//! The window of `BotBullpen`. The rules are in modules without Bevy or egui: the settings that the user keeps
//! between two uses of the program, the log of its failures, what a click decides about a permission request,
//! the state of the office, how it comes to life, and the threads that run the agents for it. Only [`screen`] draws.

pub mod agent_factory;
pub mod clean_text;
pub mod failure_log;
pub mod messages;
pub mod office_life;
pub mod office_state;
pub mod office_style;
pub mod open_folder;
pub mod permission_queue;
pub mod pixel_art;
pub mod project_technologies;
pub mod run_bridge;
pub mod screen;
pub mod settings_keeper;

#[cfg(test)]
mod test_folder;
pub mod texts;
pub mod user_settings;
