//! Finds the files of the project on disk.
//!
//! The program looks at the folders by itself, and git only tells which names an ignore rule covers.
//! What git misses is then in the diff, never out of it: it cannot open a folder whose name ends in a
//! dot or in a space, it follows junctions, and it does not enter another repository.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::Bound;
use std::path::Path;

use super::git_command::GitRunner;
use super::hidden_items::{DiskState, HiddenItems, NotShownReason};
use super::private_repository::PrivateRepository;
use super::repository::Repository;
use super::snapshot_files::FileKind;
use super::{Snapshot, SnapshotError};
use crate::secret_files::is_secret_file_name;

/// What decides which files are in a snapshot.
pub(super) struct ProjectWalk<'a> {
    pub(super) repository: &'a Repository,
    pub(super) private: &'a PrivateRepository<'a>,
    pub(super) runner: &'a GitRunner<'a>,
    pub(super) before: Option<&'a Snapshot>,
    /// The files of the index that an ignore rule covers.
    pub(super) tracked_although_ignored: &'a BTreeSet<String>,
    /// The folder with the evidence of the runs, which is not part of the project.
    pub(super) records: &'a str,
}

/// What a walk found.
#[derive(Default)]
pub(super) struct FoundFiles {
    pub(super) files: BTreeMap<String, FileKind>,
    pub(super) hidden: HiddenItems,
}

/// A folder to look at.
struct Folder {
    /// From the root, empty or ending in `/`.
    prefix: String,
    ignored: Ignored,
}

/// Which entries of a folder an ignore rule covers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ignored {
    SomeByTheRules,
    /// The folder itself is ignored.
    All,
    /// A submodule that is tracked, inside an ignored folder. Git would call all of it ignored.
    None,
}

struct Entry {
    path: String,
    kind: EntryKind,
    ignored_in_folder: Ignored,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    Folder,
    File(FileKind),
}

impl ProjectWalk<'_> {
    /// One level of folders at a time, so git gets all the names of a level in one command.
    pub(super) fn run(&self) -> Result<FoundFiles, SnapshotError> {
        let mut found = FoundFiles::default();
        if let Some(before) = self.before {
            found.hidden = before.hidden.read_again(&self.repository.root)?;
        }
        let mut folders = vec![Folder {
            prefix: String::new(),
            ignored: Ignored::SomeByTheRules,
        }];
        while !folders.is_empty() {
            let mut entries = Vec::new();
            for folder in &folders {
                self.runner.stop_if_cancelled()?;
                self.list(folder, &mut entries, &mut found.hidden)?;
            }
            let asked: Vec<&str> = entries
                .iter()
                .filter(|entry| entry.ignored_in_folder == Ignored::SomeByTheRules)
                .map(|entry| entry.path.as_str())
                .collect();
            let ignored = self
                .private
                .ignored_among(&asked, &self.repository.work_tree)?;
            folders.clear();
            for entry in entries {
                let is_ignored = entry.ignored_in_folder == Ignored::All
                    || ignored.contains(&entry.path)
                    || self.was_ignored(&entry.path);
                folders.extend(self.sort(entry, is_ignored, &mut found)?);
            }
        }
        Ok(found)
    }

    /// Adds what is in a folder. One that was deleted meanwhile is only absent.
    fn list(
        &self,
        folder: &Folder,
        entries: &mut Vec<Entry>,
        hidden: &mut HiddenItems,
    ) -> Result<(), SnapshotError> {
        let Folder { prefix, ignored } = folder;
        let not_readable = |_| SnapshotError::not_readable(prefix);
        let listing = match fs::read_dir(self.repository.root.join(prefix)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && !prefix.is_empty() => {
                return Ok(());
            }
            other => other.map_err(not_readable)?,
        };
        for entry in listing {
            let entry = entry.map_err(not_readable)?;
            let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.file_name().to_str().is_none() {
                return Err(SnapshotError::NotReadable { path });
            }
            if entry.file_name().eq_ignore_ascii_case(".git") {
                if let Some(nested) = prefix.strip_suffix('/')
                    && *ignored != Ignored::All
                {
                    let commit = self.commit_of_nested(prefix)?;
                    let state = DiskState::Repository(commit);
                    hidden.add(nested, NotShownReason::NestedRepository, state);
                }
                continue;
            }
            if path == self.records {
                continue;
            }
            let file_type = entry
                .file_type()
                .map_err(|_| SnapshotError::not_readable(&path))?;
            let kind = if file_type.is_symlink() {
                EntryKind::File(FileKind::Link)
            } else if file_type.is_dir() {
                EntryKind::Folder
            } else if file_type.is_file() {
                EntryKind::File(kind_of_file(&entry))
            } else {
                // A pipe or a socket of Unix, which has no content.
                continue;
            };
            entries.push(Entry {
                path,
                kind,
                ignored_in_folder: *ignored,
            });
        }
        Ok(())
    }

    /// Puts an entry in its place, and returns it when it is a folder to look at.
    fn sort(
        &self,
        entry: Entry,
        is_ignored: bool,
        found: &mut FoundFiles,
    ) -> Result<Option<Folder>, SnapshotError> {
        let Entry {
            path,
            kind,
            ignored_in_folder,
        } = entry;
        let root = &self.repository.root;
        let kind = match kind {
            EntryKind::Folder => {
                let ignored = if !is_ignored {
                    ignored_in_folder
                } else if self.is_wanted(&path) {
                    Ignored::None
                } else if self.has_wanted_files(&path) {
                    Ignored::All
                } else {
                    found
                        .hidden
                        .add_from_disk(root, &path, NotShownReason::Ignored)?;
                    return Ok(None);
                };
                return Ok(Some(Folder {
                    prefix: path + "/",
                    ignored,
                }));
            }
            EntryKind::File(kind) => kind,
        };
        let name = path.rsplit('/').next().unwrap_or(&path);
        if is_secret_file_name(name) {
            found
                .hidden
                .add_from_disk(root, &path, NotShownReason::SecretFile)?;
        } else if is_ignored && !self.is_wanted(&path) {
            found
                .hidden
                .add_from_disk(root, &path, NotShownReason::Ignored)?;
        } else {
            if kind == FileKind::Link && leads_to_a_folder_anywhere(&root.join(&path)) {
                found
                    .hidden
                    .add(&path, NotShownReason::FolderLink, DiskState::Unknown);
            }
            found.files.insert(path, kind);
        }
        Ok(None)
    }

    /// What was ignored in the snapshot before belongs to the user, also when an agent changes the rules
    /// or uses `git add --force`.
    fn was_ignored(&self, path: &str) -> bool {
        self.before
            .is_some_and(|before| before.hidden.ignores(path))
    }

    /// Whether the file, or the submodule, is in the snapshot although an ignore rule covers it: it is
    /// tracked, or it was in the snapshot before.
    fn is_wanted(&self, path: &str) -> bool {
        self.before
            .is_some_and(|before| before.files.contains_key(path))
            || self.tracked_although_ignored.contains(path) && !self.was_ignored(path)
    }

    fn has_wanted_files(&self, folder: &str) -> bool {
        let prefix = format!("{folder}/");
        let from = (Bound::Included(prefix.as_str()), Bound::Unbounded);
        let is_inside = |path: &&String| path.starts_with(&prefix);
        let was_in_the_snapshot = self.before.is_some_and(|before| {
            before
                .files
                .range::<str, _>(from)
                .next()
                .is_some_and(|(path, _)| is_inside(&path))
        });
        was_in_the_snapshot
            || self
                .tracked_although_ignored
                .range::<str, _>(from)
                .take_while(is_inside)
                .any(|path| !self.was_ignored(path))
    }

    /// Only reads the name of the commit. The diff has the files of that repository, so its settings
    /// and its index do not matter.
    fn commit_of_nested(&self, prefix: &str) -> Result<Option<String>, SnapshotError> {
        let git_folder = self.repository.work_tree.join(format!("{prefix}.git"));
        let commit = self.runner.run(
            self.runner
                .git(&self.repository.work_tree)
                .env("GIT_DIR", git_folder)
                .args(["rev-parse", "--verify", "--quiet", "HEAD"]),
        );
        match commit {
            Err(SnapshotError::Cancelled) => Err(SnapshotError::Cancelled),
            // It has no commits, or it is not a repository.
            Err(_) => Ok(None),
            Ok(id) => Ok(Some(String::from_utf8_lossy(&id).trim().to_owned())),
        }
    }
}

/// Whether a link leads to a folder that can be out of the project. A junction of Windows always has an
/// absolute target.
fn leads_to_a_folder_anywhere(link: &Path) -> bool {
    let is_relative = fs::read_link(link).is_ok_and(|target| target.is_relative());
    // A broken link leads nowhere now, but its target can appear later.
    !is_relative && !fs::metadata(link).is_ok_and(|target| target.is_file())
}

#[cfg(unix)]
fn kind_of_file(entry: &fs::DirEntry) -> FileKind {
    use std::os::unix::fs::PermissionsExt;

    let is_executable = entry
        .metadata()
        .is_ok_and(|metadata| metadata.permissions().mode() & 0o100 != 0);
    if is_executable {
        FileKind::Executable
    } else {
        FileKind::Regular
    }
}

/// Windows has no permission to execute.
#[cfg(not(unix))]
fn kind_of_file(_entry: &fs::DirEntry) -> FileKind {
    FileKind::Regular
}
