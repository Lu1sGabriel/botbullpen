//! What the user has to see even with every panel closed.

use std::collections::VecDeque;

use super::OfficeState;
use crate::clean_text::CleanMessage;
use crate::texts;

/// Nobody reads more than this one by one. What does not fit is still in the messages of its role.
pub(super) const MOST_NOTICES: usize = 10;

/// The oldest first. A new one never takes the place of another, so the one that the user is about to
/// dismiss is always the one on the screen.
#[derive(Default)]
pub(super) struct Notices {
    waiting: VecDeque<CleanMessage>,
}

impl Notices {
    pub(super) fn add(&mut self, message: CleanMessage) {
        if self.waiting.len() < MOST_NOTICES {
            self.waiting.push_back(message);
        }
    }

    pub(super) fn clear(&mut self) {
        self.waiting.clear();
    }
}

impl OfficeState {
    /// The oldest notice that the user did not dismiss. It stays until
    /// [`dismiss_notice`](Self::dismiss_notice) or the next start, which are both acts of the user.
    #[must_use]
    pub fn notice(&self) -> Option<&CleanMessage> {
        self.notices.waiting.front()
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

    /// Takes the notice on the screen away, and the next one appears.
    pub fn dismiss_notice(&mut self) {
        self.notices.waiting.pop_front();
    }
}
