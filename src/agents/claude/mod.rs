//! Runs tasks with the user's own Claude Code CLI.

mod hook_server;
mod limits;
mod protocol;
mod session;

pub use limits::parse_claude_usage;
pub(crate) use limits::read_claude_usage;
pub use protocol::{ClaudeSignal, claude_arguments, parse_claude_message};
pub(crate) use protocol::{
    MINIMUM_VERSION as CLAUDE_MINIMUM_VERSION,
    is_older_than_minimum as is_claude_older_than_minimum,
};
pub use session::ClaudeAgent;
