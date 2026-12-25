//! What the agents changed: the difference between two snapshots of the project.
//!
//! A snapshot is a Git tree written through a temporary index, so the user's index, branch and
//! commits are never touched. The tree and file objects stay unreachable in the repository, and
//! `git gc` removes them later.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use std::{fs, io};

use super::git_command::{GitRunner, git};
use super::repository::{Repository, Settings, changed_settings, refuse_unsafe_filters, utf8};
use crate::agents::CancelToken;
use crate::secret_files::{git_exclude_pathspecs, git_secret_pathspecs};

/// The content of the project at one moment, without ignored and secret files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    tree_id: String,
    repository: Repository,
    settings: Settings,
    /// The files and folders that were ignored at the first snapshot: they belong to the user.
    ignored: HashSet<Vec<u8>>,
    /// The files marked with `git update-index --skip-worktree` that were on disk in this snapshot
    /// or in an earlier one. A sparse checkout has the same mark in files that never were.
    skipped_on_disk: HashSet<Vec<u8>>,
}

impl Snapshot {
    /// Whether nothing changed between them, except what no snapshot has.
    pub(super) fn has_the_same_files(&self, other: &Self) -> bool {
        self.tree_id == other.tree_id
    }

    /// Whether the path or a folder above it was ignored at the first snapshot.
    fn ignores(&self, path: &[u8]) -> bool {
        let mut folders = path
            .iter()
            .enumerate()
            .filter(|(_, byte)| **byte == b'/')
            .map(|(end, _)| &path[..end]);
        self.ignored.contains(path) || folders.any(|folder| self.ignored.contains(folder))
    }
}

/// Why a snapshot or a diff could not be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotError {
    #[error("the folder is not inside a Git repository")]
    NotAGitRepository,
    /// The repository itself, not the user, tells git to run a command for each file. It would run
    /// without a request.
    #[error("the repository has an unsafe filter: {setting}")]
    UnsafeFilter { setting: String },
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

/// Records the current content of the whole repository that contains `project`, before the agents work.
///
/// # Errors
///
/// Returns [`SnapshotError`] when `project` is not in a Git repository or git fails.
pub fn take_snapshot(project: &Path, cancel: &CancelToken) -> Result<Snapshot, SnapshotError> {
    let runner = GitRunner::new(cancel)?;
    let repository = Repository::find(project, &runner)?;
    let references = repository.references(&runner)?;
    let settings = repository.settings(&references, &runner)?;
    refuse_unsafe_filters(&settings)?;

    let index = TemporaryIndex::copy_from_user(&repository, &runner)?;
    let entries = index.list()?;
    let skipped_on_disk = index.clear_user_marks(&entries, HashSet::new())?;
    let ignored = index.ignored_paths()?;
    index.add_everything()?;

    Ok(Snapshot {
        tree_id: index.write_tree()?,
        repository: repository.clone(),
        settings,
        ignored,
        skipped_on_disk,
    })
}

/// Records the current content after the agents worked, to compare with `before`.
///
/// The agents may have changed the ignore rules or the index, so what counts comes from `before`:
/// its files stay in the snapshot while they are on disk, and the files ignored at the first
/// snapshot stay out.
///
/// # Errors
///
/// Returns [`SnapshotError`] when `project` is not in a Git repository or git fails.
pub fn take_snapshot_since(
    project: &Path,
    before: &Snapshot,
    cancel: &CancelToken,
) -> Result<Snapshot, SnapshotError> {
    let runner = GitRunner::new(cancel)?;
    let repository = Repository::find(project, &runner)?;
    let references = repository.references(&runner)?;
    let settings = repository.settings(&references, &runner)?;
    let changed_settings = if repository == before.repository {
        changed_settings(&before.settings, &settings)
    } else {
        vec![".git".to_owned()]
    };
    if !changed_settings.is_empty() {
        return Err(SnapshotError::SettingsChanged {
            settings: changed_settings,
        });
    }

    let index = TemporaryIndex::copy_from_user(&repository, &runner)?;
    let entries = index.list()?;
    let skipped_on_disk = index.clear_user_marks(&entries, before.skipped_on_disk.clone())?;
    index.track_files_of(before, &entries)?;
    index.add_everything()?;
    index.remove_ignored_by(before)?;

    Ok(Snapshot {
        tree_id: index.write_tree()?,
        repository: repository.clone(),
        settings,
        ignored: before.ignored.clone(),
        skipped_on_disk,
    })
}

/// The unified diff from `before` to `after`, empty when nothing changed.
///
/// Bytes that are not valid UTF-8 appear as the replacement character.
///
/// # Errors
///
/// Returns [`SnapshotError`] when git fails.
pub fn diff_between(
    before: &Snapshot,
    after: &Snapshot,
    cancel: &CancelToken,
) -> Result<String, SnapshotError> {
    let runner = GitRunner::new(cancel)?;
    let root = &after.repository.root;
    // Git does not check that an object has the content of its name, and an agent can write a false
    // one before the snapshot does.
    for (new, old) in [(after, before), (before, after)] {
        runner.run(
            git(root)
                .args(["rev-list", "--objects", "--verify-objects", "--quiet"])
                .args([&new.tree_id, "--not", &old.tree_id]),
        )?;
    }
    let diff = runner.run(
        git(root)
            // Only the attributes of the project count, not the ones of this machine, and they come
            // from the old snapshot: an agent could add one that hides what it did.
            .env("GIT_ATTR_NOSYSTEM", "1")
            .env("GIT_ATTR_SOURCE", &before.tree_id)
            // Without an index. With the one of the user, git takes the content from the project when
            // the size and the date of a file did not change, and shows it as the old content.
            .env("GIT_INDEX_FILE", runner.temporary_file("no-index"))
            .args(["-c", "core.attributesFile="])
            .args(["diff-tree", "-p", "-r", "--full-index"])
            .args(["--no-ext-diff", "--no-textconv", "--no-color"])
            .arg("--ignore-submodules=none")
            .args([&before.tree_id, &after.tree_id]),
    )?;
    Ok(String::from_utf8_lossy(&diff).into_owned())
}

/// Copies the user's index, or does nothing in a new repository that has none yet.
///
/// Git reads a file again only when its size or its date is not the one of the index, or when it is
/// newer than the index. An agent can restore both, so the copy gets a date older than any file: git
/// then compares every content.
fn copy_index(user_index: &Path, copy: &Path) -> io::Result<()> {
    match fs::copy(user_index, copy) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        other => other?,
    };
    // Zero would mean that the date is unknown.
    let one_second_after_1970 = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
    fs::File::options()
        .write(true)
        .open(copy)?
        .set_modified(one_second_after_1970)
}

/// One line of `git ls-files -v`: the tag and the path.
type Entry = (u8, Vec<u8>);

/// Splits NUL-terminated output, as in `H a.txt`, into tags and paths.
fn parse_entries(output: &[u8]) -> Vec<Entry> {
    output
        .split(|byte| *byte == 0)
        .filter_map(|entry| match entry {
            [tag, b' ', path @ ..] => Some((*tag, path.to_vec())),
            _ => None,
        })
        .collect()
}

/// Only "not found" means absent: any other error could hide a change.
fn is_on_disk(file: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(file) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// An index in the temporary folder of the runner.
struct TemporaryIndex<'a> {
    runner: &'a GitRunner<'a>,
    root: &'a Path,
}

impl<'a> TemporaryIndex<'a> {
    fn path(&self) -> PathBuf {
        self.runner.temporary_file("index")
    }

    /// A git command that uses this index instead of the user's.
    fn git(&self) -> Command {
        let mut command = git(self.root);
        command.env("GIT_INDEX_FILE", self.path());
        command
    }

    fn run(&self, command: &mut Command) -> Result<Vec<u8>, SnapshotError> {
        self.runner.run(command)
    }

    /// A copy of the user's index without the secret files.
    ///
    /// Starting from the user's index keeps the tracked files that match .gitignore.
    fn copy_from_user(
        repository: &'a Repository,
        runner: &'a GitRunner,
    ) -> Result<Self, SnapshotError> {
        let index = Self {
            runner,
            root: &repository.root,
        };
        copy_index(&repository.index, &index.path())
            .map_err(|error| SnapshotError::from_io("copy the index", &error))?;
        index.run(
            index
                .git()
                .args(["rm", "--cached", "-r", "--force", "--quiet"])
                .args(["--sparse", "--ignore-unmatch", "--"])
                .args(git_secret_pathspecs()),
        )?;
        Ok(index)
    }

    fn list(&self) -> Result<Vec<Entry>, SnapshotError> {
        let output = self.run(self.git().args(["ls-files", "-v", "-z"]))?;
        Ok(parse_entries(&output))
    }

    /// Makes git look at the files the user told it to ignore with `git update-index`
    /// (`--assume-unchanged` and `--skip-worktree`): a change to them must be in the diff.
    ///
    /// The skip-worktree files that never were on disk keep the mark, or a sparse checkout would
    /// look like deletions. Returns the others, added to `skipped_on_disk`.
    fn clear_user_marks(
        &self,
        entries: &[Entry],
        mut skipped_on_disk: HashSet<Vec<u8>>,
    ) -> Result<HashSet<Vec<u8>>, SnapshotError> {
        let mut assume_unchanged = Vec::new();
        let mut skip_worktree = Vec::new();
        for (tag, path) in entries {
            // Lowercase means assume-unchanged, and the letter S means skip-worktree.
            if tag.is_ascii_lowercase() {
                assume_unchanged.push(path.as_slice());
            }
            if tag.eq_ignore_ascii_case(&b'S') {
                let on_disk = is_on_disk(&self.root.join(utf8(path)?))
                    .map_err(|error| SnapshotError::from_io("look for a file", &error))?;
                if on_disk {
                    skipped_on_disk.insert(path.clone());
                }
                if skipped_on_disk.contains(path) {
                    skip_worktree.push(path.as_slice());
                }
            }
        }
        self.update(&["--no-assume-unchanged", "--stdin"], &assume_unchanged)?;
        self.update(&["--no-skip-worktree", "--stdin"], &skip_worktree)?;
        Ok(skipped_on_disk)
    }

    /// The untracked paths that match an ignore rule, without entering the folders that match one.
    fn ignored_paths(&self) -> Result<HashSet<Vec<u8>>, SnapshotError> {
        let output = self.run(
            self.git()
                .args(["status", "--porcelain", "-z", "--no-renames"])
                .args(["--untracked-files=all", "--ignored=matching"])
                .arg("--ignore-submodules=all"),
        )?;
        Ok(output
            .split(|byte| *byte == 0)
            .filter_map(|line| line.strip_prefix(b"!! "))
            .map(|path| path.strip_suffix(b"/").unwrap_or(path).to_vec())
            .collect())
    }

    /// Puts back the files of `before` that are no longer in the user's index, so git compares them
    /// with the disk even when they are ignored now.
    fn track_files_of(&self, before: &Snapshot, entries: &[Entry]) -> Result<(), SnapshotError> {
        let tracked: HashSet<&[u8]> = entries.iter().map(|(_, path)| path.as_slice()).collect();
        let tree = self.run(self.git().args(["ls-tree", "-r", "-z", &before.tree_id]))?;
        // Each entry is `mode type id`, a tab and the path, which `--index-info` reads as it is.
        let missing: Vec<&[u8]> = tree
            .split(|byte| *byte == 0)
            .filter(|entry| {
                let mut parts = entry.splitn(2, |byte| *byte == b'\t');
                parts.nth(1).is_some_and(|path| !tracked.contains(path))
            })
            .collect();
        self.update(&["--index-info"], &missing)
    }

    /// Records what is on disk, except secret files and new files that are ignored.
    fn add_everything(&self) -> Result<(), SnapshotError> {
        self.run(
            self.git()
                .args(["add", "--all", "--sparse", "--"])
                .args(git_exclude_pathspecs()),
        )?;
        self.update_nested_repositories()
    }

    /// Records the current commit of each submodule and nested repository. `git add` leaves out the
    /// submodules with `ignore = all` in the settings, which `git update-index` does not read.
    fn update_nested_repositories(&self) -> Result<(), SnapshotError> {
        let listing = self.run(self.git().args(["ls-files", "--stage", "-z"]))?;
        let mut on_disk = Vec::new();
        // Each entry is `mode id stage`, a tab and the path. This mode is the one of a repository.
        let nested = listing
            .split(|byte| *byte == 0)
            .filter_map(|entry| entry.strip_prefix(b"160000 "))
            .filter_map(|entry| entry.splitn(2, |byte| *byte == b'\t').nth(1));
        for path in nested {
            // The ones that a sparse checkout left out stay as they are.
            if is_on_disk(&self.root.join(utf8(path)?))
                .map_err(|error| SnapshotError::from_io("look for a file", &error))?
            {
                on_disk.push(path);
            }
        }
        self.update(&["--stdin"], &on_disk)
    }

    /// Takes out what the agents exposed by changing the ignore rules or with `git add --force`.
    fn remove_ignored_by(&self, before: &Snapshot) -> Result<(), SnapshotError> {
        let entries = self.list()?;
        let exposed: Vec<&[u8]> = entries
            .iter()
            .map(|(_, path)| path.as_slice())
            .filter(|path| before.ignores(path))
            .collect();
        self.update(&["--force-remove", "--stdin"], &exposed)
    }

    /// Runs `git update-index` on a list, or does nothing when it is empty.
    fn update(&self, options: &[&str], lines: &[&[u8]]) -> Result<(), SnapshotError> {
        if lines.is_empty() {
            return Ok(());
        }
        // Git reads the list from a file, because a pipe could block with both sides waiting.
        let list = self.runner.temporary_file("list");
        let mut content = lines.join(&0);
        content.push(0);
        let input = fs::write(&list, content)
            .and_then(|()| fs::File::open(&list))
            .map_err(|error| SnapshotError::from_io("write the list of paths", &error))?;
        self.run(
            self.git()
                .args(["update-index", "-z"])
                .args(options)
                .stdin(input),
        )?;
        Ok(())
    }

    fn write_tree(&self) -> Result<String, SnapshotError> {
        let tree_id = self.run(self.git().arg("write-tree"))?;
        Ok(String::from_utf8_lossy(&tree_id).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    #[test]
    fn splits_the_listing_whatever_the_file_names() {
        let output = "H a.txt\0h com espaço.txt\0s two\nlines.txt\0";

        assert_eq!(
            parse_entries(output.as_bytes()),
            [
                (b'H', b"a.txt".to_vec()),
                (b'h', "com espaço.txt".as_bytes().to_vec()),
                (b's', b"two\nlines.txt".to_vec()),
            ]
        );
    }

    #[test]
    fn only_not_found_means_absent_from_disk() {
        let folder = env::temp_dir();

        assert!(is_on_disk(&folder).unwrap());
        assert!(!is_on_disk(&folder.join("botbullpen-missing-file")).unwrap());
        let error = is_on_disk(Path::new("invalid\0name")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }
}
