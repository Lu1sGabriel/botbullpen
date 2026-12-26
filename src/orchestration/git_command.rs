//! Runs git the same way whatever the settings, the language and the variables of the user.
//!
//! What git prints goes to files, not to pipes: a pipe could block with both sides waiting.

use std::cell::Cell;
use std::ffi::OsString;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;
use std::{env, fs, mem, thread};

use super::SnapshotError;
use super::temporary_folder::TemporaryFolder;
use crate::agents::{CancelToken, locate_outside_project};
use crate::process_tree::ProcessTree;

/// How often a running git is checked. The standard library cannot wait for a process and for a
/// cancel at the same time.
const EXIT_CHECK_INTERVAL: Duration = Duration::from_millis(2);

/// The inherited `GIT_*` variables that are kept. They point to the user's settings files, which name
/// the global ignore list: without it, files the user always ignores would enter the diff.
const KEPT_VARIABLES: &[&str] = &[
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_CONFIG_SYSTEM",
];

/// Settings that replace the user's in every command.
const FIXED_SETTINGS: &[&str] = &[
    // Prints accents in paths as they are, not as octal escapes.
    "core.quotePath=false",
    // Windows refuses paths over 260 characters unless the program asks for them.
    "core.longpaths=true",
    // Does not start the file system monitor daemon.
    "core.fsmonitor=false",
    // With a sparse index, a folder outside the sparse checkout is one entry, without its files.
    "index.sparse=false",
];

/// Runs git commands one after the other until the user cancels. Their files go to a temporary folder.
pub(super) struct GitRunner<'a> {
    program: PathBuf,
    cancel: &'a CancelToken,
    folder: TemporaryFolder,
    next_command: Cell<u32>,
}

/// A git that is running, and the files where it prints.
struct RunningGit {
    tree: ProcessTree,
    output: PathBuf,
    errors: PathBuf,
}

impl<'a> GitRunner<'a> {
    pub(super) fn new(
        project_folder: &Path,
        cancel: &'a CancelToken,
    ) -> Result<Self, SnapshotError> {
        Ok(Self {
            program: git_program(project_folder)?,
            cancel,
            folder: TemporaryFolder::create()
                .map_err(|error| SnapshotError::from_io("create a temporary folder", &error))?,
            next_command: Cell::new(0),
        })
    }

    /// The path of a file in the temporary folder.
    pub(super) fn temporary_file(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Ends the work and gives the folder, which then lives as long as the new owner.
    pub(super) fn into_folder(self) -> TemporaryFolder {
        self.folder
    }

    /// A git command that behaves the same whatever the user's language, variables and settings.
    pub(super) fn git(&self, folder: &Path) -> Command {
        let mut command = Command::new(&self.program);
        command
            .current_dir(folder)
            .stdin(Stdio::null())
            .env("LC_ALL", "C");
        for (name, _) in env::vars_os() {
            // Windows ignores the case of variable names.
            let upper_name = name.to_string_lossy().to_uppercase();
            if upper_name.starts_with("GIT_") && !KEPT_VARIABLES.contains(&upper_name.as_str()) {
                command.env_remove(name);
            }
        }
        command
            // Otherwise `git replace` shows the content of another object.
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            // A missing object of a partial clone would start the transport of its settings.
            .env("GIT_NO_LAZY_FETCH", "1")
            // The index belongs to the user.
            .env("GIT_OPTIONAL_LOCKS", "0");
        for setting in FIXED_SETTINGS {
            command.args(["-c", setting]);
        }
        // Not `/dev/null`: Git LFS writes its hooks in this folder, and in Windows that name is a folder
        // inside the project.
        let mut hooks = OsString::from("core.hooksPath=");
        hooks.push(self.temporary_file("hooks"));
        command.arg("-c").arg(hooks);
        command
    }

    /// Runs the command and returns what it printed.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Cancelled`] after a cancel, which also ends a git that is running, and another
    /// [`SnapshotError`] when git fails.
    pub(super) fn run(&self, command: &mut Command) -> Result<Vec<u8>, SnapshotError> {
        self.finish(self.start(command)?, 0)
    }

    /// The same, for a command that uses the exit code 1 to answer "nothing", which is not a failure.
    pub(super) fn run_that_may_find_nothing(
        &self,
        command: &mut Command,
    ) -> Result<Vec<u8>, SnapshotError> {
        self.finish(self.start(command)?, 1)
    }

    /// The same as [`Self::run`], for a command that reads what `write` sends.
    pub(super) fn run_with_input(
        &self,
        command: &mut Command,
        write: impl FnOnce(&mut dyn Write) -> Result<(), SnapshotError>,
    ) -> Result<Vec<u8>, SnapshotError> {
        let mut git = self.start(command.stdin(Stdio::piped()))?;
        if let Some(input) = git.tree.take_stdin() {
            let mut input = BufWriter::new(input);
            write(&mut input)?;
            input
                .flush()
                .map_err(|error| SnapshotError::from_io("send the files to git", &error))?;
        }
        self.finish(git, 0)
    }

    /// A file with these texts, each one ended by NUL, to be the input of a command.
    pub(super) fn input_file(&self, texts: &[String]) -> Result<fs::File, SnapshotError> {
        let list = self.temporary_file("input");
        let mut content = texts.join("\0");
        content.push('\0');
        fs::write(&list, content)
            .and_then(|()| fs::File::open(&list))
            .map_err(|error| SnapshotError::from_io("write the input of git", &error))
    }

    pub(super) fn stop_if_cancelled(&self) -> Result<(), SnapshotError> {
        if self.cancel.is_cancelled() {
            return Err(SnapshotError::Cancelled);
        }
        Ok(())
    }

    fn start(&self, command: &mut Command) -> Result<RunningGit, SnapshotError> {
        self.stop_if_cancelled()?;
        let number = self.next_command.replace(self.next_command.get() + 1);
        let output = self.temporary_file(&format!("output-{number}"));
        let errors = self.temporary_file(&format!("errors-{number}"));
        let tree = fs::File::create_new(&output)
            .and_then(|output| Ok((output, fs::File::create_new(&errors)?)))
            .and_then(|(output, errors)| {
                command.stdout(output).stderr(errors);
                // A group needs a command of its own, and the caller never uses this one again.
                ProcessTree::spawn(mem::replace(command, Command::new("")))
            })
            .map_err(|error| SnapshotError::from_io("run git in the project folder", &error))?;
        Ok(RunningGit {
            tree,
            output,
            errors,
        })
    }

    fn finish(&self, git: RunningGit, normal_code: i32) -> Result<Vec<u8>, SnapshotError> {
        let status = self.wait(git.tree)?;
        let read = |file: &Path| {
            fs::read(file).map_err(|error| SnapshotError::from_io("read the output of git", &error))
        };
        let errors = read(&git.errors)?;
        let errors = String::from_utf8_lossy(&errors);
        if status.success() || status.code() == Some(normal_code) {
            return read(&git.output);
        }
        // Git has no specific exit code for them. The texts are stable because of `LC_ALL=C`.
        Err(if errors.contains("not a git repository") {
            SnapshotError::NotAGitRepository
        } else if errors.contains("must be run in a work tree") {
            SnapshotError::FilesElsewhere
        } else {
            SnapshotError::GitFailed {
                detail: format!("{status}: {}", errors.trim()),
            }
        })
    }

    /// Waits until git ends. What it left running, and git itself after a cancel, ends with `tree`.
    fn wait(&self, mut tree: ProcessTree) -> Result<ExitStatus, SnapshotError> {
        loop {
            let status = tree
                .exit_status()
                .map_err(|error| SnapshotError::from_io("wait for git", &error))?;
            if let Some(status) = status {
                return Ok(status);
            }
            self.stop_if_cancelled()?;
            thread::sleep(EXIT_CHECK_INTERVAL);
        }
    }
}

/// The only place that decides which git runs. An agent could write one in the project.
fn git_program(project_folder: &Path) -> Result<PathBuf, SnapshotError> {
    // Without the folder nobody knows which programs are in the project.
    fs::read_dir(project_folder).map_err(|_| SnapshotError::FolderNotReadable)?;
    locate_outside_project("git", None, Some(project_folder)).ok_or(SnapshotError::GitNotFound)
}
