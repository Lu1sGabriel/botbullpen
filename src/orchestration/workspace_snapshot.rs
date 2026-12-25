//! What the agents changed: the difference between two snapshots of the project.
//!
//! A snapshot is a Git tree in a repository of this program, in the system temp directory. The
//! repository of the user is only read, and what an agent writes there cannot change a snapshot.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::git_command::GitRunner;
use super::git_state::{GitChange, GitState};
use super::hidden_items::{HiddenItems, NotShown};
use super::private_repository::PrivateRepository;
use super::project_walk::ProjectWalk;
use super::repository::{IgnoreLists, Repository, name_without_case};
use super::run_record::RECORDS_FOLDER;
use super::snapshot_files::{SnapshotFiles, store_files};
use super::temporary_folder::{TemporaryFolder, remove_abandoned_folders};
use crate::agents::CancelToken;

/// The content of the project at one moment, without ignored and secret files. The files stay in a
/// temporary folder until the last copy of this value is dropped.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub(super) repository: Repository,
    ignore_lists: IgnoreLists,
    /// The files, with Unix line endings.
    pub(super) tree_id: String,
    pub(super) files: SnapshotFiles,
    /// What the tree does not have. An item stays here in the next snapshots, also when an agent
    /// changes the ignore rules: what was ignored belongs to the user.
    pub(super) hidden: HiddenItems,
    pub(super) git: GitState,
    /// Where the content of the files is, in the format of git.
    pub(super) packs: Vec<PathBuf>,
    /// The folder of the packs, deleted with this value.
    _folder: Arc<TemporaryFolder>,
}

impl Snapshot {
    /// Whether nothing changed between them, except what no snapshot has.
    pub(super) fn has_the_same_files(&self, other: &Self) -> bool {
        self.files == other.files
    }

    /// The paths of the files whose content is not the one of `before`, also the new and the removed
    /// ones.
    pub(super) fn changed_files_since(&self, before: &Self) -> BTreeSet<String> {
        let files = before.files.keys().chain(self.files.keys());
        files
            .filter(|path| before.files.get(*path) != self.files.get(*path))
            .cloned()
            .collect()
    }

    /// The paths of the files of the project, from its folder. The other ones of the repository are
    /// not here.
    pub(super) fn project_files(&self) -> impl Iterator<Item = &str> {
        self.files
            .keys()
            .filter_map(|path| path.strip_prefix(&self.repository.project_prefix))
    }

    /// What changed since `before` in the items that no snapshot has.
    #[must_use]
    pub fn hidden_changes_since(&self, before: &Self) -> BTreeSet<NotShown> {
        self.hidden.changes_since(&before.hidden)
    }

    /// What moved in Git since `before`.
    #[must_use]
    pub fn git_changes_since(&self, before: &Self) -> BTreeSet<GitChange> {
        self.git.changes_since(&before.git)
    }
}

/// Why a snapshot or a diff could not be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotError {
    /// It does not exist, it is a file, or the user has no access.
    #[error("the folder of the project cannot be read")]
    FolderNotReadable,
    #[error("the folder is not inside a Git repository")]
    NotAGitRepository,
    /// It is not installed, or it is only inside the project, where an agent could have put it.
    #[error("git was not found outside of the project")]
    GitNotFound,
    /// The folder is the inside of a repository, such as a bare one, or the settings of the repository
    /// point to another folder. The snapshots would not show the project.
    #[error("the files of the repository are not in the folder")]
    FilesElsewhere,
    /// An ignore rule covers the whole project, so git would never see a change.
    #[error("git ignores the folder of the project")]
    ProjectIgnored,
    /// The user cancelled while git was working.
    #[error("cancelled")]
    Cancelled,
    #[error("git failed: {detail}")]
    GitFailed { detail: String },
    /// A file or folder of the project that nobody can review: another program keeps it open, the user
    /// has no access, or its name is not valid Unicode. A folder ends in `/`.
    #[error("could not read {path}")]
    NotReadable { path: String },
}

impl SnapshotError {
    /// Uses the kind of the error, because its message comes in the language of the system.
    pub(super) fn from_io(action: &str, error: &io::Error) -> Self {
        Self::GitFailed {
            detail: format!("could not {action}: {}", error.kind()),
        }
    }

    pub(super) fn not_readable(path: &str) -> Self {
        Self::NotReadable {
            path: path.to_owned(),
        }
    }
}

/// Checks that `project` is in a Git repository, without reading its files. Before that, it deletes
/// what the runs that were killed left in the temp directory.
pub(super) fn check_repository(project: &Path, cancel: &CancelToken) -> Result<(), SnapshotError> {
    remove_abandoned_folders();
    Repository::find(project, &GitRunner::new(project, cancel)?).map(drop)
}

/// Records the current content of the whole repository that contains `project`, before the agents work.
///
/// # Errors
///
/// Returns [`SnapshotError`] when `project` is not in a Git repository, git fails, or a file cannot be
/// read.
pub fn take_snapshot(project: &Path, cancel: &CancelToken) -> Result<Snapshot, SnapshotError> {
    let runner = GitRunner::new(project, cancel)?;
    let repository = Repository::find(project, &runner)?;
    let ignore_lists = repository.ignore_lists(&runner)?;
    record_project(repository, ignore_lists, None, runner)
}

/// Records the current content after the agents worked, to compare with `before`.
///
/// The agents may have changed the ignore rules or the repository, so what counts comes from `before`:
/// where the project is, the ignore rules outside of it, the files that stay in the snapshot although
/// they are ignored now, and the ignored ones that stay out.
///
/// # Errors
///
/// Returns [`SnapshotError`] when git fails or a file cannot be read.
pub fn take_snapshot_since(
    before: &Snapshot,
    cancel: &CancelToken,
) -> Result<Snapshot, SnapshotError> {
    record_project(
        before.repository.clone(),
        before.ignore_lists.clone(),
        Some(before),
        GitRunner::new(&before.repository.root, cancel)?,
    )
}

fn record_project(
    repository: Repository,
    ignore_lists: IgnoreLists,
    before: Option<&Snapshot>,
    runner: GitRunner,
) -> Result<Snapshot, SnapshotError> {
    let git = GitState::read(&repository, &runner)?;
    let private = PrivateRepository::create(&runner, &repository.object_format)?;
    private.use_ignore_lists(&ignore_lists)?;
    let found = ProjectWalk {
        repository: &repository,
        private: &private,
        runner: &runner,
        before,
        tracked: &git.tracked_files().map(name_without_case).collect(),
        records: &format!("{}{RECORDS_FOLDER}", repository.project_prefix),
    }
    .run()?;
    if found
        .hidden
        .ignores(repository.project_prefix.trim_end_matches('/'))
    {
        return Err(SnapshotError::ProjectIgnored);
    }
    let (tree_id, files) = store_files(&found.files, &repository.root, &private, &runner)?;
    Ok(Snapshot {
        packs: private.packs()?,
        repository,
        ignore_lists,
        tree_id,
        files,
        hidden: found.hidden,
        git,
        _folder: Arc::new(runner.into_folder()),
    })
}
