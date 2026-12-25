//! Whether the next commit would have a content that no reviewer saw.

use std::collections::HashMap;
use std::fs;

use super::git_command::GitRunner;
use super::git_state::{GitObject, Staged};
use super::private_repository::PrivateRepository;
use super::repository::{name_without_case, texts};
use super::snapshot_files::SnapshotFile;
use super::{Snapshot, SnapshotError};
use crate::agents::CancelToken;

/// What `git add --intent-to-add` stages: an empty file that no commit gets (SHA-1 and SHA-256).
const INTENT_TO_ADD: &[&str] = &[
    "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391",
    "473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813",
];

/// How the files that Git LFS stages in the place of the real ones start.
const LFS_POINTER_START: &[u8] = b"version https://git-lfs.github.com/spec/v1\n";

/// A larger object is not a pointer of Git LFS.
const LARGEST_LFS_POINTER_BYTES: usize = 1024;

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
                || is_reviewed_with_another_case(path, object)
                || is_pointer_of(object, path, [before, after, now], &runner)?
        } else {
            // A removal, which changes nothing when the last commit does not have the file.
            let name = name_without_case(path);
            let [files_before, files_after] = &files_by_name;
            !committed.contains_key(path)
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
            is_new && INTENT_TO_ADD.contains(&object.id.as_str())
                || files.iter().flatten().any(|file| has_content(file, object))
                || [before, after]
                    .iter()
                    .any(|snapshot| snapshot.hidden.nested_commit(path) == Some(&object.id))
        }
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
