//! What is in the project and not in a snapshot, and what a diff does not show.
//!
//! The content of these items never reaches a reviewer, so an approval does not cover them. Only their
//! names and dates are kept: a secret file is never opened.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io};

use super::SnapshotError;

/// An item that changed during the run without its content in the diff.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NotShown {
    /// From the root of the repository, with `/`.
    pub path: String,
    pub reason: NotShownReason,
}

/// Why no diff has the content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotShownReason {
    /// The diff only tells that it changed. A file over 16 MB counts as binary.
    Binary,
    /// The lines have another ending now (Windows or Unix), or can have it because the file has both
    /// kinds. The diff has only the other changes of the file, or nothing.
    LineEndings,
    /// Its name is one of the [`SECRET_FILE_PATTERNS`](super::SECRET_FILE_PATTERNS).
    SecretFile,
    /// An ignore rule of Git covers it, or covered it at the start of the run. When it is a folder, only
    /// its creation or its removal is noticed, not the changes inside. If no rule covers the folder
    /// anymore, it is always in the list.
    Ignored,
    /// Another repository inside this one was created or removed, or has another commit. The diff has
    /// its files, and nothing of its `.git`.
    NestedRepository,
    /// A link that leads out of the repository or nowhere, or an absolute one to a folder, as a Windows
    /// junction. No snapshot follows it, so it is always in the list.
    Link,
}

/// What can be told about an item without opening it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DiskState {
    Missing,
    Folder,
    File {
        length: u64,
        modified: Option<SystemTime>,
    },
    Link(PathBuf),
    /// The current commit, or `None` when git finds none.
    Repository(Option<String>),
    /// Nobody can tell whether it changed.
    Unknown,
}

impl DiskState {
    /// The state of the item itself, not of what a link points to.
    fn of(item: &Path) -> io::Result<Self> {
        let metadata = match fs::symlink_metadata(item) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::Missing),
            other => other?,
        };
        Ok(if metadata.is_symlink() {
            Self::Link(fs::read_link(item)?)
        } else if metadata.is_dir() {
            Self::Folder
        } else {
            Self::File {
                length: metadata.len(),
                modified: metadata.modified().ok(),
            }
        })
    }
}

/// The items of one moment, by path.
#[derive(Debug, Clone, Default)]
pub(super) struct HiddenItems(BTreeMap<String, (NotShownReason, DiskState)>);

impl HiddenItems {
    /// The same items, as they are on disk now. Whoever looks for nested repositories and links finds
    /// them again: until then a repository is missing, and the diff shows that a link is gone. The same
    /// goes for what the agents ignored, because without the ignore rule it is a file as the others.
    pub(super) fn read_again(
        &self,
        root: &Path,
        ignored_by_the_user: &BTreeSet<String>,
    ) -> Result<Self, SnapshotError> {
        let mut now = Self::default();
        for (path, (reason, _)) in &self.0 {
            match reason {
                NotShownReason::Ignored if !covers(ignored_by_the_user, path) => {}
                NotShownReason::NestedRepository => now.add(path, *reason, DiskState::Missing),
                NotShownReason::Link => {}
                _ => now.add_from_disk(root, path, *reason)?,
            }
        }
        Ok(now)
    }

    pub(super) fn add_from_disk(
        &mut self,
        root: &Path,
        path: &str,
        reason: NotShownReason,
    ) -> Result<(), SnapshotError> {
        let state =
            DiskState::of(&root.join(path)).map_err(|_| SnapshotError::not_readable(path))?;
        self.add(path, reason, state);
        Ok(())
    }

    pub(super) fn add(&mut self, path: &str, reason: NotShownReason, state: DiskState) {
        self.0.insert(path.to_owned(), (reason, state));
    }

    pub(super) fn contains(&self, path: &str) -> bool {
        self.0.contains_key(path)
    }

    /// Whether an ignore rule covers the path or a folder above it.
    pub(super) fn ignores(&self, path: &str) -> bool {
        with_folders_above(path)
            .any(|path| matches!(self.0.get(path), Some((NotShownReason::Ignored, _))))
    }

    pub(super) fn paths(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }

    /// The items that an ignore rule covers.
    pub(super) fn ignored(&self) -> impl Iterator<Item = &String> {
        self.0
            .iter()
            .filter(|(_, (reason, _))| *reason == NotShownReason::Ignored)
            .map(|(path, _)| path)
    }

    /// The commit of a nested repository.
    pub(super) fn nested_commit(&self, path: &str) -> Option<&str> {
        match self.0.get(path) {
            Some((_, DiskState::Repository(commit))) => commit.as_deref(),
            _ => None,
        }
    }

    /// The items that are not the same as `before`, or that nobody can compare.
    pub(super) fn changes_since(&self, before: &Self) -> BTreeSet<NotShown> {
        self.0
            .iter()
            .filter(|(path, (_, now))| {
                let old = before
                    .0
                    .get(*path)
                    .map_or(&DiskState::Missing, |(_, state)| state);
                *now == DiskState::Unknown || now != old
            })
            .map(|(path, (reason, _))| NotShown {
                path: path.clone(),
                reason: *reason,
            })
            .collect()
    }
}

/// Whether the path or a folder above it is one of the items.
pub(super) fn covers(items: &BTreeSet<String>, path: &str) -> bool {
    with_folders_above(path).any(|path| items.contains(path))
}

/// The path, and then each folder that contains it.
fn with_folders_above(path: &str) -> impl Iterator<Item = &str> {
    let folders = path.match_indices('/').map(|(end, _)| &path[..end]);
    std::iter::once(path).chain(folders)
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    #[test]
    fn a_path_comes_with_the_folders_above_it() {
        let paths: Vec<&str> = with_folders_above("a/b/c.txt").collect();

        assert_eq!(paths, ["a/b/c.txt", "a", "a/b"]);
    }

    #[test]
    fn only_not_found_means_missing() {
        let folder = env::temp_dir();

        assert_eq!(DiskState::of(&folder).unwrap(), DiskState::Folder);
        let missing = folder.join("botbullpen-missing-file");
        assert_eq!(DiskState::of(&missing).unwrap(), DiskState::Missing);
        let error = DiskState::of(Path::new("invalid\0name")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn tells_what_changed_and_what_cannot_be_compared() {
        use NotShownReason::{Ignored, Link, SecretFile};

        let items = |list: &[(&str, NotShownReason, DiskState)]| {
            let mut items = HiddenItems::default();
            for (path, reason, state) in list {
                items.add(path, *reason, state.clone());
            }
            items
        };
        let before = items(&[
            ("build", Ignored, DiskState::Folder),
            ("gone.key", SecretFile, DiskState::Folder),
            ("link", Link, DiskState::Unknown),
        ]);
        let after = items(&[
            ("build", Ignored, DiskState::Folder),
            ("gone.key", SecretFile, DiskState::Missing),
            ("link", Link, DiskState::Unknown),
            ("new", Ignored, DiskState::Folder),
        ]);

        let changes: Vec<_> = after
            .changes_since(&before)
            .into_iter()
            .map(|item| (item.path, item.reason))
            .collect();

        assert_eq!(
            changes,
            [
                ("gone.key".to_owned(), SecretFile),
                ("link".to_owned(), Link),
                ("new".to_owned(), Ignored),
            ]
        );
    }
}
