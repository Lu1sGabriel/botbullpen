//! What each person of the office said and did, in order.

use std::collections::VecDeque;

use crate::clean_text::{CleanMessage, CleanText};
use crate::texts;

/// The most entries of one role. The oldest ones leave first.
pub const MOST_ENTRIES: usize = 2_000;

/// One thing in the messages of a role. The kinds are apart so that the screen can draw what an agent wrote
/// visibly apart from what the program tells.
pub enum Entry {
    Program(CleanMessage),
    Agent(CleanText),
    Tool { name: CleanText, summary: CleanText },
}

impl Entry {
    fn was_cut(&self) -> bool {
        match self {
            Self::Program(message) => message.was_cut(),
            Self::Agent(text) => text.was_cut(),
            Self::Tool { name, summary } => name.was_cut() || summary.was_cut(),
        }
    }
}

/// The newest [`MOST_ENTRIES`] entries of one role.
#[derive(Default)]
pub struct MessageLog {
    entries: VecDeque<Entry>,
    left_out: usize,
}

impl MessageLog {
    /// The oldest first. The number of the first one, counted from zero, is [`left_out`](Self::left_out).
    #[must_use]
    pub fn entries(&self) -> &VecDeque<Entry> {
        &self.entries
    }

    /// How many entries already left. The screen tells it when it is not zero.
    #[must_use]
    pub fn left_out(&self) -> usize {
        self.left_out
    }

    /// An entry that was cut is followed by one that says so.
    pub(crate) fn push(&mut self, entry: Entry) {
        let was_cut = entry.was_cut();
        self.push_one(entry);
        if was_cut {
            self.push_one(Entry::Program(CleanMessage::program(texts::ENTRY_WAS_CUT)));
        }
    }

    fn push_one(&mut self, entry: Entry) {
        if self.entries.len() == MOST_ENTRIES {
            self.entries.pop_front();
            self.left_out += 1;
        }
        self.entries.push_back(entry);
    }
}
