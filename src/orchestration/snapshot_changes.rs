//! What changed between two snapshots: the diff that a reviewer gets, and what the diff cannot show.

use std::collections::BTreeSet;

use super::git_command::{GitRunner, git};
use super::git_state::Objects;
use super::hidden_items::{NotShown, NotShownReason};
use super::repository::utf8;
use super::temporary_index::split_object;
use super::{Snapshot, SnapshotError};
use crate::agents::CancelToken;

/// The binary files of one git command: a command line of Windows has at most 32 thousand characters.
const PATHS_IN_A_COMMAND: usize = 50;

/// What changed between two snapshots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// The unified diff, empty when nothing changed. Bytes that are not valid UTF-8 appear as the
    /// replacement character.
    pub diff: String,
    /// The files that the diff only names.
    pub not_shown: BTreeSet<NotShown>,
    /// The files that had text before and that git now takes for binary: one NUL byte is enough to
    /// take a source file out of the diff.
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
    if before.has_the_same_files(after) {
        return Ok(Changes::default());
    }
    let runner = GitRunner::new(cancel)?;
    let root = &after.repository.root;
    // Git does not check that an object has the content of its name, and an agent can write a false
    // one before the snapshot does.
    for (new, old) in [(after, before), (before, after)] {
        runner.run(
            git(root)
                .args(["rev-list", "--objects", "--verify-objects", "--quiet"])
                .args([&new.tree_id, "--not", &old.tree_id]),
        )?;
    }

    let compare = Comparison { before, runner };
    let diff = compare.run(
        &["-p", "--full-index", &before.tree_id, &after.tree_id],
        &[],
    )?;
    let listing = compare.run(&["--numstat", "-z", &before.tree_id, &after.tree_id], &[])?;
    let (binary, text) = parse_numstat(&listing);

    let binary_in_both: Vec<Vec<u8>> = binary
        .iter()
        .filter(|path| before.files.contains_key(*path) && after.files.contains_key(*path))
        .cloned()
        .collect();
    let text_became_binary = compare.text_files_among(&binary_in_both)?;

    let changed: Vec<&[u8]> = binary.iter().chain(&text).map(Vec::as_slice).collect();
    let filtered = compare.filtered_files_among(&changed, after)?;
    let name = |path: &[u8], reason| NotShown {
        path: String::from_utf8_lossy(path).into_owned(),
        reason,
    };
    let not_shown = binary
        .iter()
        .map(|path| name(path, NotShownReason::Binary))
        .chain(
            filtered
                .iter()
                .map(|path| name(path, NotShownReason::Filtered)),
        )
        .collect();
    Ok(Changes {
        diff: String::from_utf8_lossy(&diff).into_owned(),
        not_shown,
        text_became_binary: text_became_binary
            .iter()
            .map(|path| String::from_utf8_lossy(path).into_owned())
            .collect(),
    })
}

/// The files whose staged content is not what a reviewer saw in the changes from `before` to `after`,
/// nor what the user had staged or committed when `before` was taken. The next commit would have it.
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
        .filter(|path| {
            now.git
                .stages_unknown_content(path, &[&before.files, &after.files])
        })
        .peekable();
    if unknown.peek().is_none() {
        return Ok(Vec::new());
    }

    // To take a file out of the next commit, git stages the content of the last commit again.
    let committed = match &before.git.commit {
        Some(commit) => {
            let runner = GitRunner::new(cancel)?;
            let tree = runner.run(
                git(&before.repository.root)
                    .args(["ls-tree", "-r", "-z"])
                    // The format of `git ls-files --stage`.
                    .args(["--format=%(objectmode) %(objectname) 0%x09%(path)", commit]),
            )?;
            tree.split(|byte| *byte == 0)
                .filter_map(split_object)
                .collect()
        }
        None => Objects::new(),
    };
    Ok(unknown
        .filter(|path| now.git.stages_unknown_content(path, &[&committed]))
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect())
}

/// Runs `git diff-tree` with the same rules every time.
struct Comparison<'a> {
    before: &'a Snapshot,
    runner: GitRunner<'a>,
}

impl Comparison<'_> {
    fn run(&self, options: &[&str], paths: &[&str]) -> Result<Vec<u8>, SnapshotError> {
        self.runner.run(
            git(&self.before.repository.root)
                // Only the attributes of the project count, not the ones of this machine, and they
                // come from the old snapshot: an agent could add one that hides what it did.
                .env("GIT_ATTR_NOSYSTEM", "1")
                .env("GIT_ATTR_SOURCE", &self.before.tree_id)
                // Without an index. With the one of the user, git takes the content from the project
                // when the size and the date of a file did not change, and shows it as the old one.
                .env("GIT_INDEX_FILE", self.runner.temporary_file("no-index"))
                .env("GIT_LITERAL_PATHSPECS", "1")
                .args(["-c", "core.attributesFile="])
                .args(["diff-tree", "-r", "--no-renames"])
                .args(["--no-ext-diff", "--no-textconv", "--no-color"])
                .arg("--ignore-submodules=none")
                .args(options)
                .arg("--")
                .args(paths),
        )
    }

    /// The ones that the old snapshot has as text.
    fn text_files_among(&self, paths: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, SnapshotError> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        // From an empty input, git makes the tree without files.
        let empty = self
            .runner
            .run(git(&self.before.repository.root).arg("mktree"))?;
        let empty = String::from_utf8_lossy(&empty).trim().to_owned();
        let mut text_files = Vec::new();
        for some_paths in paths.chunks(PATHS_IN_A_COMMAND) {
            let some_paths = some_paths
                .iter()
                .map(|path| utf8(path))
                .collect::<Result<Vec<_>, _>>()?;
            let listing = self.run(
                &["--numstat", "-z", &empty, &self.before.tree_id],
                &some_paths,
            )?;
            text_files.extend(parse_numstat(&listing).1);
        }
        Ok(text_files)
    }

    /// The ones that git stores through a filter, by the attributes of the new snapshot.
    fn filtered_files_among(
        &self,
        paths: &[&[u8]],
        after: &Snapshot,
    ) -> Result<Vec<Vec<u8>>, SnapshotError> {
        let input = self.runner.input_file(paths)?;
        let listing = self.runner.run(
            git(&after.repository.root)
                .env("GIT_ATTR_SOURCE", &after.tree_id)
                .args(["check-attr", "--stdin", "-z", "filter"])
                .stdin(input),
        )?;
        // Each entry is the path, the name of the attribute and its value.
        let fields: Vec<&[u8]> = listing.split(|byte| *byte == 0).collect();
        let (entries, _) = fields.as_chunks::<3>();
        Ok(entries
            .iter()
            .filter(|[_, _, value]| !matches!(*value, b"unspecified" | b"unset"))
            .map(|[path, _, _]| path.to_vec())
            .collect())
    }
}

/// Splits the output of `git diff-tree --numstat -z` into the binary files and the ones with text. Each
/// entry has the lines added, the lines removed and the path, with `-` in the place of the numbers of a
/// binary file.
fn parse_numstat(output: &[u8]) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let mut binary = Vec::new();
    let mut text = Vec::new();
    for entry in output.split(|byte| *byte == 0) {
        let mut parts = entry.splitn(3, |byte| *byte == b'\t');
        if let (Some(added), Some(_), Some(path)) = (parts.next(), parts.next(), parts.next()) {
            let list = if added == b"-" {
                &mut binary
            } else {
                &mut text
            };
            list.push(path.to_vec());
        }
    }
    (binary, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_binary_files_from_text_ones() {
        let (binary, text) = parse_numstat(b"1\t0\ta.txt\0-\t-\tlogo.png\0");

        assert_eq!(binary, [b"logo.png"]);
        assert_eq!(text, [b"a.txt"]);
    }
}
