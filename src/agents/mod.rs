//! One adapter per agent protocol, all of them speaking the same types.

mod types;

pub use types::{
    AgentAccess, AgentError, AgentEvent, AgentKind, AgentMode, Decision, PermissionRequest,
    QuotaWindow, WindowKind,
};
