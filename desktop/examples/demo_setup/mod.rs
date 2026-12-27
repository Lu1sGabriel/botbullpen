//! An invented computer for the introduction: Git is there, Claude is too old and the other agents are missing. Nothing is
//! downloaded, installed, updated or removed, and no login and no page opens. What the demonstration has "installed" is only
//! written in memory.
//!
//! Some things do not work in the first time, so that the user sees what the window says then.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use botbullpen::agent_installation::{
    Account, FoundIn, InstallFailure, InstallationEnd, ProgramFile, SetupCheck, SetupProgram,
    SignInFailure,
};
use botbullpen::agents::CancelToken;
use botbullpen_desktop::office_state::{InstallOrder, InstallTask};
use botbullpen_desktop::screen::SetupSource;

const TIME_TO_CHECK: Duration = Duration::from_secs(3);
const TIME_TO_INSTALL: Duration = Duration::from_secs(5);
const TIME_TO_SIGN_IN: Duration = Duration::from_secs(4);

/// The disk fills in the middle of its first installation, and half of the program stays.
const LEAVES_HALF: SetupProgram = SetupProgram::Antigravity;
/// The connection falls in its first installation.
const LOSES_THE_CONNECTION: SetupProgram = SetupProgram::Codex;
/// Its first login is closed without a session.
const CLOSES_THE_LOGIN: SetupProgram = SetupProgram::Antigravity;
/// The window of its login does not open in the first two times.
const HAS_NO_LOGIN_WINDOW: SetupProgram = SetupProgram::Codex;

const PATH_OF_THE_HALF: &str = "C:\\Users\\Pessoa\\AppData\\Local\\agy\\bin\\agy.exe";

const WORDS_OF_THE_INSTALLER: &str = "Setting up (demonstration)...\nDownloading the latest version\n\
     Checking the file\nInstalling to the folder of the user";

/// From then on, the checks find what is rare: see [`rare_check`].
static IS_RARE: AtomicBool = AtomicBool::new(false);

pub fn find_what_is_rare() {
    IS_RARE.store(true, Ordering::SeqCst);
}

/// A version that nobody can read, a configured path that does not open, and a broken file that was there before.
fn rare_check(program: SetupProgram) -> Option<SetupCheck> {
    let broken = |path: &str, found_in| SetupCheck::DoesNotAnswer {
        file: broken_file(path),
        found_in,
    };
    match program {
        SetupProgram::Claude => Some(SetupCheck::UnknownVersion {
            account: Account::SignedOut,
        }),
        SetupProgram::Antigravity => Some(broken("D:\\programas\\agy.exe", FoundIn::TheSettings)),
        SetupProgram::Codex => Some(broken(
            "C:\\Users\\Pessoa\\AppData\\Local\\Programs\\OpenAI\\Codex\\bin\\codex.exe",
            FoundIn::TheFolderOfItsScript,
        )),
        SetupProgram::Git => None,
    }
}

fn broken_file(path: &str) -> ProgramFile {
    ProgramFile {
        path: path.into(),
        written: Some((1_000, SystemTime::UNIX_EPOCH)),
    }
}

#[derive(Default)]
struct InventedComputer {
    /// What is not here is missing.
    found: Mutex<HashMap<SetupProgram, SetupCheck>>,
    failures: Mutex<HashMap<SetupProgram, u32>>,
    failed_logins: Mutex<HashMap<SetupProgram, u32>>,
}

impl InventedComputer {
    fn note(&self, program: SetupProgram, check: SetupCheck) {
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        found.insert(program, check);
    }

    fn put(&self, program: SetupProgram, account: Account) {
        let version = match program {
            SetupProgram::Claude => "2.1.358",
            SetupProgram::Antigravity => "1.6.4",
            SetupProgram::Codex => "0.180.0",
            SetupProgram::Git => "2.56.1",
        };
        let version = version.to_owned();
        self.note(program, SetupCheck::Installed { version, account });
    }

    fn check(&self, program: SetupProgram) -> SetupCheck {
        if IS_RARE.load(Ordering::SeqCst)
            && let Some(check) = rare_check(program)
        {
            return check;
        }
        let found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        let check = found.get(&program).cloned();
        check.unwrap_or(SetupCheck::NotInstalled)
    }

    fn install(&self, order: &InstallOrder, cancel: &CancelToken) -> InstallationEnd {
        wait(TIME_TO_INSTALL, cancel);
        let program = order.setup.program;
        let is_first = !cancel.is_cancelled() && times(&self.failures, program) == 1;
        let mut left = None;
        let result = if cancel.is_cancelled() {
            Err(InstallFailure::Cancelled)
        } else if program == LEAVES_HALF && is_first && order.task == InstallTask::Install {
            let file = broken_file(PATH_OF_THE_HALF);
            left = Some(file.clone());
            let found_in = FoundIn::TheFolderOfItsScript;
            self.note(program, SetupCheck::DoesNotAnswer { file, found_in });
            Err(InstallFailure::DiskIsFull)
        } else if program == LOSES_THE_CONNECTION && is_first {
            Err(InstallFailure::DownloadWasCut)
        } else {
            self.put(program, Account::SignedOut);
            Ok(())
        };
        InstallationEnd {
            result,
            details: WORDS_OF_THE_INSTALLER.to_owned(),
            left,
        }
    }

    fn sign_in(&self, program: SetupProgram, cancel: &CancelToken) -> Result<(), SignInFailure> {
        let time = times(&self.failed_logins, program);
        if program == HAS_NO_LOGIN_WINDOW && time <= 2 {
            return Err(SignInFailure::CouldNotOpen(std::io::ErrorKind::Other));
        }
        wait(TIME_TO_SIGN_IN, cancel);
        if program != CLOSES_THE_LOGIN || time > 1 {
            self.put(program, Account::SignedIn);
        }
        Ok(())
    }
}

/// How many times this was called for the program, with this one.
fn times(calls: &Mutex<HashMap<SetupProgram, u32>>, program: SetupProgram) -> u32 {
    let mut calls = calls.lock().unwrap_or_else(PoisonError::into_inner);
    let times = calls.entry(program).or_default();
    *times += 1;
    *times
}

pub fn invented_setup() -> SetupSource {
    let computer = Arc::new(InventedComputer::default());
    computer.put(SetupProgram::Git, Account::NotNeeded);
    let version = "2.0.0".to_owned();
    computer.note(SetupProgram::Claude, SetupCheck::TooOld { version });
    let (to_check, to_install) = (Arc::clone(&computer), Arc::clone(&computer));
    SetupSource {
        check: Arc::new(move |order, cancel| {
            wait(TIME_TO_CHECK, cancel);
            to_check.check(order.program)
        }),
        install: Arc::new(move |order, cancel| to_install.install(order, cancel)),
        sign_in: Arc::new(move |order, cancel| computer.sign_in(order.program, cancel)),
        // As if the browser had not opened, so that the window shows the address.
        open_page: Arc::new(|_| Err(std::io::ErrorKind::NotFound.into())),
    }
}

fn wait(time: Duration, cancel: &CancelToken) {
    let start = Instant::now();
    while start.elapsed() < time && !cancel.is_cancelled() {
        thread::sleep(Duration::from_millis(10));
    }
}
