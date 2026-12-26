//! Runs the installations in an invented computer, where `PowerShell`, `winget` and every program are copies of
//! `src/bin/fake_agent.rs`. No real installer can start here: the computer of the test has no other program.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, Instant};
use std::{fs, thread};

use botbullpen::agent_installation::{
    Account, InstallFailure, InstallationEnd, SetupCheck, SetupPlaces, SetupProgram, SignInFailure,
    check_setup, install_program, open_official_page, recipe_of, wait_for_the_sign_in,
};
use botbullpen::agents::{CancelToken, ProgramPlaces};
use serde_json::{Value, json};

#[expect(
    dead_code,
    reason = "the helpers that make a repository are for other test files"
)]
mod common;

use common::TemporaryFolder;

/// Only stops a test that would hang.
const DEADLINE: Duration = Duration::from_secs(60);
const SOON: Duration = Duration::from_secs(8);

const POWERSHELL: &str = "Windows/System32/WindowsPowerShell/v1.0/powershell.exe";
const WINGET: &str = "Local/Microsoft/WindowsApps/winget.exe";

struct FakeComputer {
    folder: TemporaryFolder,
}

impl FakeComputer {
    fn new() -> Self {
        Self {
            folder: TemporaryFolder::new(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Puts a program there, with what it does.
    fn put(&self, program: &str, answers: &Value) -> PathBuf {
        let program = self.path(program);
        let folder = program.parent().expect("a folder");
        fs::create_dir_all(folder).expect("a new folder");
        fs::copy(env!("CARGO_BIN_EXE_fake_agent"), &program).expect("a copy of the fake program");
        fs::write(folder.join("check.json"), answers.to_string()).expect("a new file");
        program
    }

    /// Its installers do this.
    fn with_installers(steps: &Value) -> Self {
        let computer = Self::new();
        for installer in [POWERSHELL, WINGET] {
            computer.put(installer, &json!({ "install": steps }));
        }
        computer
    }

    fn places(&self) -> SetupPlaces {
        SetupPlaces {
            programs: ProgramPlaces {
                search_path: None,
                home: Some(self.path("Home")),
                local_data: Some(self.path("Local")),
                program_files: Some(self.path("Programs")),
                system: Some(self.path("Windows")),
            },
            configured: None,
            project: None,
        }
    }

    fn install(&self, program: SetupProgram) -> InstallationEnd {
        install_program(program, &self.places(), &CancelToken::new())
    }

    fn check(&self, program: SetupProgram) -> SetupCheck {
        check_setup(program, &self.places(), &CancelToken::new())
    }

    /// What the program was started with, each time.
    fn starts_of(&self, program: &str) -> Vec<String> {
        let folder = self.path(program);
        let folder = folder.parent().expect("a folder");
        fs::read_to_string(folder.join("questions.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let question: Value = serde_json::from_str(line).expect("a JSON line");
                question["arguments"].as_str().expect("a text").to_owned()
            })
            .collect()
    }
}

/// What a program answers about itself.
fn answers(version: &str, exit_code_of_the_session: i32) -> Value {
    json!({
        "version": [{ "print_raw": version }],
        "auth": [
            { "print_raw": "someone@example.invalid" },
            { "exit_with": exit_code_of_the_session },
        ],
    })
}

fn is_free(lock: &Path) -> bool {
    fs::File::open(lock).is_ok_and(|file| file.try_lock().is_ok())
}

fn wait_until(what: &str, is_true: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_true() {
        assert!(start.elapsed() < DEADLINE, "{what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// Where the installer of each program puts it, and what the program says there.
const INSTALLED: [(SetupProgram, &str, &str, &str); 4] = [
    (
        SetupProgram::Claude,
        "Home/.local/bin/claude.exe",
        "2.1.358 (Claude Code)",
        "2.1.358",
    ),
    (
        SetupProgram::Antigravity,
        "Local/agy/bin/agy.exe",
        "1.6.4",
        "1.6.4",
    ),
    (
        SetupProgram::Codex,
        "Local/Programs/OpenAI/Codex/bin/codex.exe",
        "codex-cli 0.98.0",
        "0.98.0",
    ),
    (
        SetupProgram::Git,
        "Local/Programs/Git/cmd/git.exe",
        "git version 2.56.1.windows.2",
        "2.56.1.windows.2",
    ),
];

/// `PATH` is the one of before, as in a program that stays open.
#[test]
fn each_program_is_installed_and_then_found_with_its_version_and_without_a_session() {
    for (program, path, says, version) in INSTALLED {
        let computer = FakeComputer::new();
        let installed = json!({ "path": computer.path(path), "answers": answers(says, 1) });
        let steps = json!([{ "print_raw": "Instalando" }, { "install": installed }, { "complain": "a warning" }]);
        for installer in [POWERSHELL, WINGET] {
            computer.put(installer, &json!({ "install": steps }));
        }
        assert_eq!(computer.check(program), SetupCheck::NotInstalled);

        let end = computer.install(program);

        assert_eq!(end.result, Ok(()), "{program:?}");
        assert!(end.details.contains("Instalando"), "{}", end.details);
        assert!(end.details.contains("a warning"), "{}", end.details);
        let account = if program == SetupProgram::Git {
            Account::NotNeeded
        } else {
            Account::SignedOut
        };
        let expected = SetupCheck::Installed {
            version: Some(version.to_owned()),
            account,
        };
        assert_eq!(computer.check(program), expected);
    }
}

#[test]
fn the_script_has_only_the_official_address_and_winget_only_the_official_package() {
    let computer = FakeComputer::with_installers(&json!([]));
    for program in SetupProgram::ALL {
        assert_eq!(computer.install(program).result, Ok(()));
    }
    let scripts = computer.starts_of(POWERSHELL);
    let sources = [
        SetupProgram::Claude,
        SetupProgram::Antigravity,
        SetupProgram::Codex,
    ]
    .map(|program| recipe_of(program).source.as_str());
    assert_eq!(scripts.len(), sources.len());
    for (script, source) in scripts.iter().zip(sources) {
        assert!(
            script.starts_with("-NoLogo -NoProfile -NonInteractive "),
            "{script}"
        );
        assert!(!script.contains("ExecutionPolicy"), "{script}");
        let mut addresses = script.split('\'').filter(|part| part.contains("://"));
        assert_eq!(addresses.next(), Some(source));
        assert_eq!(addresses.next(), None);
    }
    assert_eq!(
        computer.starts_of(WINGET),
        [
            "install --id Git.Git --exact --source winget --scope user --silent --accept-package-agreements \
             --accept-source-agreements --disable-interactivity --no-upgrade"
        ]
    );
}

#[test]
fn a_program_that_is_already_there_is_never_installed_again() {
    let computer = FakeComputer::with_installers(&json!([{ "exit_with": 9 }]));
    for (program, path, says, _) in INSTALLED {
        // Whatever its version is.
        computer.put(path, &answers(says, 0));
        assert_eq!(computer.install(program).result, Ok(()));
    }
    assert_eq!(computer.starts_of(POWERSHELL), [""; 0]);
    assert_eq!(computer.starts_of(WINGET), [""; 0]);
}

#[test]
fn a_wrong_path_in_the_settings_is_corrected_and_not_installed_over() {
    let computer = FakeComputer::with_installers(&json!([]));
    let project = computer.path("project");
    fs::create_dir_all(&project).expect("a new folder");
    let inside = computer.put("project/tools/claude.exe", &answers("2.1.358", 0));
    for configured in [computer.path("nowhere/claude.exe"), inside] {
        let places = SetupPlaces {
            configured: Some(configured),
            project: Some(project.clone()),
            ..computer.places()
        };
        let cancel = CancelToken::new();
        let check = check_setup(SetupProgram::Claude, &places, &cancel);
        assert_eq!(check, SetupCheck::WrongPath);
        let end = install_program(SetupProgram::Claude, &places, &cancel);
        assert_eq!(end.result, Err(InstallFailure::PlacesAreWrong));
    }
    assert_eq!(computer.starts_of(POWERSHELL), [""; 0]);
}

/// An agent could write there.
#[test]
fn a_program_inside_the_project_is_never_the_one_that_was_installed() {
    let computer = FakeComputer::with_installers(&json!([]));
    computer.put(
        "Home/.local/bin/claude.exe",
        &answers("2.1.358 (Claude Code)", 0),
    );
    let places = SetupPlaces {
        project: Some(computer.path("Home")),
        ..computer.places()
    };
    let cancel = CancelToken::new();

    let check = check_setup(SetupProgram::Claude, &places, &cancel);

    assert_eq!(check, SetupCheck::NotInstalled);
    assert_eq!(computer.starts_of("Home/.local/bin/claude.exe"), [""; 0]);
    let nowhere = SetupPlaces {
        project: Some(computer.path("missing")),
        ..computer.places()
    };
    let check = check_setup(SetupProgram::Claude, &nowhere, &cancel);
    assert_eq!(check, SetupCheck::CouldNotLook);
}

#[test]
fn an_installer_that_says_it_worked_does_not_make_the_program_appear() {
    let computer =
        FakeComputer::with_installers(&json!([{ "print_raw": "Installation complete!" }]));
    assert_eq!(computer.install(SetupProgram::Claude).result, Ok(()));
    let check = computer.check(SetupProgram::Claude);
    assert_eq!(check, SetupCheck::NotInstalled);
}

#[test]
fn a_failure_is_told_with_what_the_installer_wrote() {
    let steps = json!([{ "complain": "the hash is wrong" }, { "exit_with": 7 }]);
    let computer = FakeComputer::with_installers(&steps);
    for program in SetupProgram::ALL {
        let end = computer.install(program);
        let reason = InstallFailure::EndedWithError(Some(7));
        assert_eq!(end.result, Err(reason), "{program:?}");
        assert_eq!(end.details, "the hash is wrong");
    }
    // `APPINSTALLER_CLI_ERROR_INSTALL_NO_NETWORK`.
    let steps = json!([{ "exit_with": 0x8A15_0107_u32.cast_signed() }]);
    let computer = FakeComputer::with_installers(&steps);
    let end = computer.install(SetupProgram::Git);
    assert_eq!(end.result, Err(InstallFailure::NoInternet));
}

#[test]
fn without_winget_or_powershell_the_reason_says_it() {
    let computer = FakeComputer::new();
    let end = computer.install(SetupProgram::Git);
    assert_eq!(end.result, Err(InstallFailure::NoWinGet));
    let end = computer.install(SetupProgram::Claude);
    let reason = InstallFailure::CouldNotStart(std::io::ErrorKind::NotFound);
    assert_eq!(end.result, Err(reason));
}

/// Starts the installation in another thread.
fn begin(computer: &FakeComputer, cancel: &CancelToken) -> Receiver<InstallationEnd> {
    let (done, end) = sync_channel(1);
    let (places, cancel) = (computer.places(), cancel.clone());
    thread::spawn(move || done.send(install_program(SetupProgram::Claude, &places, &cancel)));
    end
}

#[test]
fn a_cancel_ends_the_installer_and_everything_that_it_started() {
    let computer = FakeComputer::new();
    let (lock, lock_of_the_child) = (computer.path("lock"), computer.path("child"));
    computer.put(
        POWERSHELL,
        &json!({ "install": [
            { "print_raw": "half" },
            { "start_child_holding": lock_of_the_child },
            { "hang_holding": lock },
        ] }),
    );
    let cancel = CancelToken::new();
    let end = begin(&computer, &cancel);
    let is_held = |lock: &Path| lock.exists() && !is_free(lock);
    wait_until("the installer did not start", || {
        is_held(&lock) && is_held(&lock_of_the_child)
    });

    cancel.cancel();

    let end = end.recv_timeout(SOON).expect("the installation should end");
    assert_eq!(end.result, Err(InstallFailure::Cancelled));
    assert!(end.details.starts_with("half"), "{}", end.details);
    assert!(is_free(&lock), "the installer is still running");
    assert!(is_free(&lock_of_the_child), "its child is still running");
}

#[test]
fn an_installation_that_is_already_cancelled_starts_nothing() {
    let computer = FakeComputer::with_installers(&json!([]));
    let cancel = CancelToken::new();
    cancel.cancel();
    let end = install_program(SetupProgram::Claude, &computer.places(), &cancel);
    assert_eq!(end.result, Err(InstallFailure::Cancelled));
    assert_eq!(computer.starts_of(POWERSHELL), [""; 0]);
}

#[test]
fn only_the_documented_codes_tell_about_the_session() {
    for (code, account) in [
        (0, Account::SignedIn),
        (1, Account::SignedOut),
        (2, Account::Unknown),
    ] {
        for (program, path, says, version) in &INSTALLED[..3] {
            let computer = FakeComputer::new();
            computer.put(path, &answers(says, code));
            let expected = SetupCheck::Installed {
                version: Some((*version).to_owned()),
                account,
            };
            assert_eq!(computer.check(*program), expected, "{program:?} {code}");
        }
    }
}

#[test]
fn an_old_claude_is_told_and_not_asked_for_its_session() {
    let computer = FakeComputer::new();
    let path = "Home/.local/bin/claude.exe";
    computer.put(path, &answers("2.0.0 (Claude Code)", 0));
    let version = "2.0.0".to_owned();
    let expected = SetupCheck::TooOld { version };
    assert_eq!(computer.check(SetupProgram::Claude), expected);
    assert_eq!(computer.starts_of(path), ["--version"]);
}

#[test]
fn the_login_is_only_opened_for_a_program_that_is_there() {
    let computer = FakeComputer::with_installers(&json!([]));
    let cancel = CancelToken::new();
    for program in [SetupProgram::Claude, SetupProgram::Git] {
        let end = wait_for_the_sign_in(program, &computer.places(), &cancel);
        assert_eq!(end, Err(SignInFailure::NoProgram), "{program:?}");
    }
    assert_eq!(computer.starts_of(POWERSHELL), [""; 0]);

    computer.put("Local/agy/bin/agy.exe", &answers("1.6.4", 1));
    let end = wait_for_the_sign_in(SetupProgram::Antigravity, &computer.places(), &cancel);
    assert_eq!(end, Ok(()));
    let scripts = computer.starts_of(POWERSHELL);
    assert!(
        scripts[0].contains("-ArgumentList 'login'"),
        "{}",
        scripts[0]
    );
    assert!(!scripts[0].contains("agy"), "{}", scripts[0]);
}

#[test]
fn a_cancel_stops_waiting_for_the_login() {
    let computer = FakeComputer::new();
    let lock = computer.path("lock");
    computer.put(
        POWERSHELL,
        &json!({ "install": [{ "hang_holding": lock }] }),
    );
    computer.put("Local/agy/bin/agy.exe", &answers("1.6.4", 1));
    let cancel = CancelToken::new();
    let (done, end) = sync_channel(1);
    let (places, job_cancel) = (computer.places(), cancel.clone());
    thread::spawn(move || {
        done.send(wait_for_the_sign_in(
            SetupProgram::Antigravity,
            &places,
            &job_cancel,
        ))
    });
    wait_until("the login did not start", || lock.exists());

    cancel.cancel();

    let end = end.recv_timeout(SOON).expect("the wait should end");
    assert_eq!(end, Err(SignInFailure::Cancelled));
}

#[test]
fn a_page_that_does_not_open_is_an_error() {
    let page = recipe_of(SetupProgram::Git).page;
    let nowhere = ProgramPlaces::default();
    assert!(open_official_page(page, &nowhere).is_err());
    let computer = FakeComputer::with_installers(&json!([{ "exit_with": 1 }]));
    assert!(open_official_page(page, &computer.places().programs).is_err());
}
