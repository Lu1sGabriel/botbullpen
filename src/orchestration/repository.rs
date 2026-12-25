//! The repository of the project: where it is, and the settings that change what a snapshot shows.
//!
//! No diff shows what is inside `.git`. An agent that writes there could hide a change from the
//! reviewer, or leave a command for the next `git commit`, so the settings of the first snapshot are
//! compared with the ones of every later snapshot.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

use super::SnapshotError;
use super::git_command::GitRunner;

/// The commands that `git lfs install --local` writes. Any other command in the settings of the
/// repository would run without a request, because git runs it for each file of a snapshot.
const LFS_COMMANDS: &[&[u8]] = &[
    b"git-lfs clean -- %f",
    b"git-lfs filter-process",
    b"git-lfs filter-process --skip",
];

/// The name of each setting, as the user would find it, and its value.
pub(super) type Settings = BTreeMap<String, Vec<u8>>;

/// The name and the object of each branch, tag and other reference.
pub(super) type References = BTreeMap<String, String>;

/// Where git keeps the repository that contains the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Repository {
    /// The top folder of the files. From there the pathspecs reach every file.
    pub(super) root: PathBuf,
    /// The path of the project from the root, empty or ending in `/`.
    pub(super) project_prefix: String,
    /// The index of the user.
    pub(super) index: PathBuf,
    /// `.git`, or the private part of it that belongs to a linked worktree.
    git_folder: PathBuf,
    /// `.git`, also in a linked worktree.
    common_folder: PathBuf,
}

impl Repository {
    /// # Errors
    ///
    /// [`SnapshotError::NotAGitRepository`], or another one when git fails.
    pub(super) fn find(project: &Path, runner: &GitRunner) -> Result<Self, SnapshotError> {
        let output = runner
            .run(
                runner
                    .git(project)
                    .args(["rev-parse", "--show-cdup"])
                    .args(["--show-prefix", "--path-format=absolute"])
                    .args(["--git-dir", "--git-common-dir"])
                    .args(["--git-path", "index"]),
            )
            .map_err(|error| match error {
                // Git has no specific exit code for this. The text is stable because of `LC_ALL=C`.
                SnapshotError::GitFailed { detail } if detail.contains("not a git repository") => {
                    SnapshotError::NotAGitRepository
                }
                other => other,
            })?;
        let lines: Vec<&str> = utf8(&output)?.lines().collect();
        let [path_to_root, prefix, git_folder, common_folder, index] = lines[..] else {
            return Err(SnapshotError::GitFailed {
                detail: "the repository has no working folder, or git gave an unexpected answer"
                    .to_owned(),
            });
        };
        let repository = Self {
            root: project.join(path_to_root),
            project_prefix: prefix.to_owned(),
            index: index.into(),
            git_folder: git_folder.into(),
            common_folder: common_folder.into(),
        };
        repository.check_contains(project)?;
        Ok(repository)
    }

    /// `core.worktree` can point to another folder. The snapshots would show that one, not the
    /// project.
    fn check_contains(&self, project: &Path) -> Result<(), SnapshotError> {
        let real_path = |folder: &Path| {
            fs::canonicalize(folder)
                .map_err(|error| SnapshotError::from_io("find the root of the repository", &error))
        };
        if real_path(project)?.starts_with(real_path(&self.root)?) {
            return Ok(());
        }
        Err(SnapshotError::GitFailed {
            detail: "the settings of the repository point to the files of another folder"
                .to_owned(),
        })
    }

    /// Reads the settings that can change what a snapshot shows, or run a command.
    pub(super) fn settings(
        &self,
        references: &References,
        runner: &GitRunner,
    ) -> Result<Settings, SnapshotError> {
        let mut settings = read_settings(runner.git(&self.root), runner)?;
        // The same folder, except in a linked worktree.
        for folder in BTreeSet::from([&self.git_folder, &self.common_folder]) {
            self.read_folder(&folder.join("info"), &mut settings)?;
        }
        self.read_folder(&self.common_folder.join("hooks"), &mut settings)?;
        settings.extend(
            references
                .iter()
                .filter(|(name, _)| name.starts_with("refs/replace/"))
                .map(|(name, id)| (name.clone(), id.clone().into_bytes())),
        );
        Ok(settings)
    }

    /// Adds the content of each file of a folder of `.git`, which may not exist.
    fn read_folder(&self, folder: &Path, settings: &mut Settings) -> Result<(), SnapshotError> {
        let read = || -> io::Result<Vec<(String, Vec<u8>)>> {
            let mut files = Vec::new();
            for entry in fs::read_dir(folder)? {
                let path = entry?.path();
                let name = path
                    .strip_prefix(&self.common_folder)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                // `info/refs` is a list for old servers, which `git gc` writes by itself.
                if path.is_file() && name != "info/refs" {
                    files.push((name, fs::read(&path)?));
                }
            }
            Ok(files)
        };
        match read() {
            Ok(files) => settings.extend(files),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(SnapshotError::from_io("read the settings of git", &error));
            }
        }
        Ok(())
    }

    pub(super) fn references(&self, runner: &GitRunner) -> Result<References, SnapshotError> {
        let output = runner.run(
            runner
                .git(&self.root)
                .args(["for-each-ref", "--format=%(refname) %(objectname)"]),
        )?;
        Ok(String::from_utf8_lossy(&output)
            .lines()
            .filter_map(|line| line.rsplit_once(' '))
            .map(|(name, id)| (name.to_owned(), id.to_owned()))
            .collect())
    }
}

/// The entries of `git config` that matter, by name. `git` is a command in the folder of a repository.
pub(super) fn read_settings(
    mut git: Command,
    runner: &GitRunner,
) -> Result<Settings, SnapshotError> {
    let output = runner.run(git.args(["config", "--list", "--show-scope", "-z"]))?;
    let mut settings = Settings::new();
    for (scope, key, value) in parse_config(&output) {
        if let Some(name) = name_of_setting(&scope, &key) {
            let values = settings.entry(name).or_default();
            values.extend_from_slice(value);
            // A setting can have several values.
            values.push(0);
        }
    }
    Ok(settings)
}

/// Refuses the filters of the repository itself, before any command that would run them. The filters
/// of the user are a choice of the user, and stay.
pub(super) fn refuse_unsafe_filters(settings: &Settings) -> Result<(), SnapshotError> {
    let unsafe_filter = settings.iter().find(|(name, values)| {
        let runs_a_command = name.starts_with("filter.")
            && matches!(name.rsplit_once('.'), Some((_, "clean" | "process")));
        runs_a_command
            && values
                .split(|byte| *byte == 0)
                .any(|value| !value.is_empty() && !LFS_COMMANDS.contains(&value))
    });
    match unsafe_filter {
        Some((name, _)) => Err(SnapshotError::UnsafeFilter {
            setting: name.clone(),
        }),
        None => Ok(()),
    }
}

/// The names of the settings that are not the same in both.
pub(super) fn changed_settings(before: &Settings, after: &Settings) -> Vec<String> {
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    names
        .into_iter()
        .filter(|name| before.get(*name) != after.get(*name))
        .cloned()
        .collect()
}

/// Splits the output of `git config --list --show-scope -z` into scope, key and value. Each entry is
/// `scope NUL key LF value NUL`, without the line feed when the key has no value.
fn parse_config(output: &[u8]) -> Vec<(String, String, &[u8])> {
    let fields: Vec<&[u8]> = output.split(|byte| *byte == 0).collect();
    let (entries, _) = fields.as_chunks::<2>();
    entries
        .iter()
        .map(|[scope, entry]| {
            let mut parts = entry.splitn(2, |byte| *byte == b'\n');
            let key = parts.next().unwrap_or_default();
            (
                String::from_utf8_lossy(scope).into_owned(),
                String::from_utf8_lossy(key).into_owned(),
                parts.next().unwrap_or_default(),
            )
        })
        .collect()
}

/// The name to show for a setting, or `None` when it cannot change a snapshot or run a command.
fn name_of_setting(scope: &str, key: &str) -> Option<String> {
    match scope {
        "local" | "worktree" => (!changes_in_normal_work(key)).then(|| key.to_owned()),
        "global" | "system" => {
            let matters = key.starts_with("core.") || key.starts_with("filter.");
            matters.then(|| format!("{key} ({scope})"))
        }
        // The ones that this program sends.
        _ => None,
    }
}

/// What git, Git LFS and the editors write by themselves while the user works in another branch.
fn changes_in_normal_work(key: &str) -> bool {
    key.starts_with("branch.")
        || key == "lfs.repositoryformatversion"
        || (key.starts_with("lfs.") && matches!(key.rsplit_once('.'), Some((_, "access"))))
}

pub(super) fn utf8(path: &[u8]) -> Result<&str, SnapshotError> {
    str::from_utf8(path).map_err(|_| SnapshotError::GitFailed {
        detail: format!("not valid UTF-8: {}", String::from_utf8_lossy(path)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_scope_the_key_and_the_value_of_each_setting() {
        let output =
            b"local\0core.bare\nfalse\0command\0a.b\n\0local\0no.value\0worktree\0x.y\none\ntwo\0";

        let entries = parse_config(output);

        let entry = |scope: &str, key: &str, value| (scope.to_owned(), key.to_owned(), value);
        assert_eq!(
            entries,
            [
                entry("local", "core.bare", b"false".as_slice()),
                entry("command", "a.b", b""),
                entry("local", "no.value", b""),
                entry("worktree", "x.y", b"one\ntwo"),
            ]
        );
    }

    #[test]
    fn only_the_commands_of_git_lfs_are_safe_filters() {
        let cases = [
            ("filter.lfs.clean", "git-lfs clean -- %f\0", true),
            ("filter.lfs.process", "git-lfs filter-process\0", true),
            ("filter.x.clean", "\0", true),
            ("filter.x.smudge", "anything\0", true),
            ("core.pager", "less\0", true),
            ("filter.lfs.clean", "git-lfs clean -- %f; evil\0", false),
            ("filter.x.clean", "\0evil\0", false),
            ("filter.x.process", "evil\0", false),
        ];
        for (name, values, is_safe) in cases {
            let settings = Settings::from([(name.to_owned(), values.as_bytes().to_vec())]);

            assert_eq!(
                refuse_unsafe_filters(&settings).is_ok(),
                is_safe,
                "{name} {values}"
            );
        }
    }
}
