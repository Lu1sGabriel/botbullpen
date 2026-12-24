//! Runs tasks with the user's own Antigravity CLI (Gemini).

mod protocol;
mod session;

pub use protocol::{gemini_mode_id, permission_result};
pub use session::GeminiAgent;
