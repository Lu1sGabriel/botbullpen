//! Types shared by every agent adapter. Nothing here depends on a specific protocol.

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
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("agent program not found")]
    ProgramNotFound,
    #[error("could not start the agent process")]
    Spawn(#[source] std::io::Error),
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
    Failed(String),
}

/// The two usage limits of an agent account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    FiveHour,
    Weekly,
}

/// How much of one usage limit was consumed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaWindow {
    pub kind: WindowKind,
    pub used_percent: u8,
    /// Renewal date as the agent reports it, or `None` when it does not say.
    pub resets_at: Option<String>,
}
