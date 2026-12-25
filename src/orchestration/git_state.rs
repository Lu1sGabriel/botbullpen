//! Where the user is in Git (branch, commit, references and staged content), to tell what moved during
//! a run.
//!
//! The user may fetch, or work in another branch or worktree, so a change here is told and does not
//! end the run. Staged content is different: it goes into the next commit.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::repository::References;

/// The mode, the id and the stage of a file in an index, as `100644 <id> 0`, by path.
pub(super) type Objects = HashMap<Vec<u8>, Vec<u8>>;

/// The same, with every stage of a file in conflict.
pub(super) type StagedObjects = BTreeMap<Vec<u8>, Vec<Vec<u8>>>;

/// What `git add --intent-to-add` stages: an empty file that no commit gets (SHA-1 and SHA-256).
const INTENT_TO_ADD: &[&[u8]] = &[
    b"100644 e69de29bb2d1d6434b8b29ae775ad8c2e48c5391 0",
    b"100644 473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813 0",
];

/// Something that changed in Git during the run, by the user or by an agent. No diff shows it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum GitChange {
    /// Another branch is checked out.
    CurrentBranch,
    /// The branch has another commit: a new one, or an older one.
    CurrentCommit,
    /// Another branch, a tag, the stash or a remote branch, as `refs/heads/other`.
    Reference(String),
    /// The path of a file whose staged content changed.
    Staged(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GitState {
    /// `None` when no branch is checked out.
    pub(super) branch: Option<String>,
    /// `None` before the first commit.
    pub(super) commit: Option<String>,
    pub(super) references: References,
    pub(super) staged: StagedObjects,
}

impl GitState {
    pub(super) fn changes_since(&self, before: &Self) -> BTreeSet<GitChange> {
        let mut changes = BTreeSet::new();
        if self.branch != before.branch {
            changes.insert(GitChange::CurrentBranch);
        }
        if self.commit != before.commit {
            changes.insert(GitChange::CurrentCommit);
        }
        let current = self
            .branch
            .as_ref()
            .map(|branch| format!("refs/heads/{branch}"));
        changes.extend(
            different_keys(&before.references, &self.references)
                .filter(|name| Some(*name) != current.as_ref())
                .cloned()
                .map(GitChange::Reference),
        );
        changes.extend(
            self.staged_since(before)
                .map(|path| GitChange::Staged(String::from_utf8_lossy(path).into_owned())),
        );
        changes
    }

    /// The files whose staged content is not the one of `before`.
    pub(super) fn staged_since<'a>(
        &'a self,
        before: &'a Self,
    ) -> impl Iterator<Item = &'a Vec<u8>> {
        different_keys(&before.staged, &self.staged)
    }

    /// Whether the next commit can have a content of this file that is in none of the `known` lists.
    /// A file in conflict cannot be committed.
    pub(super) fn stages_unknown_content(&self, path: &[u8], known: &[&Objects]) -> bool {
        match self.staged.get(path).map(Vec::as_slice) {
            None => known.iter().all(|objects| objects.contains_key(path)),
            Some([object]) if object.ends_with(b" 0") => {
                let is_new = known.iter().any(|objects| !objects.contains_key(path));
                let is_known = known
                    .iter()
                    .any(|objects| objects.get(path) == Some(object));
                !(is_known || is_new && INTENT_TO_ADD.contains(&object.as_slice()))
            }
            Some(_) => false,
        }
    }
}

fn different_keys<'a, Key: Ord, Value: PartialEq>(
    before: &'a BTreeMap<Key, Value>,
    after: &'a BTreeMap<Key, Value>,
) -> impl Iterator<Item = &'a Key> {
    let keys: BTreeSet<&Key> = before.keys().chain(after.keys()).collect();
    keys.into_iter()
        .filter(|key| before.get(key) != after.get(key))
}
