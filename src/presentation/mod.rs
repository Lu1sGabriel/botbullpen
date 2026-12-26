//! What every screen shares: the pt-BR text of each thing that the core tells, and text from outside made
//! safe to look at. It depends on the rest of the core, and nothing in the core depends on it.

mod pt_br;
mod visible_text;

pub use pt_br::{
    Message, agent_error, agent_name, block_reason, git_change, not_shown, notice, review_failure,
    role_name, run_failure, settings_error, snapshot_error,
};
pub use visible_text::{CUT_MARK, readable_details, readable_text, strict_text};
