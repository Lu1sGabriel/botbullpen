//! The fixed sequence orchestrate, implement, review, and the settings of one run.

mod git_command;
mod git_state;
mod hidden_items;
mod private_repository;
mod project_walk;
mod prompts;
mod repository;
mod run_record;
mod sequence;
mod settings;
mod snapshot_changes;
mod snapshot_files;
mod staged_content;
mod temporary_folder;
mod verdict;
mod workspace_snapshot;

pub use crate::secret_files::SECRET_FILE_PATTERNS;
pub use git_state::GitChange;
pub use hidden_items::{NotShown, NotShownReason};
pub use run_record::{RecordError, check_record_folder};
pub use sequence::{
    AgentFailure, Baseline, Evidence, LARGEST_DIFF_BYTES, LARGEST_PROMPT_BYTES, Review,
    ReviewFailure, Role, RunEvent, RunFailure, RunOutcome, RunReport, Unreviewed, WorkOrder,
    run_sequence,
};
pub use settings::{RoleAssignment, RunSettings, SettingsError};
pub use snapshot_changes::{Changes, changes_between};
pub use staged_content::unreviewed_staged_files;
pub use verdict::{Verdict, combine_verdicts, parse_verdict};
pub use workspace_snapshot::{
    Snapshot, SnapshotError, check_project_folder, take_snapshot, take_snapshot_since,
};
