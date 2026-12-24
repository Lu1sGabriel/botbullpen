//! Runs tasks with the user's own Claude Code CLI.

mod hook_server;
mod protocol;
mod session;

pub use protocol::{ClaudeSignal, claude_arguments, parse_claude_message};
pub use session::ClaudeAgent;
