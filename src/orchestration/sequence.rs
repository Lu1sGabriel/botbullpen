//! The fixed sequence of a run: orchestrate, implement, review.
//!
//! Each agent runs in its own thread, with its own bounded channel. The thread that started it
//! passes its events on to the channel of the run and then waits for its answer, so no event of an
//! agent can come after its step.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::{Duration, Instant};
use std::{fmt, io, iter};

use super::prompts::{
    MAIN_CONVENTION_FILE, QueuePosition, Request, ReviewMaterial, gives_instructions_to_agents,
    implementer_prompt, is_convention_file, orchestrator_prompt, reviewer_prompt,
};
use super::run_record::{RecordError, RunRecord};
use super::staged_content::{RefusedContents, RunOrigin, unreviewed_staged_files_of_run};
use super::workspace_snapshot::{find_repository, take_snapshot_between_runs};
use super::{
    Changes, GitChange, NotShown, RoleAssignment, RunSettings, SettingsError, Snapshot,
    SnapshotError, Verdict, changes_between, combine_verdicts, parse_verdict, take_snapshot,
    take_snapshot_since,
};
use crate::agents::{
    Agent, AgentAccess, AgentError, AgentEvent, AgentKind, AgentTask, CancelToken, Delivery,
    deliver,
};

/// The channel between one agent and the sequence. A full one only makes the agent wait.
const AGENT_EVENTS_CAPACITY: usize = 16;

/// How long the last event is tried when the run is cancelled, counted from the first try. A cancel
/// that comes after this time ends the wait at once.
const LAST_EVENT_WAIT: Duration = Duration::from_secs(2);

/// The largest diff that goes to a reviewer. At about 4 bytes for each token, which is only an
/// estimate, it takes some 100 thousand tokens: half of a context of 200 thousand, so the request and
/// the files that the reviewer opens still fit. A diff that does not fit could be approved unread.
pub const LARGEST_DIFF_BYTES: usize = 400 * 1024;

/// The largest prompt, with every text in it. The rest over the largest diff is for the request, the
/// plan and the lists of files.
pub const LARGEST_PROMPT_BYTES: usize = 500 * 1024;

/// Gives the agent of each kind.
type Agents<'a> = &'a dyn Fn(AgentKind) -> Arc<dyn Agent>;

/// Who is working. The numbers start at 1 and follow the order of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Orchestrator,
    Implementer(usize),
    Reviewer(usize),
}

/// For logs, in English.
impl fmt::Display for Role {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Orchestrator => write!(formatter, "orchestrator"),
            Self::Implementer(number) => write!(formatter, "implementer {number}"),
            Self::Reviewer(number) => write!(formatter, "reviewer {number}"),
        }
    }
}

/// What happens during a run, in order for each role.
#[derive(Debug)]
pub enum RunEvent {
    /// The folder with the evidence of this run exists. Its files appear during the run.
    RecordCreated(PathBuf),
    Agent {
        role: Role,
        event: AgentEvent,
    },
    /// The last event, with the same outcome as the report that [`run_sequence`] returns.
    Finished(RunOutcome),
}

/// What a run has to do.
#[expect(
    clippy::large_enum_variant,
    reason = "each run has only one order, so its size does not matter"
)]
#[derive(Debug, Clone)]
pub enum WorkOrder {
    New {
        request: String,
    },
    /// Changes the work of an earlier run on the same request. The reviewers get all the work since the
    /// first run, so what was rejected cannot be approved unseen.
    Correction {
        /// The first request, also in a second correction.
        original: String,
        /// What has to change, usually the reasons of the rejection.
        criticism: String,
        /// The one of the report of the run that is corrected. In a second correction, that report
        /// still has the first snapshot of all.
        baseline: Baseline,
    },
}

impl WorkOrder {
    fn request(&self) -> Request<'_> {
        match self {
            Self::New { request } => Request {
                original: request,
                correction: None,
            },
            Self::Correction {
                original,
                criticism,
                ..
            } => Request {
                original,
                correction: Some(criticism),
            },
        }
    }

    fn baseline(&self) -> Option<&Baseline> {
        match self {
            Self::New { .. } => None,
            Self::Correction { baseline, .. } => Some(baseline),
        }
    }
}

/// What a run gives back: how it ended, and what a screen shows to prove it.
#[derive(Debug)]
pub struct RunReport {
    pub outcome: RunOutcome,
    /// What was known when the run ended, whatever the outcome is.
    pub evidence: Evidence,
    /// It exists whenever a snapshot of the project was taken. A correction always has one, because it
    /// starts with the one of its order: the user can try it again after any outcome.
    pub baseline: Option<Baseline>,
}

/// What the agents answered and changed. It comes from the memory of the program, never from the folder
/// of the record: the agents can write there.
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    pub plan: Option<String>,
    /// `None` when there is none or it could not be made.
    pub diff: Option<String>,
    /// In the order of the queue, only the ones that did not fail.
    pub implementer_answers: Vec<String>,
    /// In the order of the settings, only the ones that answered.
    pub reviews: Vec<Review>,
}

/// The whole answer of one reviewer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    /// The number of the reviewer, the same as in [`Role::Reviewer`].
    pub reviewer: usize,
    pub text: String,
    pub verdict: Verdict,
}

/// What a correction starts from. Its fields are private: only a run makes one.
///
/// The files of its snapshots stay in the temp directory of the system until it is dropped.
#[derive(Debug, Clone)]
pub struct Baseline {
    /// The one from before any agent worked on the request. The diff and the lists start from it.
    first: Snapshot,
    /// The most recent one. The next snapshot comes after it, because a file that is ignored now only
    /// stays in the diff when the snapshot before had it.
    last: Snapshot,
    /// What all the runs until now refused, and that a commit does not make known.
    refused: RefusedContents,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunOutcome {
    /// Every reviewer approved the diff, and none of them changed the project. The approval does not
    /// cover what is in [`Unreviewed`]: a screen must show it next to the approval.
    Approved(Unreviewed),
    Rejected(Unreviewed),
    /// What the agents did is still in the project.
    ReviewDidNotHappen(ReviewFailure, Unreviewed),
    /// The agents left the project as it was, except for what no snapshot has.
    NothingChanged(Unreviewed),
    /// The user cancelled before the outcome was known.
    Stopped,
    /// The second value is empty when no implementer worked in this run.
    Failed(RunFailure, Unreviewed),
}

/// What changed during the run and no reviewer saw. The user may have changed it, too.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unreviewed {
    pub not_shown: BTreeSet<NotShown>,
    pub git_changes: BTreeSet<GitChange>,
}

impl Unreviewed {
    /// `changes` is what the diff between the snapshots of the work cannot show.
    ///
    /// Git also counts from the start of the run: a correction can take a commit of the user back, and
    /// then nothing is different from before the first run. For the same reason, a hidden item of the
    /// user also counts from there.
    fn since(origin: RunOrigin, now: &Snapshot, changes: &Changes) -> Self {
        let RunOrigin { first, start, .. } = origin;
        let hidden =
            &now.hidden_changes_since(first) | &now.hidden_changes_of_the_user_since(start);
        Self {
            not_shown: &hidden | &changes.not_shown,
            git_changes: &now.git_changes_since(first) | &now.git_changes_since(start),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.not_shown.is_empty() && self.git_changes.is_empty()
    }
}

/// Why a run could not reach the review, or save its evidence. The texts are in English, for logs.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RunFailure {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Record(#[from] RecordError),
    #[error(transparent)]
    Snapshot(#[from] SnapshotError),
    /// Also when what a correction has to change is empty.
    #[error("the request is empty")]
    EmptyRequest,
    /// Each agent would find a relative path from its own folder.
    #[error("the path of the project is not absolute")]
    RelativeProjectPath,
    /// The run that the order corrects worked in another folder.
    #[error("the work to correct is in another project")]
    BaselineOfAnotherProject,
    /// The files with staged content that comes neither from before the first run nor from a commit, or
    /// that an earlier run refused. The next commit would have it, whatever the correction does.
    #[error("content was staged before the correction:\n{}", .0.join("\n"))]
    StagedBeforeCorrection(Vec<String>),
    /// The prompt of this role has more than [`LARGEST_PROMPT_BYTES`].
    #[error("the prompt of the {0} is too large")]
    PromptTooLarge(Role),
    #[error("the orchestrator answered without a plan")]
    EmptyPlan,
    #[error(transparent)]
    Agent(#[from] AgentFailure),
    /// Something that the user cannot fix, with the technical reason.
    #[error("{0}")]
    Other(String),
}

impl From<getrandom::Error> for RunFailure {
    fn from(error: getrandom::Error) -> Self {
        Self::Other(format!("could not write the prompt: {error}"))
    }
}

/// Which agent failed, and why.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{role}: {error}")]
pub struct AgentFailure {
    pub role: Role,
    pub error: AgentError,
}

/// Why there is no valid review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewFailure {
    /// The diff has more than [`LARGEST_DIFF_BYTES`], so no reviewer got it.
    DiffTooLarge,
    /// The diff fits, but not with the request and the lists: the prompt of a reviewer has more than
    /// [`LARGEST_PROMPT_BYTES`].
    PromptTooLarge,
    /// A reviewer ended without a verdict, or with the two verdicts.
    MissingVerdict,
    /// One for each reviewer that failed.
    ReviewerFailed(Vec<AgentFailure>),
    /// The reviewed diff is no longer what is in the project.
    ReviewerChangedFiles,
    /// The files that had text and that the diff only names now, because they are binary now.
    TextBecameBinary(Vec<String>),
    /// The files whose staged content is not the one of the reviewed diff. The next commit would have
    /// it.
    UnreviewedStagedContent(Vec<String>),
    /// The project could not be read after the agents worked. What they did is still there, and
    /// nobody reviewed it.
    ProjectNotReadable(SnapshotError),
}

/// The text of `verdict.txt`. Only the first line is stable: an identifier that does not depend on the
/// language of the screen. The technical reason of a failure starts on the second line and can have
/// several lines, with any text.
impl fmt::Display for RunOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Approved(unreviewed) => write!(formatter, "approved{unreviewed}"),
            Self::Rejected(unreviewed) => write!(formatter, "rejected{unreviewed}"),
            Self::ReviewDidNotHappen(failure, unreviewed) => {
                write!(formatter, "review_did_not_happen: {failure}{unreviewed}")
            }
            Self::NothingChanged(unreviewed) => write!(formatter, "nothing_changed{unreviewed}"),
            Self::Stopped => write!(formatter, "stopped"),
            Self::Failed(reason, unreviewed) => write!(formatter, "failed\n{reason}{unreviewed}"),
        }
    }
}

/// One line for each item, each one after a line break, so nothing at all when there is no item.
impl fmt::Display for Unreviewed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for NotShown { path, reason } in &self.not_shown {
            write!(formatter, "\nnot reviewed ({reason:?}): {path}")?;
        }
        for change in &self.git_changes {
            write!(formatter, "\nchanged in git: {change:?}")?;
        }
        Ok(())
    }
}

impl fmt::Display for ReviewFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DiffTooLarge => write!(formatter, "diff_too_large"),
            Self::PromptTooLarge => write!(formatter, "prompt_too_large"),
            Self::MissingVerdict => write!(formatter, "missing_verdict"),
            Self::ReviewerFailed(failures) => {
                write!(formatter, "reviewer_failed")?;
                write_lines(formatter, failures)
            }
            Self::ReviewerChangedFiles => write!(formatter, "reviewer_changed_files"),
            Self::TextBecameBinary(files) => {
                write!(formatter, "text_became_binary")?;
                write_lines(formatter, files)
            }
            Self::UnreviewedStagedContent(files) => {
                write!(formatter, "unreviewed_staged_content")?;
                write_lines(formatter, files)
            }
            Self::ProjectNotReadable(error) => {
                write!(formatter, "project_not_readable\n{error}")
            }
        }
    }
}

fn write_lines(formatter: &mut fmt::Formatter<'_>, lines: &[impl fmt::Display]) -> fmt::Result {
    lines
        .iter()
        .try_for_each(|line| write!(formatter, "\n{line}"))
}

/// How a run that reached its end concluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Conclusion {
    Approved,
    Rejected,
    NothingChanged,
}

/// Why the sequence stopped before a conclusion.
#[derive(Debug)]
enum StepError {
    Cancelled,
    NotReviewed(ReviewFailure),
    Failed(RunFailure),
}

impl<Failure: Into<RunFailure>> From<Failure> for StepError {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure.into())
    }
}

/// What is known at each moment of a run. The steps fill it as they go, so it also has what happened
/// before a step that failed.
#[derive(Default)]
struct Findings {
    unreviewed: Unreviewed,
    evidence: Evidence,
    baseline: Option<Baseline>,
}

impl Findings {
    /// The first snapshot of a run stays, and each new one takes the place of the last.
    fn keep_snapshot(&mut self, snapshot: &Snapshot) {
        match &mut self.baseline {
            Some(baseline) => baseline.last = snapshot.clone(),
            None => {
                self.baseline = Some(Baseline {
                    first: snapshot.clone(),
                    last: snapshot.clone(),
                    refused: RefusedContents::default(),
                });
            }
        }
    }
}

/// Runs the whole sequence for `order` in `project` and returns how it ended, which is also the last
/// event, with the evidence.
///
/// It blocks until every agent has ended, also after a cancel, which can take some seconds. A copy of
/// the evidence goes to a new folder in `.botbullpen/runs/` of the project.
///
/// `events` needs a reader in another thread: while the channel is full, the run waits. A cancel
/// interrupts that wait, and then the last events may be lost. The channel needs room for at least one
/// event: with zero, a reader that only looks at it from time to time (`try_recv`) gets nothing, and
/// the run waits until a cancel.
///
/// Dropping the receiver is the same as a cancel, noticed at the next event. Every permission request is
/// denied then.
pub fn run_sequence(
    order: &WorkOrder,
    project: &Path,
    settings: &RunSettings,
    agents: &dyn Fn(AgentKind) -> Arc<dyn Agent>,
    events: &SyncSender<RunEvent>,
    cancel: &CancelToken,
) -> RunReport {
    let mut findings = Findings {
        baseline: order.baseline().cloned(),
        ..Findings::default()
    };
    let outcome = match open_record(order, project, settings, agents, cancel) {
        Ok(record) => {
            let run = Run {
                order,
                project,
                settings,
                events,
                cancel,
                record: &record,
            };
            let result = run.execute(agents, &mut findings);
            save_verdict(&record, settle(result, findings.unreviewed, cancel))
        }
        Err(error) => settle(Err(error), findings.unreviewed, cancel),
    };
    tell_outcome(&outcome, events, cancel);
    RunReport {
        outcome,
        evidence: findings.evidence,
        baseline: findings.baseline,
    }
}

/// The record is the first thing that the program writes in the folder, so a run that cannot start
/// leaves nothing there.
fn open_record(
    order: &WorkOrder,
    project: &Path,
    settings: &RunSettings,
    agents: Agents,
    cancel: &CancelToken,
) -> Result<RunRecord, StepError> {
    settings.validate()?;
    let Request {
        original,
        correction,
    } = order.request();
    let is_empty = |text: &str| text.trim().is_empty();
    if is_empty(original) || correction.is_some_and(is_empty) {
        return Err(RunFailure::EmptyRequest.into());
    }
    if !project.is_absolute() {
        return Err(RunFailure::RelativeProjectPath.into());
    }
    let repository = find_repository(project, cancel)?;
    if order
        .baseline()
        .is_some_and(|baseline| !baseline.first.is_of(&repository))
    {
        return Err(RunFailure::BaselineOfAnotherProject.into());
    }
    check_agents(project, settings, agents)?;
    Ok(RunRecord::create(project)?)
}

/// A project that the agent of a later role refuses would waste the work of the ones before it.
fn check_agents(
    project: &Path,
    settings: &RunSettings,
    agents: Agents,
) -> Result<(), AgentFailure> {
    let implementers = (1..).map(Role::Implementer).zip(&settings.implementers);
    let reviewers = (1..).map(Role::Reviewer).zip(&settings.reviewers);
    iter::once((Role::Orchestrator, &settings.orchestrator))
        .chain(implementers)
        .chain(reviewers)
        .try_for_each(|(role, assignment)| {
            agents(assignment.agent)
                .check_project(project)
                .map_err(|error| AgentFailure { role, error })
        })
}

/// Decides the outcome. After a cancel it is always the same, because the cancel also makes agents
/// fail and reviews end without a verdict.
fn settle(
    result: Result<Conclusion, StepError>,
    unreviewed: Unreviewed,
    cancel: &CancelToken,
) -> RunOutcome {
    match result {
        _ if cancel.is_cancelled() => RunOutcome::Stopped,
        Ok(Conclusion::Approved) => RunOutcome::Approved(unreviewed),
        Ok(Conclusion::Rejected) => RunOutcome::Rejected(unreviewed),
        Ok(Conclusion::NothingChanged) => RunOutcome::NothingChanged(unreviewed),
        Err(StepError::Cancelled) => RunOutcome::Stopped,
        Err(StepError::NotReviewed(failure)) => RunOutcome::ReviewDidNotHappen(failure, unreviewed),
        Err(StepError::Failed(failure)) => RunOutcome::Failed(failure, unreviewed),
    }
}

/// An outcome without its evidence is a failure. One that is already a failure stays as it is, because
/// it tells more than the failure to save it.
fn save_verdict(record: &RunRecord, outcome: RunOutcome) -> RunOutcome {
    let saved = record
        .write_all()
        .and_then(|()| record.write("verdict.txt", &outcome.to_string()));
    let Err(error) = saved else {
        return outcome;
    };
    match outcome {
        RunOutcome::Stopped | RunOutcome::Failed(..) => outcome,
        RunOutcome::Approved(unreviewed)
        | RunOutcome::Rejected(unreviewed)
        | RunOutcome::NothingChanged(unreviewed)
        | RunOutcome::ReviewDidNotHappen(_, unreviewed) => {
            RunOutcome::Failed(error.into(), unreviewed)
        }
    }
}

/// Nothing depends on the delivery: the caller gets the outcome anyway.
fn tell_outcome(outcome: &RunOutcome, events: &SyncSender<RunEvent>, cancel: &CancelToken) {
    let start = Instant::now();
    deliver(events, RunEvent::Finished(outcome.clone()), || {
        cancel.is_cancelled() && start.elapsed() >= LAST_EVENT_WAIT
    });
}

/// One agent ready to work.
struct Job {
    role: Role,
    agent: Arc<dyn Agent>,
    task: AgentTask,
}

/// What the steps of one run share.
struct Run<'a> {
    order: &'a WorkOrder,
    project: &'a Path,
    settings: &'a RunSettings,
    events: &'a SyncSender<RunEvent>,
    cancel: &'a CancelToken,
    record: &'a RunRecord,
}

impl Run<'_> {
    /// The snapshot of the start comes before the orchestrator: being read-only is a rule for the
    /// agents, and what one of them changes against it must reach the diff.
    ///
    /// What changed is always counted from `first`. In a new order it is the snapshot of the start, and
    /// in a correction the one from before the first run.
    ///
    /// `findings` always has what is known until then, also when a step fails.
    fn execute(&self, agents: Agents, findings: &mut Findings) -> Result<Conclusion, StepError> {
        self.tell(RunEvent::RecordCreated(self.record.folder().to_owned()));
        let request = self.order.request();
        self.record.write("request.txt", request.original)?;
        if let Some(correction) = request.correction {
            self.record.write("correction.txt", correction)?;
        }
        let baseline = self.order.baseline();
        let start = match baseline {
            None => take_snapshot(self.project, self.cancel)?,
            Some(baseline) => take_snapshot_between_runs(&baseline.last, self.cancel)?,
        };
        findings.keep_snapshot(&start);
        let origin = RunOrigin {
            first: baseline.map_or(&start, |baseline| &baseline.first),
            start: &start,
            refused: baseline.map(|baseline| &baseline.refused),
        };
        self.refuse_content_staged_before_the_start(origin)?;
        let conventions = self.convention_files(&start);

        let plan = self.orchestrate(agents, &conventions)?;
        findings.evidence.plan = Some(plan.clone());
        self.record.write("plan.md", &plan)?;

        let answers = &mut findings.evidence.implementer_answers;
        let implemented = self.implement(agents, &plan, &conventions, answers);
        if implemented.is_err() {
            // The failure of the agent tells more than one of here.
            let _ = self.look_at_the_work(origin, findings);
        }
        implemented?;

        let (after, changes) = self.look_at_the_work(origin, findings)?;
        if changes.diff.is_empty() {
            return Ok(Conclusion::NothingChanged);
        }
        if !changes.text_became_binary.is_empty() {
            return Err(StepError::NotReviewed(ReviewFailure::TextBecameBinary(
                changes.text_became_binary,
            )));
        }
        if changes.diff.len() > LARGEST_DIFF_BYTES {
            return Err(StepError::NotReviewed(ReviewFailure::DiffTooLarge));
        }

        let material = ReviewMaterial {
            diff: &changes.diff,
            not_shown: &findings.unreviewed.not_shown,
            git_changes: &findings.unreviewed.git_changes,
            changed_instructions: &after
                .changed_files_since(origin.first)
                .into_iter()
                .filter(|path| gives_instructions_to_agents(path))
                .collect(),
            conventions: &self.convention_files(&after),
        };
        let reviews = self.review(agents, &material)?;
        let verdicts = keep_reviews(reviews, &mut findings.evidence.reviews);

        let after_review = self.snapshot_since(&after)?;
        findings.unreviewed = Unreviewed::since(origin, &after_review, &changes);
        self.keep_work(origin, &after, &after_review, findings)?;
        combine_reviews(verdicts, !after.has_the_same_files(&after_review))
    }

    /// The snapshot after the start, and what changed since the first one. The diff is saved here, so
    /// the work of an implementer that failed also leaves one.
    fn look_at_the_work(
        &self,
        origin: RunOrigin,
        findings: &mut Findings,
    ) -> Result<(Snapshot, Changes), StepError> {
        let after = self.snapshot_since(origin.start)?;
        findings.unreviewed = Unreviewed::since(origin, &after, &Changes::default());
        let kept = self.keep_work(origin, &after, &after, findings);
        let changes = changes_between(origin.first, &after, self.cancel).map_err(not_reviewed)?;
        findings.unreviewed = Unreviewed::since(origin, &after, &changes);
        if !changes.diff.is_empty() {
            findings.evidence.diff = Some(changes.diff.clone());
            self.record.write("changes.diff", &changes.diff)?;
        }
        // The user gets the diff also when the staged content is refused.
        kept?;
        Ok((after, changes))
    }

    /// The files that every role gets by name. Claude does not load them by itself, because the adapter
    /// leaves the settings of the project out.
    fn convention_files(&self, snapshot: &Snapshot) -> BTreeSet<String> {
        // Git may ignore this one, and then no snapshot has it.
        let main_file = MAIN_CONVENTION_FILE.to_owned();
        let main_file = self.project.join(&main_file).is_file().then_some(main_file);
        snapshot
            .project_files()
            .filter(|path| is_convention_file(path))
            .map(str::to_owned)
            .chain(main_file)
            .collect()
    }

    /// A snapshot after an agent worked.
    fn snapshot_since(&self, before: &Snapshot) -> Result<Snapshot, StepError> {
        take_snapshot_since(before, self.cancel).map_err(not_reviewed)
    }

    /// Before any agent works, so nothing of the earlier runs counts as reviewed. A new order never has
    /// such content: its first snapshot is the one of the start.
    fn refuse_content_staged_before_the_start(&self, origin: RunOrigin) -> Result<(), StepError> {
        let RunOrigin { first, start, .. } = origin;
        let files = unreviewed_staged_files_of_run(origin, first, start, self.cancel)?;
        if files.is_empty() {
            return Ok(());
        }
        Err(RunFailure::StagedBeforeCorrection(files).into())
    }

    /// Keeps a snapshot of the work for the next correction, always together with what this run refuses
    /// in it: without that, the next one would take a commit with it for known.
    ///
    /// # Errors
    ///
    /// [`ReviewFailure::UnreviewedStagedContent`] when the next commit would have a content that is not
    /// in `reviewed`.
    fn keep_work(
        &self,
        origin: RunOrigin,
        reviewed: &Snapshot,
        now: &Snapshot,
        findings: &mut Findings,
    ) -> Result<(), StepError> {
        let files = unreviewed_staged_files_of_run(origin, reviewed, now, self.cancel)
            .map_err(not_reviewed)?;
        findings.keep_snapshot(now);
        if let Some(baseline) = &mut findings.baseline {
            baseline.refused.add(&files, now);
        }
        if files.is_empty() {
            return Ok(());
        }
        Err(StepError::NotReviewed(
            ReviewFailure::UnreviewedStagedContent(files),
        ))
    }

    fn orchestrate(
        &self,
        agents: Agents,
        conventions: &BTreeSet<String>,
    ) -> Result<String, StepError> {
        let assignment = &self.settings.orchestrator;
        let prompt =
            orchestrator_prompt(&assignment.instructions, self.order.request(), conventions)?;
        let plan = self.run_agent(&Job {
            role: Role::Orchestrator,
            agent: agents(assignment.agent),
            task: self.task(assignment, AgentAccess::ReadOnly, prompt),
        })?;
        if plan.trim().is_empty() {
            return Err(RunFailure::EmptyPlan.into());
        }
        Ok(plan)
    }

    /// One at a time, because they all edit the same folder. Each answer goes to `answers` at once, so
    /// the ones from before a failure stay.
    fn implement(
        &self,
        agents: Agents,
        plan: &str,
        conventions: &BTreeSet<String>,
        answers: &mut Vec<String>,
    ) -> Result<(), StepError> {
        let total = self.settings.implementers.len();
        for (number, assignment) in (1..).zip(&self.settings.implementers) {
            let position = QueuePosition { number, total };
            let prompt = implementer_prompt(
                &assignment.instructions,
                self.order.request(),
                plan,
                position,
                conventions,
            )?;
            let answer = self.run_agent(&Job {
                role: Role::Implementer(number),
                agent: agents(assignment.agent),
                task: self.task(assignment, AgentAccess::CanEdit, prompt),
            })?;
            answers.push(answer);
        }
        Ok(())
    }

    /// All at the same time. Returns when the last one ends, with one result for each.
    fn review(
        &self,
        agents: Agents,
        material: &ReviewMaterial,
    ) -> Result<Vec<Result<Review, StepError>>, StepError> {
        let mut jobs = Vec::with_capacity(self.settings.reviewers.len());
        for (number, assignment) in (1..).zip(&self.settings.reviewers) {
            let prompt = reviewer_prompt(&assignment.instructions, self.order.request(), material)?;
            if prompt.len() > LARGEST_PROMPT_BYTES {
                return Err(StepError::NotReviewed(ReviewFailure::PromptTooLarge));
            }
            jobs.push(Job {
                role: Role::Reviewer(number),
                agent: agents(assignment.agent),
                task: self.task(assignment, AgentAccess::ReadOnly, prompt),
            });
        }

        Ok(thread::scope(|scope| {
            let reviews: Vec<_> = (1..)
                .zip(&jobs)
                .map(|(number, job)| {
                    let review = thread::Builder::new()
                        .spawn_scoped(scope, move || self.review_once(number, job))
                        .map_err(|error| no_thread(&error));
                    (job.role, review)
                })
                .collect();
            reviews
                .into_iter()
                .map(|(role, review)| {
                    review?
                        .join()
                        .unwrap_or_else(|_| Err(failed(role, AgentError::Panicked)))
                })
                .collect()
        }))
    }

    /// The review is saved only at the end of the run: another reviewer that is still working could read
    /// it and repeat its verdict.
    fn review_once(&self, reviewer: usize, job: &Job) -> Result<Review, StepError> {
        let text = self.run_agent(job)?;
        self.record.keep(&format!("review-{reviewer}.md"), &text);
        Ok(Review {
            reviewer,
            verdict: parse_verdict(&text),
            text,
        })
    }

    fn task(&self, assignment: &RoleAssignment, access: AgentAccess, prompt: String) -> AgentTask {
        AgentTask {
            prompt,
            cwd: self.project.to_owned(),
            model: assignment.model.clone(),
            access,
            mode: self.settings.mode,
            use_mcp_servers: access == AgentAccess::CanEdit
                && self.settings.implementers_use_mcp_servers,
        }
    }

    /// Runs one agent until it returns, unless the run is already cancelled.
    fn run_agent(&self, job: &Job) -> Result<String, StepError> {
        self.stop_if_cancelled()?;
        if job.task.prompt.len() > LARGEST_PROMPT_BYTES {
            return Err(RunFailure::PromptTooLarge(job.role).into());
        }
        let (sender, events) = sync_channel(AGENT_EVENTS_CAPACITY);
        let answer = thread::scope(|scope| {
            // The sender moves to the thread, so the channel closes when the agent ends.
            let agent = thread::Builder::new()
                .spawn_scoped(scope, move || {
                    job.agent.run(&job.task, &sender, self.cancel)
                })
                .map_err(|error| no_thread(&error))?;
            self.pass_on(job.role, events);
            Ok::<_, StepError>(agent.join())
        })?;
        let answer = answer.unwrap_or_else(|_| {
            // The agent could not tell its own end.
            self.tell(RunEvent::Agent {
                role: job.role,
                event: AgentEvent::Failed(AgentError::Panicked),
            });
            Err(AgentError::Panicked)
        });
        answer.map_err(|error| failed(job.role, error))
    }

    /// Passes the events of one agent on until it ends. When that is not possible anymore, it drops
    /// the receiver: the permission requests still in the channel are denied, and the agent learns
    /// that nobody is listening.
    fn pass_on(&self, role: Role, events: Receiver<AgentEvent>) {
        for event in events {
            if self.tell(RunEvent::Agent { role, event }) != Delivery::Delivered {
                return;
            }
        }
    }

    /// Waits while the channel is full, until a cancel. When nobody is listening anymore, it cancels the
    /// run: nobody could see what the agents do, or stop them.
    fn tell(&self, event: RunEvent) -> Delivery {
        let delivery = deliver(self.events, event, || self.cancel.is_cancelled());
        if delivery == Delivery::NobodyIsListening {
            self.cancel.cancel();
        }
        delivery
    }

    fn stop_if_cancelled(&self) -> Result<(), StepError> {
        if self.cancel.is_cancelled() {
            return Err(StepError::Cancelled);
        }
        Ok(())
    }
}

/// The error of a snapshot or of a diff made after the agents worked.
fn not_reviewed(error: SnapshotError) -> StepError {
    match error {
        SnapshotError::Cancelled => StepError::Cancelled,
        other => StepError::NotReviewed(ReviewFailure::ProjectNotReadable(other)),
    }
}

/// The system has no resources for one more thread.
fn no_thread(error: &io::Error) -> StepError {
    RunFailure::Other(format!("could not start a thread: {}", error.kind())).into()
}

fn failed(role: Role, error: AgentError) -> StepError {
    AgentFailure { role, error }.into()
}

/// Moves the reviews to `kept`, and leaves what decides the outcome: the verdicts and the failures.
fn keep_reviews(
    reviews: Vec<Result<Review, StepError>>,
    kept: &mut Vec<Review>,
) -> Vec<Result<Verdict, StepError>> {
    reviews
        .into_iter()
        .map(|review| {
            let review = review?;
            let verdict = review.verdict;
            kept.push(review);
            Ok(verdict)
        })
        .collect()
}

/// Joins what the reviewers answered. A reviewer that failed counts as one without a verdict.
///
/// # Errors
///
/// When there is no valid review, or a reviewer did not start: the run was cancelled, or the system has
/// no resources.
fn combine_reviews(
    reviews: Vec<Result<Verdict, StepError>>,
    reviewers_changed_files: bool,
) -> Result<Conclusion, StepError> {
    let mut verdicts = Vec::with_capacity(reviews.len());
    let mut failures = Vec::new();
    for review in reviews {
        match review {
            Ok(verdict) => verdicts.push(verdict),
            Err(StepError::Failed(RunFailure::Agent(failure))) => {
                verdicts.push(Verdict::Missing);
                failures.push(failure);
            }
            Err(error) => return Err(error),
        }
    }

    let failure = match combine_verdicts(&verdicts) {
        _ if reviewers_changed_files => ReviewFailure::ReviewerChangedFiles,
        Verdict::Approved => return Ok(Conclusion::Approved),
        Verdict::Rejected => return Ok(Conclusion::Rejected),
        Verdict::Missing if failures.is_empty() => ReviewFailure::MissingVerdict,
        Verdict::Missing => ReviewFailure::ReviewerFailed(failures),
    };
    Err(StepError::NotReviewed(failure))
}
