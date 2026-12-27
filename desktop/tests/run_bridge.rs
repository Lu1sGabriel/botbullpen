//! Runs the real sequence through the bridge, with scripted agents in real Git repositories.

// Clippy only takes the helpers of this package for test code when it is said here.
#![cfg(test)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{
    Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError, channel, sync_channel,
};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use botbullpen::agents::{
    Agent, AgentAccess, AgentError, AgentEvent, AgentKind, AgentTask, CancelToken, Decision,
    PermissionRequest,
};
use botbullpen::orchestration::{
    AgentFailure, Role, RunEvent, RunFailure, RunOutcome, RunReport, RunSettings, Unreviewed,
    WorkOrder,
};
use botbullpen_desktop::agent_factory::{AgentFactory, FindAgents, MissingAgent, real_agents};
use botbullpen_desktop::office_state::{
    BridgeEvent, CancelRun, DeskStatus, OfficeState, OutcomeKind, StartOrder,
};
use botbullpen_desktop::permission_queue::Answered;
use botbullpen_desktop::run_bridge::{Background, JobPanicked, RunHandle};
use botbullpen_desktop::user_settings::UserSettings;

#[expect(
    dead_code,
    reason = "part of the Git repository helper is for the tests of the core"
)]
#[path = "../../tests/common/mod.rs"]
mod common;
#[expect(
    dead_code,
    reason = "only the window of the demonstration keeps settings"
)]
#[path = "../examples/demo_agents/mod.rs"]
mod demo_agents;

use common::{TemporaryFolder, TemporaryRepository};
use demo_agents::abandoned_folders::delete_abandoned_folders;
use demo_agents::{DemoProject, Pace};

/// Only stops a test that would hang.
const DEADLINE: Duration = Duration::from_secs(60);
/// How many events wait for a window that does not read.
const WAITING_EVENTS: usize = 256;
const REQUEST: &str = "add a greeting";

const ORCHESTRATOR: Role = Role::Orchestrator;
const REVIEWER: Role = Role::Reviewer(1);

type Answer = Result<String, AgentError>;

/// One call to an agent, as its script sees it.
struct Call<'a> {
    role: Role,
    task: &'a AgentTask,
    events: &'a SyncSender<AgentEvent>,
    cancel: &'a CancelToken,
}

impl Call<'_> {
    fn say(&self, text: &str) {
        // Nobody may be listening, which is not a problem of the agent.
        let _ = self.events.send(AgentEvent::Text(text.to_owned()));
    }

    fn ask(&self) -> Receiver<Decision> {
        let (reply, decision) = sync_channel(1);
        let request = PermissionRequest::new("Bash".to_owned(), "rm".to_owned(), reply);
        let _ = self.events.send(AgentEvent::Permission(request));
        decision
    }

    /// Says nothing until the cancel.
    fn wait_for_cancel(&self) -> Answer {
        while !self.cancel.is_cancelled() {
            thread::yield_now();
        }
        Err(AgentError::Cancelled)
    }
}

/// Talks until nobody listens anymore.
fn talk_without_end(call: &Call) -> Answer {
    while call
        .events
        .send(AgentEvent::Text("again".to_owned()))
        .is_ok()
    {}
    Err(AgentError::Cancelled)
}

/// Each role says who it is, and does its part.
#[expect(
    clippy::unnecessary_wraps,
    reason = "it is a script, and other scripts can fail"
)]
fn succeed(call: &Call) -> Answer {
    call.say(&call.role.to_string());
    let answer = match call.role {
        Role::Orchestrator => "1. write the greeting",
        Role::Implementer(_) => {
            fs::write(call.task.cwd.join("greeting.txt"), "hello\n").unwrap();
            "done"
        }
        Role::Reviewer(_) => "looks good\nAPROVADO",
    };
    Ok(answer.to_owned())
}

struct ScriptedAgent<Script> {
    kind: AgentKind,
    script: Arc<Script>,
}

impl<Script: Fn(&Call) -> Answer + Send + Sync> Agent for ScriptedAgent<Script> {
    fn run(
        &self,
        task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        cancel: &CancelToken,
    ) -> Answer {
        // The default team: Claude plans and implements, and Gemini reviews.
        let role = match (self.kind, task.access) {
            (AgentKind::Gemini, _) => REVIEWER,
            (AgentKind::Claude, AgentAccess::CanEdit) => Role::Implementer(1),
            (AgentKind::Claude, AgentAccess::ReadOnly) => ORCHESTRATOR,
            (AgentKind::Codex, _) => panic!("Codex is not in the default team"),
        };
        (self.script)(&Call {
            role,
            task,
            events,
            cancel,
        })
    }
}

fn scripted<Script>(script: Script) -> FindAgents
where
    Script: Fn(&Call) -> Answer + Send + Sync + 'static,
{
    let script = Arc::new(script);
    let factory: AgentFactory = Arc::new(move |kind| {
        Arc::new(ScriptedAgent {
            kind,
            script: Arc::clone(&script),
        })
    });
    Box::new(|| Ok(factory))
}

fn new_repository() -> TemporaryRepository {
    let repository = TemporaryRepository::new();
    repository.write("readme.txt", "committed\n");
    repository.commit_everything();
    repository
}

fn order_in(project: &Path) -> StartOrder {
    StartOrder {
        order: WorkOrder::New {
            request: REQUEST.to_owned(),
        },
        project: project.to_owned(),
        team: RunSettings::default(),
    }
}

/// Only the state makes one.
fn cancel_order() -> CancelRun {
    OfficeState::new(UserSettings::default()).stop(Instant::now())
}

fn failed(role: Role, error: AgentError) -> RunOutcome {
    run_failed(RunFailure::Agent(AgentFailure { role, error }))
}

fn run_failed(failure: RunFailure) -> RunOutcome {
    RunOutcome::Failed(failure, Unreviewed::default())
}

/// A window that looks at the events only when it is woken.
struct Window {
    handle: RunHandle,
    /// It closes when the thread of the bridge ends.
    wakes: Receiver<()>,
}

impl Window {
    fn open(project: &Path, agents: FindAgents) -> Self {
        Self::open_with(order_in(project), agents)
    }

    fn open_with(order: StartOrder, agents: FindAgents) -> Self {
        let (wake, wakes) = channel();
        let handle = RunHandle::start(order, agents, waker(wake)).unwrap();
        Self { handle, wakes }
    }

    /// `None` when the bridge ended and nothing is left.
    fn next(&self) -> Option<BridgeEvent> {
        loop {
            if let Some(event) = self.handle.next_event() {
                return Some(event);
            }
            if !self.is_woken() {
                return self.handle.next_event();
            }
        }
    }

    /// `false` when the bridge ended.
    fn is_woken(&self) -> bool {
        is_woken(&self.wakes)
    }

    fn wait_until_the_channel_is_full(&self) {
        for _ in 0..WAITING_EVENTS {
            assert!(self.is_woken(), "the run ended before");
        }
    }

    /// The events of the run and its report, which has to come once and last.
    fn finish(self) -> (Vec<RunEvent>, RunReport) {
        let mut events = Vec::new();
        let report = loop {
            match self.next().expect("the end of the run") {
                BridgeEvent::Run(event) => events.push(event),
                BridgeEvent::Ended(report) => break *report,
            }
        };
        assert!(self.next().is_none(), "something came after the end");
        (events, report)
    }

    fn outcome(self) -> RunOutcome {
        self.finish().1.outcome
    }
}

fn waker(wake: Sender<()>) -> impl Fn() + Send + 'static {
    move || {
        // The test may have ended.
        let _ = wake.send(());
    }
}

fn is_woken(wakes: &Receiver<()>) -> bool {
    match wakes.recv_timeout(DEADLINE) {
        Ok(()) => true,
        Err(RecvTimeoutError::Disconnected) => false,
        Err(RecvTimeoutError::Timeout) => panic!("the bridge should not hang"),
    }
}

fn wait_for_the_end_of_the_bridge(wakes: &Receiver<()>) {
    while is_woken(wakes) {}
}

fn name_of(event: &RunEvent) -> String {
    match event {
        RunEvent::RecordCreated(_) => "record".to_owned(),
        RunEvent::Agent {
            role,
            event: AgentEvent::Text(text),
        } => format!("{role} says {text}"),
        RunEvent::Agent { role, .. } => format!("{role} does something else"),
        RunEvent::Finished(_) => "finished".to_owned(),
    }
}

#[test]
fn a_run_gives_its_events_in_order_and_then_its_end() {
    let repository = new_repository();
    let window = Window::open(repository.path(), scripted(succeed));

    let (events, report) = window.finish();

    let names: Vec<_> = events.iter().map(name_of).collect();
    assert_eq!(
        names,
        [
            "record",
            "orchestrator says orchestrator",
            "implementer 1 says implementer 1",
            "reviewer 1 says reviewer 1",
            "finished",
        ]
    );
    assert_eq!(report.outcome, RunOutcome::Approved(Unreviewed::default()));
    assert!(report.evidence.diff.is_some());
    assert!(report.baseline.is_some());
}

#[test]
fn each_event_is_there_when_the_window_is_woken_for_it() {
    let repository = new_repository();
    let window = Window::open(repository.path(), scripted(succeed));
    let mut is_ended = false;

    while window.is_woken() {
        let event = window.handle.next_event().expect("one event for each wake");
        is_ended = matches!(event, BridgeEvent::Ended(_));
    }

    assert!(is_ended, "the last wake is for the end");
    assert!(window.handle.next_event().is_none());
}

/// Clicks on "Permitir" as the window does. Each call needs a later `now`.
fn allow_current_request(office: &mut OfficeState, now: Instant) -> Option<Answered> {
    let id = office.current_request()?.id;
    let ready = now + Duration::from_secs(1);
    office.requests_visible_again();
    office.request_shown(id, true, now);
    office.allow_pressed(id, ready);
    office.allow_released(id, ready)
}

#[test]
fn an_answer_given_in_the_window_reaches_the_agent() {
    let repository = new_repository();
    let mut office = OfficeState::new(UserSettings {
        recent_projects: vec![repository.path().to_owned()],
        ..UserSettings::default()
    });
    office.accept_notice();
    REQUEST.clone_into(office.request_mut().unwrap());
    let order = office.start().unwrap();
    let (tell_decision, decision) = channel();
    let window = Window::open_with(
        order,
        scripted(move |call| {
            if call.role == ORCHESTRATOR {
                let decision = call.ask().recv_timeout(DEADLINE);
                tell_decision.send(decision).unwrap();
            }
            succeed(call)
        }),
    );

    let mut answers = Vec::new();
    while let Some(event) = window.next() {
        office.receive(event);
        answers.extend(allow_current_request(&mut office, Instant::now()));
    }

    assert_eq!(answers, [Answered::Allowed]);
    assert_eq!(decision.recv_timeout(DEADLINE), Ok(Ok(Decision::Allow)));
    let outcome = office.outcome_view().map(|outcome| outcome.kind);
    assert_eq!(outcome, Some(OutcomeKind::Approved));
}

#[test]
fn a_cancel_ends_the_run_of_a_window_that_stopped_reading() {
    let repository = new_repository();
    let (tell_decision, decision) = channel();
    let window = Window::open(
        repository.path(),
        scripted(move |call| {
            let pending = call.ask();
            let answer = talk_without_end(call);
            tell_decision.send(pending).unwrap();
            answer
        }),
    );
    window.wait_until_the_channel_is_full();

    window.handle.cancel(cancel_order());
    let pending = decision.recv_timeout(DEADLINE).expect("the agent ends");
    let reads_again = Instant::now();
    let (events, report) = window.finish();

    assert!(reads_again.elapsed() < Duration::from_secs(10));
    assert_eq!(report.outcome, RunOutcome::Stopped);
    assert!(events.len() >= WAITING_EVENTS);
    // The request was only in the events, and nobody answered it.
    drop(events);
    assert!(pending.recv_timeout(DEADLINE).is_err());
}

#[test]
fn the_end_waits_for_room_when_every_event_fits_and_it_does_not() {
    let repository = new_repository();
    let window = Window::open(
        repository.path(),
        scripted(|call| {
            // The creation of the record and the end of the sequence are the other two.
            for _ in 0..WAITING_EVENTS - 2 {
                call.say("one more");
            }
            Err(AgentError::ExitedEarly)
        }),
    );
    window.wait_until_the_channel_is_full();

    // It only gives time to an end that would be lost: a slow bridge passes here too.
    let wake = window.wakes.recv_timeout(Duration::from_millis(500));
    assert_eq!(wake, Err(RecvTimeoutError::Timeout));
    let (events, report) = window.finish();

    assert_eq!(events.len(), WAITING_EVENTS);
    assert_eq!(
        report.outcome,
        failed(ORCHESTRATOR, AgentError::ExitedEarly)
    );
}

#[test]
fn a_dropped_handle_ends_a_silent_agent_without_waiting_for_it() {
    let repository = new_repository();
    let (tell_start, start) = channel();
    let (open_gate, gate) = channel::<()>();
    let gate = Mutex::new(gate);
    let (tell_end, end) = channel();
    let window = Window::open(
        repository.path(),
        scripted(move |call| {
            tell_start.send(()).unwrap();
            let answer = call.wait_for_cancel();
            // As a real agent, it still takes a while to end.
            let was_opened = gate.lock().unwrap().recv_timeout(DEADLINE).is_ok();
            tell_end.send(was_opened).unwrap();
            answer
        }),
    );
    start.recv_timeout(DEADLINE).unwrap();
    let Window { handle, wakes } = window;

    drop(handle);

    open_gate
        .send(())
        .expect("the drop did not wait for the agent");
    assert_eq!(end.recv_timeout(DEADLINE), Ok(true));
    wait_for_the_end_of_the_bridge(&wakes);
}

#[test]
fn a_dropped_handle_denies_a_request_that_nobody_read() {
    let repository = new_repository();
    let (tell_decision, decision) = channel();
    let window = Window::open(
        repository.path(),
        scripted(move |call| {
            tell_decision.send(call.ask()).unwrap();
            call.wait_for_cancel()
        }),
    );
    let pending = decision.recv_timeout(DEADLINE).unwrap();
    // The creation of the record, and the request.
    assert!(window.is_woken() && window.is_woken());
    assert_eq!(pending.try_recv(), Err(TryRecvError::Empty));

    drop(window.handle);

    // An agent takes a reply that is dropped for a denial.
    assert_eq!(
        pending.recv_timeout(DEADLINE),
        Err(RecvTimeoutError::Disconnected)
    );
}

#[test]
fn a_dropped_handle_ends_the_run_also_with_a_full_channel() {
    let repository = new_repository();
    let window = Window::open(repository.path(), scripted(talk_without_end));
    window.wait_until_the_channel_is_full();
    let Window { handle, wakes } = window;

    drop(handle);

    wait_for_the_end_of_the_bridge(&wakes);
}

fn program_not_found(kind: AgentKind) -> MissingAgent {
    MissingAgent {
        kind,
        error: AgentError::ProgramNotFound,
    }
}

#[test]
fn a_missing_program_ends_the_run() {
    let repository = new_repository();
    let window = Window::open(
        repository.path(),
        Box::new(|| Err(program_not_found(AgentKind::Gemini))),
    );

    let (events, report) = window.finish();

    assert!(events.is_empty());
    assert_eq!(
        report.outcome,
        failed(REVIEWER, AgentError::ProgramNotFound)
    );
}

/// The same reasons as in the check of the programs.
#[test]
fn only_a_search_blames_a_missing_project() {
    let folder = TemporaryFolder::new();
    let gone = folder.path().join("gone");
    let outcome_with = |claude_path: Option<PathBuf>| {
        let settings = UserSettings {
            claude_path,
            ..UserSettings::default()
        };
        let project = gone.clone();
        let agents = Box::new(move || real_agents(&settings, &project));
        Window::open(&gone, agents).outcome()
    };

    assert_eq!(
        outcome_with(None),
        failed(ORCHESTRATOR, AgentError::FolderNotFound)
    );
    // The user chose it, so the project does not matter.
    assert_eq!(
        outcome_with(Some(gone.join("claude.exe"))),
        failed(ORCHESTRATOR, AgentError::ProgramNotFound)
    );
}

#[test]
fn a_stop_during_the_search_of_the_agents_ends_as_stopped() {
    for found in [true, false] {
        let repository = new_repository();
        let (open_gate, gate) = channel::<()>();
        let window = Window::open(
            repository.path(),
            Box::new(move || {
                gate.recv_timeout(DEADLINE).unwrap();
                if found {
                    scripted(succeed)()
                } else {
                    Err(program_not_found(AgentKind::Claude))
                }
            }),
        );

        window.handle.cancel(cancel_order());
        open_gate.send(()).unwrap();

        assert_eq!(window.outcome(), RunOutcome::Stopped, "found: {found}");
    }
}

fn panicked_run() -> RunOutcome {
    run_failed(RunFailure::Other(
        "the thread of the run panicked".to_owned(),
    ))
}

#[test]
fn a_panic_of_the_sequence_ends_the_run() {
    let repository = new_repository();
    // The sequence calls it, out of any agent.
    let factory: AgentFactory = Arc::new(|_| panic!("expected in the output"));
    let window = Window::open(repository.path(), Box::new(|| Ok(factory)));

    assert_eq!(window.outcome(), panicked_run());
}

#[test]
fn a_panic_in_the_search_of_the_agents_ends_the_run() {
    let repository = new_repository();
    let window = Window::open(
        repository.path(),
        Box::new(|| panic!("expected in the output")),
    );

    assert_eq!(window.outcome(), panicked_run());
}

#[test]
fn an_agent_that_panics_ends_the_run() {
    let repository = new_repository();
    let window = Window::open(
        repository.path(),
        scripted(|_| panic!("expected in the output")),
    );

    assert_eq!(window.outcome(), failed(ORCHESTRATOR, AgentError::Panicked));
}

#[test]
fn a_wake_that_panics_loses_no_event() {
    let repository = new_repository();
    let (wake, wakes) = channel();
    let wake = waker(wake);
    let handle = RunHandle::start(order_in(repository.path()), scripted(succeed), move || {
        wake();
        panic!("expected in the output");
    })
    .unwrap();

    let (events, report) = Window { handle, wakes }.finish();

    assert_eq!(events.len(), 5);
    assert_eq!(report.outcome, RunOutcome::Approved(Unreviewed::default()));
}

/// Waits for the thread of the job to end.
fn result_of<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> (Background<T>, Option<Result<T, JobPanicked>>) {
    let (wake, wakes) = channel();
    let background = Background::start(job, waker(wake)).unwrap();
    assert!(is_woken(&wakes), "one wake for the result");
    assert!(!is_woken(&wakes), "only one");
    let result = background.take();
    (background, result)
}

#[test]
fn a_background_job_gives_its_result_once() {
    let (background, result) = result_of(|| "checked");

    assert_eq!(result, Some(Ok("checked")));
    assert_eq!(background.take(), None);
}

#[test]
fn a_background_job_has_no_result_before_its_end() {
    let (open_gate, gate) = channel::<()>();
    let (wake, wakes) = channel();
    let background =
        Background::start(move || gate.recv_timeout(DEADLINE).is_ok(), waker(wake)).unwrap();

    assert_eq!(background.take(), None);
    open_gate.send(()).unwrap();
    assert!(is_woken(&wakes));
    assert_eq!(background.take(), Some(Ok(true)));
}

#[test]
fn a_panic_of_a_background_job_is_a_result() {
    let (_background, result) = result_of(|| -> u32 { panic!("expected in the output") });

    assert_eq!(result, Some(Err(JobPanicked)));
}

#[test]
fn a_dropped_background_cancels_its_job() {
    let (tell_start, start) = channel();
    let (tell_end, end) = channel();
    let (wake, wakes) = channel();
    let background = Background::start_cancellable(
        move |cancel| {
            tell_start.send(()).unwrap();
            while !cancel.is_cancelled() {
                thread::yield_now();
            }
            tell_end.send(()).unwrap();
        },
        waker(wake),
    )
    .unwrap();
    start.recv_timeout(DEADLINE).unwrap();

    drop(background);

    assert_eq!(end.recv_timeout(DEADLINE), Ok(()));
    wait_for_the_end_of_the_bridge(&wakes);
}

/// The agents of the demonstration do not wait between the messages.
const FAST: Pace = Pace {
    before_each_message: Duration::ZERO,
    expiry: Duration::ZERO,
    rounds_of_reading: 1,
};

/// The window of the demonstration, used by someone who allows everything that does not expire.
struct Demo {
    project: DemoProject,
    office: OfficeState,
    /// It goes forward by itself, so that the test does not wait for the times of the queue.
    now: Instant,
    longest_request: usize,
    allowed: usize,
    expired: usize,
}

impl Demo {
    fn open() -> Self {
        let project = DemoProject::create().unwrap();
        let mut office = OfficeState::new(project.settings());
        office.accept_notice();
        Self {
            project,
            office,
            now: Instant::now(),
            longest_request: 0,
            allowed: 0,
            expired: 0,
        }
    }

    fn start(&mut self) -> Window {
        let factory = self.project.agents(FAST);
        Window::open_with(self.office.start().unwrap(), Box::new(|| Ok(factory)))
    }

    fn follow(&mut self, window: &Window) {
        let mut announced_tool = None;
        while let Some(event) = window.next() {
            if let BridgeEvent::Run(RunEvent::Agent { event, .. }) = &event {
                match event {
                    AgentEvent::ToolUse { name, .. } => announced_tool = Some(name.clone()),
                    AgentEvent::Permission(request) => {
                        // As the real agents do.
                        assert_eq!(announced_tool.take().as_ref(), Some(&request.tool));
                        self.longest_request = self.longest_request.max(request.details.len());
                    }
                    AgentEvent::PermissionEnded(_) => self.expired += 1,
                    _ => {}
                }
            }
            self.office.receive(event);
            self.allow_what_does_not_expire();
        }
    }

    fn allow_what_does_not_expire(&mut self) {
        while self
            .office
            .current_request()
            .is_some_and(|request| !request.details.as_str().contains("expira"))
        {
            self.now += Duration::from_secs(2);
            let answered = allow_current_request(&mut self.office, self.now);
            assert_eq!(answered, Some(Answered::Allowed));
            self.allowed += 1;
        }
    }

    fn outcome(&self) -> Option<OutcomeKind> {
        self.office.outcome_view().map(|outcome| outcome.kind)
    }
}

#[test]
fn the_demonstration_is_rejected_and_its_correction_is_approved() {
    let mut demo = Demo::open();
    let folder = demo.project.settings().recent_projects[0].clone();
    REQUEST.clone_into(demo.office.request_mut().unwrap());

    let window = demo.start();
    demo.follow(&window);

    assert_eq!(demo.outcome(), Some(OutcomeKind::Rejected));
    assert_eq!((demo.allowed, demo.expired), (3, 1));
    assert!(demo.longest_request >= 1024 * 1024);
    assert!(folder.join("anotacoes.txt").is_file());
    assert!(!folder.join("rascunho.txt").exists());
    for role in [ORCHESTRATOR, Role::Implementer(1), REVIEWER] {
        assert_eq!(demo.office.status_of(role), DeskStatus::Finished, "{role}");
    }
    assert!(matches!(
        demo.office.status_of(Role::Reviewer(2)),
        DeskStatus::LimitReached { resets_at: Some(_) }
    ));

    demo.office.prepare_correction();
    let window = demo.start();
    demo.follow(&window);

    assert_eq!(demo.outcome(), Some(OutcomeKind::Approved));
    assert_eq!(
        demo.office.status_of(Role::Reviewer(2)),
        DeskStatus::Finished
    );
    drop(demo);
    assert!(!folder.exists());
}

#[test]
fn a_stop_ends_the_demonstration_while_it_waits_for_the_user() {
    let mut demo = Demo::open();
    REQUEST.clone_into(demo.office.request_mut().unwrap());
    let window = demo.start();

    while demo.office.current_request().is_none() {
        demo.office.receive(window.next().expect("a request"));
    }
    window.handle.cancel(demo.office.stop(demo.now));
    while let Some(event) = window.next() {
        demo.office.receive(event);
    }

    assert_eq!(demo.outcome(), Some(OutcomeKind::Stopped));
}

#[test]
fn the_agents_of_the_demonstration_refuse_another_project() {
    let demo = Demo::open();
    let repository = new_repository();
    let factory = demo.project.agents(Pace::default());
    let window = Window::open(repository.path(), Box::new(|| Ok(factory)));

    let outcome = window.outcome();

    assert!(
        matches!(
            &outcome,
            RunOutcome::Failed(RunFailure::Agent(failure), _) if failure.role == ORCHESTRATOR
        ),
        "{outcome:?}"
    );
    assert!(!repository.path().join(".botbullpen").exists());
}

/// The variables of a process cannot change in a test, so another process runs the tests above.
fn run_the_demonstration_with(variable: &str, value: &Path) {
    let output = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "a_stop_ends_the_demonstration_while_it_waits_for_the_user",
            "the_demonstration_is_rejected_and_its_correction_is_approved",
        ])
        .env(variable, value)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("2 passed"), "{text}");
}

#[test]
fn the_ignore_list_of_the_user_does_not_reach_the_demonstration() {
    let folder = TemporaryFolder::new();
    fs::create_dir(folder.path().join("git")).unwrap();
    fs::write(folder.path().join("git/ignore"), "*.txt\n").unwrap();

    run_the_demonstration_with("XDG_CONFIG_HOME", folder.path());
}

#[test]
fn the_attributes_of_the_user_do_not_reach_the_demonstration() {
    let folder = TemporaryFolder::new();
    fs::create_dir(folder.path().join("git")).unwrap();
    // Git refuses to add a file that is not in this encoding.
    let attributes = "*.txt working-tree-encoding=UTF-16\n";
    fs::write(folder.path().join("git/attributes"), attributes).unwrap();

    run_the_demonstration_with("XDG_CONFIG_HOME", folder.path());
}

/// The clock may tell the same time twice.
#[test]
fn two_demonstrations_at_the_same_time_have_their_own_folders() {
    assert_ne!(DemoProject::folder_name(1), DemoProject::folder_name(1));
}

/// Windows ignores the case of the names of the variables.
#[test]
fn no_variable_leads_the_demonstration_to_another_repository() {
    let folder = TemporaryFolder::new();
    let other_repository = folder.path().join("other");

    run_the_demonstration_with("git_dir", &other_repository);

    assert!(!other_repository.exists());
}

/// All of it happens in a folder of the test, never in the one of the system.
#[cfg(windows)]
#[test]
fn only_the_folders_of_the_demonstrations_that_ended_are_deleted() {
    let temp = TemporaryFolder::new();
    let in_temp = |name: &str| temp.path().join(name);
    let make = |name: &str| {
        let folder = in_temp(name);
        fs::create_dir_all(folder.join("inside")).unwrap();
        fs::write(folder.join("inside/file.txt"), "content").unwrap();
        folder
    };
    // Windows gives the number of a process to no other one while somebody still has the process.
    let mut ended = Command::new("git").arg("--version").spawn().unwrap();
    ended.wait().unwrap();
    let ended = ended.id();

    let precious = make("precious");
    let abandoned = make(&format!(
        "botbullpen demonstração {ended}-1782570000000000000-0"
    ));
    link_folder(&abandoned.join("link"), &precious);
    let its_data = make(&format!(
        "botbullpen demonstração {ended}-1782570000000000000-0 dados"
    ));
    let link = in_temp(&format!("botbullpen demonstração {ended}-5-0"));
    link_folder(&link, &precious);
    let kept = [
        make(&DemoProject::folder_name(1)),
        make(&format!("{} dados", DemoProject::folder_name(1))),
        make(&format!("botbullpen demonstração {ended}-1")),
        make(&format!("botbullpen demonstração {ended}-1-0 cópia")),
        make(&format!("botbullpen demonstração {ended}-1-0-2")),
        make(&format!("botbullpen demonstração {ended}--0")),
        make(&format!("Meu botbullpen demonstração {ended}-1-0")),
        make(&format!("botbullpen test ação {ended}-1-0")),
        make(&format!("inside/botbullpen demonstração {ended}-1-0")),
        precious,
        link,
    ];

    delete_abandoned_folders(temp.path());

    assert!(!abandoned.exists());
    assert!(!its_data.exists());
    for folder in kept {
        assert!(
            folder.join("inside/file.txt").is_file(),
            "{}",
            folder.display()
        );
    }
}

/// A junction, which needs no special permission.
#[cfg(windows)]
fn link_folder(link: &Path, target: &Path) {
    let output = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
