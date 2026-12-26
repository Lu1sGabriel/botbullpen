//! Where the user is in Git (branch, commit, references, staged content and settings), to tell what
//! moved during a run.
//!
//! No snapshot depends on it, so a change here is told and does not end the run: the user may fetch, or
//! work in another branch or worktree. Staged content is different: it goes into the next commit.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::SnapshotError;
use super::git_command::GitRunner;
use super::repository::{References, Repository, Settings, texts};

/// The kind and the id of an object of git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GitObject {
    /// As `100644`.
    pub(super) mode: String,
    pub(super) id: String,
}

/// What the index has for a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Staged {
    Object(GitObject),
    /// Nothing can be committed until somebody decides.
    Conflict,
}

/// Something that changed in Git during the run, by the user or by an agent. No diff shows it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum GitChange {
    /// Another branch is checked out.
    CurrentBranch,
    /// The branch has another commit: a new one, or an older one.
    CurrentCommit,
    /// Another branch, a tag, the stash or a remote branch, as `refs/heads/other`.
    Reference(String),
    /// The path of a file whose staged content changed, or is not staged anymore. A new commit that has
    /// it tells the same.
    Staged(String),
    /// The path of a file that git was told not to compare with the disk (`assume-unchanged` or
    /// `skip-worktree`): `git status` does not show its changes.
    HiddenFromStatus(String),
    /// A setting, a hook or another file of `.git` that changes what git does, as `core.hooksPath`. It
    /// can run a command in the next `git commit`, or send the next `git push` to another place.
    Setting(String),
}

#[derive(Debug, Clone)]
pub(super) struct GitState {
    /// The full name, or `None` when no branch is checked out.
    branch: Option<String>,
    /// `None` before the first commit.
    pub(super) commit: Option<String>,
    references: References,
    settings: Settings,
    staged: BTreeMap<String, Staged>,
    /// The files that `git status` does not compare with the disk.
    marked: BTreeSet<String>,
    /// The paths whose staged content is not the one of the last commit.
    uncommitted: HashSet<String>,
}

impl GitState {
    pub(super) fn read(repository: &Repository, runner: &GitRunner) -> Result<Self, SnapshotError> {
        let references = repository.references(runner)?;
        let head = runner.run_that_may_find_nothing(repository.git(runner).args([
            "symbolic-ref",
            "--quiet",
            "HEAD",
        ]))?;
        let head = String::from_utf8_lossy(&head).trim().to_owned();
        let (branch, commit) = if head.is_empty() {
            let commit = runner.run(repository.git(runner).args(["rev-parse", "HEAD"]))?;
            let commit = String::from_utf8_lossy(&commit).trim().to_owned();
            (None, Some(commit))
        } else {
            let commit = references.get(&head).cloned();
            (Some(head), commit)
        };
        let index = runner.run(
            repository
                .git(runner)
                .args(["ls-files", "-v", "--stage", "-z"]),
        )?;
        let (staged, marked) = parse_index(&index);
        let uncommitted = if commit.is_some() {
            let paths = runner.run(repository.git(runner).args([
                "diff-index",
                "--cached",
                "--no-renames",
                "--ignore-submodules=none",
                "--name-only",
                "-z",
                "HEAD",
                // A file can have this name too.
                "--",
            ]))?;
            texts(&paths).collect()
        } else {
            staged.keys().cloned().collect()
        };
        Ok(Self {
            branch,
            commit,
            settings: repository.settings(runner)?,
            references,
            staged,
            marked,
            uncommitted,
        })
    }

    pub(super) fn changes_since(&self, before: &Self) -> BTreeSet<GitChange> {
        let mut changes = BTreeSet::new();
        if self.branch != before.branch {
            changes.insert(GitChange::CurrentBranch);
        }
        if self.commit != before.commit {
            changes.insert(GitChange::CurrentCommit);
        }
        changes.extend(
            different_keys(&before.references, &self.references)
                .filter(|name| Some(*name) != self.branch.as_ref())
                .cloned()
                .map(GitChange::Reference),
        );
        // What was committed is told by the commit. Without a new one, the staged work is gone.
        changes.extend(
            self.staged_since(before)
                .filter(|path| self.commit == before.commit || self.uncommitted.contains(*path))
                .cloned()
                .map(GitChange::Staged),
        );
        changes.extend(
            self.marked
                .difference(&before.marked)
                .cloned()
                .map(GitChange::HiddenFromStatus),
        );
        changes.extend(
            different_keys(&before.settings, &self.settings)
                .cloned()
                .map(GitChange::Setting),
        );
        changes
    }

    /// The files whose staged content is not the one of `before`.
    pub(super) fn staged_since<'a>(&'a self, before: &'a Self) -> impl Iterator<Item = &'a String> {
        different_keys(&before.staged, &self.staged)
    }

    /// Whether the next commit would change the file.
    pub(super) fn is_uncommitted(&self, path: &str) -> bool {
        self.uncommitted.contains(path)
    }

    pub(super) fn tracked_files(&self) -> impl Iterator<Item = &str> {
        self.staged.keys().map(String::as_str)
    }

    /// `None` when the path is not in the index.
    pub(super) fn staged(&self, path: &str) -> Option<&Staged> {
        self.staged.get(path)
    }
}

/// Reads the output of `git ls-files -v --stage -z`: `H 100644 <id> 0`, a tab and the path. Also returns
/// the paths of the files that are marked: a lowercase letter means assume-unchanged, and the letter S
/// means skip-worktree.
fn parse_index(output: &[u8]) -> (BTreeMap<String, Staged>, BTreeSet<String>) {
    let mut staged = BTreeMap::new();
    let mut marked = BTreeSet::new();
    for entry in texts(output) {
        let Some((object, path)) = entry.split_once('\t') else {
            continue;
        };
        let [tag, mode, id, stage] = object.split(' ').collect::<Vec<_>>()[..] else {
            continue;
        };
        let object = if stage == "0" {
            Staged::Object(GitObject {
                mode: mode.to_owned(),
                id: id.to_owned(),
            })
        } else {
            Staged::Conflict
        };
        staged.insert(path.to_owned(), object);
        if tag == "S" || tag.starts_with(|letter: char| letter.is_ascii_lowercase()) {
            marked.insert(path.to_owned());
        }
    }
    (staged, marked)
}

fn different_keys<'a, Key: Ord, Value: PartialEq>(
    before: &'a BTreeMap<Key, Value>,
    after: &'a BTreeMap<Key, Value>,
) -> impl Iterator<Item = &'a Key> {
    let keys: BTreeSet<&Key> = before.keys().chain(after.keys()).collect();
    keys.into_iter()
        .filter(|key| before.get(key) != after.get(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_index_whatever_the_file_names() {
        let output = "H 100644 a 0\ta.txt\0h 100755 b 0\tcom espaço.txt\0S 120000 c 0\ttwo\nlines\t.txt\0\
                      M 100644 d 1\tboth\0M 100644 e 2\tboth\0";

        let (staged, marked) = parse_index(output.as_bytes());

        let object = |mode: &str, id: &str| {
            Staged::Object(GitObject {
                mode: mode.to_owned(),
                id: id.to_owned(),
            })
        };
        let expected = [
            ("a.txt", object("100644", "a")),
            ("both", Staged::Conflict),
            ("com espaço.txt", object("100755", "b")),
            ("two\nlines\t.txt", object("120000", "c")),
        ];
        assert_eq!(
            staged,
            expected
                .map(|(path, staged)| (path.to_owned(), staged))
                .into()
        );
        assert_eq!(
            marked.into_iter().collect::<Vec<_>>(),
            ["com espaço.txt", "two\nlines\t.txt"]
        );
    }
}
