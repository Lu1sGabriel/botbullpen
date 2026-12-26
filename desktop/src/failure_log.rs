//! The file where the program tells its own failures, for whoever helps the user.
//!
//! It never has a request, a text of an agent, the content of a file or data of an account. The text of a
//! panic is left out too, because it often repeats the value that caused it: the place in the code is
//! enough to find the failure.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::panic::{self, Location};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::SystemTime;

use jiff::Timestamp;

const FILE_NAME: &str = "botbullpen.log";
const OLD_FILE_NAME: &str = "botbullpen.old.log";

/// Above this size, the file becomes the old one.
const LARGEST_FILE_BYTES: u64 = 1024 * 1024;

/// Above this size, nothing more is written to a file that cannot become the old one.
const CEILING_BYTES: u64 = 2 * LARGEST_FILE_BYTES;

/// Starts the log, whose folder is created if it does not exist. From then on, every panic of the
/// program has a line in it, and its text is hidden as in [`hide_text_of_panics`]. Call it once, at the
/// start.
///
/// # Errors
///
/// Returns the error of the file system when the first line cannot be written. The text of a panic is
/// hidden also then, and each panic tries to write its line again.
pub fn start_failure_log(log: &Arc<FailureLog>) -> io::Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    let started = log.append(SystemTime::now(), &format!("started version {version}"));
    replace_panic_hook(Some(Arc::clone(log)));
    started
}

/// For a program that has no folder for its log: the final program prints nothing about a panic, whose text
/// may have data of the user.
pub fn hide_text_of_panics() {
    replace_panic_hook(None);
}

fn replace_panic_hook(log: Option<Arc<FailureLog>>) {
    let previous_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if let Some(log) = &log {
            let event = panic_event(thread::current().name(), info.location());
            // The program is already failing. Whoever tells the user asks later if the line is there.
            if log.append(SystemTime::now(), &event).is_err() {
                log.lost_a_panic.store(true, Ordering::Relaxed);
            }
        }
        // It prints the text of the panic, which may have data of the user. Only a developer needs it:
        // the output of the final program may end in a file of the system.
        if cfg!(debug_assertions) {
            previous_hook(info);
        }
    }));
}

/// Opens the file for each line: failures are rare, and nothing stays open in between.
pub struct FailureLog {
    folder: PathBuf,
    /// Held while a line is written, or two threads could change the file for a new one at the same time.
    writing: Mutex<()>,
    lost_a_panic: AtomicBool,
}

impl FailureLog {
    /// Nothing is written until [`start_failure_log`].
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
            writing: Mutex::new(()),
            lost_a_panic: AtomicBool::new(false),
        }
    }

    #[must_use]
    pub fn file(&self) -> PathBuf {
        self.folder.join(FILE_NAME)
    }

    /// Writes the line of a failure that is not a panic. The event is a fixed text of the program, never one of
    /// the user, of an agent or of a library.
    pub(crate) fn tell(&self, event: &str) -> io::Result<()> {
        self.append(SystemTime::now(), event)
    }

    /// False when the line of some panic could not be written.
    pub(crate) fn has_every_panic(&self) -> bool {
        !self.lost_a_panic.load(Ordering::Relaxed)
    }

    fn append(&self, time: SystemTime, event: &str) -> io::Result<()> {
        let time = Timestamp::try_from(time)
            .map_or_else(|_| "unknown-time".to_owned(), |time| format!("{time:.3}"));
        // The lock protects no value, so it does not matter that another thread failed with it.
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);

        fs::create_dir_all(&self.folder)?;
        let path = self.file();
        let size = fs::metadata(&path).map_or(0, |file| file.len());
        if size > LARGEST_FILE_BYTES {
            let renamed = fs::rename(&path, self.folder.join(OLD_FILE_NAME));
            // Another program may be using the old file. The line matters more than the size, for a while.
            if size > CEILING_BYTES {
                renamed?;
            }
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?
            .write_all(format!("{time} {event}\n").as_bytes())
    }
}

/// Where a panic happened, without its text. The quotes keep any name of a thread in one line.
fn panic_event(thread: Option<&str>, place: Option<&Location>) -> String {
    let thread = thread.unwrap_or("unnamed");
    let place = place.map_or_else(|| "unknown place".to_owned(), ToString::to_string);
    format!("panic in thread {thread:?} at {place}")
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::test_folder::TestFolder;

    #[test]
    fn a_line_has_the_time_and_the_event() {
        let folder = TestFolder::new();
        let log = FailureLog::new(folder.path());

        log.append(at_second(1_798_200_000), "first").unwrap();
        log.append(at_second(1_798_200_001), "second").unwrap();

        assert_eq!(
            text_of(&folder, FILE_NAME),
            "2026-12-25T12:00:00.000Z first\n2026-12-25T12:00:01.000Z second\n"
        );
    }

    #[test]
    fn a_time_out_of_the_calendar_does_not_lose_the_event() {
        let folder = TestFolder::new();
        let Some(time) = UNIX_EPOCH.checked_add(Duration::from_secs(400_000_000_000)) else {
            return;
        };

        FailureLog::new(folder.path())
            .append(time, "event")
            .unwrap();

        assert_eq!(text_of(&folder, FILE_NAME), "unknown-time event\n");
    }

    #[test]
    fn a_file_over_the_limit_becomes_the_old_one() {
        let folder = TestFolder::new();
        let log = FailureLog::new(folder.path());
        let full = "x".repeat(usize::try_from(LARGEST_FILE_BYTES).unwrap());
        fs::write(folder.path().join(OLD_FILE_NAME), "older").unwrap();
        fs::write(folder.path().join(FILE_NAME), &full).unwrap();

        log.append(at_second(0), "still fits").unwrap();
        assert_eq!(text_of(&folder, OLD_FILE_NAME), "older");

        log.append(at_second(0), "new file").unwrap();
        assert_eq!(
            text_of(&folder, OLD_FILE_NAME),
            format!("{full}1970-01-01T00:00:00.000Z still fits\n")
        );
        assert_eq!(
            text_of(&folder, FILE_NAME),
            "1970-01-01T00:00:00.000Z new file\n"
        );
    }

    #[test]
    fn a_file_that_cannot_become_the_old_one_grows_up_to_the_ceiling() {
        let folder = TestFolder::new();
        let log = FailureLog::new(folder.path());
        // No system renames a file over a folder.
        fs::create_dir(folder.path().join(OLD_FILE_NAME)).unwrap();
        let size_with = |bytes: u64| {
            fs::write(
                folder.path().join(FILE_NAME),
                "x".repeat(usize::try_from(bytes).unwrap()),
            )
            .unwrap();
            let result = log.append(at_second(0), "event");
            (result.is_ok(), text_of(&folder, FILE_NAME).len() as u64)
        };
        let line = "1970-01-01T00:00:00.000Z event\n".len() as u64;

        assert_eq!(
            size_with(LARGEST_FILE_BYTES + 1),
            (true, LARGEST_FILE_BYTES + 1 + line)
        );
        assert_eq!(size_with(CEILING_BYTES), (true, CEILING_BYTES + line));
        assert_eq!(size_with(CEILING_BYTES + 1), (false, CEILING_BYTES + 1));
    }

    #[test]
    fn a_panic_is_told_by_its_thread_and_its_place() {
        let place = Location::caller();

        assert_eq!(
            panic_event(Some("run\nof the user"), Some(place)),
            format!(
                "panic in thread \"run\\nof the user\" at {}:{}:{}",
                place.file(),
                place.line(),
                place.column()
            )
        );
        assert_eq!(
            panic_event(None, None),
            "panic in thread \"unnamed\" at unknown place"
        );
    }

    fn at_second(second: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(second)
    }

    fn text_of(folder: &TestFolder, name: &str) -> String {
        fs::read_to_string(folder.path().join(name)).unwrap()
    }
}
