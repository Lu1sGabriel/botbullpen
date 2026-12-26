//! Runs tasks with the user's own Antigravity CLI (Gemini).

mod limits;
mod project_files;
mod protocol;
mod session;

pub use limits::parse_gemini_usage;
pub(crate) use limits::read_gemini_usage;
pub use protocol::{gemini_mode_id, permission_result};
pub use session::GeminiAgent;
