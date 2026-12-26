//! The evidence of one run, in `.botbullpen/runs/<unix-seconds>/` inside the project.
//!
//! Nothing here follows a link. A cloned repository can bring one in the place of a folder of the
//! record, and an agent can create one: the evidence, and the rule that hides it from Git, would go
//! to another folder.

use std::collections::BTreeMap;
use std::fs::{File, FileType, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

pub(super) const RECORDS_FOLDER: &str = ".botbullpen";

/// Hides the whole records folder, this rule included, from Git.
const IGNORE_EVERYTHING: &str = "*\n";

/// Why the evidence could not be saved.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    /// It keeps the kind of the error, because the message comes in the language of the system.
    #[error("could not write {item} of the run record: {kind}")]
    NotWritten { item: String, kind: io::ErrorKind },
    #[error("{item} of the run record is a link or has the wrong type")]
    Replaced { item: String },
    /// Two runs at the same time would review the changes of each other.
    #[error("another run is working in the project")]
    AnotherRun,
}

impl RecordError {
    fn not_written(path: &Path, error: &io::Error) -> Self {
        Self::NotWritten {
            item: name_of(path),
            kind: error.kind(),
        }
    }
}

/// The folder of one run. No other run ever uses it.
#[derive(Debug)]
pub(super) struct RunRecord {
    records: PathBuf,
    runs: PathBuf,
    folder: PathBuf,
    /// By the name of the file. The agents can write in the folder, so this is what counts.
    evidence: Mutex<BTreeMap<String, String>>,
    /// Locked while the run lasts. The system unlocks it when the program ends, also after a crash.
    _lock: File,
}

impl RunRecord {
    /// Creates the folder of a run that starts now, out of the reach of Git.
    ///
    /// # Errors
    ///
    /// When the project folder does not exist or cannot be written, or when something else is in the
    /// place of the record, which stays untouched.
    pub(super) fn create(project: &Path) -> Result<Self, RecordError> {
        // A clock before 1970 only makes the name strange.
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        Self::create_at(project, seconds)
    }

    /// Runs that start in the same second get `<seconds>`, `<seconds>-2`, `<seconds>-3`...
    fn create_at(project: &Path, seconds: u64) -> Result<Self, RecordError> {
        let records = project.join(RECORDS_FOLDER);
        ensure_folder(&records)?;
        let lock = lock_project(&records)?;
        let runs = records.join("runs");
        ensure_folder(&runs)?;
        hide_from_git(&records)?;

        let mut folder = runs.join(seconds.to_string());
        let mut number = 1;
        while !create_new_folder(&folder)? {
            number += 1;
            folder = runs.join(format!("{seconds}-{number}"));
        }
        Ok(Self {
            records,
            runs,
            folder,
            evidence: Mutex::default(),
            _lock: lock,
        })
    }

    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Saves one piece of evidence, in the place of anything that an agent left with that name.
    ///
    /// # Errors
    ///
    /// When the file cannot be written, for example because an agent put a link in the place of the
    /// folder.
    pub(super) fn write(&self, file: &str, content: &str) -> Result<(), RecordError> {
        self.keep(file, content);
        self.write_file(file, content)
    }

    /// Keeps one piece of evidence that the agents still working must not read, until
    /// [`Self::write_all`].
    pub(super) fn keep(&self, file: &str, content: &str) {
        self.evidence
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(file.to_owned(), content.to_owned());
    }

    /// Saves everything that [`Self::write`] and [`Self::keep`] got, also what was already written: an
    /// agent could have changed it.
    ///
    /// # Errors
    ///
    /// The first one, as in [`Self::write`], after trying every file.
    pub(super) fn write_all(&self) -> Result<(), RecordError> {
        let evidence = self.evidence.lock().unwrap_or_else(PoisonError::into_inner);
        let mut result = Ok(());
        for (file, content) in evidence.iter() {
            result = result.and(self.write_file(file, content));
        }
        result
    }

    fn write_file(&self, file: &str, content: &str) -> Result<(), RecordError> {
        // An agent that runs `git clean -fdx` deletes all of them.
        for folder in [&self.records, &self.runs, &self.folder] {
            ensure_folder(folder)?;
        }
        hide_from_git(&self.records)?;
        replace_file(&self.folder.join(file), content)
    }
}

/// Checks that a folder that came in [`RunEvent::RecordCreated`](super::RunEvent::RecordCreated) is still the one of
/// the record, before showing it to the user: nothing in its place, or in the place of `runs` or `.botbullpen`, is a
/// link. What is above them is the project, which the user chose, also when there is a link in its path.
///
/// # Errors
///
/// When one of the three is a link, is not a folder or does not exist.
pub fn check_record_folder(folder: &Path) -> Result<(), RecordError> {
    let mut from_the_run_to_the_records = folder.ancestors().take(3);
    from_the_run_to_the_records.try_for_each(|folder| check_type(folder, FileType::is_dir))
}

/// Takes the lock of the project, or fails when another run has it.
fn lock_project(records: &Path) -> Result<File, RecordError> {
    let path = records.join("lock");
    check_type_if_present(&path, FileType::is_file)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|error| RecordError::not_written(&path, &error))?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => Err(RecordError::AnotherRun),
        Err(TryLockError::Error(error)) => Err(RecordError::not_written(&path, &error)),
    }
}

/// Writes the ignore rule, whatever the file had: the record must never enter the diff or a commit.
fn hide_from_git(records: &Path) -> Result<(), RecordError> {
    let gitignore = records.join(".gitignore");
    check_type_if_present(&gitignore, FileType::is_file)?;
    if fs::read_to_string(&gitignore).is_ok_and(|content| content == IGNORE_EVERYTHING) {
        return Ok(());
    }
    replace_file(&gitignore, IGNORE_EVERYTHING)
}

/// Removes the old file, if any, and creates a new one, because writing over the old one could reach
/// the target of a link. The creation fails if anything has the name again, also a link.
fn replace_file(file: &Path, content: &str) -> Result<(), RecordError> {
    let removed = match fs::remove_file(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    };
    removed
        .and_then(|()| fs::File::create_new(file))
        .and_then(|mut created| created.write_all(content.as_bytes()))
        .map_err(|error| RecordError::not_written(file, &error))
}

/// Does not create the parents: a wrong project path must not become a new folder.
fn ensure_folder(folder: &Path) -> Result<(), RecordError> {
    create_new_folder(folder)?;
    check_type(folder, FileType::is_dir)
}

/// Checks what is in the path itself. For the standard library a link is neither a folder nor a file,
/// and a Windows junction is a link too.
fn check_type(path: &Path, is_expected: fn(&FileType) -> bool) -> Result<(), RecordError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| RecordError::not_written(path, &error))?;
    if is_expected(&metadata.file_type()) {
        Ok(())
    } else {
        Err(RecordError::Replaced {
            item: name_of(path),
        })
    }
}

fn check_type_if_present(
    path: &Path,
    is_expected: fn(&FileType) -> bool,
) -> Result<(), RecordError> {
    match check_type(path, is_expected) {
        Err(RecordError::NotWritten {
            kind: io::ErrorKind::NotFound,
            ..
        }) => Ok(()),
        other => other,
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Whether the folder was created now. `false` means that the name is already taken.
fn create_new_folder(folder: &Path) -> Result<bool, RecordError> {
    match fs::create_dir(folder) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(RecordError::not_written(folder, &error)),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::{env, process};

    use super::*;

    static NEXT_PROJECT: AtomicU32 = AtomicU32::new(0);

    /// An empty folder, deleted when the test ends.
    struct Project(PathBuf);

    impl Project {
        fn new() -> Self {
            let number = NEXT_PROJECT.fetch_add(1, Ordering::Relaxed);
            let name = format!("botbullpen record ação {}-{number}", process::id());
            let folder = env::temp_dir().join(name);
            // Left by a test that was killed and had the same process number.
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            // A panic here would hide the failure of the test itself.
            if let Err(error) = fs::remove_dir_all(&self.0) {
                eprintln!("could not remove {}: {error}", self.0.display());
            }
        }
    }

    #[test]
    fn runs_in_the_same_second_get_different_folders() {
        let project = Project::new();
        let runs = project.0.join(".botbullpen").join("runs");

        for (expected, verdict) in [
            ("1700000000", "rejected"),
            ("1700000000-2", "approved"),
            ("1700000000-3", "approved"),
        ] {
            let record = RunRecord::create_at(&project.0, 1_700_000_000).unwrap();
            record.write("verdict.txt", verdict).unwrap();
            assert_eq!(record.folder(), runs.join(expected));
        }

        let kept = fs::read_to_string(runs.join("1700000000").join("verdict.txt")).unwrap();
        assert_eq!(kept, "rejected");
    }

    #[test]
    fn hides_the_records_from_git_whatever_was_there() {
        let project = Project::new();
        let gitignore = project.0.join(".botbullpen").join(".gitignore");
        fs::create_dir(project.0.join(".botbullpen")).unwrap();
        fs::write(&gitignore, "!runs\n").unwrap();

        RunRecord::create_at(&project.0, 1).unwrap();

        assert_eq!(fs::read_to_string(&gitignore).unwrap(), "*\n");
    }

    #[test]
    fn only_one_run_at_a_time_has_the_project() {
        let project = Project::new();
        let first = RunRecord::create(&project.0).unwrap();

        let error = RunRecord::create(&project.0).unwrap_err();
        assert_eq!(error, RecordError::AnotherRun);

        drop(first);
        RunRecord::create(&project.0).unwrap();
    }

    /// Another program, such as an editor, may have the file open.
    #[test]
    fn leaves_a_correct_ignore_rule_alone() {
        let project = Project::new();
        drop(RunRecord::create(&project.0).unwrap());
        let gitignore = project.0.join(".botbullpen").join(".gitignore");
        let written = fs::metadata(&gitignore).unwrap().created().unwrap();
        let mut permissions = fs::metadata(&gitignore).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&gitignore, permissions).unwrap();

        RunRecord::create(&project.0).unwrap();

        assert_eq!(
            fs::metadata(&gitignore).unwrap().created().unwrap(),
            written
        );
    }

    #[test]
    fn saves_everything_and_what_an_agent_changed() {
        let project = Project::new();
        let record = RunRecord::create(&project.0).unwrap();
        record.write("review-1.md", "REPROVADO").unwrap();
        record.write("plan.md", "the plan").unwrap();
        fs::write(record.folder().join("review-1.md"), "APROVADO").unwrap();
        fs::remove_file(record.folder().join("plan.md")).unwrap();
        record.keep("review-2.md", "APROVADO");

        record.write_all().unwrap();

        let read = |file| fs::read_to_string(record.folder().join(file)).unwrap();
        assert_eq!(read("review-1.md"), "REPROVADO");
        assert_eq!(read("plan.md"), "the plan");
        assert_eq!(read("review-2.md"), "APROVADO");
    }

    #[test]
    fn a_file_that_cannot_be_saved_does_not_lose_the_others() {
        let project = Project::new();
        let record = RunRecord::create(&project.0).unwrap();
        record.keep("plan.md", "the plan");
        record.keep("review-1.md", "APROVADO");
        fs::create_dir(record.folder().join("plan.md")).unwrap();

        record.write_all().unwrap_err();

        let review = record.folder().join("review-1.md");
        assert_eq!(fs::read_to_string(review).unwrap(), "APROVADO");
    }

    #[test]
    fn a_missing_project_is_not_created() {
        let project = Project::new();
        let missing = project.0.join("missing");

        let error = RunRecord::create(&missing).unwrap_err();

        assert_eq!(
            error.to_string(),
            "could not write .botbullpen of the run record: entity not found"
        );
        assert!(!missing.exists());
    }

    #[test]
    fn a_file_that_cannot_be_written_is_an_error() {
        let project = Project::new();
        let record = RunRecord::create(&project.0).unwrap();
        fs::create_dir(record.folder().join("plan.md")).unwrap();

        let error = record.write("plan.md", "the plan").unwrap_err();

        assert!(
            matches!(&error, RecordError::NotWritten { item, .. } if item == "plan.md"),
            "{error}"
        );
    }

    #[test]
    fn a_folder_removed_during_the_run_is_created_again() {
        let project = Project::new();
        let record = RunRecord::create_at(&project.0, 7).unwrap();
        record.write("request.txt", "the request").unwrap();
        fs::remove_dir_all(project.0.join(".botbullpen")).unwrap();

        record.write("plan.md", "the plan").unwrap();
        record.write_all().unwrap();

        let read = |file| fs::read_to_string(record.folder().join(file)).unwrap();
        assert_eq!(read("request.txt"), "the request");
        assert_eq!(read("plan.md"), "the plan");
        let gitignore = project.0.join(".botbullpen").join(".gitignore");
        assert_eq!(fs::read_to_string(gitignore).unwrap(), "*\n");
    }

    /// An agent may have left a file with the name of the evidence, also as another name (hard link)
    /// of a file outside the record.
    #[test]
    fn replaces_a_file_without_writing_through_it() {
        let project = Project::new();
        let user_file = project.0.join("notes.txt");
        fs::write(&user_file, "of the user").unwrap();
        fs::create_dir(project.0.join(".botbullpen")).unwrap();
        let gitignore = project.0.join(".botbullpen").join(".gitignore");
        fs::hard_link(&user_file, &gitignore).unwrap();

        let record = RunRecord::create(&project.0).unwrap();
        let verdict = record.folder().join("verdict.txt");
        fs::hard_link(&user_file, &verdict).unwrap();
        record.write("verdict.txt", "rejected").unwrap();

        assert_eq!(fs::read_to_string(&gitignore).unwrap(), "*\n");
        assert_eq!(fs::read_to_string(&verdict).unwrap(), "rejected");
        assert_eq!(fs::read_to_string(&user_file).unwrap(), "of the user");
    }
}
