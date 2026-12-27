//! Types shared by every agent adapter. Nothing here depends on a specific protocol.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;

use serde::{Deserialize, Serialize};

/// Which AI coding agent plays a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentKind {
    Claude,
    Gemini,
    Codex,
}

impl AgentKind {
    /// Every agent, in the order in which a screen shows them.
    pub const ALL: [Self; 3] = [Self::Claude, Self::Gemini, Self::Codex];
}

/// How much the agent may do without a click of the user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentMode {
    /// The agent's own automatic mode. It never skips all permission checks.
    #[default]
    Automatic,
    /// The agent asks before acting.
    Manual,
}

/// Whether a task may change files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentAccess {
    ReadOnly,
    CanEdit,
}

/// Answer to a permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

/// Why an agent could not finish its task.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AgentError {
    #[error("agent program not found")]
    ProgramNotFound,
    /// It keeps the kind of the error, because the message comes in the language of the system.
    #[error("could not start the agent process: {0}")]
    Spawn(io::ErrorKind),
    #[error("the folder of the task does not exist")]
    FolderNotFound,
    /// The program of the agent may run commands because of this file of the project, without asking,
    /// even in a read-only task.
    #[error("the project has a file that may run commands without a request: {}", path.display())]
    UnsafeProjectFile { path: PathBuf },
    /// This folder of the project may have a file as the one of
    /// [`UnsafeProjectFile`](Self::UnsafeProjectFile), and nobody can tell.
    #[error("a folder of the project cannot be read: {}", path.display())]
    ProjectFolderNotReadable { path: PathBuf },
    /// The user, or who manages the computer, has rules that may make the agent run a command without a request,
    /// even in a read-only task.
    #[error("the rules of the user may run commands without a request: {}", path.display())]
    UnsafeUserRules { path: PathBuf },
    /// The agent has no protection for the commands that it runs until the user sets it up.
    #[error("the sandbox of the agent is not set up")]
    SandboxNotReady,
    /// The agent did not confirm that this option of its command line took effect, so it could do what this
    /// program does not see.
    #[error("the agent did not confirm the option {0}")]
    OptionNotOff(&'static str),
    /// The agent called another one, whose work and requests nobody would see here.
    #[error("the agent started a subagent")]
    SubagentStarted,
    /// `found` is `None` when the agent did not tell its version.
    #[error("the agent must have version {minimum} or newer, and it has {found:?}")]
    UnsupportedVersion {
        found: Option<String>,
        minimum: &'static str,
    },
    /// Its process ended or closed its output before the answer, and it did not tell why.
    #[error("the agent process exited before finishing")]
    ExitedEarly,
    /// The same as [`ExitedEarly`](Self::ExitedEarly), with the end of its error output.
    #[error("the agent process exited before finishing: {0}")]
    ExitedWithError(String),
    #[error("the run was cancelled")]
    Cancelled,
    #[error("the agent sent a line that is too long")]
    LineTooLong,
    #[error("unexpected message from the agent: {0}")]
    Protocol(String),
    /// An error in the words of the agent, when no other variant tells it.
    #[error("the agent reported an error: {0}")]
    Agent(String),
    #[error("the user has to sign in to the agent")]
    LoginRequired,
    /// The account has no usage left. The words of the agent may tell when it renews.
    #[error("the usage limit of the account was reached: {0}")]
    LimitReached(String),
    #[error("the chosen model is not available")]
    ModelNotAvailable,
    /// The protocol of the agent has no way to tell such a folder.
    #[error("the path of the folder of the task is not Unicode")]
    FolderNotUnicode,
    /// The agent took too long to get ready for the prompt.
    #[error("the agent did not get ready in time")]
    NotReadyInTime,
    #[error("the answer of the agent is too long")]
    AnswerTooLong,
    /// A request was denied, and then the agent ended its turn without a word.
    #[error("the agent stopped without an answer after a denied request")]
    StoppedAfterDenial,
    /// The automatic mode refused this tool because its safety check did not work, so the agent may not
    /// have done all of its work.
    #[error("the safety check of the agent did not work, so it refused the tool {0}")]
    ToolNotChecked(String),
    /// A bug of the adapter.
    #[error("the agent thread panicked")]
    Panicked,
    /// The turn ended before the agent finished, for the reason that it gives, such as `refusal` or
    /// `max_tokens`. What it wrote is not an answer.
    #[error("the turn ended early: {0}")]
    EndedEarly(String),
    /// The agent replaced the start of the conversation, where the text of a review is, by a summary.
    #[error("the agent lost a part of the text that it had to read")]
    ContextLost,
}

/// Tells one [`PermissionRequest`] from every other one of this program, whatever agent or run it came
/// from, so that an answer or an end never reaches another request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PermissionId(u64);

impl PermissionId {
    fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        // Only the number matters, and not its order among other changes in memory.
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// A tool call waiting for the user. Dropping `reply` without answering must be treated as
/// [`Decision::Deny`] by the adapter.
#[derive(Debug)]
pub struct PermissionRequest {
    pub id: PermissionId,
    pub tool: String,
    pub details: String,
    /// Allowing it may also let it run outside of the sandbox of the agent, and `details` does not tell that.
    pub may_run_unprotected: bool,
    pub reply: SyncSender<Decision>,
}

impl PermissionRequest {
    /// A request with an id of its own.
    #[must_use]
    pub fn new(tool: String, details: String, reply: SyncSender<Decision>) -> Self {
        Self {
            id: PermissionId::next(),
            tool,
            details,
            may_run_unprotected: false,
            reply,
        }
    }

    /// Changes whether the user is told that it may run outside of the sandbox, which is false at first.
    #[must_use]
    pub fn with_unprotected_run(self, may_run_unprotected: bool) -> Self {
        Self {
            may_run_unprotected,
            ..self
        }
    }
}

/// What an agent is doing, in the same shape for every protocol.
#[derive(Debug)]
pub enum AgentEvent {
    Started {
        model: Option<String>,
    },
    /// The automatic mode was not available, so the agent is asking before acting.
    ManualModeFallback,
    Text(String),
    ToolUse {
        name: String,
        summary: String,
    },
    /// A tool call was refused without a decision of the user.
    Blocked {
        tool: String,
        reason: BlockReason,
    },
    Permission(PermissionRequest),
    /// Nobody waits for the answer to this request anymore, and nothing was allowed, even if the user
    /// just did: the agent gave up on it, its time ended, or the approval could not be delivered.
    ///
    /// It never comes for a request whose decision reached the agent, nor for the ones that are open when
    /// the run ends or is stopped, because the end of the run tells it. If the process of the agent ends
    /// by itself, it may still come before `Failed`.
    PermissionEnded(PermissionId),
    Quota(Vec<QuotaWindow>),
    Finished,
    Failed(AgentError),
    /// Something that the user should know, and that does not end the run.
    Notice(Notice),
}

/// Why a tool call was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockReason {
    ReadOnlyTask,
    /// The request does not tell what the tool would do, so nobody could decide about it.
    NotDescribed,
    /// The agent only offers to allow this request and also the next ones.
    CannotBeAllowedOnce,
    /// The user did not answer in time, or the request was not valid.
    NotDecided,
    /// It would read something out of the folder of the task.
    OutsideOfTheProject,
    /// The agent's own safety check, or a rule of the user, in the words of the agent.
    Agent(String),
}

/// The subject of an [`AgentEvent::Notice`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The conversation got too long, so the agent replaced its start by a summary.
    ContextSummarized,
    /// The service of the agent did not answer, for a reason such as `overloaded`, and the agent will
    /// ask again. Meanwhile it says nothing else.
    Retrying {
        attempt: u64,
        most_attempts: u64,
        reason: String,
    },
    /// The model refused, and another one goes on in its place.
    ModelReplaced {
        original: String,
        replacement: String,
    },
    /// The account has no usage left. The agent may still go on with paid credits.
    LimitReached,
    /// A tool that was announced did not work. A refusal by a rule may come only like this.
    ToolFailed { tool: String, reason: String },
    /// A warning in the words of the agent.
    Warning(String),
}

/// The two usage limits of an agent account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    FiveHour,
    Weekly,
}

/// A percentage of a usage limit as a whole number between 0 and 100.
pub(super) fn whole_percent(percent: f64) -> u8 {
    let percent = percent.round().clamp(0.0, 100.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is between 0 and 100"
    )]
    let percent = percent as u8;
    percent
}

/// When a usage limit renews, in the format of the source that told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetTime {
    /// A date and time, such as `2026-12-28T14:25:38Z`.
    Iso8601(String),
    /// Seconds since 1970.
    UnixSeconds(u64),
}

/// How much of one usage limit was consumed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaWindow {
    pub kind: WindowKind,
    pub used_percent: u8,
    /// When the limit renews, or `None` when the agent does not say.
    pub resets_at: Option<ResetTime>,
}
