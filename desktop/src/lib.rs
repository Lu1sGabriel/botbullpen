//! The window of `BotBullpen`. For now, what it needs before any screen exists: the settings that the user
//! keeps between two uses of the program, the log of its failures and what a click decides about a
//! permission request.

pub mod failure_log;
pub mod permission_queue;
#[cfg(test)]
mod test_folder;
pub mod user_settings;
