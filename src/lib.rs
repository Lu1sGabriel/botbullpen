//! Core of `BotBullpen`: the agent adapters, the orchestration sequence, the program checks, their installation and the texts
//! that every screen shares, without any screen code.

pub mod agent_installation;
pub mod agents;
pub mod orchestration;
pub mod presentation;
mod process_tree;
pub mod program_check;
mod secret_files;
