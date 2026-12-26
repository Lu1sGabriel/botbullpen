//! Core of `BotBullpen`: the agent adapters, the orchestration sequence and the program checks, without
//! any screen code.

pub mod agents;
pub mod orchestration;
mod process_tree;
pub mod program_check;
mod secret_files;
