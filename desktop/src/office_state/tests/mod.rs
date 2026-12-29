//! What the user and the core can cause, one event at a time. The helpers of every group are here.

mod checks;
mod correction;
mod desks;
mod introduction;
mod look_draft;
mod outcome;
mod panel;
mod permissions;
mod project;
mod run;
mod settings_file;
mod team;

use std::collections::BTreeSet;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

use botbullpen::agents::{
    Agent, AgentError, AgentEvent, AgentTask, CancelToken, Decision, PermissionId,
    PermissionRequest,
};
use botbullpen::orchestration::{
    Baseline, Evidence, GitChange, NotShown, NotShownReason, Review, Role, RunEvent, RunOutcome,
    RunReport, RunSettings, Unreviewed, Verdict, WorkOrder, run_sequence,
};

use super::*;
use crate::clean_text::CleanMessage;
use crate::messages::Entry;
use crate::permission_queue::Answered;
use crate::test_folder::TestFolder;
use crate::user_settings::UserSettings;

const ORCHESTRATOR: Role = Role::Orchestrator;
const IMPLEMENTER: Role = Role::Implementer(1);
const REVIEWER: Role = Role::Reviewer(1);

const REQUEST: &str = "Crie a página de contato.";
const PROJECT: &str = "C:/projects/site";
const NO_MESSAGES: [&str; 0] = [];

/// The same clock for a whole test: the moment that is some milliseconds after its start.
fn test_clock() -> impl Fn(u64) -> Instant {
    let start = Instant::now();
    move |milliseconds| start + Duration::from_millis(milliseconds)
}

/// An office that can start: a project whose notice was accepted, and a request in the bar.
fn ready_office() -> OfficeState {
    ready_office_with(RunSettings::default())
}

fn ready_office_with(team: RunSettings) -> OfficeState {
    let mut office = OfficeState::new(UserSettings {
        team,
        informed_projects: vec![PathBuf::from(PROJECT)],
        ..UserSettings::default()
    });
    office.choose_project(PathBuf::from(PROJECT));
    write_request(&mut office, REQUEST);
    office
}

fn running_office() -> OfficeState {
    let mut office = ready_office();
    begin(&mut office);
    office
}

fn team_with(implementers: usize, reviewers: usize) -> RunSettings {
    let one = RunSettings::default();
    RunSettings {
        implementers: vec![one.implementers[0].clone(); implementers],
        reviewers: vec![one.reviewers[0].clone(); reviewers],
        ..one
    }
}

fn write_request(office: &mut OfficeState, text: &str) {
    text.clone_into(office.request_mut().expect("the bar is not locked"));
}

fn begin(office: &mut OfficeState) -> StartOrder {
    office
        .start()
        .unwrap_or_else(|refusal| panic!("it should start: {refusal:?}"))
}

fn refusal(office: &mut OfficeState) -> Option<StartRefusal> {
    office.start().err()
}

fn send(office: &mut OfficeState, role: Role, event: AgentEvent) {
    office.receive(BridgeEvent::Run(RunEvent::Agent { role, event }));
}

fn send_started(office: &mut OfficeState, role: Role) {
    send(office, role, AgentEvent::Started { model: None });
}

fn send_text(office: &mut OfficeState, role: Role, text: &str) {
    send(office, role, AgentEvent::Text(text.to_owned()));
}

fn end(office: &mut OfficeState, outcome: RunOutcome) {
    end_with(office, outcome, Evidence::default(), None);
}

fn end_with(
    office: &mut OfficeState,
    outcome: RunOutcome,
    evidence: Evidence,
    baseline: Option<Baseline>,
) {
    office.receive(BridgeEvent::Ended(Box::new(RunReport {
        outcome,
        evidence,
        baseline,
    })));
}

fn approved() -> RunOutcome {
    RunOutcome::Approved(Unreviewed::default())
}

/// One item in each list of what nobody reviewed.
fn unreviewed_items() -> Unreviewed {
    Unreviewed {
        not_shown: BTreeSet::from([NotShown {
            path: "logo\u{202e}.png".to_owned(),
            reason: NotShownReason::Binary,
        }]),
        git_changes: BTreeSet::from([GitChange::Setting("core.hooksPath".to_owned())]),
    }
}

fn review(reviewer: usize, text: &str, verdict: Verdict) -> Review {
    Review {
        reviewer,
        text: text.to_owned(),
        verdict,
    }
}

fn evidence_with(reviews: Vec<Review>) -> Evidence {
    Evidence {
        reviews,
        ..Evidence::default()
    }
}

/// What the agent of a request sees.
struct Asking {
    id: PermissionId,
    decision: Receiver<Decision>,
}

impl Asking {
    fn still_waits(&self) -> bool {
        self.decision.try_recv() == Err(TryRecvError::Empty)
    }

    fn received(&self, decision: Decision) -> bool {
        self.decision.try_recv() == Ok(decision)
    }

    /// It was denied, or its answer was dropped, which the agents take as a denial.
    fn was_not_allowed(&self) -> bool {
        matches!(
            self.decision.try_recv(),
            Ok(Decision::Deny) | Err(TryRecvError::Disconnected)
        )
    }
}

fn ask(office: &mut OfficeState, role: Role) -> Asking {
    let (reply, decision) = sync_channel(1);
    let request = PermissionRequest::new("Bash".to_owned(), "cargo test".to_owned(), reply);
    let id = request.id;
    send(office, role, AgentEvent::Permission(request));
    Asking { id, decision }
}

/// What the window does with a request that the user reads and then allows, in one second from `now`.
fn read_and_allow(office: &mut OfficeState, id: PermissionId, now: Instant) -> Option<Answered> {
    office.requests_visible_again();
    office.request_shown(id, true, now);
    let click = now + Duration::from_secs(1);
    office.allow_pressed(id, click);
    office.allow_released(id, click)
}

fn notice_text(office: &OfficeState) -> Option<&str> {
    office.notice().map(CleanMessage::text)
}

/// Each entry as `kind: words`, with what is from outside after a bar.
fn messages_of(office: &OfficeState, role: Role) -> Vec<String> {
    office
        .messages_of(role)
        .into_iter()
        .flat_map(MessageLog::entries)
        .map(|entry| match entry {
            Entry::Program(message) => format!("program: {}", joined(message)),
            Entry::Agent(text) => format!("agent: {}", text.as_str()),
            Entry::Tool { name, summary } => {
                format!("tool: {} | {}", name.as_str(), summary.as_str())
            }
        })
        .collect()
}

fn joined(message: &CleanMessage) -> String {
    match message.quote() {
        Some(quote) => format!("{} | {}", message.text(), quote.as_str()),
        None => message.text().to_owned(),
    }
}

/// An agent that never answers, so that a run ends right after its first snapshot.
struct FailingAgent;

impl Agent for FailingAgent {
    fn run(
        &self,
        _task: &AgentTask,
        _events: &SyncSender<AgentEvent>,
        _cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        Err(AgentError::ExitedEarly)
    }
}

/// A real one, because only a run makes it: in a new repository that is deleted at once.
pub(crate) fn new_baseline() -> Baseline {
    let folder = TestFolder::new();
    create_repository(folder.path());
    let (sender, _events) = sync_channel(16);
    let order = WorkOrder::New {
        request: REQUEST.to_owned(),
    };
    run_sequence(
        &order,
        folder.path(),
        &RunSettings::default(),
        &|_| Arc::new(FailingAgent),
        &sender,
        &CancelToken::new(),
    )
    .baseline
    .expect("the first snapshot was taken")
}

fn create_repository(folder: &Path) {
    let mut command = Command::new("git");
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let status = command
        .args(["init", "--quiet"])
        .current_dir(folder)
        .status()
        .expect("git should start");
    assert!(status.success());
}

/// Two baselines are the same when they have the same snapshots, whose folders have unique names.
fn is_same_baseline(one: &Baseline, other: &Baseline) -> bool {
    format!("{one:?}") == format!("{other:?}")
}
