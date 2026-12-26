//! Runs the official installer of one program, without a window, and tells how it ended.

use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use super::powershell::powershell;
use super::recipes::{Method, OfficialAddress, recipe_of};
use super::{CAN_INSTALL, SetupCheck, SetupPlaces, find, folder_of, wait_for_exit};
use crate::agents::{AgentError, CancelToken, ProgramPlaces, SetupProgram, agent_command};
use crate::process_tree::ProcessTree;

/// How much of the end of what the installer wrote is kept.
const KEPT_OUTPUT_BYTES: usize = 16 * 1024;

/// What an installer left running may hold its output open for ever.
const LAST_OUTPUT_WAIT: Duration = Duration::from_secs(1);

/// Why a program was not installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallFailure {
    /// Nobody answered in the official address.
    NoInternet,
    /// The official address refused, or something in the way, such as the sign-in page of a network, answered in its
    /// place. Nothing of the answer ran.
    UnexpectedAnswer,
    /// An antivirus or a policy of the computer did not let it run.
    Blocked,
    NoWinGet,
    /// Or the user refused the question of Windows.
    NeedsAdministrator,
    /// Windows only installs one thing at a time.
    AnotherInstallation,
    NeedsRestart,
    DiskIsFull,
    /// The path in the settings, or the folder of the project, has to be corrected first.
    PlacesAreWrong,
    /// The installer explained why in what it wrote. `None` when it was ended by something else.
    EndedWithError(Option<i32>),
    CouldNotStart(io::ErrorKind),
    /// See [`CAN_INSTALL`].
    NotOnThisSystem,
    /// Everything that the installer started was ended too, except what Windows opened as an administrator.
    Cancelled,
}

/// How an installation ended. It has no `Debug`: what the installer wrote never goes to a log.
pub struct InstallationEnd {
    /// The installer said that it worked. Only [`check_setup`](super::check_setup) tells whether the program is there.
    pub result: Result<(), InstallFailure>,
    /// The end of what the installer wrote. These are words from outside.
    pub details: String,
}

impl InstallationEnd {
    fn without_details(result: Result<(), InstallFailure>) -> Self {
        Self {
            result,
            details: String::new(),
        }
    }
}

/// Installs the program with the method that its official page recommends, and waits for the end, which may take minutes.
/// One that is already there is left as it is, and that is not a failure.
///
/// The caller runs only one at a time, and only after the user asked for this one.
#[must_use]
pub fn install_program(
    program: SetupProgram,
    places: &SetupPlaces,
    cancel: &CancelToken,
) -> InstallationEnd {
    if !CAN_INSTALL {
        return InstallationEnd::without_details(Err(InstallFailure::NotOnThisSystem));
    }
    match find(program, places) {
        Err(SetupCheck::NotInstalled) => {}
        Ok(_) => return InstallationEnd::without_details(Ok(())),
        Err(_) => return InstallationEnd::without_details(Err(InstallFailure::PlacesAreWrong)),
    }
    let recipe = recipe_of(program);
    match recipe.method {
        Method::Script => match powershell(&places.programs, &installer_script(recipe.source)) {
            Ok(command) => run(command, reason_of_script, cancel),
            Err(error) => InstallationEnd::without_details(Err(reason_of_start(&error))),
        },
        Method::WinGet { package } => match winget(&places.programs, package) {
            Ok(command) => run(command, reason_of_winget, cancel),
            Err(_) => InstallationEnd::without_details(Err(InstallFailure::NoWinGet)),
        },
    }
}

/// The codes with which [`installer_script`] ends by itself. An installer has no reason to use such numbers.
const NO_ANSWER: i32 = 4101;
const NOT_AN_INSTALLER: i32 = 4102;
const NOT_ALLOWED: i32 = 4103;

/// What the official pages tell to run, `irm <address> | iex`, with an end that can be understood.
///
/// The download and the run are apart, so that no internet is not the same as an installer that failed, and so that a page
/// of a network, which is HTML, never runs. The checks of the installer itself, such as the hash of what it downloads, are
/// its own, and nothing here changes them.
///
/// `UseBasicParsing` is what Microsoft recommends for scripts, because without it PowerShell asks before it reads a page:
/// <https://support.microsoft.com/help/5074596>.
fn installer_script(address: OfficialAddress) -> String {
    format!("$address = '{}'\n{RUN_THE_INSTALLER}", address.as_str())
        .replace("NO_ANSWER", &NO_ANSWER.to_string())
        .replace("NOT_AN_INSTALLER", &NOT_AN_INSTALLER.to_string())
        .replace("NOT_ALLOWED", &NOT_ALLOWED.to_string())
}

/// 225 and 226 are a virus that Windows found, and 1260 is a policy that blocks the program:
/// <https://learn.microsoft.com/windows/win32/debug/system-error-codes>. In a computer that only allows some programs,
/// PowerShell itself is limited, and the installers cannot work.
const RUN_THE_INSTALLER: &str = r"
if ($ExecutionContext.SessionState.LanguageMode -ne 'FullLanguage') { exit NOT_ALLOWED }
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$PSDefaultParameterValues['Invoke-WebRequest:UseBasicParsing'] = $true
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
if ([int][Net.ServicePointManager]::SecurityProtocol -ne 0) {
    [Net.ServicePointManager]::SecurityProtocol =
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
}
try {
    $installer = Invoke-RestMethod -Uri $address
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    if ($_.Exception -is [Net.WebException] -and $null -eq $_.Exception.Response) { exit NO_ANSWER }
    exit NOT_AN_INSTALLER
}
if ($installer -isnot [string] -or $installer.TrimStart().Length -eq 0 -or $installer.TrimStart()[0] -eq '<') {
    exit NOT_AN_INSTALLER
}
try {
    & { Invoke-Expression $installer }
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    if ($_.FullyQualifiedErrorId -like 'ScriptContainedMaliciousContent*') { exit NOT_ALLOWED }
    $reason = $_.Exception
    while ($null -ne $reason) {
        if ($reason -is [ComponentModel.Win32Exception] -and 225, 226, 1260 -contains $reason.NativeErrorCode) {
            exit NOT_ALLOWED
        }
        if ($reason -is [Net.WebException] -and $null -eq $reason.Response) { exit NO_ANSWER }
        $reason = $reason.InnerException
    }
    exit 1
}
exit 0
";

fn reason_of_script(code: Option<i32>) -> InstallFailure {
    match code {
        Some(NO_ANSWER) => InstallFailure::NoInternet,
        Some(NOT_AN_INSTALLER) => InstallFailure::UnexpectedAnswer,
        Some(NOT_ALLOWED) => InstallFailure::Blocked,
        code => InstallFailure::EndedWithError(code),
    }
}

/// The package comes only from the `winget` source, for this user, and is never updated when it is already there.
///
/// Reference: <https://learn.microsoft.com/windows/package-manager/winget/install>.
fn winget(places: &ProgramPlaces, package: &str) -> io::Result<Command> {
    let program = winget_of_the_user(places).ok_or(io::ErrorKind::NotFound)?;
    let arguments = [
        "install",
        "--id",
        package,
        "--exact",
        "--source",
        "winget",
        "--scope",
        "user",
        "--silent",
        // The user saw the license beside the button.
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity",
        "--no-upgrade",
    ];
    Ok(agent_command(&program, &arguments, folder_of(&program)?))
}

/// The one of Windows, which is in this folder and not in another one of `PATH`. It is a special link that cannot be
/// followed, so only its own entry is looked at.
///
/// Reference: <https://learn.microsoft.com/windows/package-manager/winget/>.
fn winget_of_the_user(places: &ProgramPlaces) -> Option<PathBuf> {
    let folder = places.local_data.as_ref()?.join("Microsoft/WindowsApps");
    let program = folder.join("winget.exe");
    (program.is_absolute() && program.symlink_metadata().is_ok()).then_some(program)
}

/// The meaning of each code is in
/// <https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md>. The three that
/// start with `0x8007` are of the network part of Windows: a name that was not found, no connection and no answer in time.
fn reason_of_winget(code: Option<i32>) -> InstallFailure {
    match code.map(i32::cast_unsigned) {
        Some(0x8A15_0008 | 0x8A15_0107 | 0x8007_2EE7 | 0x8007_2EFD | 0x8007_2EE2) => {
            InstallFailure::NoInternet
        }
        Some(0x8A15_003A | 0x8A15_010F) => InstallFailure::Blocked,
        // No installer for this user only, an order to run as an administrator, or a question of Windows that was refused.
        Some(0x8A15_0010 | 0x8A15_0019 | 0x8A15_010C) => InstallFailure::NeedsAdministrator,
        Some(0x8A15_0102) => InstallFailure::AnotherInstallation,
        Some(0x8A15_0105) => InstallFailure::DiskIsFull,
        Some(0x8A15_0109..=0x8A15_010B) => InstallFailure::NeedsRestart,
        _ => InstallFailure::EndedWithError(code),
    }
}

/// `reason_of` explains any code but 0.
fn run(
    mut command: Command,
    reason_of: fn(Option<i32>) -> InstallFailure,
    cancel: &CancelToken,
) -> InstallationEnd {
    command
        // Read by the installer of Codex: without it, it asks questions.
        .env("CODEX_NON_INTERACTIVE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if cancel.is_cancelled() {
        return InstallationEnd::without_details(Err(InstallFailure::Cancelled));
    }
    let mut tree = match ProcessTree::spawn(command) {
        Ok(tree) => tree,
        Err(error) => return InstallationEnd::without_details(Err(reason_of_start(&error))),
    };
    let output = KeptOutput::default();
    let outputs = tree.take_outputs();
    let is_read = [outputs.0.map(boxed), outputs.1.map(boxed)]
        .into_iter()
        .flatten()
        .map(|source| output.follow(source))
        .collect::<Vec<_>>();

    let end = wait_for_exit(&mut tree, None, cancel);
    // What the installer left behind ends here.
    drop(tree);
    for end_of_output in is_read {
        // Then the details have what came until now.
        let _ = end_of_output.recv_timeout(LAST_OUTPUT_WAIT);
    }
    InstallationEnd {
        result: match end {
            Ok(Some(0)) => Ok(()),
            Ok(code) => Err(reason_of(code)),
            Err(AgentError::Cancelled) => Err(InstallFailure::Cancelled),
            Err(_) => Err(InstallFailure::EndedWithError(None)),
        },
        details: output.text(),
    }
}

fn boxed(source: impl Read + Send + 'static) -> Box<dyn Read + Send> {
    Box::new(source)
}

fn reason_of_start(error: &io::Error) -> InstallFailure {
    match error.raw_os_error() {
        // Access denied, a virus, and a policy.
        Some(5 | 225 | 226 | 1260) => InstallFailure::Blocked,
        _ => InstallFailure::CouldNotStart(error.kind()),
    }
}

/// The end of the two outputs of an installer, in the order in which they came.
#[derive(Clone, Default)]
struct KeptOutput(Arc<Mutex<Vec<u8>>>);

impl KeptOutput {
    /// Reads until the output closes, in another thread. The receiver ends when that happens.
    fn follow(&self, mut source: Box<dyn Read + Send>) -> Receiver<()> {
        let (is_open, end) = sync_channel(1);
        let kept = self.clone();
        // Without a thread the installer still runs: a full output would hold it, and the user can cancel.
        let _ = thread::Builder::new()
            .name("installer output".to_owned())
            .spawn(move || {
                let _is_open = is_open;
                let mut piece = [0; 4096];
                // An output that cannot be read is the same as a closed one.
                while let Ok(length @ 1..) = source.read(&mut piece) {
                    kept.add(&piece[..length]);
                }
            });
        end
    }

    fn add(&self, piece: &[u8]) {
        // It is valid at every moment, so a panic in another thread does not matter.
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.extend_from_slice(piece);
        let too_much = kept.len().saturating_sub(KEPT_OUTPUT_BYTES);
        kept.drain(..too_much);
    }

    fn text(&self) -> String {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        what_stays_on_a_terminal(&String::from_utf8_lossy(&kept))
    }
}

/// A progress bar writes over its own line again and again: only the last one stays. Empty lines leave.
fn what_stays_on_a_terminal(output: &str) -> String {
    output
        .lines()
        .filter_map(|line| line.rsplit('\r').find(|part| !part.trim().is_empty()))
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_code_of_winget_has_a_reason() {
        for (code, reason) in [
            (0x8A15_0107, InstallFailure::NoInternet),
            (0x8007_2EE7, InstallFailure::NoInternet),
            (0x8A15_010F, InstallFailure::Blocked),
            (0x8A15_010C, InstallFailure::NeedsAdministrator),
            (0x8A15_0102, InstallFailure::AnotherInstallation),
            (0x8A15_0105, InstallFailure::DiskIsFull),
            (0x8A15_010A, InstallFailure::NeedsRestart),
        ] {
            let code = u32::cast_signed(code);
            assert_eq!(reason_of_winget(Some(code)), reason, "{code:x}");
        }
        for code in [None, Some(1), Some(0x8A15_0001_u32.cast_signed())] {
            let reason = InstallFailure::EndedWithError(code);
            assert_eq!(reason_of_winget(code), reason);
        }
    }

    #[test]
    fn a_progress_bar_is_one_line_and_only_the_end_of_a_long_output_is_kept() {
        assert_eq!(
            what_stays_on_a_terminal("start\r\n  10%\r  50%\r 100%\r\n\r\n   \nend\n"),
            "start\n 100%\nend"
        );

        let output = KeptOutput::default();
        output.add(&vec![b'a'; KEPT_OUTPUT_BYTES]);
        output.add(b"end");
        let text = output.text();
        assert_eq!(text.len(), KEPT_OUTPUT_BYTES);
        assert!(text.ends_with("aend"));
    }

    /// The real `PowerShell` of the computer, and an address of this same computer that a test answers. Nothing is
    /// downloaded from outside and nothing is installed.
    #[cfg(windows)]
    mod script {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        use super::*;

        /// Answers one request with this, and gives the address.
        fn answers(status: &str, body: &str) -> String {
            let server = TcpListener::bind("127.0.0.1:0").expect("a free port");
            let address = server.local_addr().expect("an address");
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
            thread::spawn(move || {
                let (mut connection, _) = server.accept().expect("a connection");
                let mut request = BufReader::new(connection.try_clone().expect("the connection"));
                let mut line = String::new();
                while request.read_line(&mut line).expect("a request") > 2 {
                    line.clear();
                }
                connection
                    .write_all(answer.as_bytes())
                    .expect("a client that waits");
            });
            format!("http://{address}/install.ps1")
        }

        fn install_from(address: String) -> InstallationEnd {
            let address = OfficialAddress::for_a_test(address);
            let places = ProgramPlaces::of_this_computer();
            let command = powershell(&places, &installer_script(address)).expect("PowerShell");
            run(command, reason_of_script, &CancelToken::new())
        }

        #[test]
        fn an_installer_that_works_is_run_and_its_words_are_kept() {
            let end = install_from(answers(
                "200 OK",
                "Set-StrictMode -Version Latest\nWrite-Output 'Instalação pronta'\n\
                 [Console]::Error.WriteLine('a warning')\nWrite-Output $env:CODEX_NON_INTERACTIVE",
            ));
            assert_eq!(end.result, Ok(()));
            assert!(end.details.contains("Instalação pronta"), "{}", end.details);
            assert!(end.details.contains("a warning"), "{}", end.details);
            assert!(end.details.ends_with('1'), "{}", end.details);
        }

        /// The ways in which the three real ones fail.
        #[test]
        fn an_installer_that_fails_gives_its_code() {
            for (script, code) in [
                ("exit 7", 7),
                ("$ErrorActionPreference = 'Stop'\nWrite-Error 'no'", 1),
                (
                    "Set-StrictMode -Version Latest\nthrow 'the hash is wrong'",
                    1,
                ),
                ("Read-Host 'yes or no'", 1),
            ] {
                let end = install_from(answers("200 OK", script));
                let reason = InstallFailure::EndedWithError(Some(code));
                assert_eq!(end.result, Err(reason), "{script}: {}", end.details);
            }
        }

        #[test]
        fn nobody_in_the_address_is_no_internet() {
            let free = TcpListener::bind("127.0.0.1:0").expect("a free port");
            let address = free.local_addr().expect("an address");
            drop(free);
            let end = install_from(format!("http://{address}/install.ps1"));
            assert_eq!(end.result, Err(InstallFailure::NoInternet));
            assert_ne!(end.details, "");
        }

        #[test]
        fn a_connection_that_is_lost_in_the_middle_is_no_internet_too() {
            let end = install_from(answers(
                "200 OK",
                "throw (New-Object System.Net.WebException 'the connection was lost')",
            ));
            assert_eq!(end.result, Err(InstallFailure::NoInternet));
        }

        #[test]
        fn what_is_not_an_installer_never_runs() {
            for (status, body) in [
                ("403 Forbidden", "Write-Output 'ran'"),
                ("200 OK", "<html>Write-Output 'ran'</html>"),
                ("200 OK", "  \n<!DOCTYPE html>"),
                ("200 OK", " "),
            ] {
                let end = install_from(answers(status, body));
                let reason = InstallFailure::UnexpectedAnswer;
                assert_eq!(end.result, Err(reason), "{status} {body}");
                assert!(!end.details.contains("ran"), "{}", end.details);
            }
        }

        #[test]
        fn a_virus_or_a_policy_is_told() {
            for code in [225, 1260] {
                let script = format!("throw (New-Object ComponentModel.Win32Exception {code})");
                let end = install_from(answers("200 OK", &script));
                assert_eq!(end.result, Err(InstallFailure::Blocked), "{code}");
            }
        }

        /// It would hold a script without a window for ever.
        #[test]
        fn a_page_can_be_read_without_the_question_of_powershell() {
            let page = answers("200 OK", "the page");
            let script = format!("(Invoke-WebRequest -Uri '{page}').Content");
            let end = install_from(answers("200 OK", &script));
            assert_eq!(end.result, Ok(()));
            assert_eq!(end.details, "the page");
        }
    }
}
