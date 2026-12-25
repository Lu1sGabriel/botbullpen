//! Runs git the same way whatever the settings, the language and the variables of the user.
//!
//! What git prints goes to files, not to pipes. A program that git starts, such as a filter, can leave
//! another one running that keeps a pipe open, and reading a pipe to its end would wait for it.

use std::cell::Cell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
#[cfg(windows)]
use std::time::Instant;
use std::{env, fs, io, process, thread};

use super::SnapshotError;
use crate::agents::CancelToken;

/// How often a running git is checked. The standard library cannot wait for a process and for a
/// cancel at the same time.
const EXIT_CHECK_INTERVAL: Duration = Duration::from_millis(2);

/// How long `taskkill` may take. After that, only the process that this program started is ended.
#[cfg(windows)]
const TASKKILL_LIMIT: Duration = Duration::from_secs(5);

/// The Windows flag that keeps a console program from opening a window when this program has none.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The inherited `GIT_*` variables that are kept. They point to the user's settings files, which hold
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
    // `true` makes `git add` reject files because of their line endings.
    "core.safecrlf=false",
    // Keeps the temporary index in one file, with nothing written next to the user's index.
    "core.splitIndex=false",
    // Windows refuses paths over 260 characters unless the program asks for them.
    "core.longpaths=true",
    // Does not start the file system monitor daemon.
    "core.fsmonitor=false",
    // The dates of the folders do not decide whether they have new files.
    "core.untrackedCache=false",
    // The default. With a smaller one, git shows text files as binary ones.
    "core.bigFileThreshold=512m",
    "diff.suppressBlankEmpty=false",
    // The hooks of the user could change the project. The ones from files are in `GitRunner::git`.
    "hook.post-index-change.enabled=false",
    // Otherwise a sparse checkout hides the skip-worktree mark of the files that are on disk.
    "sparse.expectFilesOutsideOfPatterns=true",
    // With a sparse index, `git status` reports a folder as ignored even when it has tracked files.
    "index.sparse=false",
];

static NEXT_FOLDER_NUMBER: AtomicU64 = AtomicU64::new(0);

/// Runs git commands one after the other until the user cancels.
///
/// It owns a new folder in the system temp directory, deleted when this value is dropped, also after
/// an error.
pub(super) struct GitRunner<'a> {
    cancel: &'a CancelToken,
    folder: PathBuf,
    next_command: Cell<u32>,
}

impl<'a> GitRunner<'a> {
    pub(super) fn new(cancel: &'a CancelToken) -> Result<Self, SnapshotError> {
        loop {
            let number = NEXT_FOLDER_NUMBER.fetch_add(1, Ordering::Relaxed);
            let name = format!("botbullpen-snapshot-{}-{number}", process::id());
            let folder = env::temp_dir().join(name);
            match fs::create_dir(&folder) {
                Ok(()) => {
                    return Ok(Self {
                        cancel,
                        folder,
                        next_command: Cell::new(0),
                    });
                }
                // Left by a program that was killed and had the same process number.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(SnapshotError::from_io("create a temporary folder", &error));
                }
            }
        }
    }

    /// The path of a file in the temporary folder.
    pub(super) fn temporary_file(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    /// A git command that behaves the same whatever the user's language, variables and settings.
    pub(super) fn git(&self, folder: &Path) -> Command {
        let mut command = Command::new(git_program());
        without_window(&mut command);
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
        // Otherwise `git replace` shows the content of another object.
        command.env("GIT_NO_REPLACE_OBJECTS", "1");
        for setting in FIXED_SETTINGS {
            command.args(["-c", setting]);
        }
        // Not `/dev/null`: Git LFS writes its hooks in this folder while git reads a file, and in Windows
        // that name is a folder inside the project.
        let mut hooks = OsString::from("core.hooksPath=");
        hooks.push(self.temporary_file("hooks"));
        command.arg("-c").arg(hooks);
        command
    }

    /// Runs the command and returns what it printed.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Cancelled`] after a cancel, which also ends a git that is running, and
    /// another [`SnapshotError`] when git fails or could not read part of the project.
    pub(super) fn run(&self, command: &mut Command) -> Result<Vec<u8>, SnapshotError> {
        self.run_with_code(command, 0)
    }

    /// The same, for a command that also uses this exit code for a normal answer.
    pub(super) fn run_with_code(
        &self,
        command: &mut Command,
        normal_code: i32,
    ) -> Result<Vec<u8>, SnapshotError> {
        self.stop_if_cancelled()?;
        let number = self.next_command.replace(self.next_command.get() + 1);
        let output = self.temporary_file(&format!("output-{number}"));
        let errors = self.temporary_file(&format!("errors-{number}"));
        let status = fs::File::create_new(&output)
            .and_then(|output| Ok((output, fs::File::create_new(&errors)?)))
            .and_then(|(output, errors)| command.stdout(output).stderr(errors).spawn())
            .map_err(|error| SnapshotError::from_io("run git in the project folder", &error))
            .and_then(|mut child| self.wait(&mut child))?;

        let read = |file: &Path| {
            fs::read(file).map_err(|error| SnapshotError::from_io("read the output of git", &error))
        };
        let errors = read(&errors)?;
        let errors = String::from_utf8_lossy(&errors);
        if let Some(path) = unreadable_path(&errors) {
            return Err(SnapshotError::NotReadable {
                path: path.to_owned(),
            });
        }
        // Git only prints this error and goes on.
        let is_forged = errors
            .lines()
            .any(|line| line.starts_with("error: hash mismatch"));
        let is_normal = status.success() || status.code() == Some(normal_code);
        if is_normal && !is_forged {
            return read(&output);
        }
        Err(SnapshotError::GitFailed {
            detail: format!("{status}: {}", errors.trim()),
        })
    }

    /// A file with these texts, each one ended by NUL, to be the input of a command: a pipe could
    /// block with both sides waiting.
    pub(super) fn input_file(&self, texts: &[&[u8]]) -> Result<fs::File, SnapshotError> {
        let list = self.temporary_file("input");
        let mut content = texts.join(&0);
        content.push(0);
        fs::write(&list, content)
            .and_then(|()| fs::File::open(&list))
            .map_err(|error| SnapshotError::from_io("write the input of git", &error))
    }

    /// The ones that git changes before it stores them: with a filter, or with `ident`, which takes out
    /// what is written in `$Id: ... $`. The `git` command decides where the attributes come from.
    pub(super) fn filtered_files_among(
        &self,
        git: &mut Command,
        paths: &[&[u8]],
    ) -> Result<Vec<Vec<u8>>, SnapshotError> {
        let listing = self.run(
            git.args(["check-attr", "--stdin", "-z", "filter", "ident"])
                .stdin(self.input_file(paths)?),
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

    pub(super) fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub(super) fn stop_if_cancelled(&self) -> Result<(), SnapshotError> {
        if self.cancel.is_cancelled() {
            return Err(SnapshotError::Cancelled);
        }
        Ok(())
    }

    fn wait(&self, child: &mut Child) -> Result<ExitStatus, SnapshotError> {
        loop {
            let status = child
                .try_wait()
                .map_err(|error| SnapshotError::from_io("wait for git", &error))?;
            if let Some(status) = status {
                return Ok(status);
            }
            if self.cancel.is_cancelled() {
                end(child);
                return Err(SnapshotError::Cancelled);
            }
            thread::sleep(EXIT_CHECK_INTERVAL);
        }
    }
}

impl Drop for GitRunner<'_> {
    fn drop(&mut self) {
        // Nothing to do about a failure here: the result is already decided, and the folder is in the
        // system temp directory.
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// The only place that decides which git runs.
fn git_program() -> PathBuf {
    PathBuf::from("git")
}

fn without_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// Ends git. On Windows, the `git` in `PATH` is a launcher of the real one, so its descendants have
/// to end too.
fn end(child: &mut Child) {
    #[cfg(windows)]
    end_descendants_and_process(child.id());
    // It fails when the process already ended, and then the wait is short.
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(windows)]
fn end_descendants_and_process(process_id: u32) {
    let windows_folder = env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let taskkill = Path::new(&windows_folder).join(r"System32\taskkill.exe");
    let mut command = Command::new(taskkill);
    without_window(&mut command);
    let started = command
        .args(["/T", "/F", "/PID", &process_id.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    // Without it, the caller still ends the process that it started.
    let Ok(mut taskkill) = started else { return };
    let deadline = Instant::now() + TASKKILL_LIMIT;
    while matches!(taskkill.try_wait(), Ok(None)) {
        if Instant::now() >= deadline {
            let _ = taskkill.kill();
            return;
        }
        thread::sleep(EXIT_CHECK_INTERVAL);
    }
}

/// The file or folder that git could not read. For a folder it only prints a warning and goes on, so
/// everything inside would be missing from the snapshot. The texts are stable because of `LC_ALL=C`.
fn unreadable_path(errors: &str) -> Option<&str> {
    const MESSAGES: &[&str] = &[
        "warning: could not open directory '",
        "warning: unable to access '",
        "error: unable to index file '",
    ];
    errors
        .lines()
        // Something deleted while git was looking is only absent.
        .filter(|line| !line.ends_with(": No such file or directory"))
        .find_map(|line| {
            let named = MESSAGES
                .iter()
                .find_map(|message| line.strip_prefix(message))?;
            named.rsplit_once('\'').map(|(path, _)| path)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_git_could_not_read() {
        let cases = [
            (
                "warning: could not open directory 'a b/': Permission denied",
                Some("a b/"),
            ),
            (
                "hint: x\nwarning: unable to access 'it's/.gitignore': Invalid argument",
                Some("it's/.gitignore"),
            ),
            (
                "error: short read while indexing nul\nerror: unable to index file 'nul'\nfatal: \
                 adding files failed",
                Some("nul"),
            ),
            (
                "warning: could not open directory 'gone/': No such file or directory",
                None,
            ),
            ("warning: adding embedded git repository: lib", None),
            ("", None),
        ];
        for (errors, expected) in cases {
            assert_eq!(unreadable_path(errors), expected, "{errors}");
        }
    }
}
