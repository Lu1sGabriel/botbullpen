//! The window of `BotBullpen`. For now, what it needs before any screen exists: the settings that the user
//! keeps between two uses of the program, the log of its failures, what a click decides about a permission
//! request, and the state that a screen draws.

pub mod clean_text;
pub mod failure_log;
pub mod messages;
pub mod office_state;
pub mod permission_queue;
#[cfg(test)]
mod test_folder;
pub mod texts;
pub mod user_settings;
