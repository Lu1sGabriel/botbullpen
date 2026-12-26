//! What changed between two snapshots: the diff that a reviewer gets, and what the diff cannot show.

use std::collections::BTreeSet;

use super::git_command::GitRunner;
use super::hidden_items::{NotShown, NotShownReason};
use super::private_repository::PrivateRepository;
use super::snapshot_files::SnapshotFile;
use super::{Snapshot, SnapshotError};
use crate::agents::CancelToken;

/// What changed between two snapshots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// The unified diff, empty when no text changed. Bytes that are not valid UTF-8 appear as the
    /// replacement character. It has Unix line endings.
    pub diff: String,
    /// The files whose changes are not in the diff, or not all of them.
    pub not_shown: BTreeSet<NotShown>,
    /// The files that had text before, or in a snapshot between the two, and that are binary now: one NUL
    /// byte is enough to take a source file out of the diff.
    pub text_became_binary: Vec<String>,
}

/// What changed from `before` to `after`.
///
/// # Errors
///
/// Returns [`SnapshotError`] when git fails.
pub fn changes_between(
    before: &Snapshot,
    after: &Snapshot,
    cancel: &CancelToken,
) -> Result<Changes, SnapshotError> {
    let mut changes = Changes::default();
    for path in after.changed_files_since(before) {
        let (old, new) = (before.files.get(&path), after.files.get(&path));
        let became_binary =
            |old: &SnapshotFile| old.has_text() && new.is_some_and(|new| new.is_binary);
        if old.is_some_and(became_binary) || after.text_became_binary.contains(&path) {
            changes.text_became_binary.push(path.clone());
        }
        let is_binary = [old, new].iter().flatten().any(|file| file.is_binary);
        let reason = if is_binary {
            NotShownReason::Binary
        } else if has_other_line_endings(old, new) {
            NotShownReason::LineEndings
        } else {
            continue;
        };
        changes.not_shown.insert(NotShown { path, reason });
    }
    if before.tree_id != after.tree_id {
        changes.diff = diff(before, after, cancel)?;
    }
    Ok(changes)
}

/// Whether the diff has nothing about a change, or the file went from one kind of line endings to the
/// other. In a file with both kinds, nobody knows which lines changed theirs.
fn has_other_line_endings(old: Option<&SnapshotFile>, new: Option<&SnapshotFile>) -> bool {
    let (Some(old), Some(new)) = (old, new) else {
        return false;
    };
    let (old_text, new_text) = (&old.id_with_unix_lines, &new.id_with_unix_lines);
    let is_the_same_text =
        old_text.as_ref().unwrap_or(&old.id) == new_text.as_ref().unwrap_or(&new.id);
    old.kind == new.kind && is_the_same_text
        || old_text.is_some() != new_text.is_some()
        || old.has_mixed_lines
        || new.has_mixed_lines
}

fn diff(
    before: &Snapshot,
    after: &Snapshot,
    cancel: &CancelToken,
) -> Result<String, SnapshotError> {
    let runner = GitRunner::new(&after.repository.root, cancel)?;
    let repository = PrivateRepository::with_files_of([before, after], &runner)?;
    let diff = runner.run(
        repository
            .git()
            .args(["diff-tree", "-r", "-p", "--full-index", "--no-renames"])
            .args([&before.tree_id, &after.tree_id]),
    )?;
    Ok(String::from_utf8_lossy(&diff).into_owned())
}
