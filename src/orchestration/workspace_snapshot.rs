//! What the agents changed: the difference between two snapshots of the project.
//!
//! A snapshot is a Git tree written through a temporary index, so the user's index, branch and
//! commits are never touched. The tree and file objects stay unreachable in the repository, and
//! `git gc` removes them later.

use std::collections::{BTreeSet, HashSet};
use std::io;
use std::path::Path;

use super::git_command::GitRunner;
use super::git_state::{GitChange, GitState, Objects, StagedObjects};
use super::hidden_items::{DiskState, HiddenItems, NotShown, NotShownReason};
use super::repository::{Repository, Settings, changed_settings, refuse_unsafe_filters};
use super::run_record::RECORDS_FOLDER;
use super::temporary_index::{Entry, TemporaryIndex, is_behind};
use crate::agents::CancelToken;

/// The content of the project at one moment, without ignored and secret files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub(super) tree_id: String,
    /// What the tree has.
    pub(super) files: Objects,
    pub(super) repository: Repository,
    settings: Settings,
    pub(super) git: GitState,
    /// What the tree does not have. An item stays here in the next snapshots, also when an agent
    /// changes the ignore rules: what was ignored belongs to the user.
    hidden: HiddenItems,
    /// The files that a sparse checkout left out of the disk since the first snapshot. The tree has
    /// them as they are in the index.
    left_out_of_disk: HashSet<Vec<u8>>,
}

impl Snapshot {
    /// Whether nothing changed between them, except what no snapshot has.
    pub(super) fn has_the_same_files(&self, other: &Self) -> bool {
        self.tree_id == other.tree_id
    }

    /// The paths of the files whose content is not the one of `before`, also the new and the removed
    /// ones.
    pub(super) fn changed_files_since(&self, before: &Self) -> BTreeSet<String> {
        let files = before.files.keys().chain(self.files.keys());
        files
            .filter(|path| before.files.get(*path) != self.files.get(*path))
            .map(|path| String::from_utf8_lossy(path).into_owned())
            .collect()
    }

    /// The paths of the files of the project, from its folder. The other ones of the repository are
    /// not here.
    pub(super) fn project_files(&self) -> impl Iterator<Item = &str> {
        let prefix = self.repository.project_prefix.as_bytes();
        self.files
            .keys()
            .filter_map(|path| path.strip_prefix(prefix))
            .filter_map(|path| str::from_utf8(path).ok())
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

    /// The first snapshot already refused the unsafe filters.
    fn refuse_other_settings(
        &self,
        repository: &Repository,
        settings: &Settings,
    ) -> Result<(), SnapshotError> {
        let changed = if *repository == self.repository {
            changed_settings(&self.settings, settings)
        } else {
            vec![".git".to_owned()]
        };
        if changed.is_empty() {
            return Ok(());
        }
        Err(SnapshotError::SettingsChanged { settings: changed })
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
    /// The repository itself, not the user, tells git to run a command for each file. It would run
    /// without a request.
    #[error("the repository has an unsafe filter: {setting}")]
    UnsafeFilter { setting: String },
    /// An ignore rule covers the whole project, so git would never see a change.
    #[error("git ignores the folder of the project")]
    ProjectIgnored,
    /// What an agent, or the user, changed in the settings of the repository since the first
    /// snapshot. From then on a diff can hide or replace content, so there is none.
    #[error("the settings of the repository changed: {}", settings.join(", "))]
    SettingsChanged { settings: Vec<String> },
    /// The user cancelled while git was working.
    #[error("cancelled")]
    Cancelled,
    #[error("git failed: {detail}")]
    GitFailed { detail: String },
    /// A file or folder of the project that Git cannot read, so nobody can review it: another program
    /// keeps it open, the user has no access, it has a name that Windows reserves (`nul`), or it is a
    /// repository without commits.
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
}

/// Checks that `project` is in a Git repository, without reading its files.
pub(super) fn check_repository(project: &Path, cancel: &CancelToken) -> Result<(), SnapshotError> {
    Repository::find(project, &GitRunner::new(project, cancel)?).map(drop)
}

/// Records the current content of the whole repository that contains `project`, before the agents work.
///
/// # Errors
///
/// Returns [`SnapshotError`] when `project` is not in a Git repository or git fails.
pub fn take_snapshot(project: &Path, cancel: &CancelToken) -> Result<Snapshot, SnapshotError> {
    record_project(project, None, cancel)
}

/// Records the current content after the agents worked, to compare with `before`.
///
/// The agents may have changed the ignore rules or the index, so what counts comes from `before`:
/// its files stay in the snapshot while they are on disk, and the files that were ignored stay out.
///
/// # Errors
///
/// Returns [`SnapshotError`] when `project` is not in a Git repository or git fails.
pub fn take_snapshot_since(
    project: &Path,
    before: &Snapshot,
    cancel: &CancelToken,
) -> Result<Snapshot, SnapshotError> {
    record_project(project, Some(before), cancel)
}

fn record_project(
    project: &Path,
    before: Option<&Snapshot>,
    cancel: &CancelToken,
) -> Result<Snapshot, SnapshotError> {
    let runner = GitRunner::new(project, cancel)?;
    let repository = Repository::find(project, &runner)?;
    let references = repository.references(&runner)?;
    let settings = repository.settings(&references, &runner)?;
    // Before any command that reads the files, because a filter runs then.
    match before {
        Some(before) => before.refuse_other_settings(&repository, &settings)?,
        None => refuse_unsafe_filters(&settings)?,
    }

    let index = TemporaryIndex::copy_from_user(&repository, &runner)?;
    let user_entries = index.list()?;
    let left_out_of_disk =
        index.clear_user_marks(&user_entries, before.map(|before| &before.left_out_of_disk))?;
    index.remove_secret_files()?;
    let links = index.visible_links()?;
    let (entries, behind_links): (Vec<_>, Vec<_>) = user_entries
        .iter()
        .partition(|entry| !is_behind(&links, &entry.path));
    index.remove(behind_links.iter().map(|entry| &entry.path))?;
    if let Some(before) = before {
        index.track_files_of(before, &entries, &links)?;
    }

    // The evidence of the runs is not part of the project, whatever the ignore rules say.
    let records = format!("{}{RECORDS_FOLDER}", repository.project_prefix).into_bytes();
    let left_out: Vec<Vec<u8>> = links.iter().cloned().chain([records]).collect();
    // First, because it reads every file, and then the index is up to date for `git status`.
    let mut files = index.add_everything(&left_out)?;
    let status = index.status(&left_out)?;
    let mut hidden = match before {
        Some(before) => before.hidden.read_again(&repository.root)?,
        None => HiddenItems::default(),
    };
    for path in &status.ignored {
        if !hidden.ignores(path) {
            hidden.add_from_disk(&repository.root, path, NotShownReason::Ignored)?;
        }
    }
    if hidden.ignores(repository.project_prefix.trim_end_matches('/').as_bytes()) {
        return Err(SnapshotError::ProjectIgnored);
    }

    if let Some(before) = before {
        // What the agents exposed by changing the ignore rules or with `git add --force`.
        let exposed: Vec<Vec<u8>> = files
            .extract_if(|path, _| before.hidden.ignores(path))
            .map(|(path, _)| path)
            .collect();
        index.remove(&exposed)?;
    }
    index.add_filtered_files(&mut hidden, &files)?;
    for path in &links {
        hidden.add(path, NotShownReason::FolderLink, DiskState::Unknown);
    }
    index.add_nested_repositories(&mut hidden, &files)?;
    let known = entries.iter().map(|entry| &entry.path);
    index.add_secret_files(&mut hidden, known.chain(&status.untracked), &files)?;

    Ok(Snapshot {
        tree_id: index.write_tree()?,
        files,
        settings,
        git: GitState {
            branch: status.branch,
            commit: status.commit,
            references,
            staged: staged_objects(user_entries),
        },
        repository: repository.clone(),
        hidden,
        left_out_of_disk,
    })
}

fn staged_objects(entries: Vec<Entry>) -> StagedObjects {
    let mut staged = StagedObjects::new();
    for entry in entries {
        staged.entry(entry.path).or_default().push(entry.object);
    }
    staged
}
