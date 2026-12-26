//! An invented computer for the introduction: Git is there and the agents are not. Nothing is downloaded or installed, no
//! login and no page opens. What the demonstration has "installed" is only written in memory.
//!
//! One installation and one login do not work in the first time, so that the user sees what the window says then.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use botbullpen::agent_installation::{
    Account, InstallFailure, InstallationEnd, SetupCheck, SetupProgram,
};
use botbullpen::agents::CancelToken;
use botbullpen_desktop::screen::SetupSource;

const TIME_TO_CHECK: Duration = Duration::from_secs(3);
const TIME_TO_INSTALL: Duration = Duration::from_secs(5);
const TIME_TO_SIGN_IN: Duration = Duration::from_secs(4);

const FAILS_ONCE: SetupProgram = SetupProgram::Codex;
const CLOSES_THE_LOGIN_ONCE: SetupProgram = SetupProgram::Antigravity;

const WORDS_OF_THE_INSTALLER: &str = "Setting up (demonstration)...\nDownloading the latest version\n\
     Checking the file\nInstalling to the folder of the user";

#[derive(Default)]
struct InventedComputer {
    accounts: Mutex<HashMap<SetupProgram, Account>>,
    /// What already had its bad moment.
    already_failed: Mutex<HashSet<SetupProgram>>,
}

impl InventedComputer {
    fn put(&self, program: SetupProgram, account: Account) {
        let mut accounts = self.accounts.lock().unwrap_or_else(PoisonError::into_inner);
        accounts.insert(program, account);
    }

    fn check(&self, program: SetupProgram) -> SetupCheck {
        let accounts = self.accounts.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(account) = accounts.get(&program) else {
            return SetupCheck::NotInstalled;
        };
        let version = match program {
            SetupProgram::Claude => "2.1.295",
            SetupProgram::Antigravity => "1.0.16",
            SetupProgram::Codex => "0.130.0",
            SetupProgram::Git => "2.54.0",
        };
        SetupCheck::Installed {
            version: Some(version.to_owned()),
            account: *account,
        }
    }

    fn is_the_bad_moment_of(&self, program: SetupProgram, unlucky: SetupProgram) -> bool {
        let mut failed = self
            .already_failed
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        program == unlucky && failed.insert(program)
    }
}

pub fn invented_setup() -> SetupSource {
    let computer = Arc::new(InventedComputer::default());
    computer.put(SetupProgram::Git, Account::NotNeeded);
    let (to_check, to_install) = (Arc::clone(&computer), Arc::clone(&computer));
    let failed_logins = InventedComputer::default();
    SetupSource {
        check: Arc::new(move |order, cancel| {
            wait(TIME_TO_CHECK, cancel);
            to_check.check(order.program)
        }),
        install: Arc::new(move |order, cancel| {
            wait(TIME_TO_INSTALL, cancel);
            let result = if cancel.is_cancelled() {
                Err(InstallFailure::Cancelled)
            } else if to_install.is_the_bad_moment_of(order.program, FAILS_ONCE) {
                Err(InstallFailure::NoInternet)
            } else {
                to_install.put(order.program, Account::SignedOut);
                Ok(())
            };
            InstallationEnd {
                result,
                details: WORDS_OF_THE_INSTALLER.to_owned(),
            }
        }),
        sign_in: Arc::new(move |order, cancel| {
            wait(TIME_TO_SIGN_IN, cancel);
            if !failed_logins.is_the_bad_moment_of(order.program, CLOSES_THE_LOGIN_ONCE) {
                computer.put(order.program, Account::SignedIn);
            }
            Ok(())
        }),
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
