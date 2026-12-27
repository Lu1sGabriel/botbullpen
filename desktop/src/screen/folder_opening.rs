//! Shows a folder in the file manager of the system: "Abrir a pasta do registro", the one of the log of failures and the
//! one of the licenses. The order goes to another thread, because the disk and the system may take their time, and only a
//! failure comes back to the user. When it works, the window of the folder already tells it.
//!
//! The agents can write in the project, so the folder of a record may have been replaced by a link to another one. It is
//! checked right before it opens.

use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::prelude::*;
use botbullpen::orchestration::check_record_folder;

use super::Office;
use super::window_rules::Wake;
use crate::open_folder::open_folder;
use crate::run_bridge::Background;

type OpenFolder = Arc<dyn Fn(&Path) -> io::Result<()> + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShownFolder {
    /// Of the last run.
    Record,
    /// Of the log of failures, with the settings.
    Data,
    /// Of a program that does not work.
    Program,
    /// Of the notices of the licenses.
    Licenses,
}

/// Next to the program, where the installer puts it (`installer/botbullpen.iss`).
const LICENSES_FOLDER: &str = "licencas";

/// The job can only be used in one thread, which is the one of the window.
pub(super) struct FolderOpening {
    current: Option<(ShownFolder, Background<io::Result<()>>)>,
    /// Did not even begin.
    failed: Option<ShownFolder>,
    /// `None` when the system did not tell where it is.
    data_folder: Option<PathBuf>,
    open: OpenFolder,
    wake: Wake,
}

impl FolderOpening {
    pub(super) fn new(data_folder: Option<PathBuf>, wake: Wake) -> Self {
        Self {
            current: None,
            failed: None,
            data_folder,
            open: Arc::new(open_folder),
            wake,
        }
    }

    /// A test never opens a window on the screen of who runs it.
    #[cfg(test)]
    pub(super) fn opens_with(
        &mut self,
        open: impl Fn(&Path) -> io::Result<()> + Send + Sync + 'static,
    ) {
        self.open = Arc::new(open);
    }

    #[cfg(test)]
    pub(super) fn is_busy(&self) -> bool {
        self.current.is_some()
    }

    /// The folder is the one that the state got from the run.
    pub(super) fn open_record(&mut self, folder: Option<&Path>) {
        let Some(folder) = folder.map(Path::to_owned) else {
            return;
        };
        let open = Arc::clone(&self.open);
        self.start(ShownFolder::Record, move || {
            check_record_folder(&folder).map_err(io::Error::other)?;
            open(&folder)
        });
    }

    /// Only the program and the user write there.
    pub(super) fn open_data_folder(&mut self) {
        let Some(folder) = self.data_folder.clone() else {
            self.failed = Some(ShownFolder::Data);
            return;
        };
        let open = Arc::clone(&self.open);
        self.start(ShownFolder::Data, move || open(&folder));
    }

    /// The folder is one where the introduction found a program. Its path is already on the screen.
    pub(super) fn open_program_folder(&mut self, folder: Option<&Path>) {
        let Some(folder) = folder.map(Path::to_owned) else {
            return;
        };
        let open = Arc::clone(&self.open);
        self.start(ShownFolder::Program, move || open(&folder));
    }

    pub(super) fn open_licenses_folder(&mut self) {
        let Some(folder) = licenses_folder() else {
            self.failed = Some(ShownFolder::Licenses);
            return;
        };
        let open = Arc::clone(&self.open);
        self.start(ShownFolder::Licenses, move || open(&folder));
    }

    /// A second click before the file manager started does nothing. After it started, the button works again, whatever the
    /// file manager does.
    fn start(
        &mut self,
        folder: ShownFolder,
        open: impl FnOnce() -> io::Result<()> + Send + 'static,
    ) {
        if self.current.is_some() {
            return;
        }
        let wake = Arc::clone(&self.wake);
        match Background::start(open, move || wake()) {
            Ok(job) => self.current = Some((folder, job)),
            Err(_) => self.failed = Some(folder),
        }
    }

    fn take_failure(&mut self) -> Option<ShownFolder> {
        let ended = self
            .current
            .as_ref()
            .and_then(|(folder, job)| Some((*folder, job.take()?)));
        if let Some((folder, result)) = ended {
            self.current = None;
            if !matches!(result, Ok(Ok(()))) {
                return Some(folder);
            }
        }
        self.failed.take()
    }
}

/// `None` when the system does not tell where the program is.
fn licenses_folder() -> Option<PathBuf> {
    Some(env::current_exe().ok()?.parent()?.join(LICENSES_FOLDER))
}

pub(super) fn tell_when_the_folder_did_not_open(
    mut opening: NonSendMut<FolderOpening>,
    mut office: ResMut<Office>,
) {
    match opening.take_failure() {
        Some(ShownFolder::Record) => office.0.record_folder_did_not_open(),
        Some(ShownFolder::Data) => {
            office
                .0
                .data_folder_did_not_open(opening.data_folder.as_deref());
        }
        Some(ShownFolder::Program) => office.0.program_folder_did_not_open(),
        Some(ShownFolder::Licenses) => {
            let folder = licenses_folder();
            office.0.licenses_folder_did_not_open(folder.as_deref());
        }
        None => {}
    }
}
