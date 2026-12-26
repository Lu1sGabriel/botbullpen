//! The window of `BotBullpen`. For now, what it needs before any screen exists: the settings that the user
//! keeps between two uses of the program and the log of its failures.

pub mod failure_log;
#[cfg(test)]
mod test_folder;
pub mod user_settings;
