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
use super::snapshot_files::{SnapshotFile, SnapshotFiles, store_files};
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
    /// What the tree does not have.
    pub(super) hidden: HiddenItems,
    /// The items that were already ignored in the first snapshot, or that became ignored between two
    /// runs. They stay hidden in the next snapshots, also when an agent changes the ignore rules. What
    /// became ignored during a run is not here: it is work of the agents.
    pub(super) ignored_by_the_user: BTreeSet<String>,
    /// The hidden items that existed in the first snapshot, or that changed between two runs. A correction
    /// tells what it did to them, also when nothing is different from the first snapshot.
    hidden_items_of_the_user: BTreeSet<String>,
    /// The binary files that had text in a snapshot before this one. They stay here while they are
    /// binary, so a correction cannot approve what the run before refused.
    pub(super) text_became_binary: BTreeSet<String>,
    pub(super) git: GitState,
    /// Where the content of the files is, in the format of git.
    pub(super) packs: Vec<PathBuf>,
    /// The folder of the packs, deleted with this value.
    _folder: Arc<TemporaryFolder>,
}

impl Snapshot {
    /// Whether it is of the project that `repository` was found for.
    pub(super) fn is_of(&self, repository: &Repository) -> bool {
        self.repository.root == repository.root
            && self.repository.project_prefix == repository.project_prefix
    }

    /// Whether nothing changed between them, except what no snapshot has.
    pub(super) fn has_the_same_files(&self, other: &Self) -> bool {
        self.files == other.files
    }

    fn had_text(&self, path: &str) -> bool {
        self.files.get(path).is_some_and(SnapshotFile::has_text)
            || self.text_became_binary.contains(path)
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

    /// The same, only for the items of the user.
    pub(super) fn hidden_changes_of_the_user_since(&self, before: &Self) -> BTreeSet<NotShown> {
        let mut changes = self.hidden_changes_since(before);
        changes.retain(|item| self.hidden_items_of_the_user.contains(&item.path));
        changes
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

/// Finds the Git repository of `project`, without reading its files. Before that, it deletes what the
/// runs that were killed left in the temp directory.
pub(super) fn find_repository(
    project: &Path,
    cancel: &CancelToken,
) -> Result<Repository, SnapshotError> {
    remove_abandoned_folders();
    Repository::find(project, &GitRunner::new(project, cancel)?)
}

/// Whether a run could work in `project`: it is a folder of a Git repository that can be read. It reads no
/// file of the project.
///
/// It is quick, but it runs git, so it does not belong in the thread of a screen.
///
/// # Errors
///
/// - [`SnapshotError::Cancelled`] when the token is cancelled, also while git is working.
/// - The reason why the folder does not serve, in every other case.
pub fn check_project_folder(project: &Path, cancel: &CancelToken) -> Result<(), SnapshotError> {
    find_repository(project, cancel).map(drop)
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

/// The snapshot at the start of a correction. What became ignored since `last`, the most recent one of
/// the run before, belongs to the user, and so does each hidden item that changed: no agent was working.
/// For the same reason, the ignore rules outside of the project are read again.
///
/// # Errors
///
/// As in [`take_snapshot_since`].
pub(super) fn take_snapshot_between_runs(
    last: &Snapshot,
    cancel: &CancelToken,
) -> Result<Snapshot, SnapshotError> {
    let runner = GitRunner::new(&last.repository.root, cancel)?;
    let ignore_lists = last.repository.ignore_lists(&runner)?;
    let mut now = record_project(last.repository.clone(), ignore_lists, Some(last), runner)?;
    let became_ignored = now
        .hidden
        .ignored()
        .filter(|path| !last.hidden.ignores(path));
    now.ignored_by_the_user.extend(became_ignored.cloned());
    let changed = now.hidden_changes_since(last);
    now.hidden_items_of_the_user
        .extend(changed.into_iter().map(|item| item.path));
    Ok(now)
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
    let ignored_by_the_user = before.map_or_else(
        || found.hidden.ignored().cloned().collect(),
        |before| before.ignored_by_the_user.clone(),
    );
    let hidden_items_of_the_user = before.map_or_else(
        || found.hidden.paths().cloned().collect(),
        |before| before.hidden_items_of_the_user.clone(),
    );
    let text_became_binary = files
        .iter()
        .filter(|(path, file)| file.is_binary && before.is_some_and(|before| before.had_text(path)))
        .map(|(path, _)| path.clone())
        .collect();
    Ok(Snapshot {
        packs: private.packs()?,
        repository,
        ignore_lists,
        tree_id,
        files,
        hidden: found.hidden,
        ignored_by_the_user,
        hidden_items_of_the_user,
        text_became_binary,
        git,
        _folder: Arc::new(runner.into_folder()),
    })
}
