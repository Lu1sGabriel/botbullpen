//! The repository of the project. The program only reads lists there: no command of this file reads the
//! content of the files of the project, so none can run a filter.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

use super::SnapshotError;
use super::git_command::GitRunner;

/// The name of each setting, as the user would find it, and its value.
pub(super) type Settings = BTreeMap<String, Vec<u8>>;

/// The name and the object of each branch, tag and other reference.
pub(super) type References = BTreeMap<String, String>;

/// Whether two names that differ only in the case of the letters are the same file.
pub(super) const IGNORES_CASE: bool = cfg!(any(windows, target_os = "macos"));

/// The same text for all the names of one file. In capital letters, as Windows compares names: the small
/// form of a letter can depend on the next one. Two files can get the same text (`ß` becomes `SS`).
pub(super) fn name_without_case(path: &str) -> String {
    if IGNORES_CASE {
        path.to_uppercase()
    } else {
        path.to_owned()
    }
}

/// Where git keeps the repository that contains the project.
#[derive(Debug, Clone)]
pub(super) struct Repository {
    /// The top folder of the files, in the form that allows any name (`\\?\` on Windows). In the usual
    /// one, Windows takes the dot or the space out of the end of a name, and finds another folder.
    pub(super) root: PathBuf,
    /// The same folder, for git.
    pub(super) work_tree: PathBuf,
    /// The path of the project from the root, empty or ending in `/`.
    pub(super) project_prefix: String,
    /// The kind of the object ids: `sha1` or `sha256`.
    pub(super) object_format: String,
    /// `.git`, or the private part of it that belongs to a linked worktree.
    git_folder: PathBuf,
    /// `.git`, also in a linked worktree.
    common_folder: PathBuf,
}

/// The ignore rules that are not in a `.gitignore`. The ones of the first snapshot count for the whole
/// run, because no diff shows them.
#[derive(Debug, Clone)]
pub(super) struct IgnoreLists {
    /// `.git/info/exclude`.
    pub(super) repository: Vec<u8>,
    /// The global list of the user.
    pub(super) global: Vec<u8>,
}

impl Repository {
    /// # Errors
    ///
    /// [`SnapshotError::NotAGitRepository`], [`SnapshotError::FilesElsewhere`], or another one when git
    /// fails.
    pub(super) fn find(project: &Path, runner: &GitRunner) -> Result<Self, SnapshotError> {
        let output = runner.run(
            runner
                .git(project)
                .args(["rev-parse", "--path-format=absolute"])
                .args(["--show-toplevel", "--show-prefix"])
                .args(["--git-dir", "--git-common-dir"])
                .arg("--show-object-format"),
        )?;
        let output = str::from_utf8(&output).map_err(|_| SnapshotError::GitFailed {
            detail: "the path of the repository is not valid UTF-8".to_owned(),
        })?;
        let lines: Vec<&str> = output.lines().collect();
        let [work_tree, prefix, git_folder, common_folder, object_format] = lines[..] else {
            return Err(SnapshotError::GitFailed {
                detail: format!("unexpected answer about the repository: {output}"),
            });
        };
        let real_path = |folder: &Path| {
            fs::canonicalize(folder)
                .map_err(|error| SnapshotError::from_io("find the root of the repository", &error))
        };
        let root = real_path(Path::new(work_tree))?;
        // `core.worktree` can point to another folder. The snapshots would show that one, not the
        // project.
        if !real_path(project)?.starts_with(&root) {
            return Err(SnapshotError::FilesElsewhere);
        }
        Ok(Self {
            root,
            work_tree: work_tree.into(),
            project_prefix: prefix.to_owned(),
            object_format: object_format.to_owned(),
            git_folder: git_folder.into(),
            common_folder: common_folder.into(),
        })
    }

    /// A git command in this repository, also when an agent creates another one around the project.
    pub(super) fn git(&self, runner: &GitRunner) -> Command {
        let mut command = runner.git(&self.work_tree);
        command
            .env("GIT_DIR", &self.git_folder)
            .env("GIT_WORK_TREE", &self.work_tree);
        command
    }

    /// The ignore rules that are not in the project.
    pub(super) fn ignore_lists(&self, runner: &GitRunner) -> Result<IgnoreLists, SnapshotError> {
        // Where git looks when there is no setting.
        let default_list = env::var_os("XDG_CONFIG_HOME")
            .filter(|folder| !folder.is_empty())
            .map_or_else(
                || "~/.config/git/ignore".into(),
                |folder| Path::new(&folder).join("git/ignore"),
            );
        let global = runner.run(
            self.git(runner)
                .args(["config", "--get", "-z", "--type=path", "--default"])
                .arg(default_list)
                .arg("core.excludesFile"),
        )?;
        let global = String::from_utf8_lossy(&global);
        Ok(IgnoreLists {
            repository: read_if_exists(&self.common_folder.join("info/exclude"))?,
            global: read_if_exists(&self.work_tree.join(global.trim_end_matches('\0')))?,
        })
    }

    /// What the settings of git say now, to tell the user what changed. An agent could leave there a
    /// command for the next `git commit`, or another address for the next `git push`.
    pub(super) fn settings(&self, runner: &GitRunner) -> Result<Settings, SnapshotError> {
        let output =
            runner.run(
                self.git(runner)
                    .args(["config", "--list", "--show-scope", "-z"]),
            )?;
        let mut settings = Settings::new();
        for (scope, key, value) in parse_config(&output) {
            if let Some(name) = name_of_setting(&scope, &key, value) {
                let values = settings.entry(name).or_default();
                values.extend_from_slice(value);
                // A setting can have several values.
                values.push(0);
            }
        }
        // The same folder, except in a linked worktree.
        for folder in BTreeSet::from([&self.git_folder, &self.common_folder]) {
            self.read_folder(&folder.join("info"), &mut settings)?;
        }
        self.read_folder(&self.common_folder.join("hooks"), &mut settings)?;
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
            self.git(runner)
                .args(["for-each-ref", "--format=%(refname) %(objectname)"]),
        )?;
        Ok(String::from_utf8_lossy(&output)
            .lines()
            .filter_map(|line| line.rsplit_once(' '))
            .map(|(name, id)| (name.to_owned(), id.to_owned()))
            .collect())
    }
}

fn read_if_exists(file: &Path) -> Result<Vec<u8>, SnapshotError> {
    match fs::read(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        other => {
            other.map_err(|error| SnapshotError::from_io("read an ignore list of git", &error))
        }
    }
}

/// Splits what git prints with `-z`. A name that is not valid UTF-8 cannot be one of the project,
/// whose snapshot would fail.
pub(super) fn texts(output: &[u8]) -> impl Iterator<Item = String> {
    output
        .split(|byte| *byte == 0)
        .filter(|text| !text.is_empty())
        .map(|text| String::from_utf8_lossy(text).into_owned())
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

/// The name to show for a setting, or `None` when a change in it does not matter.
fn name_of_setting(scope: &str, key: &str, value: &[u8]) -> Option<String> {
    if changes_in_normal_work(key, value) {
        return None;
    }
    match scope {
        "local" | "worktree" => Some(key.to_owned()),
        "global" | "system" => Some(format!("{key} ({scope})")),
        // The ones that this program sends.
        _ => None,
    }
}

/// What git, Git LFS and the editors write by themselves while the user works in another branch. The
/// remote of a branch has a name there: an address would send the next `git push` to another place.
fn changes_in_normal_work(key: &str, value: &[u8]) -> bool {
    let last_part = key.rsplit_once('.').map(|(_, part)| part);
    if key.starts_with("branch.") {
        let is_target = matches!(last_part, Some("remote" | "pushremote"));
        return !(is_target && value.iter().any(|byte| b":/\\".contains(byte)));
    }
    key == "lfs.repositoryformatversion" || (key.starts_with("lfs.") && last_part == Some("access"))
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
    fn only_the_settings_of_the_normal_work_do_not_matter() {
        let cases = [
            ("branch.main.remote", "origin", false),
            ("branch.main.merge", "refs/heads/main", false),
            ("branch.main.remote", "https://example.invalid/x", true),
            ("branch.main.pushremote", "git@example.invalid:x", true),
            ("branch.main.pushremote", "..\\other", true),
            ("lfs.https://example.invalid.access", "basic", false),
            ("lfs.url", "https://example.invalid", true),
            ("remote.origin.pushurl", "x", true),
        ];
        for (key, value, matters) in cases {
            let name = name_of_setting("local", key, value.as_bytes());

            assert_eq!(name.is_some(), matters, "{key} {value}");
        }
    }
}
