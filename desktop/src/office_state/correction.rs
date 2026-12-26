//! What a correction needs, kept from a rejection until an approval, another request or another project.
//!
//! The next request takes rejected work for the user's own, and nobody reviews it. When an agent works on
//! another request, the correction of the first one is lost, and only the fact that there was one stays: every
//! later request and its corrections warn about it, until the user chooses another project. It is not known
//! whether the work is still there, so the warning asks the user to look.

use std::mem;

use botbullpen::orchestration::{Baseline, Role, Verdict, WorkOrder};

use super::OfficeState;
use super::outcome::{OutcomeKind, ShownReview};
use crate::texts;

/// It has its own copies, because the report of a later run may lack them.
pub(super) struct RejectedWork {
    /// The request of the first run, as the user wrote it.
    first_request: String,
    /// What the bar gets when the user asks for a correction.
    criticism: String,
    /// The only one that the window keeps: the files of its snapshots stay in the temp directory.
    baseline: Baseline,
    /// What was in the bar before the criticism took its place. `Some` while the next start is a
    /// correction, and during it.
    draft: Option<String>,
}

impl RejectedWork {
    fn is_being_corrected(&self) -> bool {
        self.draft.is_some()
    }
}

/// How a run ended, for the part that matters to a correction.
pub(super) struct RunEnd<'a> {
    pub(super) kind: OutcomeKind,
    pub(super) reviews: &'a [ShownReview],
    pub(super) baseline: Option<Baseline>,
    /// The rejected work of before a new request, when no agent worked on that request.
    pub(super) untouched: Option<RejectedWork>,
}

impl OfficeState {
    /// Whether "Mandar corrigir" appears.
    #[must_use]
    pub fn can_correct(&self) -> bool {
        !self.is_running() && self.rejected.is_some() && !self.is_correcting()
    }

    /// Puts the criticism in the bar, for the user to edit. The next start is a correction. It does
    /// nothing when [`can_correct`](Self::can_correct) is `false`.
    pub fn prepare_correction(&mut self) {
        if !self.can_correct() {
            return;
        }
        if let Some(rejected) = &mut self.rejected {
            let draft = mem::replace(&mut self.request, rejected.criticism.clone());
            rejected.draft = Some(draft);
        }
    }

    /// Goes back to a new request, with what was in the bar before the criticism.
    pub fn cancel_correction(&mut self) {
        if !self.is_running() {
            self.put_draft_back();
        }
    }

    /// The first request, while the bar has what has to change in its work. The screen shows it
    /// read-only.
    #[must_use]
    pub fn request_under_correction(&self) -> Option<&str> {
        self.rejected
            .as_ref()
            .filter(|rejected| rejected.is_being_corrected())
            .map(|rejected| rejected.first_request.as_str())
    }

    /// What the user has to know before starting what is in the bar.
    #[must_use]
    pub fn start_warning(&self) -> Option<&'static str> {
        let would_start = !self.is_running() && !self.request.trim().is_empty();
        (would_start && self.leaves_rejected_work_out()).then_some(texts::REJECTED_WORK_IS_LEFT_OUT)
    }

    /// Whether the review of what is in the bar would not cover some rejected work. A correction covers only
    /// the work that it corrects.
    pub(super) fn leaves_rejected_work_out(&self) -> bool {
        self.has_uncovered_rejected_work || (self.rejected.is_some() && !self.is_correcting())
    }

    pub(super) fn is_correcting(&self) -> bool {
        self.rejected
            .as_ref()
            .is_some_and(RejectedWork::is_being_corrected)
    }

    /// The order for what is in the bar.
    pub(super) fn work_order(&self) -> WorkOrder {
        match &self.rejected {
            Some(rejected) if rejected.is_being_corrected() => WorkOrder::Correction {
                original: rejected.first_request.clone(),
                criticism: self.request.clone(),
                baseline: rejected.baseline.clone(),
            },
            _ => WorkOrder::New {
                request: self.request.clone(),
            },
        }
    }

    /// The rejected work of one project says nothing about another.
    pub(super) fn forget_rejected_work(&mut self) {
        self.put_draft_back();
        self.rejected = None;
        self.has_uncovered_rejected_work = false;
    }

    /// Decides what can be corrected after a run, and what stays in the bar.
    pub(super) fn keep_rejected_work(&mut self, end: RunEnd) {
        if self.is_correcting() {
            self.end_correction(end);
        } else {
            self.end_new_request(end);
        }
    }

    fn end_correction(&mut self, end: RunEnd) {
        let sent = self.put_draft_back();
        if end.kind == OutcomeKind::Approved {
            self.rejected = None;
            return;
        }
        let Some(rejected) = &mut self.rejected else {
            return;
        };
        // Without a new rejection, what the user sent is still what has to change.
        rejected.criticism = if end.kind == OutcomeKind::Rejected {
            criticism_of(end.reviews)
        } else {
            sent
        };
        if let Some(baseline) = end.baseline {
            rejected.baseline = baseline;
        }
    }

    fn end_new_request(&mut self, end: RunEnd) {
        let is_rejected = end.kind == OutcomeKind::Rejected;
        if is_rejected || end.untouched.is_none() {
            // An agent worked over the rejected work of before, or it already could not be corrected.
            let cannot_be_corrected = is_rejected && end.baseline.is_none();
            self.has_uncovered_rejected_work = self.is_over_rejected_work || cannot_be_corrected;
        }
        self.rejected = match end.baseline {
            Some(baseline) if is_rejected => Some(RejectedWork {
                first_request: self.request.clone(),
                criticism: criticism_of(end.reviews),
                baseline,
                draft: None,
            }),
            _ => end.untouched,
        };
        if matches!(end.kind, OutcomeKind::Approved | OutcomeKind::Rejected) {
            self.request.clear();
        }
    }

    /// Takes the criticism out of the bar and returns it, as the user edited it.
    fn put_draft_back(&mut self) -> String {
        self.rejected
            .as_mut()
            .and_then(|rejected| rejected.draft.take())
            .map_or_default(|draft| mem::replace(&mut self.request, draft))
    }
}

/// What the reviewers that rejected wrote, each one after its name. It is the clean text: what the user
/// reads and edits in the bar is exactly what goes to the agents.
fn criticism_of(reviews: &[ShownReview]) -> String {
    reviews
        .iter()
        .filter(|review| review.verdict == Verdict::Rejected)
        .map(|review| {
            let name = texts::role_title(Role::Reviewer(review.reviewer));
            format!("{name}:\n{}", review.text.as_str())
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}
