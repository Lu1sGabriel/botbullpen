//! The copy of the user's index where git builds a snapshot.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use std::{fs, io};

use super::git_command::GitRunner;
use super::git_state::Objects;
use super::hidden_items::{
    DiskState, HiddenItems, NotShownReason, followed_links, with_folders_above,
};
use super::repository::{Repository, read_settings, refuse_unsafe_filters, utf8};
use super::{Snapshot, SnapshotError};
use crate::secret_files::{git_exclude_pathspecs, git_secret_pathspecs};

/// How the object of a submodule or other nested repository starts.
const NESTED_REPOSITORY_MODE: &[u8] = b"160000 ";

/// The exit code of `git add` when an ignore rule covers a path of the command line, also one to leave
/// out. Everything else was added: any error has another code.
const EXCLUDED_PATH_IS_IGNORED: i32 = 1;

/// The exit code of `git check-ignore` when no path is ignored.
const NOTHING_IGNORED: i32 = 1;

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

/// One line of `git ls-files -v --stage`.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Entry {
    tag: u8,
    /// The mode, the id and the stage.
    pub(super) object: Vec<u8>,
    pub(super) path: Vec<u8>,
}

/// Splits NUL-terminated output, as in `H 100644 <id> 0`, a tab and `a.txt`.
fn parse_entries(output: &[u8]) -> Vec<Entry> {
    output
        .split(|byte| *byte == 0)
        .filter_map(|entry| match entry {
            [tag, b' ', object @ ..] => split_object(object).map(|(path, object)| Entry {
                tag: *tag,
                object,
                path,
            }),
            _ => None,
        })
        .collect()
}

/// Splits `100644 <id> 0`, a tab and the path into the path and the rest.
pub(super) fn split_object(entry: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut parts = entry.splitn(2, |byte| *byte == b'\t');
    let object = parts.next()?;
    let path = parts.next()?;
    Some((path.to_vec(), object.to_vec()))
}

/// Whether the path goes through one of the links.
pub(super) fn is_behind(links: &[Vec<u8>], path: &[u8]) -> bool {
    with_folders_above(path)
        .skip(1)
        .any(|folder| links.iter().any(|link| link == folder))
}

/// What `git status` tells about the files that are not in the index, and about the user's branch.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Status {
    pub(super) branch: Option<String>,
    pub(super) commit: Option<String>,
    pub(super) untracked: Vec<Vec<u8>>,
    /// Without entering the folders that match a rule.
    pub(super) ignored: Vec<Vec<u8>>,
}

/// Reads the output of `git status --porcelain=v2 --branch -z`. A folder ends in `/`, which is left out.
fn parse_status(output: &[u8]) -> Status {
    let mut status = Status::default();
    let text = |value: &[u8]| Some(String::from_utf8_lossy(value).into_owned());
    let path = |path: &[u8]| path.strip_suffix(b"/").unwrap_or(path).to_vec();
    for line in output.split(|byte| *byte == 0) {
        if let Some(name) = line.strip_prefix(b"# branch.head ") {
            status.branch = text(name).filter(|name| name != "(detached)");
        } else if let Some(id) = line.strip_prefix(b"# branch.oid ") {
            status.commit = text(id).filter(|id| id != "(initial)");
        } else if let Some(untracked) = line.strip_prefix(b"? ") {
            status.untracked.push(path(untracked));
        } else if let Some(ignored) = line.strip_prefix(b"! ") {
            status.ignored.push(path(ignored));
        }
    }
    status
}

/// Leaves these paths out of a git command.
fn exclude_paths(paths: &[impl AsRef<[u8]>]) -> Result<Vec<String>, SnapshotError> {
    paths
        .iter()
        .map(|path| Ok(format!(":(exclude,literal){}", utf8(path.as_ref())?)))
        .collect()
}

/// An index in the temporary folder of the runner.
pub(super) struct TemporaryIndex<'a> {
    runner: &'a GitRunner<'a>,
    root: &'a Path,
}

impl<'a> TemporaryIndex<'a> {
    fn path(&self) -> PathBuf {
        self.runner.temporary_file("index")
    }

    /// A git command that uses this index instead of the user's.
    fn git(&self) -> Command {
        let mut command = self.runner.git(self.root);
        command.env("GIT_INDEX_FILE", self.path());
        command
    }

    fn run(&self, command: &mut Command) -> Result<Vec<u8>, SnapshotError> {
        self.runner.run(command)
    }

    /// Starting from the user's index keeps the tracked files that match .gitignore.
    pub(super) fn copy_from_user(
        repository: &'a Repository,
        runner: &'a GitRunner,
    ) -> Result<Self, SnapshotError> {
        let index = Self {
            runner,
            root: &repository.root,
        };
        copy_index(&repository.index, &index.path())
            .map_err(|error| SnapshotError::from_io("copy the index", &error))?;
        Ok(index)
    }

    pub(super) fn remove_secret_files(&self) -> Result<(), SnapshotError> {
        self.run(
            self.git()
                .args(["rm", "--cached", "-r", "--force", "--quiet"])
                .args(["--sparse", "--ignore-unmatch", "--"])
                .args(git_secret_pathspecs()),
        )?;
        Ok(())
    }

    pub(super) fn list(&self) -> Result<Vec<Entry>, SnapshotError> {
        let output = self.run(self.git().args(["ls-files", "-v", "--stage", "-z"]))?;
        Ok(parse_entries(&output))
    }

    fn is_on_disk(&self, path: &[u8]) -> Result<bool, SnapshotError> {
        DiskState::of(&self.root.join(utf8(path)?))
            .map(|state| state != DiskState::Missing)
            .map_err(|error| SnapshotError::from_io("look for a file", &error))
    }

    /// The links to folders that git would follow, without the ignored ones, where git does not enter.
    pub(super) fn visible_links(&self) -> Result<Vec<Vec<u8>>, SnapshotError> {
        let links = followed_links(self.root, &|| self.runner.is_cancelled())?;
        if links.is_empty() {
            return Ok(links);
        }
        let list: Vec<&[u8]> = links.iter().map(Vec::as_slice).collect();
        let ignored = self.runner.run_with_code(
            self.git()
                .args(["check-ignore", "--stdin", "-z"])
                .stdin(self.runner.input_file(&list)?),
            NOTHING_IGNORED,
        )?;
        let ignored: HashSet<&[u8]> = ignored.split(|byte| *byte == 0).collect();
        Ok(links
            .iter()
            .filter(|link| !ignored.contains(link.as_slice()))
            .cloned()
            .collect())
    }

    /// Makes git look at the files the user told it to ignore with `git update-index`
    /// (`--assume-unchanged` and `--skip-worktree`): a change to them must be in the diff.
    ///
    /// A sparse checkout has the skip-worktree mark in the files that it left out of the disk, and
    /// without it they would look like deletions. They keep the mark, but only the ones that were
    /// `left_out_before`, when there is a snapshot from before: an agent can mark a file and remove it.
    /// Returns the files that kept the mark.
    pub(super) fn clear_user_marks(
        &self,
        entries: &[Entry],
        left_out_before: Option<&HashSet<Vec<u8>>>,
    ) -> Result<HashSet<Vec<u8>>, SnapshotError> {
        let mut assume_unchanged = Vec::new();
        let mut skip_worktree = Vec::new();
        let mut left_out = HashSet::new();
        for Entry { tag, path, .. } in entries {
            // Lowercase means assume-unchanged, and the letter S means skip-worktree.
            if tag.is_ascii_lowercase() {
                assume_unchanged.push(path.as_slice());
            }
            if tag.eq_ignore_ascii_case(&b'S') {
                let was_left_out = left_out_before.is_none_or(|before| before.contains(path));
                if was_left_out && !self.is_on_disk(path)? {
                    left_out.insert(path.clone());
                } else {
                    skip_worktree.push(path.as_slice());
                }
            }
        }
        self.update(&["--no-assume-unchanged", "--stdin"], &assume_unchanged)?;
        self.update(&["--no-skip-worktree", "--stdin"], &skip_worktree)?;
        Ok(left_out)
    }

    pub(super) fn status(&self, left_out: &[Vec<u8>]) -> Result<Status, SnapshotError> {
        let output = self.run(
            self.git()
                .args(["status", "--porcelain=v2", "--branch", "-z"])
                .args(["--no-renames", "--no-ahead-behind"])
                .args(["--untracked-files=all", "--ignored=matching"])
                .args(["--ignore-submodules=all", "--"])
                .args(exclude_paths(left_out)?),
        )?;
        Ok(parse_status(&output))
    }

    /// Puts back the files of `before` that are no longer in the user's index, so git compares them
    /// with the disk even when they are ignored now.
    pub(super) fn track_files_of(
        &self,
        before: &Snapshot,
        entries: &[&Entry],
        links: &[Vec<u8>],
    ) -> Result<(), SnapshotError> {
        let tracked: HashSet<&[u8]> = entries.iter().map(|entry| entry.path.as_slice()).collect();
        let missing: Vec<Vec<u8>> = before
            .files
            .iter()
            .filter(|(path, _)| !tracked.contains(path.as_slice()) && !is_behind(links, path))
            .map(|(path, object)| [object.as_slice(), b"\t", path].concat())
            .collect();
        let missing: Vec<&[u8]> = missing.iter().map(Vec::as_slice).collect();
        self.update(&["--index-info"], &missing)
    }

    /// Records what is on disk, except secret files, new files that are ignored and `left_out`. Returns
    /// every file of the index.
    pub(super) fn add_everything(&self, left_out: &[Vec<u8>]) -> Result<Objects, SnapshotError> {
        let nested = self.nested_repositories()?;
        self.runner.run_with_code(
            self.git()
                .args(["add", "--all", "--sparse", "--"])
                .args(git_exclude_pathspecs())
                .args(exclude_paths(left_out)?)
                .args(exclude_paths(&nested)?),
            EXCLUDED_PATH_IS_IGNORED,
        )?;
        let nested: Vec<&[u8]> = nested.iter().map(Vec::as_slice).collect();
        self.update(&["--stdin"], &nested)?;
        Ok(self
            .list()?
            .into_iter()
            .map(|entry| (entry.path, entry.object))
            .collect())
    }

    /// The submodules and other nested repositories of the index that are on disk. `git add` would run
    /// `git status` inside them, with the filters of their own settings, and it leaves out the
    /// submodules with `ignore = all`. `git update-index` only reads their current commit.
    fn nested_repositories(&self) -> Result<Vec<Vec<u8>>, SnapshotError> {
        let mut nested = Vec::new();
        for entry in self.list()? {
            let is_nested = entry.object.starts_with(NESTED_REPOSITORY_MODE);
            // The others are folders that nobody initialized, or that a sparse checkout left out.
            if is_nested && self.is_on_disk(&[&entry.path, b"/.git".as_slice()].concat())? {
                nested.push(entry.path);
            }
        }
        Ok(nested)
    }

    pub(super) fn add_nested_repositories(
        &self,
        hidden: &mut HiddenItems,
        files: &Objects,
    ) -> Result<(), SnapshotError> {
        for (path, object) in files {
            if let Some(commit) = object.strip_prefix(NESTED_REPOSITORY_MODE) {
                let state = self.state_of_nested(path, commit)?;
                hidden.add(path, NotShownReason::NestedRepository, state);
            }
        }
        Ok(())
    }

    /// The files that git changes before it stores them. When what it stores stays the same, no diff
    /// tells that the file on disk is another one.
    pub(super) fn add_filtered_files(
        &self,
        hidden: &mut HiddenItems,
        files: &Objects,
    ) -> Result<(), SnapshotError> {
        let paths: Vec<&[u8]> = files.keys().map(Vec::as_slice).collect();
        for path in self.runner.filtered_files_among(&mut self.git(), &paths)? {
            hidden.add_from_disk(self.root, &path, NotShownReason::Filtered)?;
        }
        Ok(())
    }

    /// The secret files are the ones that git knows, by the index or as untracked files, and that
    /// [`Self::add_everything`] left out of `files`.
    pub(super) fn add_secret_files<'path>(
        &self,
        hidden: &mut HiddenItems,
        known: impl Iterator<Item = &'path Vec<u8>>,
        files: &Objects,
    ) -> Result<(), SnapshotError> {
        for path in known {
            let is_left_out = !files.contains_key(path) && !hidden.ignores(path);
            if is_left_out && self.is_on_disk(path)? {
                hidden.add_from_disk(self.root, path, NotShownReason::SecretFile)?;
            }
        }
        Ok(())
    }

    /// What changed inside a nested repository since its commit, or [`DiskState::Unknown`] when git
    /// cannot tell it without running a command of the settings of that repository.
    fn state_of_nested(&self, path: &[u8], commit: &[u8]) -> Result<DiskState, SnapshotError> {
        let folder = self.root.join(utf8(path)?);
        if !self.is_on_disk(&[path, b"/.git".as_slice()].concat())? {
            return DiskState::of(&folder)
                .map_err(|error| SnapshotError::from_io("look for a file", &error));
        }
        // Without its own `.git`, git would look for the repository around it.
        let nested_git = || {
            let mut command = self.runner.git(&folder);
            command
                .env("GIT_CEILING_DIRECTORIES", self.root)
                // The index of that repository belongs to the user too.
                .env("GIT_OPTIONAL_LOCKS", "0");
            command
        };
        let status = read_settings(nested_git(), self.runner)
            .and_then(|settings| refuse_unsafe_filters(&settings))
            .and_then(|()| {
                self.runner.run(
                    nested_git()
                        .args(["status", "--porcelain", "-z", "--no-renames"])
                        .args(["--untracked-files=all", "--ignore-submodules=dirty"]),
                )
            });
        let status = match status {
            Err(SnapshotError::Cancelled) => return Err(SnapshotError::Cancelled),
            Err(_) => return Ok(DiskState::Unknown),
            Ok(status) => status,
        };
        let mut changes = Vec::new();
        for line in status.split(|byte| *byte == 0) {
            // Two letters and a space come before the path.
            if let Some(file) = line.get(3..) {
                let state = DiskState::of(&folder.join(utf8(file)?))
                    .map_err(|error| SnapshotError::from_io("look for a file", &error))?;
                changes.push((line.to_vec(), state));
            }
        }
        Ok(DiskState::Repository {
            commit: commit.to_vec(),
            changes,
        })
    }

    pub(super) fn remove<'path>(
        &self,
        paths: impl IntoIterator<Item = &'path Vec<u8>>,
    ) -> Result<(), SnapshotError> {
        let paths: Vec<&[u8]> = paths.into_iter().map(Vec::as_slice).collect();
        self.update(&["--force-remove", "--stdin"], &paths)
    }

    /// Runs `git update-index` on a list, or does nothing when it is empty.
    fn update(&self, options: &[&str], lines: &[&[u8]]) -> Result<(), SnapshotError> {
        if lines.is_empty() {
            return Ok(());
        }
        let input = self.runner.input_file(lines)?;
        self.run(
            self.git()
                .args(["update-index", "-z"])
                .args(options)
                .stdin(input),
        )?;
        Ok(())
    }

    pub(super) fn write_tree(&self) -> Result<String, SnapshotError> {
        let tree_id = self.run(self.git().arg("write-tree"))?;
        Ok(String::from_utf8_lossy(&tree_id).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_listing_whatever_the_file_names() {
        let output = "H 1 a 0\ta.txt\0h 1 b 0\tcom espaço.txt\0s 1 c 2\ttwo\nlines\t.txt\0";

        let entries: Vec<_> = parse_entries(output.as_bytes())
            .into_iter()
            .map(|entry| {
                let text = |bytes| String::from_utf8(bytes).unwrap();
                (entry.tag, text(entry.object), text(entry.path))
            })
            .collect();

        let entry = |tag, object: &str, path: &str| (tag, object.to_owned(), path.to_owned());
        assert_eq!(
            entries,
            [
                entry(b'H', "1 a 0", "a.txt"),
                entry(b'h', "1 b 0", "com espaço.txt"),
                entry(b's', "1 c 2", "two\nlines\t.txt"),
            ]
        );
    }

    #[test]
    fn reads_the_status_with_and_without_a_branch() {
        let output =
            b"# branch.oid abc\0# branch.head main\x001 .M N... a.txt\0? new.txt\0? lib/\0! out/\0";
        let status = parse_status(output);

        assert_eq!(status.commit.as_deref(), Some("abc"));
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.untracked, [b"new.txt".as_slice(), b"lib"]);
        assert_eq!(status.ignored, [b"out"]);
        assert_eq!(
            parse_status(b"# branch.oid (initial)\0# branch.head (detached)\0"),
            Status::default()
        );
    }
}
