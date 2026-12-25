//! One adapter per agent protocol, all of them speaking the same types.

mod adapter;
mod cancel;
mod claude;
mod gemini;
mod locate;
mod process;
mod types;

pub use adapter::{Agent, AgentTask};
pub(crate) use adapter::{Delivery, deliver};
pub use cancel::CancelToken;
pub use claude::{
    ClaudeAgent, ClaudeSignal, claude_arguments, parse_claude_message, parse_claude_usage,
};
pub use gemini::{GeminiAgent, gemini_mode_id, parse_gemini_usage, permission_result};
pub use locate::locate_program;
pub use process::{JsonLinesProcess, child_environment};
pub use types::{
    AgentAccess, AgentError, AgentEvent, AgentKind, AgentMode, Decision, PermissionRequest,
    QuotaWindow, ResetTime, WindowKind,
};
