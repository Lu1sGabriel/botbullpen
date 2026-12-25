//! The fixed sequence orchestrate, implement, review, and the settings of one run.

mod git_command;
mod git_state;
mod hidden_items;
mod prompts;
mod repository;
mod run_record;
mod sequence;
mod settings;
mod snapshot_changes;
mod temporary_index;
mod verdict;
mod workspace_snapshot;

pub use crate::secret_files::{SECRET_FILE_PATTERNS, git_exclude_pathspecs};
pub use git_state::GitChange;
pub use hidden_items::{NotShown, NotShownReason};
pub use run_record::RecordError;
pub use sequence::{
    AgentFailure, LARGEST_DIFF_BYTES, LARGEST_PROMPT_BYTES, ReviewFailure, Role, RunEvent,
    RunFailure, RunOutcome, Unreviewed, run_sequence,
};
pub use settings::{RoleAssignment, RunSettings, SettingsError};
pub use snapshot_changes::{Changes, changes_between, unreviewed_staged_files};
pub use verdict::{Verdict, combine_verdicts, parse_verdict};
pub use workspace_snapshot::{Snapshot, SnapshotError, take_snapshot, take_snapshot_since};
