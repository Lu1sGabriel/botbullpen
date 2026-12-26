//! Shows a folder to the user in the file manager of the system.
//!
//! The program that opens it is the one of the system, always by its whole path: found by its name, it could come from
//! the current folder or from the project, where an agent can write. There is no shell in the way.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

/// Opens a window of the file manager on this folder. It does not wait for the file manager, but looking at a folder of
/// the network can take a moment, and so can starting a program: the thread of the window never calls it.
///
/// The path has to be one that the program made, never one that came from the text of an agent.
///
/// # Errors
///
/// When it is not a whole path to a folder that exists, when it is only a link to one, or when the file manager does
/// not start. A file manager that starts and then fails is not noticed: the one of Windows ends with an error code also
/// when everything worked.
pub fn open_folder(folder: &Path) -> io::Result<()> {
    start(command_to_open(folder)?)
}

fn start(mut command: Command) -> io::Result<()> {
    let mut program = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Outside of Windows, a program that ended stays in the list of the system until someone waits for it. How it ends
    // says nothing, and without the thread only that is lost.
    let _ = thread::Builder::new()
        .name("file manager".to_owned())
        .spawn(move || program.wait());
    Ok(())
}

fn command_to_open(folder: &Path) -> io::Result<Command> {
    if !folder.is_absolute() {
        return Err(ErrorKind::InvalidInput.into());
    }
    // Not what a link leads to: an agent could show another folder in the place of this one.
    if !folder.symlink_metadata()?.is_dir() {
        return Err(ErrorKind::NotADirectory.into());
    }
    // With the separators of the system, which are the only ones that Explorer knows.
    let folder: PathBuf = folder.components().collect();
    command_of_the_system(&folder)
}

/// Explorer reads its line by its own rules: without quotes, a comma ends the path. The quotes that Rust adds come only
/// with a space, so they are written here. No path of Windows has a quote inside.
#[cfg(windows)]
fn command_of_the_system(folder: &Path) -> io::Result<Command> {
    use std::ffi::OsString;
    use std::os::windows::process::CommandExt;

    let windows = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|windows| windows.is_absolute())
        .ok_or(ErrorKind::NotFound)?;
    let mut argument = OsString::from("\"");
    argument.push(folder);
    argument.push("\"");
    let mut command = Command::new(windows.join("explorer.exe"));
    command.raw_arg(argument);
    Ok(command)
}

#[cfg(not(windows))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "on Windows the program may not be found"
)]
fn command_of_the_system(folder: &Path) -> io::Result<Command> {
    let program = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else {
        "/usr/bin/xdg-open"
    };
    let mut command = Command::new(program);
    command.arg(folder);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;
    use crate::test_folder::{TestFolder, link_folder};

    fn refusal(folder: &Path) -> Option<ErrorKind> {
        command_to_open(folder).err().map(|error| error.kind())
    }

    /// The file manager would open another place in silence, or run the file.
    #[test]
    fn what_is_not_an_existing_folder_is_refused() {
        let folder = TestFolder::new();
        let file = folder.path().join("run.bat");
        fs::write(&file, "echo").unwrap();

        assert_eq!(refusal(&file), Some(ErrorKind::NotADirectory));
        let missing = folder.path().join("missing");
        assert_eq!(refusal(&missing), Some(ErrorKind::NotFound));
        assert_eq!(
            open_folder(&missing).unwrap_err().kind(),
            ErrorKind::NotFound
        );
        // It exists, and it depends on the current folder.
        assert_eq!(refusal(Path::new(".")), Some(ErrorKind::InvalidInput));
        assert_eq!(refusal(Path::new("")), Some(ErrorKind::InvalidInput));
    }

    /// An agent can put one in the place of a folder of the program, and the user would see another folder as if it were
    /// that one.
    #[test]
    fn a_link_to_a_folder_is_refused() {
        let folder = TestFolder::new();
        let target = folder.path().join("target");
        fs::create_dir(&target).unwrap();
        let link = folder.path().join("link");
        link_folder(&link, &target);

        assert_eq!(refusal(&target), None);
        assert_eq!(refusal(&link), Some(ErrorKind::NotADirectory));
    }

    /// The file manager may stay open, or stop answering, and the button has to work again.
    #[test]
    fn it_does_not_wait_for_the_end_of_the_program() {
        const GOES_ON_WHILE_THIS_EXISTS: &str = "BOTBULLPEN_TEST_GOES_ON_WHILE_THIS_EXISTS";
        let folder = TestFolder::new();
        let file = folder.path().join("go on");
        fs::write(&file, "").unwrap();
        let mut command = if cfg!(windows) {
            let mut command = Command::new("powershell");
            command.args(["-NoProfile", "-NonInteractive", "-Command"]);
            command.arg(format!(
                "while (Test-Path -LiteralPath $env:{GOES_ON_WHILE_THIS_EXISTS}) \
                 {{ Start-Sleep -Milliseconds 20 }}"
            ));
            command
        } else {
            let mut command = Command::new("sh");
            command.arg("-c");
            command.arg(format!(
                "while [ -e \"${GOES_ON_WHILE_THIS_EXISTS}\" ]; do sleep 0.02; done"
            ));
            command
        };
        command.env(GOES_ON_WHILE_THIS_EXISTS, &file);

        let (sender, started) = channel();
        let starting = thread::spawn(move || sender.send(start(command)));
        let result = started.recv_timeout(Duration::from_secs(20));
        // Also what lets the program end, whatever the result is.
        fs::remove_file(&file).unwrap();
        starting.join().unwrap().unwrap();
        assert!(result.expect("it waited for the program").is_ok());
    }

    #[test]
    fn the_program_is_the_one_of_the_system() {
        let folder = TestFolder::new();
        let command = command_to_open(folder.path()).unwrap();
        let program = Path::new(command.get_program());
        assert!(program.is_absolute(), "{}", program.display());
        if cfg!(windows) {
            assert!(program.ends_with("explorer.exe") && program.is_file());
        }
    }

    /// Tried by hand: Explorer takes an unquoted comma as the end of the path, and does not know `/`. In both cases it
    /// opens the documents of the user, without an error.
    #[cfg(windows)]
    #[test]
    fn the_whole_path_is_one_quoted_argument() {
        let folder = TestFolder::new();
        let path = folder.path().join("a, b,c [1] & ação");
        fs::create_dir(&path).unwrap();
        let with_slashes = PathBuf::from(path.to_string_lossy().replace('\\', "/"));

        for path_as_written in [&path, &with_slashes] {
            let command = command_to_open(path_as_written).unwrap();
            let arguments: Vec<_> = command.get_args().collect();
            assert_eq!(arguments, [format!("\"{}\"", path.display()).as_str()]);
        }
    }
}
