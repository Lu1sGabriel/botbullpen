//! One adapter per agent protocol, all of them speaking the same types.

mod adapter;
mod cancel;
mod claude;
mod gemini;
mod json_text;
mod locate;
mod process;
mod program_output;
mod repository;
mod types;

pub use adapter::{Agent, AgentTask};
pub(crate) use adapter::{Delivery, deliver};
pub use cancel::CancelToken;
pub(crate) use claude::{CLAUDE_MINIMUM_VERSION, is_claude_older_than_minimum, read_claude_usage};
pub use claude::{
    ClaudeAgent, ClaudeSignal, claude_arguments, parse_claude_message, parse_claude_usage,
};
pub(crate) use gemini::read_gemini_usage;
pub use gemini::{GeminiAgent, gemini_mode_id, parse_gemini_usage, permission_result};
pub(crate) use locate::locate_outside_project;
pub use locate::locate_program;
pub use process::JsonLinesProcess;
pub(crate) use program_output::read_program_output;
pub use types::{
    AgentAccess, AgentError, AgentEvent, AgentKind, AgentMode, BlockReason, Decision, Notice,
    PermissionId, PermissionRequest, QuotaWindow, ResetTime, WindowKind,
};
