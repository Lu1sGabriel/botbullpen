//! What the agents changed: the difference between two snapshots of the project.
//!
//! A snapshot is a Git tree written through a temporary index, so the user's index, branch and
//! commits are never touched. The tree and file objects stay unreachable in the repository, and
//! `git gc` removes them later.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, fs, io, process};

use crate::secret_files::{git_exclude_pathspecs, git_secret_pathspecs};

/// The inherited `GIT_*` variables that are kept. They point to the user's settings files, which hold
/// the global ignore list: without it, files the user always ignores would enter the diff.
const KEPT_VARIABLES: &[&str] = &[
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_CONFIG_SYSTEM",
];

/// Settings that replace the user's in every command.
const FIXED_SETTINGS: &[&str] = &[
    // Prints accents in paths as they are, not as octal escapes.
    "core.quotePath=false",
    // `true` makes `git add` reject files because of their line endings.
    "core.safecrlf=false",
    // Keeps the temporary index in one file, with nothing written next to the user's index.
    "core.splitIndex=false",
    // Does not start the file system monitor daemon.
    "core.fsmonitor=false",
    "diff.suppressBlankEmpty=false",
    // The hooks of the user, from a file and from the settings: they could change the project.
    "core.hooksPath=/dev/null",
    "hook.post-index-change.enabled=false",
    // Otherwise a sparse checkout hides the skip-worktree mark of the files that are on disk.
    "sparse.expectFilesOutsideOfPatterns=true",
    // With a sparse index, `git status` reports a folder as ignored even when it has tracked files.
    "index.sparse=false",
];

static NEXT_FOLDER_NUMBER: AtomicU64 = AtomicU64::new(0);

/// The content of the project at one moment, without ignored and secret files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    tree_id: String,
    /// The files and folders that were ignored at the first snapshot: they belong to the user.
    ignored: HashSet<Vec<u8>>,
    /// The files marked with `git update-index --skip-worktree` that were on disk in this snapshot
    /// or in an earlier one. A sparse checkout has the same mark in files that never were.
    skipped_on_disk: HashSet<Vec<u8>>,
}

impl Snapshot {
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
    #[error("git failed: {detail}")]
    GitFailed { detail: String },
}

impl SnapshotError {
    /// Uses the kind of the error, because its message comes in the language of the system.
    fn from_io(action: &str, error: &io::Error) -> Self {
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
pub fn take_snapshot(project: &Path) -> Result<Snapshot, SnapshotError> {
    let index = TemporaryIndex::copy_from_user(project)?;
    let entries = index.list()?;
    let skipped_on_disk = index.clear_user_marks(&entries, HashSet::new())?;
    let ignored = index.ignored_paths()?;
    index.add_everything()?;

    Ok(Snapshot {
        tree_id: index.write_tree()?,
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
pub fn take_snapshot_since(project: &Path, before: &Snapshot) -> Result<Snapshot, SnapshotError> {
    let index = TemporaryIndex::copy_from_user(project)?;
    let entries = index.list()?;
    let skipped_on_disk = index.clear_user_marks(&entries, before.skipped_on_disk.clone())?;
    index.track_files_of(before, &entries)?;
    index.add_everything()?;
    index.remove_ignored_by(before)?;

    Ok(Snapshot {
        tree_id: index.write_tree()?,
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
/// Returns [`SnapshotError`] when `project` is not in a Git repository or git fails.
pub fn diff_between(
    project: &Path,
    before: &Snapshot,
    after: &Snapshot,
) -> Result<String, SnapshotError> {
    let root = find_repository_root(project)?;
    // Only the attributes of the project count, not the ones of this machine.
    let diff = run(git(&root)
        .env("GIT_ATTR_NOSYSTEM", "1")
        .args(["-c", "core.attributesFile=", "-c", "attr.tree="])
        .args(["diff-tree", "-p", "-r", "--full-index"])
        .args(["--no-ext-diff", "--no-textconv", "--no-color"])
        .arg("--ignore-submodules=none")
        .args([&before.tree_id, &after.tree_id]))?;
    Ok(String::from_utf8_lossy(&diff).into_owned())
}

/// The top folder of the repository: from there the pathspecs reach every file.
fn find_repository_root(project: &Path) -> Result<PathBuf, SnapshotError> {
    let path_to_root = git_path(project, &["rev-parse", "--show-cdup"]).map_err(|error| {
        // Git has no specific exit code for this. The text is stable because of LC_ALL=C.
        match error {
            SnapshotError::GitFailed { detail } if detail.contains("not a git repository") => {
                SnapshotError::NotAGitRepository
            }
            other => other,
        }
    })?;
    Ok(project.join(path_to_root))
}

/// Runs a git command that prints one path.
fn git_path(folder: &Path, arguments: &[&str]) -> Result<PathBuf, SnapshotError> {
    let output = run(git(folder).args(arguments))?;
    Ok(PathBuf::from(utf8(&output)?.trim_end_matches(['\r', '\n'])))
}

fn utf8(path: &[u8]) -> Result<&str, SnapshotError> {
    str::from_utf8(path).map_err(|_| SnapshotError::GitFailed {
        detail: format!("not valid UTF-8: {}", String::from_utf8_lossy(path)),
    })
}

/// Copies the user's index, or does nothing in a new repository that has none yet.
///
/// Git compares the date of the index with the dates of the files to find the ones changed right
/// after they were staged, so the copy keeps the original date.
fn copy_index(user_index: &Path, copy: &Path) -> io::Result<()> {
    let modified = match fs::metadata(user_index) {
        Ok(metadata) => metadata.modified()?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    fs::copy(user_index, copy)?;
    fs::File::options()
        .write(true)
        .open(copy)?
        .set_modified(modified)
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

/// A git command that behaves the same whatever the user's language, variables and settings.
fn git(folder: &Path) -> Command {
    let mut command = Command::new("git");
    command.current_dir(folder).env("LC_ALL", "C");
    for (name, _) in env::vars_os() {
        // Windows ignores the case of variable names.
        let upper_name = name.to_string_lossy().to_uppercase();
        if upper_name.starts_with("GIT_") && !KEPT_VARIABLES.contains(&upper_name.as_str()) {
            command.env_remove(name);
        }
    }
    for setting in FIXED_SETTINGS {
        command.args(["-c", setting]);
    }
    command
}

/// Runs the command and returns what it printed.
fn run(command: &mut Command) -> Result<Vec<u8>, SnapshotError> {
    let output = command
        .output()
        .map_err(|error| SnapshotError::from_io("run git in the project folder", &error))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    Err(SnapshotError::GitFailed {
        detail: format!("{}: {}", output.status, errors.trim()),
    })
}

/// An index in a new folder of the system temp directory, deleted when dropped, also after an error.
struct TemporaryIndex {
    root: PathBuf,
    folder: PathBuf,
}

impl TemporaryIndex {
    fn create(root: PathBuf) -> Result<Self, SnapshotError> {
        loop {
            let number = NEXT_FOLDER_NUMBER.fetch_add(1, Ordering::Relaxed);
            let name = format!("botbullpen-snapshot-{}-{number}", process::id());
            let folder = env::temp_dir().join(name);
            match fs::create_dir(&folder) {
                Ok(()) => return Ok(Self { root, folder }),
                // Left by a program that was killed and had the same process number.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(SnapshotError::from_io("create a temporary folder", &error));
                }
            }
        }
    }

    fn path(&self) -> PathBuf {
        self.folder.join("index")
    }

    /// A git command that uses this index instead of the user's.
    fn git(&self) -> Command {
        let mut command = git(&self.root);
        command.env("GIT_INDEX_FILE", self.path());
        command
    }

    /// A copy of the user's index without the secret files.
    ///
    /// Starting from the user's index keeps the tracked files that match .gitignore.
    fn copy_from_user(project: &Path) -> Result<Self, SnapshotError> {
        let index = Self::create(find_repository_root(project)?)?;
        let user_index = git_path(&index.root, &["rev-parse", "--git-path", "index"])?;
        copy_index(&index.root.join(user_index), &index.path())
            .map_err(|error| SnapshotError::from_io("copy the index", &error))?;
        run(index
            .git()
            .args(["rm", "--cached", "-r", "--force", "--quiet"])
            .args(["--sparse", "--ignore-unmatch", "--"])
            .args(git_secret_pathspecs()))?;
        Ok(index)
    }

    fn list(&self) -> Result<Vec<Entry>, SnapshotError> {
        let output = run(self.git().args(["ls-files", "-v", "-z"]))?;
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
        let output = run(self
            .git()
            .args(["status", "--porcelain", "-z", "--no-renames"])
            .args(["--untracked-files=all", "--ignored=matching"])
            .arg("--ignore-submodules=all"))?;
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
        let tree = run(self.git().args(["ls-tree", "-r", "-z", &before.tree_id]))?;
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
        run(self
            .git()
            .args(["add", "--all", "--sparse", "--"])
            .args(git_exclude_pathspecs()))?;
        self.update_nested_repositories()
    }

    /// Records the current commit of each submodule and nested repository. `git add` leaves out the
    /// submodules with `ignore = all` in the settings, which `git update-index` does not read.
    fn update_nested_repositories(&self) -> Result<(), SnapshotError> {
        let listing = run(self.git().args(["ls-files", "--stage", "-z"]))?;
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
        let list = self.folder.join("list");
        let mut content = lines.join(&0);
        content.push(0);
        let input = fs::write(&list, content)
            .and_then(|()| fs::File::open(&list))
            .map_err(|error| SnapshotError::from_io("write the list of paths", &error))?;
        run(self
            .git()
            .args(["update-index", "-z"])
            .args(options)
            .stdin(input))?;
        Ok(())
    }

    fn write_tree(&self) -> Result<String, SnapshotError> {
        let tree_id = run(self.git().arg("write-tree"))?;
        Ok(String::from_utf8_lossy(&tree_id).trim().to_owned())
    }
}

impl Drop for TemporaryIndex {
    fn drop(&mut self) {
        // Nothing to do about a failure here: the result is already decided, and the folder only
        // holds file names and hashes, in the system temp directory.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[cfg(test)]
mod tests {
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
