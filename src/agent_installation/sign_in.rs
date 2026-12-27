//! The login of each program, which is always its own: a console window that the user sees, and the browser that the program
//! opens. Nothing here sees what happens there. When the window closes, the program is asked whether it has a session.

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use super::powershell::{open_with, powershell};
use super::recipes::OfficialAddress;
use super::{Account, SetupPlaces, find, folder_of, wait_for_exit};
use crate::agents::{AgentError, CancelToken, ProgramPlaces, SetupProgram, agent_command};
use crate::process_tree::ProcessTree;

/// The real ones answer in less than a second.
const LONGEST_ANSWER: Duration = Duration::from_secs(10);

/// Tells the path of the program to the script.
const PROGRAM: &str = "BOTBULLPEN_PROGRAM";

/// Why no login began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInFailure {
    /// The program is not there anymore, or it has no login.
    NoProgram,
    CouldNotOpen(io::ErrorKind),
    Cancelled,
}

/// The arguments of the official login of each program, and of the question about its session.
///
/// - <https://code.claude.com/docs/en/cli-reference>
/// - <https://antigravity.google/docs/cli/reference>
/// - <https://learn.chatgpt.com/docs/developer-commands.md>
fn arguments_of(program: SetupProgram) -> Option<(&'static str, &'static [&'static str])> {
    match program {
        SetupProgram::Claude => Some(("auth login", &["auth", "status"])),
        SetupProgram::Antigravity => Some(("login", &["login", "--status"])),
        SetupProgram::Codex => Some(("login", &["login", "status"])),
        SetupProgram::Git => None,
    }
}

/// The command of the login, as a person would write it in a terminal. `None` for a program without an account.
#[must_use]
pub fn sign_in_command_of(program: SetupProgram) -> Option<&'static str> {
    match program {
        SetupProgram::Claude => Some("claude auth login"),
        SetupProgram::Antigravity => Some("agy login"),
        SetupProgram::Codex => Some("codex login"),
        SetupProgram::Git => None,
    }
}

/// Asks the program itself. Only its exit code is used: 0 is a session, and 1 is none. What it prints may have data of the
/// account, and nobody reads it.
pub(super) fn account_of(program: SetupProgram, path: &Path, cancel: &CancelToken) -> Account {
    let Some((_, question)) = arguments_of(program) else {
        return Account::NotNeeded;
    };
    match exit_code_of(path, question, cancel) {
        Ok(Some(0)) => Account::SignedIn,
        Ok(Some(1)) => Account::SignedOut,
        Ok(_) | Err(_) => Account::Unknown,
    }
}

fn exit_code_of(
    program: &Path,
    arguments: &[&str],
    cancel: &CancelToken,
) -> Result<Option<i32>, AgentError> {
    let not_started = |error: io::Error| AgentError::Spawn(error.kind());
    let folder = folder_of(program).map_err(not_started)?;
    let mut command = agent_command(program, arguments, folder);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut tree = ProcessTree::spawn(command).map_err(not_started)?;
    wait_for_exit(&mut tree, Some(Instant::now() + LONGEST_ANSWER), cancel)
}

/// Opens the login of the program in a new console window, and waits until that window closes, which may take minutes. It
/// does not tell whether the user signed in: [`check_setup`](super::check_setup) asks the program.
///
/// A cancel stops waiting and leaves the window open, because the user may be in the middle of the login.
///
/// # Errors
///
/// When no window opened, and after a cancel.
pub fn wait_for_the_sign_in(
    program: SetupProgram,
    places: &SetupPlaces,
    cancel: &CancelToken,
) -> Result<(), SignInFailure> {
    let (login, _) = arguments_of(program).ok_or(SignInFailure::NoProgram)?;
    let path = find(program, places).map_err(|_| SignInFailure::NoProgram)?;
    powershell(&places.programs, &script_of_the_sign_in(login))
        .and_then(|command| open_with(command, &[(PROGRAM, path.as_os_str())], cancel))
        .map_err(|error| match error.kind() {
            io::ErrorKind::Interrupted => SignInFailure::Cancelled,
            kind => SignInFailure::CouldNotOpen(kind),
        })
}

/// Without `-Wait`, which would also wait for the browser that the login opens.
///
/// Reference: <https://learn.microsoft.com/powershell/module/microsoft.powershell.management/start-process?view=powershell-5.1>.
fn script_of_the_sign_in(login: &'static str) -> String {
    format!(
        "$ErrorActionPreference = 'Stop'
$window = Start-Process -FilePath $env:{PROGRAM} -ArgumentList '{login}' -PassThru
$window.WaitForExit()
exit 0"
    )
}

/// Opens the page in the browser of the user.
///
/// # Errors
///
/// When the system could not open it. The caller shows the address, so that the user can copy it.
pub fn open_official_page(address: OfficialAddress, places: &ProgramPlaces) -> io::Result<()> {
    let command = powershell(places, &script_of_the_page(address))?;
    open_with(command, &[] as &[(&str, &OsStr)], &CancelToken::new())
}

fn script_of_the_page(address: OfficialAddress) -> String {
    format!(
        "$ErrorActionPreference = 'Stop'
Start-Process -FilePath '{}'
exit 0",
        address.as_str()
    )
}

/// The real `PowerShell`, with its `Start-Process` replaced: no window and no page opens.
#[cfg(test)]
#[cfg(windows)]
mod tests {
    use super::*;
    use crate::agent_installation::recipe_of;

    /// Writes down what it was asked to open.
    const FAKE_START: &str = "function Start-Process {
    param($FilePath, $ArgumentList, [switch] $PassThru)
    Set-Content -LiteralPath $env:TOLD -Encoding UTF8 -Value ($FilePath, $ArgumentList, $PassThru)
    $window = New-Object PSObject
    $window | Add-Member ScriptMethod WaitForExit { Add-Content -LiteralPath $env:TOLD 'waited' }
    $window
}
";

    fn told(name: &str, script: &str, program: &str) -> Vec<String> {
        let name = format!("botbullpen {name} ação {}.txt", std::process::id());
        let file = std::env::temp_dir().join(name);
        let places = ProgramPlaces::of_this_computer();
        let command = powershell(&places, &format!("{FAKE_START}{script}")).expect("PowerShell");
        let variables = [("TOLD", file.as_os_str()), (PROGRAM, OsStr::new(program))];
        open_with(command, &variables, &CancelToken::new()).expect("a script that works");
        let text = std::fs::read_to_string(&file).expect("what was told");
        std::fs::remove_file(&file).expect("the file");
        let text = text.trim_start_matches('\u{feff}').lines();
        text.map(str::to_owned).collect()
    }

    /// Its path is only a value, whatever its characters are.
    #[test]
    fn the_login_of_the_program_opens_and_is_waited_for() {
        let program = "C:\\Users\\João d'Ávila; exit $x\\claude.exe";
        let told = told("sign in", &script_of_the_sign_in("auth login"), program);
        assert_eq!(told, [program, "auth login", "True", "waited"]);
    }

    #[test]
    fn a_page_opens_by_its_address() {
        let page = recipe_of(SetupProgram::Git).page;
        let told = told("page", &script_of_the_page(page), "");
        assert_eq!(told[0], page.as_str());
    }

    #[test]
    fn a_window_that_does_not_open_is_an_error() {
        let places = ProgramPlaces::of_this_computer();
        let script = format!(
            "function Start-Process {{ throw 'no' }}\n{}",
            script_of_the_sign_in("login")
        );
        let command = powershell(&places, &script).expect("PowerShell");
        assert!(open_with(command, &[], &CancelToken::new()).is_err());
    }
}
