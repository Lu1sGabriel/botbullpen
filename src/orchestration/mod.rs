//! The fixed sequence orchestrate, implement, review, and the settings of one run.

mod secret_files;
mod settings;
mod verdict;

pub use secret_files::{SECRET_FILE_PATTERNS, git_exclude_pathspecs};
pub use settings::{RoleAssignment, RunSettings, SettingsError};
pub use verdict::{Verdict, combine_verdicts, parse_verdict};
