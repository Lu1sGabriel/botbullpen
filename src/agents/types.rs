//! Types shared by every agent adapter. Nothing here depends on a specific protocol.

use std::io;
use std::sync::mpsc::SyncSender;

use serde::{Deserialize, Serialize};

/// Which AI coding agent plays a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentKind {
    Claude,
    Gemini,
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
    /// `found` is `None` when the agent did not tell its version.
    #[error("the agent must have version {minimum} or newer, and it has {found:?}")]
    UnsupportedVersion {
        found: Option<String>,
        minimum: &'static str,
    },
    #[error("the agent process exited before finishing")]
    ExitedEarly,
    #[error("the run was cancelled")]
    Cancelled,
    #[error("the agent sent a line that is too long")]
    LineTooLong,
    #[error("unexpected message from the agent: {0}")]
    Protocol(String),
    #[error("the agent reported an error: {0}")]
    Agent(String),
    /// A bug of the adapter.
    #[error("the agent thread panicked")]
    Panicked,
}

/// A tool call waiting for the user. Dropping `reply` without answering must be treated as
/// [`Decision::Deny`] by the adapter.
#[derive(Debug)]
pub struct PermissionRequest {
    pub tool: String,
    pub details: String,
    pub reply: SyncSender<Decision>,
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
    /// The agent's own safety check refused a tool call.
    Blocked {
        tool: String,
        reason: String,
    },
    Permission(PermissionRequest),
    Quota(Vec<QuotaWindow>),
    Finished,
    Failed(AgentError),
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
