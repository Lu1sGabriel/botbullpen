//! The folders of this program in the system temp directory.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, fs, io, process};

const NAME_PREFIX: &str = "botbullpen-snapshot-";

/// Locked while the folder is in use. The system unlocks it when the program ends in any way.
const LOCK_NAME: &str = "lock";

/// The part of the folder for its user. It is deleted before the lock, so that a deletion that stops
/// in the middle is finished by the next run.
const CONTENT_NAME: &str = "content";

static NEXT_FOLDER_NUMBER: AtomicU64 = AtomicU64::new(0);

/// A new folder, deleted when this value is dropped.
#[derive(Debug)]
pub(super) struct TemporaryFolder {
    content: PathBuf,
    /// Unlocked after the folder is deleted, so that nobody else deletes it at the same time.
    _lock: File,
}

impl TemporaryFolder {
    pub(super) fn create() -> io::Result<Self> {
        loop {
            let number = NEXT_FOLDER_NUMBER.fetch_add(1, Ordering::Relaxed);
            let name = format!("{NAME_PREFIX}{}-{number}", process::id());
            let folder = env::temp_dir().join(name);
            match fs::create_dir(&folder) {
                Ok(()) => {
                    let content = folder.join(CONTENT_NAME);
                    fs::create_dir(&content)?;
                    let lock = File::create_new(folder.join(LOCK_NAME))?;
                    // Before the lock, another run can take this folder for an abandoned one. It
                    // holds the lock until the folder is gone.
                    if lock.try_lock().is_ok() && content.exists() {
                        return Ok(Self {
                            content,
                            _lock: lock,
                        });
                    }
                }
                // Left by a program that was killed and had the same process number.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }

    pub(super) fn path(&self) -> &Path {
        &self.content
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        if let Some(folder) = self.content.parent() {
            remove_locked_folder(folder);
        }
    }
}

/// Deletes a folder whose lock belongs to the caller. There is nothing to do about a failure: the
/// result of the run does not depend on it, and the next run tries again.
fn remove_locked_folder(folder: &Path) {
    let content = folder.join(CONTENT_NAME);
    let _ = fs::remove_dir_all(&content);
    if !content.exists() {
        let _ = fs::remove_dir_all(folder);
    }
}

/// Deletes the folders of the runs that were killed: the ones with the name and with the lock of this
/// program, when nobody holds it. A failure leaves the folder there.
pub(super) fn remove_abandoned_folders() {
    let Ok(entries) = fs::read_dir(env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let has_the_name = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(NAME_PREFIX));
        // Not a link: it could point to any place.
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !has_the_name || !is_folder {
            continue;
        }
        let folder = entry.path();
        if let Ok(lock) = File::open(folder.join(LOCK_NAME))
            && lock.try_lock().is_ok()
        {
            remove_locked_folder(&folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::Duration;

    use super::*;

    /// Two runs can start at the same time.
    #[test]
    fn a_new_folder_is_never_taken_for_an_abandoned_one() {
        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..200 {
                        let folder = TemporaryFolder::create().unwrap();
                        thread::yield_now();
                        fs::write(folder.path().join("file"), "content").unwrap();
                    }
                });
                scope.spawn(|| {
                    for _ in 0..200 {
                        remove_abandoned_folders();
                    }
                });
            }
        });
    }

    #[test]
    fn only_the_folders_of_killed_runs_are_deleted() {
        let folder = |name: &str| {
            let path = env::temp_dir().join(format!("{NAME_PREFIX}{}-{name}", process::id()));
            fs::create_dir(&path).unwrap();
            path
        };
        let killed = folder("killed");
        fs::create_dir(killed.join(CONTENT_NAME)).unwrap();
        fs::write(killed.join(LOCK_NAME), "").unwrap();
        let of_someone_else = folder("without-a-lock");
        let in_use = TemporaryFolder::create().unwrap();

        remove_abandoned_folders();

        // Another run on this computer may be the one that deletes it.
        for _ in 0..100 {
            if !killed.exists() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(!killed.exists());
        assert!(of_someone_else.exists());
        assert!(in_use.path().exists());
        fs::remove_dir(of_someone_else).unwrap();
    }
}
