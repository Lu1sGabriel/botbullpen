//! The two parts of choosing a project that cannot be in the thread of the window: the dialog of the system, which waits
//! for the user, and the check of the folder, which reads the disk.
//!
//! The library that opens the dialog only allows it outside of the main thread on Windows and on Linux. On macOS it would
//! not open, and nobody tried it there.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::prelude::*;
use bevy::winit::WINIT_WINDOWS;
use botbullpen::orchestration::SnapshotError;
use rfd::FileDialog;

use super::Office;
use super::program_checks::{CheckFolder, folder_not_checked};
use super::window_rules::{Dialog, OpenDialog, Wake};
use crate::office_state::{OfficeState, ProjectChoice};
use crate::run_bridge::Background;
use crate::texts;

type PickFolder = dyn Fn(FileDialog) -> Option<PathBuf> + Send + Sync;

/// The jobs can only be used in one thread, which is the one of the window.
pub(super) struct ProjectPicker {
    /// Dropping it does not close the dialog: only the user does that.
    dialog: Option<Background<Option<PathBuf>>>,
    check: Option<Background<Result<(), SnapshotError>>>,
    pick: Arc<PickFolder>,
    check_folder: Arc<CheckFolder>,
    wake: Wake,
}

impl ProjectPicker {
    pub(super) fn new(check_folder: Arc<CheckFolder>, wake: Wake) -> Self {
        Self {
            dialog: None,
            check: None,
            pick: Arc::new(FileDialog::pick_folder),
            check_folder,
            wake,
        }
    }

    /// A test never opens a dialog on the screen of who runs it.
    #[cfg(test)]
    pub(super) fn picks_with(
        &mut self,
        pick: impl Fn(FileDialog) -> Option<PathBuf> + Send + Sync + 'static,
    ) {
        self.pick = Arc::new(pick);
    }

    /// A second click does nothing, because the state knows that the dialog is open.
    pub(super) fn open_dialog(&mut self, window: Entity, office: &mut OfficeState) {
        if !office.begin_folder_dialog() {
            return;
        }
        // The user gave up the folder that was being checked.
        self.check = None;
        let dialog = dialog_over(window, office.project());
        let (pick, wake) = (Arc::clone(&self.pick), Arc::clone(&self.wake));
        match Background::start(move || pick(dialog), move || wake()) {
            Ok(job) => self.dialog = Some(job),
            Err(_) => office.folder_dialog_did_not_open(),
        }
    }

    pub(super) fn choose(&mut self, folder: PathBuf, office: &mut OfficeState) {
        if office.begin_choice(folder.clone()) {
            self.begin_check(folder, office);
        }
    }

    pub(super) fn give_up(&mut self, office: &mut OfficeState) {
        office.give_up_choice();
        if *office.project_choice() == ProjectChoice::Nothing {
            self.check = None;
        }
    }

    fn begin_check(&mut self, folder: PathBuf, office: &mut OfficeState) {
        let (check, wake) = (Arc::clone(&self.check_folder), Arc::clone(&self.wake));
        let job =
            Background::start_cancellable(move |cancel| check(&folder, cancel), move || wake());
        self.check = job.ok();
        if self.check.is_none() {
            office.choice_checked(Err(folder_not_checked()));
        }
    }

    fn hear(&mut self, office: &mut OfficeState) {
        if let Some(picked) = self.dialog.as_ref().and_then(Background::take) {
            self.dialog = None;
            match picked {
                Ok(Some(folder)) => {
                    if office.folder_was_picked(folder.clone()) {
                        self.begin_check(folder, office);
                    }
                }
                Ok(None) => office.folder_dialog_was_cancelled(),
                Err(_) => office.folder_dialog_did_not_open(),
            }
        }
        if let Some(checked) = self.check.as_ref().and_then(Background::take) {
            self.check = None;
            office.choice_checked(checked.unwrap_or_else(|_| Err(folder_not_checked())));
        }
    }
}

/// The dialog stays over the window and keeps its clicks away, so it is never left behind it. It has to be made here, in
/// the thread of the window, and is only opened in the other one.
fn dialog_over(window: Entity, project: Option<&Path>) -> FileDialog {
    let mut dialog = FileDialog::new().set_title(texts::CHOOSE_FOLDER_TITLE);
    if let Some(folder) = project.and_then(Path::parent) {
        // With the separators of the system: the dialog of Windows ignores a path that has `/`.
        let folder: PathBuf = folder.components().collect();
        dialog = dialog.set_directory(folder);
    }
    WINIT_WINDOWS.with_borrow(|windows| match windows.get_window(window) {
        Some(window) => dialog.set_parent(&**window),
        // Only in the tests.
        None => dialog,
    })
}

/// Before anything is drawn.
pub(super) fn hear_from_the_picker(
    mut picker: NonSendMut<ProjectPicker>,
    mut office: ResMut<Office>,
    mut dialog: ResMut<OpenDialog>,
) {
    picker.hear(&mut office.0);
    let is_asking = matches!(
        office.0.project_choice(),
        ProjectChoice::NeedsConfirmation(_)
    );
    if is_asking && dialog.0.is_none() {
        dialog.0 = Some(Dialog::LeaveRejectedWork);
    }
}
