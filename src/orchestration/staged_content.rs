//! Whether the next commit would have a content that no reviewer saw.

use std::collections::{HashMap, HashSet};
use std::fs;

use super::git_command::GitRunner;
use super::git_state::{GitObject, Staged};
use super::private_repository::PrivateRepository;
use super::repository::{name_without_case, texts};
use super::snapshot_files::{EMPTY_FILE_IDS, SnapshotFile};
use super::{Snapshot, SnapshotError};
use crate::agents::CancelToken;

/// How the files that Git LFS stages in the place of the real ones start.
const LFS_POINTER_START: &[u8] = b"version https://git-lfs.github.com/spec/v1\n";

/// A larger object is not a pointer of Git LFS.
const LARGEST_LFS_POINTER_BYTES: usize = 1024;

/// What the runs refused, by path and object. In the next corrections, the commit that has it does not
/// make it known: nobody saw it, and only the program knows that.
#[derive(Debug, Clone, Default)]
pub(super) struct RefusedContents(HashSet<(String, Option<String>)>);

impl RefusedContents {
    /// Adds the staged content of these files, which is `None` for one that is out of the index, and the
    /// files that had text and that no diff can show anymore.
    pub(super) fn add(&mut self, unreviewed_staged: &[String], now: &Snapshot) {
        let staged = unreviewed_staged
            .iter()
            .map(|path| (path.clone(), staged_id(now, path)));
        let became_binary = now.text_became_binary.iter().filter_map(|path| {
            let file = now.files.get(path)?;
            Some((path.clone(), Some(file.id.clone())))
        });
        self.0.extend(staged.chain(became_binary));
    }

    fn has_staged(&self, path: &str, now: &Snapshot) -> bool {
        self.0.contains(&(path.to_owned(), staged_id(now, path)))
    }
}

fn staged_id(snapshot: &Snapshot, path: &str) -> Option<String> {
    match snapshot.git.staged(path) {
        Some(Staged::Object(object)) => Some(object.id.clone()),
        Some(Staged::Conflict) | None => None,
    }
}

/// Where the work of a run comes from.
#[derive(Clone, Copy)]
pub(super) struct RunOrigin<'a> {
    /// From before any agent worked on the request.
    pub(super) first: &'a Snapshot,
    /// From before the agents of this run. In a new order it is the first one.
    pub(super) start: &'a Snapshot,
    /// `None` in a new order.
    pub(super) refused: Option<&'a RefusedContents>,
}

/// The files whose staged content is not what a reviewer saw in the changes from `before` to `after`,
/// nor what the user had staged or committed when `before` was taken. The next commit would have it.
///
/// Git can store a text with other line endings than the disk, and a pointer in the place of a file of
/// Git LFS: both count as the content of the disk.
///
/// `now` is `after` or a later snapshot.
///
/// # Errors
///
/// Returns [`SnapshotError`] when git fails.
pub fn unreviewed_staged_files(
    before: &Snapshot,
    after: &Snapshot,
    now: &Snapshot,
    cancel: &CancelToken,
) -> Result<Vec<String>, SnapshotError> {
    let origin = RunOrigin {
        first: before,
        start: before,
        refused: None,
    };
    unreviewed_staged_files_of_run(origin, after, now, cancel)
}

/// The same for any run. In a correction, what was committed when it started also counts as known: a
/// diff had it, or the user committed it. There are two exceptions: what an earlier run refused, unless
/// the disk has it now and the diff shows it, and what the next commit would bring back because the
/// current one does not have it anymore.
pub(super) fn unreviewed_staged_files_of_run(
    origin: RunOrigin,
    after: &Snapshot,
    now: &Snapshot,
    cancel: &CancelToken,
) -> Result<Vec<String>, SnapshotError> {
    let RunOrigin {
        first: before,
        start,
        refused,
    } = origin;
    let mut unknown = now
        .git
        .staged_since(&before.git)
        .filter(|path| !is_reviewed(path, now, before, after))
        .peekable();
    if unknown.peek().is_none() {
        return Ok(Vec::new());
    }

    let runner = GitRunner::new(&before.repository.root, cancel)?;
    // To take a file out of the next commit, git stages the content of the last commit again.
    let committed = committed_objects(before, &runner)?;
    let committed_at_the_start = committed_objects(start, &runner)?;
    let is_from_the_commit_of_the_start = |path: &str, object: Option<&GitObject>| {
        committed_at_the_start.get(path) == object
            && !now.git.is_uncommitted(path)
            && (is_shown_by_the_disk(path, before, now)
                || !refused.is_some_and(|refused| refused.has_staged(path, now)))
    };
    let files_by_name = [before, after].map(|snapshot| {
        let files = snapshot.files.iter();
        files
            .map(|(path, file)| (name_without_case(path), file))
            .collect::<HashMap<_, _>>()
    });
    // Git keeps the first name of a file when only its case changes on disk.
    let is_reviewed_with_another_case = |path: &str, object| {
        let name = name_without_case(path);
        let mut files = files_by_name.iter().filter_map(|files| files.get(&name));
        !after.files.contains_key(path) && files.any(|file| has_content(file, object))
    };
    let mut unreviewed = Vec::new();
    for path in unknown {
        let is_known = if let Some(Staged::Object(object)) = now.git.staged(path) {
            committed.get(path) == Some(object)
                || is_from_the_commit_of_the_start(path, Some(object))
                || is_reviewed_with_another_case(path, object)
                || is_pointer_of(object, path, [before, after, now], &runner)?
        } else {
            // A removal, which changes nothing when the commit already does not have the file.
            let name = name_without_case(path);
            let [files_before, files_after] = &files_by_name;
            !committed.contains_key(path)
                || is_from_the_commit_of_the_start(path, None)
                || files_before.contains_key(&name) && !files_after.contains_key(&name)
        };
        if !is_known {
            unreviewed.push(path.clone());
        }
    }
    Ok(unreviewed)
}

/// Whether the staged content of the file is in one of the two reviewed snapshots.
fn is_reviewed(path: &str, now: &Snapshot, before: &Snapshot, after: &Snapshot) -> bool {
    let files = [before.files.get(path), after.files.get(path)];
    match now.git.staged(path) {
        // The diff shows the removal, or the list of the hidden items has the file.
        None => matches!(files, [Some(_), None]) || before.hidden.contains(path),
        Some(Staged::Conflict) => true,
        Some(Staged::Object(object)) => {
            let is_new = files.contains(&None);
            // What `git add --intent-to-add` stages, and no commit gets.
            is_new && EMPTY_FILE_IDS.contains(&object.id.as_str())
                || files.iter().flatten().any(|file| has_content(file, object))
                || [before, after]
                    .iter()
                    .any(|snapshot| snapshot.hidden.nested_commit(path) == Some(&object.id))
        }
    }
}

/// Whether the disk has the staged content, or neither has the file, so the diff since `first` tells
/// everything about it. A diff shows no text when the file is binary on one of its two sides.
fn is_shown_by_the_disk(path: &str, first: &Snapshot, now: &Snapshot) -> bool {
    let was_binary = first.files.get(path).is_some_and(|file| file.is_binary);
    match (now.git.staged(path), now.files.get(path)) {
        (Some(Staged::Object(object)), Some(file)) => {
            !was_binary && !file.is_binary && has_content(file, object)
        }
        (None, None) => !now.hidden.contains(path),
        _ => false,
    }
}

/// Without the permission to execute, which Windows does not have. The mode still tells a link from a
/// file.
fn has_content(file: &SnapshotFile, object: &GitObject) -> bool {
    file.kind.git_mode()[..3] == object.mode[..object.mode.len().min(3)]
        && (file.id == object.id || file.id_with_unix_lines.as_ref() == Some(&object.id))
}

/// The files of the last commit when the snapshot was taken.
fn committed_objects(
    snapshot: &Snapshot,
    runner: &GitRunner,
) -> Result<HashMap<String, GitObject>, SnapshotError> {
    let Some(commit) = &snapshot.git.commit else {
        return Ok(HashMap::new());
    };
    let tree = runner.run(
        snapshot
            .repository
            .git(runner)
            .args(["ls-tree", "-r", "-z"])
            .args(["--format=%(objectmode) %(objectname) %(path)", commit]),
    )?;
    Ok(texts(&tree)
        .filter_map(|entry| {
            let mut parts = entry.splitn(3, ' ').map(str::to_owned);
            let (mode, id) = (parts.next()?, parts.next()?);
            Some((parts.next()?, GitObject { mode, id }))
        })
        .collect())
}

/// Whether the object is the pointer that Git LFS makes for the file on disk, when that is the file of
/// `before` or of `after`.
fn is_pointer_of(
    object: &GitObject,
    path: &str,
    [before, after, now]: [&Snapshot; 3],
    runner: &GitRunner,
) -> Result<bool, SnapshotError> {
    let on_disk = now.files.get(path);
    let is_reviewed = [before, after]
        .iter()
        .any(|snapshot| snapshot.files.get(path) == on_disk);
    if on_disk.is_none() || !is_reviewed || object.mode == "160000" {
        return Ok(false);
    }
    let staged = runner.run(
        now.repository
            .git(runner)
            .args(["cat-file", "blob", &object.id]),
    )?;
    if staged.len() > LARGEST_LFS_POINTER_BYTES || !staged.starts_with(LFS_POINTER_START) {
        return Ok(false);
    }
    let file = fs::File::open(now.repository.root.join(path))
        .map_err(|_| SnapshotError::not_readable(path))?;
    let private = PrivateRepository::create(runner, &now.repository.object_format)?;
    Ok(private.lfs_pointer(file)?.as_ref() == Some(&staged))
}
