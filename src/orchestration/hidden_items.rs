//! What is in the project and not in a snapshot, and what a diff does not show.
//!
//! The content of these items never reaches a reviewer, so an approval does not cover them. Only their
//! names and dates are kept: a secret file is never opened.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io};

use super::SnapshotError;
use super::repository::utf8;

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
    /// The diff only tells that it changed.
    Binary,
    /// Git keeps other content in its place: the pointers of Git LFS, what another filter writes, or the
    /// file without the text of `$Id: ... $`, when it has the attribute `ident`.
    Filtered,
    /// Its name is one of the [`SECRET_FILE_PATTERNS`](super::SECRET_FILE_PATTERNS).
    SecretFile,
    /// An ignore rule of Git covers it. When it is a folder, only its creation or its removal is
    /// noticed, not the changes inside.
    Ignored,
    /// Another repository inside this one. The diff has at most the names of its commits.
    NestedRepository,
    /// A link to a folder that can be anywhere, as a Windows junction. No snapshot follows it, so it is
    /// always in the list.
    FolderLink,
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
    /// Its commit, and each line of its status with the state of the file.
    Repository {
        commit: Vec<u8>,
        changes: Vec<(Vec<u8>, DiskState)>,
    },
    /// Nobody can tell whether it changed.
    Unknown,
}

impl DiskState {
    /// The state of the item itself, not of what a link points to.
    pub(super) fn of(item: &Path) -> io::Result<Self> {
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct HiddenItems(BTreeMap<Vec<u8>, (NotShownReason, DiskState)>);

impl HiddenItems {
    /// The same items, as they are on disk now.
    pub(super) fn read_again(&self, root: &Path) -> Result<Self, SnapshotError> {
        let mut now = Self::default();
        for (path, (reason, _)) in &self.0 {
            now.add_from_disk(root, path, *reason)?;
        }
        Ok(now)
    }

    pub(super) fn add_from_disk(
        &mut self,
        root: &Path,
        path: &[u8],
        reason: NotShownReason,
    ) -> Result<(), SnapshotError> {
        let state = DiskState::of(&root.join(utf8(path)?))
            .map_err(|error| SnapshotError::from_io("look for a file", &error))?;
        self.add(path, reason, state);
        Ok(())
    }

    pub(super) fn add(&mut self, path: &[u8], reason: NotShownReason, state: DiskState) {
        self.0.insert(path.to_vec(), (reason, state));
    }

    /// Whether an ignore rule covers the path or a folder above it.
    pub(super) fn ignores(&self, path: &[u8]) -> bool {
        with_folders_above(path)
            .any(|path| matches!(self.0.get(path), Some((NotShownReason::Ignored, _))))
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
                path: String::from_utf8_lossy(path).into_owned(),
                reason: *reason,
            })
            .collect()
    }
}

/// The path, and then each folder that contains it.
pub(super) fn with_folders_above(path: &[u8]) -> impl Iterator<Item = &[u8]> {
    let folders = path
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'/')
        .map(|(end, _)| &path[..end]);
    std::iter::once(path).chain(folders)
}

/// The links to folders that git would follow, by their paths from the root. Git records any other link
/// as a file with its target. It treats a junction as a real folder, though: a snapshot would have
/// the content of another place, or never end when the junction points to a folder above it.
///
/// A junction always has an absolute target, and a relative link is never a junction.
#[cfg(windows)]
pub(super) fn followed_links(
    root: &Path,
    should_stop: &dyn Fn() -> bool,
) -> Result<Vec<Vec<u8>>, SnapshotError> {
    use std::os::windows::fs::FileTypeExt;

    let mut links = Vec::new();
    let mut folders = vec![(root.to_owned(), String::new())];
    while let Some((folder, prefix)) = folders.pop() {
        if should_stop() {
            return Err(SnapshotError::Cancelled);
        }
        // Git tells the folders that cannot be listed, with an error that names them.
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        let mut below = Vec::new();
        let mut is_nested_repository = false;
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            if name.eq_ignore_ascii_case(".git") {
                is_nested_repository = !prefix.is_empty();
            } else if file_type.is_symlink_dir() {
                if fs::read_link(entry.path()).map_or(true, |target| target.is_absolute()) {
                    links.push(format!("{prefix}{}", name.to_string_lossy()).into_bytes());
                }
            } else if file_type.is_dir() {
                below.push((entry.path(), format!("{prefix}{}/", name.to_string_lossy())));
            }
        }
        // Git does not enter another repository.
        if !is_nested_repository {
            folders.append(&mut below);
        }
    }
    Ok(links)
}

/// Only Windows has links that git follows.
#[cfg(not(windows))]
pub(super) fn followed_links(
    _root: &Path,
    _should_stop: &dyn Fn() -> bool,
) -> Result<Vec<Vec<u8>>, SnapshotError> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    #[test]
    fn a_path_comes_with_the_folders_above_it() {
        let paths: Vec<&[u8]> = with_folders_above(b"a/b/c.txt").collect();

        assert_eq!(paths, [b"a/b/c.txt".as_slice(), b"a", b"a/b"]);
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
        use NotShownReason::{FolderLink, Ignored, SecretFile};

        let items = |list: &[(&str, NotShownReason, DiskState)]| {
            let mut items = HiddenItems::default();
            for (path, reason, state) in list {
                items.add(path.as_bytes(), *reason, state.clone());
            }
            items
        };
        let before = items(&[
            ("build", Ignored, DiskState::Folder),
            ("gone.key", SecretFile, DiskState::Folder),
            ("link", FolderLink, DiskState::Unknown),
        ]);
        let after = items(&[
            ("build", Ignored, DiskState::Folder),
            ("gone.key", SecretFile, DiskState::Missing),
            ("link", FolderLink, DiskState::Unknown),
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
                ("link".to_owned(), FolderLink),
                ("new".to_owned(), Ignored),
            ]
        );
    }
}
