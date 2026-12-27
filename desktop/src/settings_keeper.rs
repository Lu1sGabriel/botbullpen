//! Keeps what the user chooses in the file of the settings: when it is written, in which thread, and what happens when it
//! cannot be.
//!
//! The thread of the window only calls functions that never wait. The single way for a change to get to the file is
//! [`follow`](SettingsKeeper::follow), which compares the settings of now with the ones that the file has.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::office_state::SettingsTrouble;
use crate::run_bridge::Background;
use crate::user_settings::{self, LoadedSettings, UserSettings};

/// Without another change for this long, the file is written: a text is not written at every letter.
pub const PAUSE_BEFORE_SAVING: Duration = Duration::from_secs(1);

/// How long the program waits for the last writing before it closes. A disk that does not answer cannot hold it for ever.
pub const LONGEST_WAIT_TO_CLOSE: Duration = Duration::from_secs(5);

type Wake = Arc<dyn Fn() + Send + Sync>;
type Save = Arc<dyn Fn(&Path, &UserSettings) -> io::Result<()> + Send + Sync>;
type Load = Arc<dyn Fn(&Path) -> LoadedSettings + Send + Sync>;

/// Where the settings of the user are.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    File(PathBuf),
    /// The same file, which could not be read: it may have good settings, so nothing is written over it.
    Unread(PathBuf),
    /// Nothing is kept.
    Nowhere,
}

/// What the window has to know about a job that ended.
#[derive(Debug, PartialEq, Eq)]
pub enum KeeperEvent {
    Saved,
    /// After a failure that was told, the user went back to what the file has: nothing would be lost anymore.
    NothingToSave,
    /// The file could be read at last, and its settings take the place of the ones of the window.
    Read(Box<UserSettings>),
    Trouble(SettingsTrouble),
}

struct Writing {
    content: UserSettings,
    job: Background<io::Result<()>>,
}

/// A change that the file does not have yet.
struct Change {
    content: UserSettings,
    since: Instant,
}

/// The jobs can only be used in one thread, which is the one of the window.
pub struct SettingsKeeper {
    place: Place,
    /// What the file has. `None` when it surely has nothing that can be used, so the settings of the window are written
    /// even if nobody changes them.
    saved: Option<UserSettings>,
    writing: Option<Writing>,
    reading: Option<Background<LoadedSettings>>,
    change: Option<Change>,
    /// What could not be written. It is not tried again before another change or the order of the user.
    failed: Option<UserSettings>,
    /// The window says that something could not be saved. It lasts more than `failed`, which another change forgets.
    is_failure_told: bool,
    closing: Option<Closing>,
    save: Save,
    load: Load,
    wake: Wake,
}

/// The program is about to end.
#[derive(Clone, Copy)]
struct Closing {
    since: Instant,
    /// The user already knew that the settings could not be saved, and wants to close anyway.
    is_loss_accepted: bool,
}

/// Whether the program can end now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaving {
    Now,
    /// The last change is being written.
    Wait,
    /// The last change could not be written, and the user has to see it first.
    Stay,
}

impl SettingsKeeper {
    /// Also gives the settings that the window opens with, and what the user has to know about the file.
    #[must_use]
    pub fn new(
        folder: Option<PathBuf>,
        loaded: LoadedSettings,
        wake: Wake,
    ) -> (Self, UserSettings, Option<SettingsTrouble>) {
        let (place, settings, trouble) = match folder {
            Some(folder) => opened(folder, loaded),
            None => (
                Place::Nowhere,
                UserSettings::default(),
                Some(SettingsTrouble::NoDataFolder),
            ),
        };
        let keeper = Self {
            place,
            saved: Some(settings.clone()),
            writing: None,
            reading: None,
            change: None,
            failed: None,
            is_failure_told: false,
            closing: None,
            save: Arc::new(user_settings::save),
            load: Arc::new(user_settings::load),
            wake,
        };
        (keeper, settings, trouble)
    }

    /// The end of a job, if there was one. The settings that were read have to wait while `is_locked`, because nothing of a
    /// run changes in the middle of it.
    pub fn take_event(&mut self, is_locked: bool) -> Option<KeeperEvent> {
        self.take_what_was_written()
            .or_else(|| (!is_locked).then(|| self.take_what_was_read()).flatten())
    }

    fn take_what_was_written(&mut self) -> Option<KeeperEvent> {
        let result = self.writing.as_ref()?.job.take()?;
        let Writing { content, .. } = self.writing.take()?;
        // The log of failures has the place of the panic.
        let result = result.unwrap_or_else(|_| Err(io::ErrorKind::Other.into()));
        match result {
            Ok(()) => {
                self.saved = Some(content);
                self.is_failure_told = false;
                Some(KeeperEvent::Saved)
            }
            // Another version of the program wrote the file meanwhile.
            Err(error) if error.kind() == io::ErrorKind::Unsupported => {
                self.place = Place::Nowhere;
                self.failed = Some(content);
                Some(KeeperEvent::Trouble(SettingsTrouble::NewerVersionWhileOpen))
            }
            Err(error) => Some(self.fail(content, error.kind())),
        }
    }

    fn fail(&mut self, content: UserSettings, reason: io::ErrorKind) -> KeeperEvent {
        self.failed = Some(content);
        self.is_failure_told = true;
        KeeperEvent::Trouble(SettingsTrouble::NotSaved(reason))
    }

    fn take_what_was_read(&mut self) -> Option<KeeperEvent> {
        let loaded = self.reading.as_ref()?.take()?;
        self.reading = None;
        let Place::Unread(folder) = &self.place else {
            return None;
        };
        let file = Place::File(folder.clone());
        let trouble = match loaded.unwrap_or(LoadedSettings::Unreadable(io::ErrorKind::Other)) {
            LoadedSettings::Found(settings) => {
                self.place = file;
                self.saved = Some(settings.clone());
                return Some(KeeperEvent::Read(Box::new(settings)));
            }
            // From here on, the file has nothing that could take the place of what the user chose in the window.
            LoadedSettings::Missing => {
                self.place = file;
                SettingsTrouble::GoneWhileOpen
            }
            LoadedSettings::Broken { copy } => {
                self.place = file;
                SettingsTrouble::BrokenWhileOpen { copy }
            }
            LoadedSettings::NewerVersion => {
                self.place = Place::Nowhere;
                SettingsTrouble::NewerVersionWhileOpen
            }
            LoadedSettings::Unreadable(_) => {
                return Some(KeeperEvent::Trouble(SettingsTrouble::Unreadable));
            }
        };
        self.saved = None;
        Some(KeeperEvent::Trouble(trouble))
    }

    /// Looks at the settings after each thing that may have changed them, and starts to write them when the user stopped
    /// for a moment. Only one writing happens at a time, so the newest settings are always the last ones to be written.
    pub fn follow(&mut self, settings: &UserSettings, now: Instant) -> Option<KeeperEvent> {
        let Place::File(folder) = &self.place else {
            return None;
        };
        if self
            .failed
            .as_ref()
            .is_some_and(|failed| failed != settings)
        {
            self.failed = None;
        }
        let is_in_the_file = self.writing.is_none() && self.saved.as_ref() == Some(settings);
        if is_in_the_file {
            self.change = None;
            return std::mem::take(&mut self.is_failure_told).then_some(KeeperEvent::NothingToSave);
        }
        if self.failed.is_some() {
            self.change = None;
            return None;
        }
        if self
            .change
            .as_ref()
            .is_none_or(|change| change.content != *settings)
        {
            self.change = Some(Change {
                content: settings.clone(),
                since: now,
            });
        }
        let is_the_time = self.closing.is_some() || self.next_moment().is_none_or(|due| now >= due);
        if self.writing.is_some() || !is_the_time {
            return None;
        }
        self.change = None;
        let (folder, content) = (folder.clone(), settings.clone());
        let (save, wake) = (Arc::clone(&self.save), Arc::clone(&self.wake));
        let to_write = content.clone();
        match Background::start(move || save(&folder, &to_write), move || wake()) {
            Ok(job) => {
                self.writing = Some(Writing { content, job });
                None
            }
            Err(error) => Some(self.fail(content, error.kind())),
        }
    }

    /// When [`follow`](Self::follow) has to be called again, even if nothing else happens. The end of a writing wakes the
    /// window by itself.
    #[must_use]
    pub fn next_moment(&self) -> Option<Instant> {
        let due = self
            .change
            .as_ref()
            .filter(|_| self.writing.is_none())
            .map(|change| change.since + PAUSE_BEFORE_SAVING);
        let last_moment = self
            .closing
            .map(|closing| closing.since + LONGEST_WAIT_TO_CLOSE);
        due.into_iter().chain(last_moment).min()
    }

    /// The user wants another try, with the settings of now.
    pub fn save_again(&mut self) {
        self.failed = None;
    }

    /// Reads the file that could not be read. Until it works, nothing is written.
    pub fn read_again(&mut self) -> Option<KeeperEvent> {
        let Place::Unread(folder) = &self.place else {
            return None;
        };
        if self.reading.is_some() {
            return None;
        }
        let (folder, load) = (folder.clone(), Arc::clone(&self.load));
        let wake = Arc::clone(&self.wake);
        match Background::start(move || load(&folder), move || wake()) {
            Ok(job) => {
                self.reading = Some(job);
                None
            }
            Err(_) => Some(KeeperEvent::Trouble(SettingsTrouble::Unreadable)),
        }
    }

    /// The window is about to close: from now on, a change is written without the pause.
    pub fn begin_closing(&mut self, now: Instant) {
        self.closing.get_or_insert(Closing {
            since: now,
            is_loss_accepted: self.failed.is_some(),
        });
    }

    /// Comes after [`follow`](Self::follow). After [`Leaving::Stay`], the next try to close the window is another one.
    pub fn can_close(&mut self, now: Instant) -> Leaving {
        let Some(closing) = self.closing else {
            return Leaving::Stay;
        };
        if self.failed.is_some() && !closing.is_loss_accepted {
            self.closing = None;
            return Leaving::Stay;
        }
        let is_too_late = now.saturating_duration_since(closing.since) >= LONGEST_WAIT_TO_CLOSE;
        if self.writing.is_none() || is_too_late {
            Leaving::Now
        } else {
            Leaving::Wait
        }
    }

    /// Nothing is being written, and nothing waits for it.
    #[cfg(test)]
    pub(crate) fn is_at_rest(&self) -> bool {
        self.writing.is_none() && self.change.is_none()
    }

    #[cfg(test)]
    pub(crate) fn saves_with(
        &mut self,
        save: impl Fn(&Path, &UserSettings) -> io::Result<()> + Send + Sync + 'static,
    ) {
        self.save = Arc::new(save);
    }

    #[cfg(test)]
    pub(crate) fn loads_with(
        &mut self,
        load: impl Fn(&Path) -> LoadedSettings + Send + Sync + 'static,
    ) {
        self.load = Arc::new(load);
    }
}

/// Only for the start of the program: later, what the user chose in the window counts more than a file without settings.
fn opened(
    folder: PathBuf,
    loaded: LoadedSettings,
) -> (Place, UserSettings, Option<SettingsTrouble>) {
    let settings = loaded.usable();
    let (place, trouble) = match loaded {
        LoadedSettings::Found(_) | LoadedSettings::Missing => (Place::File(folder), None),
        LoadedSettings::Broken { copy } => {
            (Place::File(folder), Some(SettingsTrouble::Broken { copy }))
        }
        LoadedSettings::NewerVersion => (Place::Nowhere, Some(SettingsTrouble::NewerVersion)),
        LoadedSettings::Unreadable(_) => (Place::Unread(folder), Some(SettingsTrouble::Unreadable)),
    };
    (place, settings, trouble)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::*;
    use crate::test_folder::TestFolder;
    use crate::user_settings::{ThemeChoice, load, save};

    /// Only stops a test that would hang.
    const DEADLINE: Duration = Duration::from_secs(30);

    /// A keeper whose jobs tell their end, and a clock that only the test moves.
    struct Kept {
        keeper: SettingsKeeper,
        settings: UserSettings,
        trouble: Option<SettingsTrouble>,
        ends: Receiver<()>,
        start: Instant,
    }

    impl Kept {
        fn new(folder: Option<&Path>, loaded: LoadedSettings) -> Self {
            let (sender, ends) = channel();
            let wake: Wake = Arc::new(move || {
                // The test ended when nobody listens.
                let _ = sender.send(());
            });
            let (keeper, settings, trouble) =
                SettingsKeeper::new(folder.map(Path::to_owned), loaded, wake);
            Self {
                keeper,
                settings,
                trouble,
                ends,
                start: Instant::now(),
            }
        }

        /// Nothing was saved in this folder yet.
        fn in_new(folder: &TestFolder) -> Self {
            Self::new(Some(folder.path()), LoadedSettings::Missing)
        }

        fn at(&self, milliseconds: u64) -> Instant {
            self.start + Duration::from_millis(milliseconds)
        }

        fn follow_at(&mut self, milliseconds: u64) {
            let now = self.at(milliseconds);
            assert_eq!(self.keeper.follow(&self.settings, now), None);
        }

        fn is_writing(&self) -> bool {
            self.keeper.writing.is_some()
        }

        fn next_event(&mut self) -> KeeperEvent {
            self.ends.recv_timeout(DEADLINE).unwrap();
            self.keeper.take_event(false).unwrap()
        }

        fn use_theme(&mut self, theme: ThemeChoice) {
            self.settings.theme = theme;
        }
    }

    impl Drop for Kept {
        /// A writing goes on after its keeper is gone, and it would make again a folder that was just deleted.
        fn drop(&mut self) {
            let nobody: Wake = Arc::new(|| {});
            self.keeper = SettingsKeeper::new(None, LoadedSettings::Missing, nobody).0;
            // The channel closes when the last writing ends.
            while self.ends.recv_timeout(DEADLINE).is_ok() {}
        }
    }

    /// Each writing waits for one word of the test. It tells what it wrote.
    fn held_writings(kept: &mut Kept) -> (Sender<io::Result<()>>, Receiver<UserSettings>) {
        let (allow, allowed) = channel();
        let (tell, written) = channel();
        let both = Mutex::new((allowed, tell));
        kept.keeper.saves_with(move |_, settings| {
            let both = both.lock().unwrap();
            both.1.send(settings.clone()).unwrap();
            both.0.recv().unwrap()
        });
        (allow, written)
    }

    fn failing(kept: &mut Kept, reason: io::ErrorKind) {
        kept.keeper.saves_with(move |_, _| Err(reason.into()));
    }

    #[test]
    fn a_change_is_written_after_a_pause_and_told_once() {
        let folder = TestFolder::new();
        let mut kept = Kept::in_new(&folder);
        kept.follow_at(0);
        assert_eq!(kept.keeper.next_moment(), None, "nothing changed");

        for (moment, letter) in [(100, "a"), (900, "ab"), (1700, "abc")] {
            kept.settings.team.reviewers[0].instructions = letter.to_owned();
            kept.follow_at(moment);
            assert!(!kept.is_writing(), "the user is still writing");
        }
        kept.follow_at(2699);
        assert!(!kept.is_writing());
        assert_eq!(kept.keeper.next_moment(), Some(kept.at(2700)));
        kept.follow_at(2700);
        assert!(kept.is_writing());

        assert_eq!(kept.next_event(), KeeperEvent::Saved);
        assert_eq!(
            load(folder.path()),
            LoadedSettings::Found(kept.settings.clone())
        );
        kept.follow_at(9000);
        assert!(!kept.is_writing());
        assert_eq!(kept.keeper.next_moment(), None);
    }

    #[test]
    fn one_writing_at_a_time_and_the_newest_one_is_the_last() {
        let folder = TestFolder::new();
        let mut kept = Kept::in_new(&folder);
        let (allow, written) = held_writings(&mut kept);
        kept.use_theme(ThemeChoice::Dark);
        kept.follow_at(0);
        kept.follow_at(1000);
        let first = written.recv_timeout(DEADLINE).unwrap();
        assert_eq!(first.theme, ThemeChoice::Dark);

        // Back to what the file had before the first writing.
        kept.use_theme(ThemeChoice::System);
        kept.follow_at(1500);
        kept.follow_at(5000);
        assert!(written.try_recv().is_err(), "the first one did not end");

        allow.send(Ok(())).unwrap();
        assert_eq!(kept.next_event(), KeeperEvent::Saved);
        kept.follow_at(5001);
        let last = written.recv_timeout(DEADLINE).unwrap();
        assert_eq!(last.theme, ThemeChoice::System);
        allow.send(Ok(())).unwrap();
        assert_eq!(kept.next_event(), KeeperEvent::Saved);
    }

    #[test]
    fn closing_writes_the_last_change_without_the_pause() {
        let folder = TestFolder::new();
        let mut kept = Kept::in_new(&folder);
        kept.use_theme(ThemeChoice::Dark);
        kept.follow_at(0);

        kept.keeper.begin_closing(kept.at(1));
        kept.follow_at(1);
        assert_eq!(kept.keeper.can_close(kept.at(1)), Leaving::Wait);
        assert_eq!(kept.next_event(), KeeperEvent::Saved);
        kept.follow_at(2);
        assert_eq!(kept.keeper.can_close(kept.at(2)), Leaving::Now);
        assert_eq!(
            load(folder.path()),
            LoadedSettings::Found(kept.settings.clone())
        );
    }

    #[test]
    fn a_disk_that_does_not_answer_holds_the_window_only_for_a_while() {
        let folder = TestFolder::new();
        let mut kept = Kept::in_new(&folder);
        let (allow, _written) = held_writings(&mut kept);
        kept.use_theme(ThemeChoice::Dark);
        kept.keeper.begin_closing(kept.at(0));
        kept.follow_at(0);

        assert_eq!(kept.keeper.can_close(kept.at(4999)), Leaving::Wait);
        assert_eq!(kept.keeper.next_moment(), Some(kept.at(5000)));
        assert_eq!(kept.keeper.can_close(kept.at(5000)), Leaving::Now);
        allow.send(Ok(())).unwrap();
    }

    #[test]
    fn a_failure_is_told_once_and_tried_again_only_for_a_reason() {
        let folder = TestFolder::new();
        let mut kept = Kept::in_new(&folder);
        failing(&mut kept, io::ErrorKind::StorageFull);
        let not_saved =
            || KeeperEvent::Trouble(SettingsTrouble::NotSaved(io::ErrorKind::StorageFull));
        kept.use_theme(ThemeChoice::Dark);
        kept.follow_at(0);
        kept.follow_at(1000);
        assert_eq!(kept.next_event(), not_saved());
        kept.follow_at(60_000);
        assert!(!kept.is_writing());

        kept.keeper.save_again();
        kept.follow_at(60_001);
        kept.follow_at(61_001);
        assert_eq!(kept.next_event(), not_saved());

        kept.keeper.saves_with(save);
        kept.use_theme(ThemeChoice::Light);
        kept.follow_at(70_000);
        kept.follow_at(71_000);
        assert_eq!(kept.next_event(), KeeperEvent::Saved);
    }

    #[test]
    fn the_window_stays_open_the_first_time_that_the_last_change_is_not_saved() {
        let folder = TestFolder::new();
        let mut kept = Kept::in_new(&folder);
        failing(&mut kept, io::ErrorKind::PermissionDenied);
        kept.use_theme(ThemeChoice::Dark);
        kept.keeper.begin_closing(kept.at(0));
        kept.follow_at(0);
        kept.next_event();
        assert_eq!(kept.keeper.can_close(kept.at(1)), Leaving::Stay);

        // The user read it, and closes the window again.
        kept.keeper.begin_closing(kept.at(9000));
        kept.follow_at(9000);
        assert_eq!(kept.keeper.can_close(kept.at(9000)), Leaving::Now);
    }

    /// The defaults of the window would take the place of the choices of the user.
    #[test]
    fn nothing_is_written_over_a_file_that_could_not_be_read() {
        let folder = TestFolder::new();
        let mut of_the_file = UserSettings {
            reduce_motion: true,
            ..UserSettings::default()
        };
        of_the_file.remember_project(PathBuf::from("C:/projects/site"));
        save(folder.path(), &of_the_file).unwrap();
        let unreadable = || LoadedSettings::Unreadable(io::ErrorKind::PermissionDenied);
        let mut kept = Kept::new(Some(folder.path()), unreadable());
        assert_eq!(kept.trouble, Some(SettingsTrouble::Unreadable));
        assert_eq!(kept.settings, UserSettings::default());

        kept.use_theme(ThemeChoice::Dark);
        kept.follow_at(0);
        kept.keeper.save_again();
        kept.follow_at(60_000);
        assert!(!kept.is_writing());
        kept.keeper.begin_closing(kept.at(60_000));
        kept.follow_at(60_001);
        assert_eq!(kept.keeper.can_close(kept.at(60_001)), Leaving::Now);

        kept.keeper.loads_with(move |_| unreadable());
        assert_eq!(kept.keeper.read_again(), None);
        let still = KeeperEvent::Trouble(SettingsTrouble::Unreadable);
        assert_eq!(kept.next_event(), still);
        kept.follow_at(70_000);
        assert!(!kept.is_writing());

        kept.keeper.loads_with(load);
        assert_eq!(kept.keeper.read_again(), None);
        let read = KeeperEvent::Read(Box::new(of_the_file.clone()));
        assert_eq!(kept.next_event(), read);
        assert_eq!(load(folder.path()), LoadedSettings::Found(of_the_file));
    }

    #[test]
    fn what_was_read_waits_for_the_end_of_a_run() {
        let folder = TestFolder::new();
        let unreadable = LoadedSettings::Unreadable(io::ErrorKind::PermissionDenied);
        let mut kept = Kept::new(Some(folder.path()), unreadable);
        kept.keeper.read_again();
        kept.ends.recv_timeout(DEADLINE).unwrap();

        assert_eq!(kept.keeper.take_event(true), None);
        let event = kept.keeper.take_event(false);
        let gone = KeeperEvent::Trouble(SettingsTrouble::GoneWhileOpen);
        assert_eq!(event, Some(gone));
    }

    /// Otherwise the window would say that they are kept, and there would be no file.
    #[test]
    fn the_settings_of_the_window_are_written_when_the_file_has_none() {
        let folder = TestFolder::new();
        let unreadable = LoadedSettings::Unreadable(io::ErrorKind::PermissionDenied);
        let mut kept = Kept::new(Some(folder.path()), unreadable);
        kept.keeper.read_again();
        kept.next_event();

        kept.follow_at(0);
        kept.follow_at(1000);

        assert_eq!(kept.next_event(), KeeperEvent::Saved);
        assert_eq!(
            load(folder.path()),
            LoadedSettings::Found(kept.settings.clone())
        );
    }

    #[test]
    fn a_file_of_a_newer_version_is_never_written() {
        let folder = TestFolder::new();
        let mut kept = Kept::new(Some(folder.path()), LoadedSettings::NewerVersion);
        assert_eq!(kept.trouble, Some(SettingsTrouble::NewerVersion));
        kept.use_theme(ThemeChoice::Dark);
        kept.follow_at(0);
        kept.follow_at(60_000);
        assert!(!kept.is_writing());

        // It can also appear while the window is open.
        let mut kept = Kept::in_new(&folder);
        failing(&mut kept, io::ErrorKind::Unsupported);
        kept.use_theme(ThemeChoice::Dark);
        kept.follow_at(0);
        kept.follow_at(1000);
        let newer = KeeperEvent::Trouble(SettingsTrouble::NewerVersionWhileOpen);
        assert_eq!(kept.next_event(), newer);
        kept.use_theme(ThemeChoice::Light);
        kept.follow_at(2000);
        kept.follow_at(60_000);
        assert!(!kept.is_writing());
    }

    #[test]
    fn a_broken_file_opens_with_the_defaults_and_a_change_makes_a_new_one() {
        let folder = TestFolder::new();
        let copy = Some(PathBuf::from("C:/copy.json"));
        let broken = LoadedSettings::Broken { copy: copy.clone() };
        let mut kept = Kept::new(Some(folder.path()), broken);
        assert_eq!(kept.trouble, Some(SettingsTrouble::Broken { copy }));
        assert_eq!(kept.settings, UserSettings::default());

        kept.follow_at(60_000);
        assert!(!kept.is_writing(), "the user changed nothing");
        kept.use_theme(ThemeChoice::Dark);
        kept.follow_at(60_001);
        kept.follow_at(61_001);
        assert_eq!(kept.next_event(), KeeperEvent::Saved);
    }

    #[test]
    fn without_a_data_folder_nothing_is_kept() {
        let mut kept = Kept::new(None, LoadedSettings::Missing);
        assert_eq!(kept.trouble, Some(SettingsTrouble::NoDataFolder));
        kept.use_theme(ThemeChoice::Dark);
        kept.follow_at(0);
        kept.follow_at(60_000);
        assert!(!kept.is_writing());
        assert_eq!(kept.keeper.next_moment(), None);
    }
}
