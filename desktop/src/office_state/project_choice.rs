//! How another project is chosen: the user picks a folder, another thread checks it, and only then it takes the place of
//! the one before.
//!
//! A choice and a run never happen together: each one refuses the other.

use std::path::{Path, PathBuf};

use botbullpen::orchestration::SnapshotError;

use super::checks::is_certain;
use super::{NoticeAction, OfficeState};
use crate::clean_text::{CleanMessage, CleanText};
use crate::texts;

/// How far the choice is. What it changes is only the project: until then the one of before is still chosen.
#[derive(Debug, PartialEq, Eq)]
pub enum ProjectChoice {
    Nothing,
    /// The dialog of the system is open.
    InTheDialog,
    /// The folder is being checked.
    Checking(PathBuf),
    /// The folder serves, and the rejected work of the project before would not be corrected anymore.
    NeedsConfirmation(PathBuf),
}

/// The functions that return `bool` tell whether the step began. The caller then opens the dialog, or checks the folder.
impl OfficeState {
    #[must_use]
    pub fn project_choice(&self) -> &ProjectChoice {
        &self.choice
    }

    #[must_use]
    pub fn can_choose_project(&self) -> bool {
        !self.is_running() && !self.is_closing()
    }

    /// A folder that is being checked is given up, because the user wants to pick another one.
    pub fn begin_folder_dialog(&mut self) -> bool {
        self.begin(ProjectChoice::InTheDialog)
    }

    pub fn folder_dialog_was_cancelled(&mut self) {
        if self.choice == ProjectChoice::InTheDialog {
            self.choice = ProjectChoice::Nothing;
        }
    }

    /// The answer of the dialog.
    pub fn folder_was_picked(&mut self, folder: PathBuf) -> bool {
        self.folder_dialog_was_cancelled();
        self.begin_choice(folder)
    }

    /// It could not even be opened, so the user is told.
    pub fn folder_dialog_did_not_open(&mut self) {
        self.folder_dialog_was_cancelled();
        self.notices.add_once(
            CleanMessage::program(texts::FOLDER_DIALOG_DID_NOT_OPEN),
            None,
        );
    }

    /// Of a folder that is known. The one of before is given up when it is still being checked.
    pub fn begin_choice(&mut self, folder: PathBuf) -> bool {
        self.begin(ProjectChoice::Checking(folder))
    }

    fn begin(&mut self, choice: ProjectChoice) -> bool {
        let can_begin = self.can_choose_project()
            && matches!(
                self.choice,
                ProjectChoice::Nothing | ProjectChoice::Checking(_)
            );
        if can_begin {
            self.choice = choice;
        }
        can_begin
    }

    /// The folder is refused only when it surely does not serve. The rest is told by the checks, as in the project that
    /// was already chosen.
    pub fn choice_checked(&mut self, result: Result<(), SnapshotError>) {
        let ProjectChoice::Checking(folder) = &mut self.choice else {
            return;
        };
        let folder = std::mem::take(folder);
        self.choice = ProjectChoice::Nothing;
        match result {
            Err(error) if error != SnapshotError::GitNotFound && is_certain(&error) => {
                self.tell_about_refused_folder(&folder, &error);
            }
            _ if self.rejected.is_some() && self.project() != Some(&folder) => {
                self.choice = ProjectChoice::NeedsConfirmation(folder);
            }
            _ => self.choose_project(folder),
        }
    }

    /// The user knows that the rejected work of the project before cannot be corrected from here anymore.
    pub fn confirm_choice(&mut self) {
        if let ProjectChoice::NeedsConfirmation(folder) = &mut self.choice {
            let folder = std::mem::take(folder);
            self.choice = ProjectChoice::Nothing;
            self.choose_project(folder);
        }
    }

    /// The project of before stays. The dialog of the system can only be closed by itself.
    pub fn give_up_choice(&mut self) {
        if self.choice != ProjectChoice::InTheDialog {
            self.choice = ProjectChoice::Nothing;
        }
    }

    /// Only because the user asked: the folder may be on a disk that is not connected now. It is not chosen anymore either,
    /// unless something of it would be lost.
    pub fn forget_recent_project(&mut self, project: &Path) {
        self.settings.forget_recent_project(project);
        let is_in_use = self.is_running() || self.rejected.is_some();
        if self.project() == Some(project) && !is_in_use {
            self.project = None;
            self.checks.forget_all();
        }
    }

    /// Told once, also when the folder is checked again.
    pub(super) fn tell_about_refused_folder(&mut self, folder: &Path, error: &SnapshotError) {
        let reason = CleanMessage::of_snapshot_error(error).after(texts::PROJECT_DID_NOT_OPEN);
        let message = CleanMessage::quoting(reason.text(), CleanText::of_path(folder));
        let is_recent = self
            .settings
            .recent_projects
            .iter()
            .any(|recent| recent == folder);
        let action = is_recent.then(|| NoticeAction::ForgetProject(folder.to_owned()));
        self.notices.add_once(message, action);
    }
}
