//! Everything that the window knows, without drawing anything: it receives what the core tells and what the
//! user does, and decides what the screen shows.
//!
//! There is no Bevy, egui, thread, disk or clock here: the caller gives `now` and what the checks found.

mod checks;
mod correction;
mod desks;
mod introduction;
mod look_draft;
mod notices;
mod outcome;
mod project_choice;
mod requests;
mod settings_file;
mod team;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::mem;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use botbullpen::agents::{AgentEvent, AgentKind, PermissionId, QuotaWindow};
use botbullpen::orchestration::{Role, RunEvent, RunReport, RunSettings, SettingsError, WorkOrder};
use botbullpen::presentation::Message;

pub use checks::{CheckOrder, CheckState, ShownProgram, ShownStatus, WhatToDo};
pub use desks::DeskStatus;
pub(crate) use desks::moment;
pub use introduction::{
    InstallOrder, InstallProgress, InstallRefusal, InstallTask, Introduction, IntroductionStep,
    SetupOrder, SetupRow, SetupState, SignInProgress, WhyNotInstalled,
};
pub use notices::NoticeAction;
pub use outcome::{ListsState, OutcomeKind, OutcomeView, ShownEvidence, ShownReview};
pub use project_choice::ProjectChoice;
pub use settings_file::{SettingsKeeping, SettingsTrouble};

use self::checks::{Checks, PerAgent};
use self::correction::{RejectedWork, RunEnd};
use self::desks::{Desks, proves_work, update_limits};
use self::look_draft::LookDraft;
use self::notices::Notices;
use self::outcome::{EndedRun, RunContext};
use crate::clean_text::{CleanMessage, CleanText};
use crate::messages::MessageLog;
use crate::permission_queue::PermissionQueue;
use crate::texts;
use crate::user_settings::UserSettings;

/// How long the program waits for the agents to end before it offers to close anyway.
const WAIT_BEFORE_FORCE_CLOSE: Duration = Duration::from_secs(10);

/// What the thread of the run tells the window. It has no `Debug`, because the texts of the agents never go
/// to the log.
pub enum BridgeEvent {
    Run(RunEvent),
    /// Always the last one, after every event of the run.
    Ended(Box<RunReport>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// No run yet.
    Idle,
    Running,
    /// The user asked to stop, and the agents are ending.
    Stopping {
        since: Instant,
    },
    Ended,
}

/// What is open beside the office.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Closed,
    Person {
        role: Role,
        tab: PersonTab,
    },
    /// How somebody looks. Only while that person has a draft: see [`OfficeState::open_look`].
    Look {
        role: Role,
        tab: LookTab,
    },
    Result(ResultTab),
    Settings,
    Check,
    /// In the place of the office: it prepares the programs.
    Introduction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonTab {
    Messages,
    Adjustments,
}

/// The parts of a look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LookTab {
    Body,
    Hair,
    Face,
    Clothes,
    Extras,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultTab {
    Diff,
    Plan,
    Reviews,
    /// The answers of the implementers.
    Summary,
}

/// Why "Começar" did nothing. [`texts::start_refusal`] explains it.
#[derive(Clone, PartialEq, Eq)]
pub enum StartRefusal {
    NoProject,
    /// The user is choosing another project, and the run would be in the one of before.
    ChoosingProject,
    /// Also when what a correction has to change is empty.
    EmptyRequest,
    /// Also while a run is stopping.
    AlreadyRunning,
    /// A program that the run may use is being installed.
    Installing,
    /// Without a run, the program only waits for the settings to be saved, and then it closes.
    Closing,
    InvalidTeam(SettingsError),
    /// The folder surely does not serve, for this reason.
    ProjectWithProblem(CleanMessage),
    ProgramWithProblem(AgentKind),
    GitWithProblem,
    /// The user has to accept the notice of this project: see [`OfficeState::accept_notice`].
    NeedsNotice,
}

/// Only the name of the variant and of the agent: the rest may have words from outside.
impl fmt::Debug for StartRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoProject => "NoProject",
            Self::ChoosingProject => "ChoosingProject",
            Self::EmptyRequest => "EmptyRequest",
            Self::AlreadyRunning => "AlreadyRunning",
            Self::Installing => "Installing",
            Self::Closing => "Closing",
            Self::InvalidTeam(_) => "InvalidTeam",
            Self::ProjectWithProblem(_) => "ProjectWithProblem",
            Self::ProgramWithProblem(AgentKind::Claude) => "ProgramWithProblem(Claude)",
            Self::ProgramWithProblem(AgentKind::Gemini) => "ProgramWithProblem(Gemini)",
            Self::ProgramWithProblem(AgentKind::Codex) => "ProgramWithProblem(Codex)",
            Self::GitWithProblem => "GitWithProblem",
            Self::NeedsNotice => "NeedsNotice",
        })
    }
}

/// What the bridge runs. It has no `Debug`, because the request never goes to the log.
pub struct StartOrder {
    pub order: WorkOrder,
    pub project: PathBuf,
    pub team: RunSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAnswer {
    CloseNow,
    /// Closing now would stop the agents, or an installation, in the middle.
    AskFirst,
}

/// The proof that the state already denied what was pending. Only the state makes one, and the handle of the
/// run asks for it to cancel.
#[must_use = "the agents go on until the run is cancelled"]
pub struct CancelRun(());

/// A folder, with its path ready to be drawn.
struct Folder {
    path: PathBuf,
    shown: CleanText,
    /// The last part of the path, or all of it when there is none, as in `C:\`.
    name: CleanText,
}

impl Folder {
    fn new(path: PathBuf) -> Self {
        Self {
            shown: CleanText::of_path(&path),
            // Before the cleaning, because the code of a character has a `\`.
            name: CleanText::of_path(path.file_name().map_or(path.as_path(), Path::new)),
            path,
        }
    }
}

/// What a start takes the place of, to put it back if the run does not begin.
struct BeforeStart {
    phase: Phase,
    panel: Panel,
    desks: Desks,
    ended: Option<EndedRun>,
    record_folder: Option<Folder>,
    /// `None` in a correction, which keeps it in its place.
    rejected: Option<RejectedWork>,
}

/// The state of the whole window.
pub struct OfficeState {
    settings: UserSettings,
    settings_keeping: SettingsKeeping,
    /// The projects whose notice was accepted since the program opened.
    informed_now: HashSet<PathBuf>,
    project: Option<Folder>,
    choice: ProjectChoice,
    /// The text in the bar: a new request, or what a correction has to change.
    request: String,
    phase: Phase,
    /// When the user confirmed to close during a run.
    closing_since: Option<Instant>,
    panel: Panel,
    /// The panel takes the place of the office.
    is_panel_enlarged: bool,
    requests: PermissionQueue,
    /// The tools of the approvals that were delivered in this run. The end of one of them can still come,
    /// and then nothing was allowed.
    approvals: HashMap<PermissionId, CleanText>,
    desks: Desks,
    ended: Option<EndedRun>,
    /// How many runs ended since the program opened.
    ended_runs: u64,
    record_folder: Option<Folder>,
    rejected: Option<RejectedWork>,
    /// Work that the reviewers rejected and that no correction can cover anymore, because an agent worked on
    /// another request over it. It stays until the user chooses another project.
    has_uncovered_rejected_work: bool,
    /// `Some` from the start until an agent begins to work. After that, nothing of the run before is
    /// kept: its diff may be huge.
    before_start: Option<BeforeStart>,
    /// Whether the current run, or the last one, leaves rejected work out of its review.
    is_over_rejected_work: bool,
    notices: Notices,
    checks: Checks,
    limits: PerAgent<Vec<QuotaWindow>>,
    introduction: Option<Introduction>,
    look_drafts: Vec<LookDraft>,
}

impl OfficeState {
    /// The newest recent project is chosen. Only the check of its folder tells whether it still exists.
    #[must_use]
    pub fn new(settings: UserSettings) -> Self {
        let project = settings.recent_projects.first().cloned().map(Folder::new);
        Self {
            settings,
            settings_keeping: SettingsKeeping::default(),
            informed_now: HashSet::new(),
            project,
            choice: ProjectChoice::Nothing,
            request: String::new(),
            phase: Phase::Idle,
            closing_since: None,
            panel: Panel::Closed,
            is_panel_enlarged: false,
            requests: PermissionQueue::default(),
            approvals: HashMap::new(),
            desks: Desks::default(),
            ended: None,
            ended_runs: 0,
            record_folder: None,
            rejected: None,
            has_uncovered_rejected_work: false,
            before_start: None,
            is_over_rejected_work: false,
            notices: Notices::default(),
            checks: Checks::default(),
            limits: PerAgent::default(),
            introduction: None,
            look_drafts: Vec::new(),
        }
    }

    /// Without a run, nothing that arrives counts, and a request that is dropped is denied.
    pub fn receive(&mut self, event: BridgeEvent) {
        if !self.is_running() {
            return;
        }
        match event {
            BridgeEvent::Run(RunEvent::RecordCreated(folder)) => {
                self.record_folder = Some(Folder::new(folder));
            }
            BridgeEvent::Run(RunEvent::Agent { role, event }) => {
                if proves_work(&event) {
                    self.before_start = None;
                    self.desks.mark_started(role);
                }
                self.receive_from_agent(role, event);
            }
            // The report has the same outcome, and comes right after it with the evidence.
            BridgeEvent::Run(RunEvent::Finished(_)) => {}
            BridgeEvent::Ended(report) => self.end_run(*report),
        }
    }

    fn receive_from_agent(&mut self, role: Role, event: AgentEvent) {
        match event {
            AgentEvent::Permission(request) => return self.receive_request(role, request),
            AgentEvent::PermissionEnded(id) => return self.end_request(role, id),
            AgentEvent::Finished | AgentEvent::Failed(_) => self.end_requests_of(role),
            AgentEvent::Quota(ref windows) => {
                if let Some(kind) = self.assignment_of(role).map(|assignment| assignment.agent) {
                    update_limits(self.limits.of_mut(kind), windows);
                }
            }
            _ => {}
        }
        self.desks.receive(role, &event);
    }

    /// Starts what is in the bar. The run exists from here on, so a second click starts nothing: the caller
    /// has to give the order to the bridge, or tell [`start_failed`](Self::start_failed).
    ///
    /// # Errors
    ///
    /// The first reason why it cannot start. Then nothing changed.
    pub fn start(&mut self) -> Result<StartOrder, StartRefusal> {
        let project = self.check_start()?;
        let start = StartOrder {
            order: self.work_order(),
            project,
            team: self.settings.team.clone(),
        };
        self.is_over_rejected_work = self.leaves_rejected_work_out();
        let rejected = if self.is_correcting() {
            None
        } else {
            self.rejected.take()
        };
        self.before_start = Some(BeforeStart {
            phase: mem::replace(&mut self.phase, Phase::Running),
            panel: self.panel,
            desks: mem::take(&mut self.desks),
            ended: self.ended.take(),
            record_folder: self.record_folder.take(),
            rejected,
        });
        self.approvals.clear();
        self.notices.forget_the_ones_of_the_last_run();
        if matches!(self.panel, Panel::Result(_)) {
            self.close_panel();
        }
        Ok(start)
    }

    fn check_start(&self) -> Result<PathBuf, StartRefusal> {
        if self.is_running() {
            return Err(StartRefusal::AlreadyRunning);
        }
        if self.is_closing() {
            return Err(StartRefusal::Closing);
        }
        if self.is_installing() {
            return Err(StartRefusal::Installing);
        }
        if !matches!(self.choice, ProjectChoice::Nothing) {
            return Err(StartRefusal::ChoosingProject);
        }
        let project = self.project().ok_or(StartRefusal::NoProject)?.to_owned();
        if self.request.trim().is_empty() {
            return Err(StartRefusal::EmptyRequest);
        }
        let team = &self.settings.team;
        team.validate().map_err(StartRefusal::InvalidTeam)?;
        let agents = [&team.orchestrator]
            .into_iter()
            .chain(&team.implementers)
            .chain(&team.reviewers)
            .map(|assignment| assignment.agent);
        if let Some(refusal) = self.checks.refusal(agents) {
            return Err(refusal);
        }
        // The last one, so that the user is only asked when the run can start.
        if !self.knows_the_notice(&project) {
            return Err(StartRefusal::NeedsNotice);
        }
        Ok(project)
    }

    /// Why [`start`](Self::start) would do nothing now, for the screen to tell it before the click. `None` when
    /// it would start. [`StartRefusal::NeedsNotice`] is not a problem: the click asks the question.
    #[must_use]
    pub fn start_refusal(&self) -> Option<StartRefusal> {
        self.check_start().err()
    }

    /// The run could not begin. Goes back to where it was, with the message on the screen.
    pub fn start_failed(&mut self, reason: Message) {
        if let Some(before) = self.before_start.take() {
            self.phase = before.phase;
            self.desks = before.desks;
            self.ended = before.ended;
            self.record_folder = before.record_folder;
            if before.rejected.is_some() {
                self.rejected = before.rejected;
            }
            self.set_panel(before.panel);
        }
        self.notices
            .add(CleanMessage::quoting_words(reason).after(texts::COULD_NOT_START));
    }

    fn end_run(&mut self, report: RunReport) {
        let RunReport {
            outcome,
            evidence,
            baseline,
        } = report;
        let before = self.before_start.take();
        // The end of the run already tells that nobody waits for them.
        self.requests.deny_all();
        self.desks.end_run();
        self.ended_runs += 1;
        let ended = EndedRun::new(
            self.ended_runs,
            &outcome,
            &evidence,
            RunContext {
                project: self.project().map_or_default(Path::to_owned),
                desks: &self.desks,
                team: &self.settings.team,
                is_correction: self.is_correcting(),
                is_over_rejected_work: self.is_over_rejected_work,
            },
        );
        self.keep_rejected_work(RunEnd {
            kind: ended.view.kind,
            reviews: &ended.evidence.reviews,
            baseline,
            untouched: before.and_then(|before| before.rejected),
        });
        self.phase = Phase::Ended;
        let panel = Panel::Result(ended.first_tab());
        self.ended = Some(ended);
        self.set_panel(panel);
    }

    /// Denies what is pending and asks the agents to end. Without a run it changes nothing, and the order to
    /// cancel is harmless.
    pub fn stop(&mut self, now: Instant) -> CancelRun {
        if self.phase == Phase::Running {
            self.phase = Phase::Stopping { since: now };
            self.deny_requests_by_the_stop();
        }
        CancelRun(())
    }

    /// The user asked to close the window.
    #[must_use]
    pub fn close_requested(&self) -> CloseAnswer {
        if self.is_running() || self.is_installing() {
            CloseAnswer::AskFirst
        } else {
            CloseAnswer::CloseNow
        }
    }

    /// The user confirmed. The window closes when [`should_close`](Self::should_close) says so.
    pub fn confirm_close(&mut self, now: Instant) -> CancelRun {
        self.closing_since.get_or_insert(now);
        self.cancel_installation();
        self.stop(now)
    }

    /// Something stopped the window from closing, and the user has to see it.
    pub fn stay_open(&mut self) {
        self.closing_since = None;
    }

    /// Whether to offer closing before the agents, or an installation, end: they are taking too long since the user
    /// confirmed.
    #[must_use]
    pub fn can_force_close(&self, now: Instant) -> bool {
        (self.is_running() || self.is_installing())
            && self.closing_since.is_some_and(|since| {
                now.saturating_duration_since(since) >= WAIT_BEFORE_FORCE_CLOSE
            })
    }

    /// The user confirmed to close, and the window is waiting for the agents.
    #[must_use]
    pub fn is_closing(&self) -> bool {
        self.closing_since.is_some()
    }

    /// The user confirmed to close, no agent works anymore, and nothing that prepares a program is left behind.
    #[must_use]
    pub fn should_close(&self) -> bool {
        let is_busy = self.is_running() || self.is_installing() || self.is_waiting_for_a_sign_in();
        self.closing_since.is_some() && !is_busy
    }

    #[must_use]
    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// Also while it is stopping. Meanwhile the team, the project and the bar are locked.
    #[must_use]
    pub fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Running | Phase::Stopping { .. })
    }

    #[must_use]
    pub fn request(&self) -> &str {
        &self.request
    }

    /// The text of the bar, for the user to edit. `None` during a run.
    pub fn request_mut(&mut self) -> Option<&mut String> {
        (!self.is_running()).then_some(&mut self.request)
    }

    #[must_use]
    pub fn status_of(&self, role: Role) -> DeskStatus {
        if self.requests.has_request_of(role) {
            DeskStatus::NeedsYou
        } else {
            self.desks.status_of(role)
        }
    }

    /// Whether an agent of this kind is in the middle of its work.
    #[must_use]
    pub fn is_working(&self, kind: AgentKind) -> bool {
        self.roles().into_iter().any(|role| {
            let has_this_agent = self
                .assignment_of(role)
                .is_some_and(|assignment| assignment.agent == kind);
            // The desk itself, because one that needs the user is also working.
            has_this_agent && self.desks.status_of(role) == DeskStatus::Working
        })
    }

    /// The messages of the current run, or of the last one. `None` when there is none.
    #[must_use]
    pub fn messages_of(&self, role: Role) -> Option<&MessageLog> {
        self.desks.messages_of(role)
    }

    /// How the last run ended, always with the lists of what nobody reviewed. `None` during a run.
    #[must_use]
    pub fn outcome_view(&self) -> Option<&OutcomeView> {
        self.ended.as_ref().map(|ended| &ended.view)
    }

    /// Another one for each result, so that the screen never takes what it kept of one for the next.
    #[must_use]
    pub fn result_number(&self) -> Option<u64> {
        self.ended.as_ref().map(|ended| ended.number)
    }

    /// The tab that the result opens with, for the way back to it. `None` when there is no result.
    #[must_use]
    pub fn first_result_tab(&self) -> Option<ResultTab> {
        self.ended.as_ref().map(EndedRun::first_tab)
    }

    /// What the tabs of the result show.
    #[must_use]
    pub fn evidence(&self) -> Option<&ShownEvidence> {
        self.ended.as_ref().map(|ended| &ended.evidence)
    }

    /// The folder with the record of the current run, or of the last one, to open it.
    #[must_use]
    pub fn record_folder(&self) -> Option<&Path> {
        self.record_folder
            .as_ref()
            .map(|folder| folder.path.as_path())
    }

    /// The same folder, to draw.
    #[must_use]
    pub fn record_folder_text(&self) -> Option<&CleanText> {
        self.record_folder.as_ref().map(|folder| &folder.shown)
    }

    #[must_use]
    pub fn panel(&self) -> Panel {
        self.panel
    }

    /// Opens a panel that the user chose. One that has nothing to show does not open.
    pub fn show_panel(&mut self, panel: Panel) {
        let has_content = match panel {
            Panel::Person { role, .. } => self.assignment_of(role).is_some(),
            Panel::Look { role, .. } => self.drafted_look(role).is_some(),
            Panel::Result(_) => self.ended.is_some(),
            Panel::Closed | Panel::Settings | Panel::Check => true,
            Panel::Introduction => self.introduction.is_some(),
        };
        if has_content {
            self.set_panel(panel);
        }
    }

    #[must_use]
    pub fn is_panel_enlarged(&self) -> bool {
        self.is_panel_enlarged
    }

    /// It stays until the panel closes, whatever is open in it.
    pub fn enlarge_panel(&mut self, is_enlarged: bool) {
        self.is_panel_enlarged = is_enlarged && self.panel != Panel::Closed;
    }

    pub fn close_panel(&mut self) {
        self.set_panel(Panel::Closed);
    }

    /// The user clicked on a desk. Before the first run there are no messages to see.
    pub fn open_person(&mut self, role: Role) {
        let tab = if self.phase == Phase::Idle {
            PersonTab::Adjustments
        } else {
            PersonTab::Messages
        };
        self.show_panel(Panel::Person { role, tab });
    }

    /// Whether the desk offers to choose another agent, because the one of the role has no usage left.
    #[must_use]
    pub fn offers_another_agent(&self, role: Role) -> bool {
        matches!(self.desks.status_of(role), DeskStatus::LimitReached { .. })
    }

    /// Opens the adjustments of the role. The choice is the user's.
    pub fn choose_another_agent(&mut self, role: Role) {
        self.show_panel(Panel::Person {
            role,
            tab: PersonTab::Adjustments,
        });
    }

    /// The only place that changes the panel. A request that is not on it cannot be allowed.
    fn set_panel(&mut self, panel: Panel) {
        if self.panel == Panel::Introduction && panel != Panel::Introduction {
            // Finished or left, whatever the way out was: it does not open by itself again.
            self.settings.is_introduction_unfinished = false;
        }
        self.panel = panel;
        if panel == Panel::Closed {
            self.is_panel_enlarged = false;
        }
        if !self.panel_shows_current_request() {
            self.requests.put_away();
        }
    }
}
