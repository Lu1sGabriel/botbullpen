//! The evidence of one run, in `.botbullpen/runs/<unix-seconds>/` inside the project.
//!
//! Nothing here follows a link. A cloned repository can bring one in the place of a folder of the
//! record, and an agent can create one: the evidence, and the rule that hides it from Git, would go
//! to another folder.

use std::fs::FileType;
use std::io::Write;
use std::path::{Path, PathBuf};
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
        })
    }

    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Saves one piece of evidence, in the place of anything that an agent left with that name.
    ///
    /// # Errors
    ///
    /// When the file cannot be written, for example because an agent removed the folder, or put a
    /// link in its place.
    pub(super) fn write(&self, file: &str, content: &str) -> Result<(), RecordError> {
        for folder in [&self.records, &self.runs, &self.folder] {
            check_type(folder, FileType::is_dir)?;
        }
        replace_file(&self.folder.join(file), content)
    }
}

/// Writes the ignore rule, whatever the file had: the record must never enter the diff or a commit.
fn hide_from_git(records: &Path) -> Result<(), RecordError> {
    let gitignore = records.join(".gitignore");
    match check_type(&gitignore, FileType::is_file) {
        Err(RecordError::NotWritten {
            kind: io::ErrorKind::NotFound,
            ..
        }) => {}
        other => other?,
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

        let first = RunRecord::create_at(&project.0, 1_700_000_000).unwrap();
        first.write("verdict.txt", "rejected").unwrap();
        let second = RunRecord::create_at(&project.0, 1_700_000_000).unwrap();
        second.write("verdict.txt", "approved").unwrap();
        let third = RunRecord::create_at(&project.0, 1_700_000_000).unwrap();

        assert_eq!(first.folder(), runs.join("1700000000"));
        assert_eq!(second.folder(), runs.join("1700000000-2"));
        assert_eq!(third.folder(), runs.join("1700000000-3"));
        let kept = fs::read_to_string(first.folder().join("verdict.txt")).unwrap();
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
    fn a_folder_removed_during_the_run_is_an_error() {
        let project = Project::new();
        let record = RunRecord::create_at(&project.0, 7).unwrap();
        fs::remove_dir_all(record.folder()).unwrap();

        let error = record.write("plan.md", "the plan").unwrap_err();

        assert_eq!(
            error.to_string(),
            "could not write 7 of the run record: entity not found"
        );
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
