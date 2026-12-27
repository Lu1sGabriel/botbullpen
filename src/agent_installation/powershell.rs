//! Windows PowerShell, the one that comes with Windows, without a window and without the profile of the user.
//!
//! The scripts are fixed in this program. What changes from one computer to another, such as the path of a program, goes in
//! a variable of the environment, and never becomes a part of a script.

use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

use super::{CHECK_INTERVAL, folder_of};
use crate::agents::{CancelToken, ProgramPlaces, agent_command};

/// Without it a console window would appear for a moment.
///
/// Reference: <https://learn.microsoft.com/windows/win32/procthread/process-creation-flags>.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The command that runs `script`.
///
/// `-NonInteractive` makes a question end the script instead of waiting for ever. The execution policy is about files of
/// scripts, not about `-Command`, so nothing changes it.
///
/// # Errors
///
/// `NotFound` when this computer has no Windows PowerShell in the folder of the system. No other one is searched.
///
/// Reference: <https://learn.microsoft.com/powershell/module/microsoft.powershell.core/about/about_powershell_exe?view=powershell-5.1>.
pub(super) fn powershell(places: &ProgramPlaces, script: &str) -> io::Result<Command> {
    let program = program_of_the_system(places).ok_or(io::ErrorKind::NotFound)?;
    let arguments = [
        "-NoLogo",
        "-NoProfile",
        "-NonInteractive",
        "-OutputFormat",
        "Text",
        "-Command",
        script,
    ];
    let mut command = agent_command(&program, &arguments, folder_of(&program)?);
    command
        // The one of PowerShell 7, when this program was started from it, hides the modules of this one.
        .env_remove("PSModulePath")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(command)
}

fn program_of_the_system(places: &ProgramPlaces) -> Option<PathBuf> {
    let folder = "System32/WindowsPowerShell/v1.0";
    let program = places.system.as_ref()?.join(folder).join("powershell.exe");
    (program.is_absolute() && program.is_file()).then_some(program)
}

/// Runs a script that opens something for the user to go on with, such as a window or the browser. What it opened is not
/// ended with it, nor with this program.
///
/// A cancel only stops waiting.
///
/// # Errors
///
/// When it does not start, when it fails, and `Interrupted` after a cancel.
pub(super) fn open_with(
    mut command: Command,
    variables: &[(&str, &OsStr)],
    cancel: &CancelToken,
) -> io::Result<()> {
    command.envs(variables.iter().copied());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut waiting = command.spawn()?;
    loop {
        if let Some(status) = waiting.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(io::ErrorKind::Other.into())
            };
        }
        if cancel.is_cancelled() {
            // It fails when it ended meanwhile, and then there is nothing to end.
            let _ = waiting.kill();
            waiting.wait()?;
            return Err(io::ErrorKind::Interrupted.into());
        }
        thread::sleep(CHECK_INTERVAL);
    }
}
