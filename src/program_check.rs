//! Looks whether the programs that a run needs are ready, without running a task.
//!
//! Each check starts programs and waits for them, so it does not belong in the thread of a screen. A
//! cancel ends it at once.
//!
//! No account data leaves this module: from the sign-in only whether there is one is read, and no text
//! of a CLI goes into an error.

use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::agents::{
    AgentError, AgentKind, CLAUDE_MINIMUM_VERSION, CancelToken, CodexAgent, LONGEST_ANSWER,
    QuotaWindow, is_claude_older_than_minimum, is_inside_the_project, locate_git, locate_program,
    read_claude_usage, read_gemini_usage, read_program_output,
};

/// The version of the Antigravity CLI that this program was tested with. Another one is not refused.
pub const TESTED_GEMINI_VERSION: &str = "1.6.4";

/// A longer text is not a version.
const LONGEST_VERSION_CHARS: usize = 40;

/// Whether a program can work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckStatus {
    Ready,
    /// Surely not installed, too old or without a sign-in, so a run with it would fail.
    Problem(AgentError),
    /// Nobody could tell, for this reason. A run may still work, so this only warns.
    Unknown(AgentError),
}

/// What is known about one program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramCheck {
    /// `None` when the program did not tell it.
    pub version: Option<String>,
    pub status: CheckStatus,
}

/// What is known about the program of an agent and about its account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentCheck {
    pub program: ProgramCheck,
    /// Empty when the agent did not tell its limits, which is not the same as nothing used.
    pub quota: Vec<QuotaWindow>,
}

/// The only part of the answer of `claude auth status` that is read. The rest is about the account.
#[derive(Deserialize)]
struct SignIn {
    #[serde(rename = "loggedIn")]
    is_logged_in: bool,
}

/// Looks for the program of the agent, its version, its sign-in and its usage limits. It starts no
/// task and never signs in.
///
/// `configured` and `project` are the ones of [`locate_program`]. It may take a minute for the version and another for the
/// account, which only happens when a program hangs, and 10 seconds for limits that are only information.
///
/// The result of a cancelled check has no meaning, not even when it is [`CheckStatus::Ready`]: drop it.
#[must_use]
pub fn check_agent(
    kind: AgentKind,
    configured: Option<&Path>,
    project: Option<&Path>,
    cancel: &CancelToken,
) -> AgentCheck {
    check_agent_within(kind, configured, project, LONGEST_ANSWER, cancel)
}

/// The same as [`check_agent`], with another limit for the question about the account.
#[must_use]
pub fn check_agent_within(
    kind: AgentKind,
    configured: Option<&Path>,
    project: Option<&Path>,
    account_limit: Duration,
    cancel: &CancelToken,
) -> AgentCheck {
    let found = find_agent_program(kind, configured, project);
    let (program, version) = match found.and_then(|program| {
        let version = read_version(&program, cancel)?;
        Ok((program, version))
    }) {
        Ok(found) => found,
        Err(error) => return AgentCheck::without_quota(None, status_of(error)),
    };
    let quota = match kind {
        AgentKind::Claude => check_claude(&program, &version, account_limit, cancel),
        AgentKind::Gemini => check_gemini(&program, account_limit, cancel),
        AgentKind::Codex => check_codex(program, account_limit, cancel),
    };
    match quota {
        Ok(quota) => AgentCheck {
            program: ProgramCheck {
                version: Some(version),
                status: CheckStatus::Ready,
            },
            quota,
        },
        Err(error) => AgentCheck::without_quota(Some(version), status_of(error)),
    }
}

/// The same as [`locate_program`], with the reason when there is no program. The check and a run that begins
/// tell the user the same one.
///
/// A configured path that is inside of the folder of the project, or that goes through it, is not used either: the
/// agents write there. The rest of an outer repository is free for it.
///
/// # Errors
///
/// - [`AgentError::FolderNotFound`] when nothing was searched, because the path of the project cannot be
///   resolved. A configured path is still used then.
/// - [`AgentError::ProgramNotFound`] in every other case.
pub fn find_agent_program(
    kind: AgentKind,
    configured: Option<&Path>,
    project: Option<&Path>,
) -> Result<PathBuf, AgentError> {
    let is_free = |program: &PathBuf| {
        configured.is_none()
            || !project.is_some_and(|project| is_inside_the_project(program, project))
    };
    locate_program(kind, configured, project)
        .filter(is_free)
        .ok_or_else(|| not_found(project.filter(|_| configured.is_none())))
}

/// Looks for Git and its version. `project` is the one of [`locate_program`]. The result of a cancelled
/// check has no meaning: drop it.
#[must_use]
pub fn check_git(project: Option<&Path>, cancel: &CancelToken) -> ProgramCheck {
    let version = locate_git(project)
        .ok_or_else(|| not_found(project))
        .and_then(|program| read_version(&program, cancel));
    match version {
        Ok(version) => ProgramCheck {
            version: Some(version),
            status: CheckStatus::Ready,
        },
        Err(error) => ProgramCheck {
            version: None,
            status: status_of(error),
        },
    }
}

impl AgentCheck {
    fn without_quota(version: Option<String>, status: CheckStatus) -> Self {
        Self {
            program: ProgramCheck { version, status },
            quota: Vec::new(),
        }
    }
}

/// Claude tells the sign-in, so its limits are only information, and may be missing.
fn check_claude(
    program: &Path,
    version: &str,
    account_limit: Duration,
    cancel: &CancelToken,
) -> Result<Vec<QuotaWindow>, AgentError> {
    let is_too_old = is_claude_older_than_minimum(version)
        .ok_or_else(|| AgentError::Protocol("the version cannot be compared".to_owned()))?;
    if is_too_old {
        return Err(AgentError::UnsupportedVersion {
            found: Some(version.to_owned()),
            minimum: CLAUDE_MINIMUM_VERSION,
        });
    }
    let answer = read_program_output(program, &["auth", "status"], account_limit, cancel)?;
    // The error of the parser may repeat a part of the answer, so it is not used.
    let sign_in: SignIn = serde_json::from_slice(&answer)
        .map_err(|_| AgentError::Protocol("the sign-in cannot be read".to_owned()))?;
    if !sign_in.is_logged_in {
        return Err(AgentError::LoginRequired);
    }
    Ok(read_claude_usage(program, &env::temp_dir(), cancel).unwrap_or_default())
}

/// The CLI is only asked for the limits, and an account that tells them is signed in.
fn check_gemini(
    program: &Path,
    account_limit: Duration,
    cancel: &CancelToken,
) -> Result<Vec<QuotaWindow>, AgentError> {
    let quota =
        read_gemini_usage(program, &env::temp_dir(), account_limit, cancel).map_err(|error| {
            match error {
                // The words of the CLI may have account data.
                AgentError::ExitedWithError(_) => AgentError::ExitedEarly,
                error => error,
            }
        })?;
    if quota.is_empty() {
        return Err(AgentError::Protocol("no usage limits".to_owned()));
    }
    Ok(quota)
}

/// Codex tells its sign-in, and on Windows also whether it can protect the commands that it runs. Its limits
/// are only information.
fn check_codex(
    program: PathBuf,
    account_limit: Duration,
    cancel: &CancelToken,
) -> Result<Vec<QuotaWindow>, AgentError> {
    CodexAgent::new(program)
        .with_preparation_limit(account_limit)
        .check_account(cancel)
        .map_err(|error| match error {
            // The words of the CLI may have account data.
            AgentError::ExitedWithError(_) => AgentError::ExitedEarly,
            AgentError::Agent(_) => AgentError::Protocol("codex answered with an error".to_owned()),
            error => error,
        })
}

/// What `--version` says.
fn read_version(program: &Path, cancel: &CancelToken) -> Result<String, AgentError> {
    match ask_version(program, cancel)? {
        VersionAnswer::Version(version) => Ok(version),
        VersionAnswer::OtherWords | VersionAnswer::Nothing => Err(AgentError::Protocol(
            "the version cannot be read".to_owned(),
        )),
    }
}

/// What a program wrote when it was asked for its version.
pub(crate) enum VersionAnswer {
    Version(String),
    /// It works, and nobody knows this way to write a version.
    OtherWords,
    Nothing,
}

/// The same question as the check of a run, for who has to know whether the program opens at all.
pub(crate) fn ask_version(
    program: &Path,
    cancel: &CancelToken,
) -> Result<VersionAnswer, AgentError> {
    let output = read_program_output(program, &["--version"], LONGEST_ANSWER, cancel)?;
    let output = String::from_utf8_lossy(&output);
    let version = output.lines().find_map(version_in_line);
    Ok(match version {
        Some(version) => VersionAnswer::Version(version.to_owned()),
        None if output.trim().is_empty() => VersionAnswer::Nothing,
        None => VersionAnswer::OtherWords,
    })
}

/// The version in `2.1.358 (Claude Code)`, `1.6.4`, `codex-cli 0.180.0` or `git version 2.56.1.windows.2`: alone in the line, or
/// with a remark in parentheses. Any other line may have the version of something else.
fn version_in_line(line: &str) -> Option<&str> {
    let line = line.trim();
    let line = ["git version ", "codex-cli ", "codex "]
        .into_iter()
        .find_map(|name| line.strip_prefix(name))
        .unwrap_or(line);
    let (word, remark) = line.split_once(' ').unwrap_or((line, ""));
    let is_alone = remark.is_empty() || remark.starts_with('(');
    (is_alone && is_version(word)).then_some(word)
}

/// At least two numbers separated by a dot, and then anything that a version may have.
fn is_version(word: &str) -> bool {
    let is_number =
        |part: &str| !part.is_empty() && part.chars().all(|digit| digit.is_ascii_digit());
    let is_of_a_version =
        |character: char| character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '+');
    let mut parts = word.split('.');
    word.len() <= LONGEST_VERSION_CHARS
        && word.chars().all(is_of_a_version)
        && parts.next().is_some_and(is_number)
        && parts.next().is_some_and(is_number)
}

/// Why no program was found. When the path of the project cannot be resolved, none is searched.
fn not_found(project: Option<&Path>) -> AgentError {
    if project.is_some_and(|project| project.canonicalize().is_err()) {
        AgentError::FolderNotFound
    } else {
        AgentError::ProgramNotFound
    }
}

/// Only what is certain is a problem. A program that does not start is not: an update or an antivirus may
/// hold its file for a moment, and a broken one still fails in the run.
fn status_of(error: AgentError) -> CheckStatus {
    match error {
        AgentError::ProgramNotFound
        | AgentError::UnsupportedVersion { .. }
        | AgentError::LoginRequired
        | AgentError::SandboxNotReady
        | AgentError::OptionNotOff(_) => CheckStatus::Problem(error),
        _ => CheckStatus::Unknown(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_of_each_program() {
        for (line, version) in [
            ("2.1.358 (Claude Code)", "2.1.358"),
            ("1.6.4", "1.6.4"),
            ("  1.7.0-rc.1\r", "1.7.0-rc.1"),
            ("git version 2.56.1.windows.2", "2.56.1.windows.2"),
            ("git version 2.39.5 (Apple Git-154)", "2.39.5"),
            ("codex-cli 0.180.0", "0.180.0"),
            ("codex 0.181.0-alpha.1", "0.181.0-alpha.1"),
        ] {
            assert_eq!(version_in_line(line), Some(version), "{line}");
        }
    }

    #[test]
    fn a_line_about_something_else_has_no_version() {
        for line in [
            "",
            "3 updates pending",
            "404",
            "2026-12-25",
            "2026-12-25 (today)",
            "Warning: 2.1.3 is old",
            "2.1.3 is old",
            "2.",
            ".5",
            "2..1",
            "2.x",
            "1.6.4\u{1b}[0m",
            "1.6.44444444444444444444444444444444444444444444444",
        ] {
            assert_eq!(version_in_line(line), None, "{line}");
        }
    }
}
