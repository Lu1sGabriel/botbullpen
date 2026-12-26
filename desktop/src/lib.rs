//! The window of `BotBullpen`. For now, what it needs before any screen exists: the settings that the user
//! keeps between two uses of the program, the log of its failures, what a click decides about a permission
//! request, the state that a screen draws, and the threads that run the agents for it.

pub mod agent_factory;
pub mod clean_text;
pub mod failure_log;
pub mod messages;
pub mod office_state;
pub mod permission_queue;
pub mod run_bridge;
#[cfg(test)]
mod test_folder;
pub mod texts;
pub mod user_settings;
