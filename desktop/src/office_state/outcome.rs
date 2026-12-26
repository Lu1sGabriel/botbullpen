//! How a run ended, ready to be drawn.

use std::path::{Path, PathBuf};

use botbullpen::orchestration::{
    AgentFailure, Evidence, GitChange, ReviewFailure, Role, RunFailure, RunOutcome, RunSettings,
    Unreviewed, Verdict,
};

use super::ResultTab;
use super::desks::Desks;
use crate::clean_text::{CleanMessage, CleanText, LONGEST_EVIDENCE_BYTES};
use crate::texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeKind {
    Approved,
    Rejected,
    NotReviewed,
    NothingChanged,
    Failed,
    Stopped,
}

/// How much the lists of what nobody reviewed prove. [`texts::lists_warning`] tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListsState {
    /// An empty list means that there is nothing to tell.
    Complete,
    /// Something may have changed that they do not have.
    MayBeIncomplete,
    /// The run ended before that, so an empty list means nothing.
    NotMade,
}

/// The only way to draw an outcome, so the lists always come with it.
pub struct OutcomeView {
    pub kind: OutcomeKind,
    /// The reason, and what the user has to know about it.
    pub messages: Vec<CleanMessage>,
    /// What changed and no reviewer saw. The text of each one is the reason, and the quote is the path.
    pub not_shown: Vec<CleanMessage>,
    pub git_changes: Vec<CleanMessage>,
    /// One of the changes in Git is a setting that may run a command, so the next use of Git may run it.
    pub is_git_unsafe: bool,
    /// An empty list is only drawn as "nothing" when this is [`ListsState::Complete`].
    pub lists: ListsState,
}

impl OutcomeView {
    fn was_cut(&self) -> bool {
        self.messages
            .iter()
            .chain(&self.not_shown)
            .chain(&self.git_changes)
            .any(CleanMessage::was_cut)
    }
}

/// The answer of one reviewer.
pub struct ShownReview {
    /// The number of the reviewer in the team of that run.
    pub reviewer: usize,
    pub verdict: Verdict,
    pub text: CleanText,
}

/// What the agents answered and changed, for the tabs of the result.
pub struct ShownEvidence {
    pub plan: Option<CleanText>,
    pub diff: Option<CleanText>,
    /// In the order of the team: the implementers work one after the other, and the first one that fails is the last.
    pub implementer_answers: Vec<CleanText>,
    pub reviews: Vec<ShownReview>,
    /// How many people the team of that run had, to know who did not answer.
    pub implementers: usize,
    pub reviewers: usize,
}

impl ShownEvidence {
    pub(super) fn new(evidence: &Evidence, team: &RunSettings) -> Self {
        let clean = |text: &String| CleanText::readable(text, LONGEST_EVIDENCE_BYTES);
        Self {
            plan: evidence.plan.as_ref().map(clean),
            diff: evidence.diff.as_ref().map(clean),
            implementer_answers: evidence.implementer_answers.iter().map(clean).collect(),
            reviews: evidence
                .reviews
                .iter()
                .map(|review| ShownReview {
                    reviewer: review.reviewer,
                    verdict: review.verdict,
                    text: clean(&review.text),
                })
                .collect(),
            implementers: team.implementers.len(),
            reviewers: team.reviewers.len(),
        }
    }

    /// Whether a text that is also in the record was cut. The answers of the implementers are not there.
    fn was_recorded_text_cut(&self) -> bool {
        self.plan
            .iter()
            .chain(&self.diff)
            .chain(self.reviews.iter().map(|review| &review.text))
            .any(CleanText::was_cut)
    }
}

/// What the outcome of the core does not know.
pub(super) struct RunContext<'a> {
    /// The project of the run.
    pub(super) project: PathBuf,
    /// After the end of the run.
    pub(super) desks: &'a Desks,
    /// It cannot change during a run.
    pub(super) team: &'a RunSettings,
    pub(super) is_correction: bool,
    /// Work that the reviewers rejected before is not covered by the review of this run.
    pub(super) is_over_rejected_work: bool,
}

/// The result of the last run.
pub(super) struct EndedRun {
    /// See [`OfficeState::result_number`](super::OfficeState::result_number).
    pub(super) number: u64,
    pub(super) view: OutcomeView,
    pub(super) evidence: ShownEvidence,
    project: PathBuf,
    tells_its_project: bool,
}

impl EndedRun {
    pub(super) fn new(
        number: u64,
        outcome: &RunOutcome,
        evidence: &Evidence,
        context: RunContext,
    ) -> Self {
        let evidence = ShownEvidence::new(evidence, context.team);
        let lists = lists_state(outcome, evidence.diff.is_some(), &context);
        let mut view = view_of(outcome, lists, &context);
        let was_answer_cut = evidence.implementer_answers.iter().any(CleanText::was_cut);
        for (was_cut, text) in [
            (view.was_cut(), texts::OUTCOME_WAS_CUT),
            (evidence.was_recorded_text_cut(), texts::EVIDENCE_WAS_CUT),
            (was_answer_cut, texts::ANSWER_WAS_CUT),
        ] {
            if was_cut {
                view.messages.push(CleanMessage::program(text));
            }
        }
        Self {
            number,
            view,
            evidence,
            project: context.project,
            tells_its_project: false,
        }
    }

    pub(super) fn first_tab(&self) -> ResultTab {
        match self.view.kind {
            OutcomeKind::Rejected => ResultTab::Reviews,
            OutcomeKind::NothingChanged => ResultTab::Summary,
            OutcomeKind::Approved
            | OutcomeKind::NotReviewed
            | OutcomeKind::Failed
            | OutcomeKind::Stopped => ResultTab::Diff,
        }
    }

    /// The result stays on the screen after the user chooses another project, and then it has to say
    /// that it is not about that one.
    pub(super) fn project_changed_to(&mut self, project: &Path) {
        if self.project == project || self.tells_its_project {
            return;
        }
        self.tells_its_project = true;
        let name = CleanText::of_path(&self.project);
        self.view.messages.push(CleanMessage::quoting(
            texts::RESULT_OF_ANOTHER_PROJECT,
            name,
        ));
    }
}

/// The core gives the same empty lists when nothing changed and when it could not look. So the lists are only
/// complete after an outcome that proves it, and in any doubt they are not.
///
/// No `match` here has a `_`, so whoever adds a variant to the core has to decide about it.
fn lists_state(outcome: &RunOutcome, has_diff: bool, context: &RunContext) -> ListsState {
    let (is_complete, was_compared) = match outcome {
        // Nobody worked after the comparison, or the files are still the same after the review.
        RunOutcome::Approved(_) | RunOutcome::Rejected(_) | RunOutcome::NothingChanged(_) => {
            (true, true)
        }
        RunOutcome::ReviewDidNotHappen(ReviewFailure::ProjectNotReadable(_), unreviewed) => {
            (false, has_diff || !unreviewed.is_empty())
        }
        RunOutcome::ReviewDidNotHappen(failure, _) => (is_compared_until_the_end(failure), true),
        RunOutcome::Failed(failure, unreviewed) => (
            has_diff && is_of_an_implementer(failure),
            has_diff || !unreviewed.is_empty() || context.desks.had_implementer_turn(),
        ),
        RunOutcome::Stopped => (false, false),
    };
    match (is_complete, was_compared) {
        (true, _) => ListsState::Complete,
        (false, true) => ListsState::MayBeIncomplete,
        (false, false) => ListsState::NotMade,
    }
}

fn is_compared_until_the_end(failure: &ReviewFailure) -> bool {
    match failure {
        // The first three come before any reviewer works, and the others only when the files are still the
        // same after the review.
        ReviewFailure::DiffTooLarge
        | ReviewFailure::PromptTooLarge
        | ReviewFailure::TextBecameBinary(_)
        | ReviewFailure::MissingVerdict
        | ReviewFailure::ReviewerFailed(_) => true,
        // The core does not compare again what changed during the review. The staged content may have been
        // found before it, but the outcome does not tell.
        ReviewFailure::ReviewerChangedFiles
        | ReviewFailure::UnreviewedStagedContent(_)
        | ReviewFailure::ProjectNotReadable(_) => false,
    }
}

/// When an implementer fails, the comparison is the last thing of the run. Any other failure that comes with a
/// diff may be from after the review, and hide that a reviewer changed the project.
fn is_of_an_implementer(failure: &RunFailure) -> bool {
    match failure {
        RunFailure::Agent(AgentFailure { role, .. }) | RunFailure::PromptTooLarge(role) => {
            matches!(role, Role::Implementer(_))
        }
        RunFailure::Settings(_)
        | RunFailure::Record(_)
        | RunFailure::Snapshot(_)
        | RunFailure::EmptyRequest
        | RunFailure::RelativeProjectPath
        | RunFailure::BaselineOfAnotherProject
        | RunFailure::StagedBeforeCorrection(_)
        | RunFailure::EmptyPlan
        | RunFailure::Other(_) => false,
    }
}

fn view_of(outcome: &RunOutcome, lists: ListsState, context: &RunContext) -> OutcomeView {
    let program = CleanMessage::program;
    let half_done_work = context
        .desks
        .may_have_left_half_done_work()
        .then(|| program(texts::HALF_DONE_WORK));
    let nothing = Unreviewed::default();
    let (kind, mut messages, unreviewed) = match outcome {
        RunOutcome::Approved(unreviewed) => (
            OutcomeKind::Approved,
            vec![program(texts::APPROVAL_COVERS_THE_DIFF)],
            unreviewed,
        ),
        RunOutcome::Rejected(unreviewed) => (
            OutcomeKind::Rejected,
            vec![program(texts::REJECTION_IS_EXPLAINED)],
            unreviewed,
        ),
        RunOutcome::ReviewDidNotHappen(failure, unreviewed) => (
            OutcomeKind::NotReviewed,
            CleanMessage::of_review_failure(failure)
                .into_iter()
                .map(|reason| reason.after(texts::REASON))
                .chain([program(texts::WORK_WITHOUT_REVIEW)])
                .collect(),
            unreviewed,
        ),
        RunOutcome::NothingChanged(unreviewed) => (
            OutcomeKind::NothingChanged,
            vec![program(texts::EMPTY_DIFF)],
            unreviewed,
        ),
        RunOutcome::Failed(failure, unreviewed) => (
            OutcomeKind::Failed,
            [CleanMessage::of_run_failure(failure).after(texts::REASON)]
                .into_iter()
                .chain(half_done_work)
                .collect(),
            unreviewed,
        ),
        RunOutcome::Stopped => (
            OutcomeKind::Stopped,
            [program(texts::STOPPED_BEFORE_THE_END)]
                .into_iter()
                .chain(half_done_work)
                .collect(),
            &nothing,
        ),
    };
    let has_no_verdict = matches!(
        kind,
        OutcomeKind::NotReviewed | OutcomeKind::Failed | OutcomeKind::Stopped
    );
    if context.is_correction && has_no_verdict {
        messages.push(program(texts::REJECTED_WORK_STAYS));
    }
    if context.is_over_rejected_work {
        messages.push(program(texts::REJECTED_WORK_IS_LEFT_OUT));
    }
    OutcomeView {
        kind,
        messages,
        not_shown: unreviewed
            .not_shown
            .iter()
            .map(CleanMessage::of_not_shown)
            .collect(),
        git_changes: unreviewed
            .git_changes
            .iter()
            .map(CleanMessage::of_git_change)
            .collect(),
        is_git_unsafe: unreviewed
            .git_changes
            .iter()
            .any(|change| matches!(change, GitChange::Setting(_))),
        lists,
    }
}
