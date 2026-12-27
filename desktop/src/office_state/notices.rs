//! What the user has to see even with every panel closed.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use super::OfficeState;
use crate::clean_text::{CleanMessage, CleanText};
use crate::texts;

/// Nobody reads more than this one by one. What does not fit is still in the messages of its role.
pub(super) const MOST_NOTICES: usize = 10;

/// What a notice offers to do about what it tells, besides being dismissed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeAction {
    /// The settings could not be written.
    SaveAgain,
    /// The settings could not be read, and until then nothing is saved.
    ReadSettingsAgain,
    /// Takes a project out of the recent ones.
    ForgetProject(PathBuf),
}

#[derive(PartialEq, Eq)]
struct Notice {
    message: CleanMessage,
    action: Option<NoticeAction>,
    /// It is still true after another run starts.
    is_about_the_settings: bool,
}

/// The ones about the settings first, and then the others, each kind with the oldest first. Only one about the settings may
/// take the place of what is on the screen, and what was there comes back after it.
#[derive(Default)]
pub(super) struct Notices {
    waiting: VecDeque<Notice>,
}

impl Notices {
    pub(super) fn add(&mut self, message: CleanMessage) {
        self.add_with(message, None);
    }

    pub(super) fn add_once(&mut self, message: CleanMessage, action: Option<NoticeAction>) {
        if self
            .waiting
            .iter()
            .all(|waiting| waiting.message != message)
        {
            self.add_with(message, action);
        }
    }

    fn add_with(&mut self, message: CleanMessage, action: Option<NoticeAction>) {
        if self.waiting.len() < MOST_NOTICES {
            self.waiting.push_back(Notice {
                message,
                action,
                is_about_the_settings: false,
            });
        }
    }

    /// Whatever else waits, this one is never left out nor behind: what the agents may do can be other than what the user
    /// chose, or nothing is being saved.
    pub(super) fn tell_about_settings(
        &mut self,
        message: CleanMessage,
        action: Option<NoticeAction>,
    ) {
        let after_the_older_ones = self
            .waiting
            .partition_point(|notice| notice.is_about_the_settings);
        let notice = Notice {
            message,
            action,
            is_about_the_settings: true,
        };
        self.waiting.insert(after_the_older_ones, notice);
    }

    pub(super) fn forget_action(&mut self, action: &NoticeAction) {
        self.waiting
            .retain(|notice| notice.action.as_ref() != Some(action));
    }

    pub(super) fn forget_the_ones_of_the_last_run(&mut self) {
        self.waiting.retain(|notice| notice.is_about_the_settings);
    }
}

impl OfficeState {
    /// The first notice that the user did not dismiss. It stays until
    /// [`dismiss_notice`](Self::dismiss_notice) or the next start, which are both acts of the user. The ones about the
    /// settings also stay after a start.
    #[must_use]
    pub fn notice(&self) -> Option<&CleanMessage> {
        self.notices.waiting.front().map(|notice| &notice.message)
    }

    /// What the button of the same notice does. `None` when it only has the one that dismisses it.
    #[must_use]
    pub fn notice_action(&self) -> Option<&NoticeAction> {
        self.notices.waiting.front()?.action.as_ref()
    }

    /// How many notices wait, with the one on the screen.
    #[must_use]
    pub fn waiting_notices(&self) -> usize {
        self.notices.waiting.len()
    }

    /// The button of the result did nothing. The path is in the notice, for the user to look for it.
    pub fn record_folder_did_not_open(&mut self) {
        if let Some(folder) = self.record_folder_text() {
            let notice = CleanMessage::quoting(texts::RECORD_FOLDER_DID_NOT_OPEN, folder.clone());
            self.notices.add(notice);
        }
    }

    /// The button of the settings did nothing. There is no folder when the system did not tell where it is.
    pub fn data_folder_did_not_open(&mut self, folder: Option<&Path>) {
        let notice = match folder {
            Some(folder) => {
                CleanMessage::quoting(texts::DATA_FOLDER_DID_NOT_OPEN, CleanText::of_path(folder))
            }
            None => CleanMessage::program(texts::NO_FAILURE_LOG),
        };
        self.notices.add_once(notice, None);
    }

    /// The button of a program that does not work did nothing. Its path is beside the button.
    pub fn program_folder_did_not_open(&mut self) {
        let notice = CleanMessage::program(texts::introduction::FOLDER_DID_NOT_OPEN);
        self.notices.add_once(notice, None);
    }

    /// The button of the settings did nothing. The folder comes with the installer, so a developer has none.
    pub fn licenses_folder_did_not_open(&mut self, folder: Option<&Path>) {
        let folder = CleanText::of_path(folder.unwrap_or(Path::new("?")));
        let notice = CleanMessage::quoting(texts::LICENSES_FOLDER_DID_NOT_OPEN, folder);
        self.notices.add_once(notice, None);
    }

    /// Takes the notice on the screen away, and the next one appears.
    pub fn dismiss_notice(&mut self) {
        self.notices.waiting.pop_front();
    }
}
