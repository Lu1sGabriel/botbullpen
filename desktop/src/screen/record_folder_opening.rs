//! "Abrir a pasta do registro": the order goes to another thread, because the disk and the system may take their time, and
//! only a failure comes back to the user. When it works, the window of the folder already tells it.
//!
//! The agents can write in the project, so the folder may have been replaced by a link to another one. It is checked right
//! before it opens.

use std::io;
use std::path::Path;
use std::sync::Arc;

use bevy::prelude::*;
use botbullpen::orchestration::check_record_folder;

use super::Office;
use super::window_rules::Wake;
use crate::open_folder::open_folder;
use crate::run_bridge::Background;

type OpenFolder = Arc<dyn Fn(&Path) -> io::Result<()> + Send + Sync>;

/// The job can only be used in one thread, which is the one of the window.
pub(super) struct RecordFolderOpening {
    current: Option<Background<io::Result<()>>>,
    /// Did not even begin.
    has_failed: bool,
    open: OpenFolder,
    wake: Wake,
}

impl RecordFolderOpening {
    pub(super) fn new(wake: Wake) -> Self {
        Self {
            current: None,
            has_failed: false,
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

    /// The folder is the one that the state got from the run. A second click before the file manager started does nothing.
    /// After it started, the button works again, whatever the file manager does.
    pub(super) fn start(&mut self, folder: Option<&Path>) {
        let Some(folder) = folder.filter(|_| self.current.is_none()) else {
            return;
        };
        let (folder, open) = (folder.to_owned(), Arc::clone(&self.open));
        let wake = Arc::clone(&self.wake);
        let open_the_record = move || {
            check_record_folder(&folder).map_err(io::Error::other)?;
            open(&folder)
        };
        match Background::start(open_the_record, move || wake()) {
            Ok(job) => self.current = Some(job),
            Err(_) => self.has_failed = true,
        }
    }

    fn take_failure(&mut self) -> bool {
        let result = self.current.as_ref().and_then(Background::take);
        if result.is_some() {
            self.current = None;
        }
        let worked = matches!(result, None | Some(Ok(Ok(()))));
        std::mem::take(&mut self.has_failed) || !worked
    }
}

pub(super) fn tell_when_the_folder_did_not_open(
    mut opening: NonSendMut<RecordFolderOpening>,
    mut office: ResMut<Office>,
) {
    if opening.take_failure() {
        office.0.record_folder_did_not_open();
    }
}
