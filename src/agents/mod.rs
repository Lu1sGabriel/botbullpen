//! One adapter per agent protocol, all of them speaking the same types.

mod cancel;
mod locate;
mod process;
mod types;

pub use cancel::CancelToken;
pub use locate::locate_program;
pub use process::{JsonLinesProcess, child_environment};
pub use types::{
    AgentAccess, AgentError, AgentEvent, AgentKind, AgentMode, Decision, PermissionRequest,
    QuotaWindow, WindowKind,
};
