//! Prepares the programs that a run needs: tells what is missing, runs the official installer of each one, and opens the
//! login of its own.
//!
//! Every function starts programs and waits for them, so none belongs in the thread of a screen. Nothing here happens by
//! itself: the caller only calls after the user asked for exactly that.
//!
//! No account data goes through here: of a sign-in only whether there is one is known, by an exit code.

mod installer;
mod powershell;
mod recipes;
mod sign_in;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use std::{fs, io, thread};

pub use self::installer::{
    InstallFailure, InstallationEnd, install_program, replace_what_was_left, update_claude,
};
pub use self::recipes::{OfficialAddress, Recipe, Terms, recipe_of};
pub use self::sign_in::{
    SignInFailure, open_official_page, sign_in_command_of, wait_for_the_sign_in,
};
pub use crate::agents::{ProgramPlaces, SetupProgram};

use self::recipes::Method;
use self::sign_in::account_of;
use crate::agents::{
    AgentError, CLAUDE_MINIMUM_VERSION, CancelToken, is_claude_older_than_minimum,
    is_inside_the_project, is_program,
};
use crate::process_tree::ProcessTree;
use crate::program_check::{VersionAnswer, ask_version};

/// Whether the installers can run here. On other systems the recipes are only a text to follow by hand, because nobody
/// tested them.
pub const CAN_INSTALL: bool = cfg!(windows);

/// The standard library cannot wait for the exit and for a cancel at the same time.
const CHECK_INTERVAL: Duration = Duration::from_millis(20);

/// Where to look for a program.
#[derive(Debug, Clone, Default)]
pub struct SetupPlaces {
    pub programs: ProgramPlaces,
    /// The path in the settings of the user. Then it is the only place that counts.
    pub configured: Option<PathBuf>,
    /// Nothing inside of it is ever used.
    pub project: Option<PathBuf>,
}

/// What is known about one program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupCheck {
    NotInstalled,
    /// The path in the settings has no program, or goes through the folder of the project. Another copy would not be used
    /// either, so the path has to be corrected first.
    WrongPath,
    /// Nothing was searched, because the folder of the project cannot be read.
    CouldNotLook,
    TooOld {
        version: String,
    },
    /// There is a file, and it does not start or ends without a word: only a part of it was written, or something blocks
    /// it.
    DoesNotAnswer {
        file: ProgramFile,
        found_in: FoundIn,
    },
    /// It opens, and it writes its version in a way that nobody here knows. Nothing says that it is broken.
    UnknownVersion {
        account: Account,
    },
    /// It is there, and the check was cancelled or took too long, as in a computer that is busy. Nobody knows whether it
    /// works.
    NoAnswerYet,
    Installed {
        version: String,
        account: Account,
    },
}

/// The file of a program, with what changes when somebody writes another one in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramFile {
    pub path: PathBuf,
    /// Its size and when it was written. `None` when the system does not tell.
    pub written: Option<(u64, SystemTime)>,
}

impl ProgramFile {
    fn at(path: PathBuf) -> Self {
        let written = fs::metadata(&path)
            .and_then(|about| Ok((about.len(), about.modified()?)))
            .ok();
        Self { path, written }
    }

    /// Whether nobody changed it since `before`. What the system does not tell is not sure.
    #[must_use]
    pub fn is_the_same_as(&self, before: &Self) -> bool {
        self.written.is_some() && self == before
    }
}

/// Where a program that does not work is, because the way out depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundIn {
    /// Where the script of its maker puts it. Without this file, the program is only missing.
    TheFolderOfItsScript,
    /// The path that the user configured, the only one that counts then.
    TheSettings,
    AnotherFolder,
}

/// Whether the program has a session of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Account {
    SignedIn,
    SignedOut,
    /// The program did not answer as its documentation says.
    Unknown,
    /// Git has none.
    NotNeeded,
}

/// Looks for the program, its version and its session. It installs nothing and never signs in.
///
/// It may take 10 seconds for each of the two questions. The result of a cancelled check has no meaning: drop it.
#[must_use]
pub fn check_setup(
    program: SetupProgram,
    places: &SetupPlaces,
    cancel: &CancelToken,
) -> SetupCheck {
    let path = match find(program, places) {
        Ok(path) => path,
        Err(missing) => return missing,
    };
    let version = match ask_version(&path, cancel) {
        Ok(VersionAnswer::Version(version)) => version,
        // The error is of one that wrote too much.
        Ok(VersionAnswer::OtherWords) | Err(AgentError::Protocol(_)) => {
            return SetupCheck::UnknownVersion {
                account: account_of(program, &path, cancel),
            };
        }
        Err(error) if says_nothing_about_the_program(&error) => return SetupCheck::NoAnswerYet,
        Ok(VersionAnswer::Nothing) | Err(_) => {
            return SetupCheck::DoesNotAnswer {
                found_in: found_in(program, &path, places),
                file: ProgramFile::at(path),
            };
        }
    };
    if program == SetupProgram::Claude && is_claude_older_than_minimum(&version) == Some(true) {
        return SetupCheck::TooOld { version };
    }
    SetupCheck::Installed {
        version,
        account: account_of(program, &path, cancel),
    }
}

/// Whether the question for the version failed because of the user or of a busy computer.
fn says_nothing_about_the_program(error: &AgentError) -> bool {
    matches!(
        error,
        AgentError::Cancelled
            | AgentError::NotReadyInTime
            | AgentError::Spawn(io::ErrorKind::OutOfMemory)
    )
}

fn found_in(program: SetupProgram, path: &Path, places: &SetupPlaces) -> FoundIn {
    if places.configured.is_some() {
        return FoundIn::TheSettings;
    }
    let folders = places.programs.installer_folders(program);
    let mut folders = folders.iter();
    let is_of_its_script = recipe_of(program).method == Method::Script
        && folders.any(|folder| path.parent() == Some(folder.as_path()));
    if is_of_its_script {
        FoundIn::TheFolderOfItsScript
    } else {
        FoundIn::AnotherFolder
    }
}

/// The oldest version of Claude that a run accepts, to tell the user.
#[must_use]
pub fn oldest_version_of_claude() -> &'static str {
    CLAUDE_MINIMUM_VERSION
}

/// The program, or why there is none.
fn find(program: SetupProgram, places: &SetupPlaces) -> Result<PathBuf, SetupCheck> {
    let project = places.project.as_deref();
    if let Some(configured) = &places.configured {
        let is_free = !project.is_some_and(|project| is_inside_the_project(configured, project));
        return if is_program(configured) && is_free {
            Ok(configured.clone())
        } else {
            Err(SetupCheck::WrongPath)
        };
    }
    if project.is_some_and(|project| project.canonicalize().is_err()) {
        return Err(SetupCheck::CouldNotLook);
    }
    places
        .programs
        .find(program, project)
        .ok_or(SetupCheck::NotInstalled)
}

/// Waits until the process itself ends. `Ok(None)` is a process that was ended without a code.
fn wait_for_exit(
    tree: &mut ProcessTree,
    deadline: Option<Instant>,
    cancel: &CancelToken,
) -> Result<Option<i32>, AgentError> {
    loop {
        if cancel.is_cancelled() {
            return Err(AgentError::Cancelled);
        }
        let status = tree.exit_status();
        if let Some(status) = status.map_err(|error| AgentError::Spawn(error.kind()))? {
            return Ok(status.code());
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Err(AgentError::NotReadyInTime);
        }
        thread::sleep(CHECK_INTERVAL);
    }
}

/// The folder of a program, where it also runs: some load settings, which may name commands, from the folder where they
/// start, and who can write there can already replace the program.
fn folder_of(program: &Path) -> io::Result<&Path> {
    program
        .parent()
        .ok_or_else(|| io::ErrorKind::NotFound.into())
}
