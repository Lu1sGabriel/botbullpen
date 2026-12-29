//! The systems without a window: each update is one frame, and only what winit would do to draw another one
//! leads to it.

mod check_panel;
mod closing_the_panel;
mod correction;
mod introduction;
mod look_panel;
mod mouse_after_zoom;
mod new_letters;
mod panel_slide;
mod permission_card;
mod program_checks;
mod project;
mod result_panel;
mod settings_panel;
mod settings_saving;
mod short_movements;
mod toasts;
mod when_nobody_looks;
mod window_size;
mod zoom;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use bevy::ecs::message::Messages;
use bevy::render::RenderPlugin;
use bevy::render::settings::{Backends, RenderCreation, WgpuSettings};
use bevy::window::{PrimaryWindow, RequestRedraw, WindowCloseRequested, WindowFocused};
use bevy::winit::WinitPlugin;
use bevy_egui::egui::{Area, Event, Id, Key, Modifiers, Order, PointerButton, Pos2, Rect};
use botbullpen::agent_installation::{Account, SetupCheck};
use botbullpen::agents::{
    Agent, AgentError, AgentEvent, AgentKind, AgentMode, AgentTask, CancelToken, Decision,
    PermissionId, PermissionRequest,
};
use botbullpen::orchestration::{Role, RunEvent};
use botbullpen::program_check::{AgentCheck, CheckStatus, ProgramCheck};
use jiff::civil::time;

use super::drawn_screen::{Drawn, DrawnScreen};
use super::frame_alarm::FrameAlarm;
use super::introduction_jobs::IntroductionJobs;
use super::living_office::{FullScreenOverTheWindow, IsMinimized, LivingOffice};
use super::program_checks::ProgramChecks;
use super::toasts::Toasts;
use super::window_rules::{
    Dialog, MOST_EVENTS_IN_A_FRAME, OpenDialog, Runner, UserAction, add_office,
};
use super::window_size::LEAST_SIZE;
use super::zoom_that_fits_the_window::zoom_with_the_keyboard;
use super::*;
use crate::messages::Entry;
use crate::office_life::FRAME;
use crate::office_state::{
    BridgeEvent, DeskStatus, ListsState, OutcomeKind, Panel, PersonTab, Phase,
};
use crate::settings_keeper::SettingsKeeper;
use crate::test_folder::TestFolder;
use crate::texts;
use crate::user_settings::UserSettings;
use crate::window_end::run_window;

/// Only stops a test that would hang.
const DEADLINE: Duration = Duration::from_secs(30);
/// Before the first agent works git is started nine times, one after the other, and in a busy computer each one takes seconds.
/// Only for that: the alarm of the scene draws a frame each minute, and would hide one that nobody asked for.
const LONGEST_WAIT_FOR_THE_FIRST_AGENT: Duration = Duration::from_secs(120);
/// How many events wait for a window that does not read.
const WAITING_EVENTS: usize = 256;
const LONG_ENOUGH: Duration = Duration::from_secs(1);

/// Says many things without a pause, and then works until the cancel.
struct TalkativeAgent {
    texts: usize,
    ends_after_cancel: Mutex<Option<Receiver<()>>>,
}

impl Agent for TalkativeAgent {
    fn check_project(&self, _folder: &Path) -> Result<(), AgentError> {
        Ok(())
    }

    fn run(
        &self,
        _task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        // Nobody may be listening after the end of the test.
        let _ = events.send(AgentEvent::Started { model: None });
        for number in 0..self.texts {
            let _ = events.send(AgentEvent::Text(number.to_string()));
        }
        while !cancel.is_cancelled() {
            thread::sleep(Duration::from_millis(1));
        }
        if let Some(end) = self.ends_after_cancel.lock().unwrap().take() {
            // The test ended when it fails.
            let _ = end.recv_timeout(DEADLINE);
        }
        Err(AgentError::Cancelled)
    }
}

/// As one whose program is not in the computer.
struct MissingAgent;

impl Agent for MissingAgent {
    fn check_project(&self, _folder: &Path) -> Result<(), AgentError> {
        Err(AgentError::ProgramNotFound)
    }

    fn run(
        &self,
        _task: &AgentTask,
        _events: &SyncSender<AgentEvent>,
        _cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        Err(AgentError::ProgramNotFound)
    }
}

/// An application with everything but the window and what draws in it.
struct TestWindow {
    app: App,
    wakes: Arc<AtomicUsize>,
    /// Every job and every run of the window has it until its end.
    wake: Weak<dyn Fn() + Send + Sync>,
    window: Entity,
    /// Where the settings are.
    data: TestFolder,
    _project: TestFolder,
}

impl TestWindow {
    fn new(texts: usize) -> Self {
        Self::with_agent(TalkativeAgent {
            texts,
            ends_after_cancel: Mutex::new(None),
        })
    }

    fn with_agent(agent: impl Agent + 'static) -> Self {
        let project = TestFolder::new();
        make_repository(project.path());
        let settings = UserSettings {
            recent_projects: vec![project.path().to_owned()],
            ..UserSettings::default()
        };
        let agent: Arc<dyn Agent> = Arc::new(agent);
        let agents = AgentSource::Fixed(Arc::new(move |_| Arc::clone(&agent)));
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        let wake: Wake = Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        });

        let wake_of_the_jobs = Arc::downgrade(&wake);

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<WindowCloseRequested>()
            .add_message::<WindowFocused>()
            .add_message::<RequestRedraw>();
        add_living_office(&mut app, Arc::clone(&wake));
        app.insert_resource(TimeOfDay(Box::new(|| time(12, 0, 0, 0))));
        let data = TestFolder::new();
        let folder = Some(data.path().to_owned());
        let loaded = LoadedSettings::Found(settings);
        let folders = FolderOpening::new(folder.clone(), Arc::clone(&wake));
        app.insert_non_send(folders);
        let (office, keeper) = open_office(folder, loaded, Arc::clone(&wake));
        let (checks, setup) = (everything_ready(), nothing_to_prepare());
        add_office(&mut app, office, agents, keeper, checks, setup, wake);
        let window = Window {
            focused: true,
            ..Window::default()
        };
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        Self {
            app,
            wakes,
            wake: wake_of_the_jobs,
            window,
            data,
            _project: project,
        }
    }

    fn office(&mut self) -> &mut OfficeState {
        &mut self.app.world_mut().resource_mut::<Office>().into_inner().0
    }

    fn dialog(&self) -> Option<Dialog> {
        self.app.world().resource::<OpenDialog>().0
    }

    fn frame(&mut self) {
        // Bevy keeps the ones of the frames before for a while.
        let mut asked = self
            .app
            .world_mut()
            .resource_mut::<Messages<RequestRedraw>>();
        asked.clear();
        self.app.update();
    }

    /// The user does something, which is an input: it draws a frame.
    fn act(&mut self, action: UserAction) {
        self.app.world_mut().write_message(action);
        self.frame();
    }

    fn start(&mut self) {
        self.office()
            .request_mut()
            .unwrap()
            .push_str("add a greeting");
        self.act(UserAction::Start);
        self.act(UserAction::AcceptNotice);
        assert_eq!(*self.office().phase(), Phase::Running);
    }

    /// Whether this frame asked for another one.
    fn asked_for_a_frame(&self) -> bool {
        let messages = self.app.world().resource::<Messages<RequestRedraw>>();
        messages.iter_current_update_messages().next().is_some()
    }

    fn exits(&self) -> bool {
        self.app.should_exit().is_some()
    }

    fn focus(&mut self, focused: bool) {
        let mut window = self.app.world_mut().get_mut::<Window>(self.window).unwrap();
        window.focused = focused;
        let window = self.window;
        self.app
            .world_mut()
            .write_message(WindowFocused { window, focused });
    }

    fn click_on_the_x(&mut self) {
        let window = self.window;
        self.app
            .world_mut()
            .write_message(WindowCloseRequested { window });
        self.frame();
    }

    /// How many texts of the agent are in the messages of the orchestrator.
    fn received_texts(&mut self) -> usize {
        let Some(messages) = self.office().messages_of(Role::Orchestrator) else {
            return 0;
        };
        messages
            .entries()
            .iter()
            .filter(|entry| matches!(entry, Entry::Agent(_)))
            .count()
    }

    /// Draws a frame only when something asks for it, as winit does, until `is_done`.
    fn run_until(&mut self, is_done: impl Fn(&mut Self) -> bool) {
        self.run_until_within(DEADLINE, is_done);
    }

    fn run_until_the_agent_works(&mut self) {
        self.run_until_within(LONGEST_WAIT_FOR_THE_FIRST_AGENT, |window| {
            window.office().status_of(Role::Orchestrator) == DeskStatus::Working
        });
    }

    fn run_until_within(&mut self, longest: Duration, is_done: impl Fn(&mut Self) -> bool) {
        let start = Instant::now();
        while !is_done(self) {
            if start.elapsed() > longest {
                // Only the first one is a defect of the window.
                self.frame();
                assert!(!is_done(self), "nothing asked for the last frame");
                panic!("the work took too long");
            }
            if self.wakes.swap(0, Ordering::SeqCst) > 0 || self.asked_for_a_frame() {
                self.frame();
            } else {
                thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Until no job of the window can wake it anymore. The run goes on.
    fn settle(&mut self) {
        self.run_until(|window| {
            let world = window.app.world();
            world.non_send::<SettingsKeeper>().is_at_rest()
                && world.non_send::<ProgramChecks>().is_at_rest()
                && world.non_send::<IntroductionJobs>().is_at_rest()
        });
    }

    fn wait_for_wakes(&self, count: usize) {
        let start = Instant::now();
        while self.wakes.load(Ordering::SeqCst) < count {
            assert!(start.elapsed() < DEADLINE, "the window was not woken");
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// A request on the open panel, as if it had been drawn for long enough to be allowed.
    fn receive_readable_request(&mut self) -> (PermissionId, Receiver<Decision>) {
        let (reply, decision) = sync_channel(1);
        let request = PermissionRequest::new("Bash".to_owned(), "rm".to_owned(), reply);
        let id = request.id;
        self.office().receive(BridgeEvent::Run(RunEvent::Agent {
            role: Role::Orchestrator,
            event: AgentEvent::Permission(request),
        }));
        self.frame();
        self.show_request(id);
        (id, decision)
    }

    fn show_request(&mut self, id: PermissionId) {
        let shown = Instant::now().checked_sub(LONG_ENOUGH).unwrap();
        self.office().request_shown(id, true, shown);
    }

    fn minimize(&mut self, is_minimized: bool) {
        self.app.world_mut().resource_mut::<IsMinimized>().0 = is_minimized;
    }

    /// Only the sky moves, once in a minute, and the hour of the test is the first second of one.
    fn stands_still(&self) -> bool {
        self.next_frame() == Some(Duration::from_secs(60))
    }

    /// As the last look at the system would tell.
    fn cover_with_a_full_screen(&mut self, is_there: bool) {
        let mut cover = self
            .app
            .world_mut()
            .resource_mut::<FullScreenOverTheWindow>();
        cover.is_there = is_there;
    }

    fn next_frame(&self) -> Option<Duration> {
        let living = self.app.world().resource::<LivingOffice>();
        living.scene.as_ref().unwrap().next_frame
    }

    /// Counts from now on only what the alarm does. A job wakes the window after it delivers its result, which a frame of
    /// the scene may have taken already, so a wake of the window can come late and says nothing about the scene. It is a new
    /// alarm because the one of before may also be about to wake.
    fn count_wakes_of_the_alarm(&mut self) -> Arc<AtomicUsize> {
        let of_the_alarm = Arc::new(AtomicUsize::new(0));
        let counters = [Arc::clone(&of_the_alarm), Arc::clone(&self.wakes)];
        let wake: Wake = Arc::new(move || {
            for counter in &counters {
                counter.fetch_add(1, Ordering::SeqCst);
            }
        });
        self.app.insert_resource(FrameAlarm::start(wake).unwrap());
        of_the_alarm
    }

    /// How many times the window was woken in that time, with a frame for each one.
    fn wakes_in(&mut self, time: Duration) -> u32 {
        let start = Instant::now();
        let mut count = 0;
        while start.elapsed() < time {
            if self.wakes.swap(0, Ordering::SeqCst) > 0 {
                count += 1;
                self.frame();
            }
            thread::sleep(Duration::from_millis(1));
        }
        count
    }

    /// Nobody touches the window, and the time alone wakes it. Typing changes six times in a second: a wake may never be
    /// added, and a busy computer loses some of them, but not in every try. How soon the next frame is asked for does not
    /// depend on the computer, and has no second try.
    fn assert_it_moves_by_itself(&mut self) {
        let mut wakes_of_each_try = Vec::new();
        for _ in 0..3 {
            let wakes_of_the_alarm = self.count_wakes_of_the_alarm();
            self.frame();
            let beat = self.next_frame().unwrap();
            assert!(
                beat >= FRAME && beat < Duration::from_millis(500),
                "{beat:?}"
            );
            self.wakes_in(Duration::from_millis(1_200));
            let wakes = wakes_of_the_alarm.load(Ordering::SeqCst);
            assert!(wakes <= 9, "{wakes}");
            if wakes >= 3 {
                return;
            }
            wakes_of_each_try.push(wakes);
        }
        panic!("too few wakes: {wakes_of_each_try:?}");
    }

    fn can_allow(&mut self) -> bool {
        self.office().can_allow(Instant::now())
    }
}

impl Drop for TestWindow {
    /// The window cancels its jobs and does not wait for them, and they still write for a moment: in a folder that was
    /// just deleted, they would make it again. The folders are deleted after this.
    fn drop(&mut self) {
        self.app = App::empty();
        let start = Instant::now();
        while self.wake.strong_count() > 0 {
            if start.elapsed() > DEADLINE {
                // A panic here would hide the failure of the test itself.
                eprintln!("a job of the window did not end");
                return;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
}

/// The whole screen, with the systems of the window behind it: what is drawn is what the user acts on.
struct DrawnWindow {
    window: TestWindow,
    screen: DrawnScreen,
    view: OfficeView,
    /// Something that is drawn over the screen here, and that takes the clicks.
    cover: Option<Rect>,
    /// Of the last frame.
    drawn: Drawn,
}

impl DrawnWindow {
    fn new(window: TestWindow) -> Self {
        let mut drawn = Self {
            window,
            screen: DrawnScreen::new(),
            view: OfficeView::default(),
            cover: None,
            drawn: Drawn::default(),
        };
        drawn.window.frame();
        drawn.frame(Vec::new());
        drawn.frame(Vec::new());
        drawn
    }

    /// One frame with these inputs, and what they change.
    fn frame(&mut self, events: Vec<Event>) {
        let living = self.window.app.world().resource::<LivingOffice>();
        let shown = living.shown_office().map(|shown| {
            (
                shown.scene.clone(),
                shown.street.clone(),
                shown.style,
                shown.looks.clone(),
            )
        });
        let over = OverTheScreen {
            dialog: self.window.dialog(),
            toast: self
                .window
                .app
                .world()
                .resource::<Toasts>()
                .current(Instant::now()),
        };
        let cover = self.cover;
        let office = self.window.office();
        let mut actions = Vec::new();
        let size = self.screen.window;
        self.drawn = self.screen.frame(events, |ui, tokens| {
            zoom_with_the_keyboard(ui.ctx(), size);
            let shown = shown
                .as_ref()
                .map(|(scene, street, style, looks)| ShownOffice {
                    scene,
                    street,
                    style: *style,
                    looks,
                });
            everything(
                ui,
                office,
                shown,
                over,
                tokens,
                &mut self.view,
                &mut actions,
            );
            if let Some(place) = cover {
                Area::new(Id::new("cover"))
                    .order(Order::Foreground)
                    .fixed_pos(place.min)
                    .show(ui.ctx(), |ui| ui.allocate_space(place.size()));
            }
        });
        self.window.app.world_mut().write_message_batch(actions);
        self.window.frame();
    }

    fn place_of(&self, words: &str) -> Pos2 {
        let place = self.drawn.place_of(words);
        place
            .unwrap_or_else(|| panic!("{words} is not on the screen"))
            .center()
    }

    /// Each part of the click in its own frame, and then one to see what it did.
    fn click(&mut self, words: &str) {
        let place = self.place_of(words);
        self.frame(vec![Event::PointerMoved(place)]);
        self.frame(vec![primary(place, true)]);
        self.frame(vec![primary(place, false)]);
        self.frame(Vec::new());
    }

    fn press(&mut self, key: Key) {
        self.frame(vec![key_event(key, true)]);
        self.frame(vec![key_event(key, false)]);
    }
}

fn primary(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// Every check finds what it looks for, at once.
fn everything_ready() -> CheckSource {
    let ready = || ProgramCheck {
        version: Some("1.2.3".to_owned()),
        status: CheckStatus::Ready,
    };
    CheckSource {
        agent: Arc::new(move |_, _, _| AgentCheck {
            program: ready(),
            quota: Vec::new(),
        }),
        git: Arc::new(move |_, _| ready()),
        folder: Arc::new(|_, _| Ok(())),
    }
}

/// Everything is there. Whoever installs or signs in here fails the test.
fn nothing_to_prepare() -> SetupSource {
    SetupSource {
        check: Arc::new(|_, _| SetupCheck::Installed {
            version: "1.2.3".to_owned(),
            account: Account::SignedIn,
        }),
        install: Arc::new(|_, _| panic!("nobody asked for it")),
        sign_in: Arc::new(|_, _| panic!("nobody asked for it")),
        open_page: Arc::new(|_| panic!("nobody asked for it")),
    }
}

fn make_repository(folder: &Path) {
    let output = std::process::Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(output.status.success());
}

#[test]
fn a_burst_of_events_arrives_without_any_input() {
    let mut window = TestWindow::new(300);
    window.start();
    window.run_until_the_agent_works();
    window.run_until(|window| window.received_texts() == 300);
}

/// Several wake-ups can give a single frame, so a frame that leaves something behind has to ask for the next.
#[test]
fn a_frame_reads_at_most_128_events_and_asks_for_another_frame() {
    let mut window = TestWindow::new(1_000);
    window.start();
    window.wait_for_wakes(WAITING_EVENTS);
    let before = window.received_texts();

    window.frame();
    assert!(window.received_texts() - before <= MOST_EVENTS_IN_A_FRAME);
    // The first two events of a run have no text of the agent.
    assert!(window.received_texts() - before >= MOST_EVENTS_IN_A_FRAME - 2);
    assert!(window.asked_for_a_frame());
}

#[test]
fn a_window_at_rest_asks_for_no_frame() {
    let mut window = TestWindow::new(0);
    window.frame();
    window.settle();
    window.frame();
    assert!(!window.asked_for_a_frame());
}

#[test]
fn the_first_run_in_a_project_asks_before() {
    let mut window = TestWindow::new(0);
    window.office().request_mut().unwrap().push_str("add");

    window.act(UserAction::Start);
    assert_eq!(window.dialog(), Some(Dialog::FirstRunNotice));
    assert_eq!(*window.office().phase(), Phase::Idle);

    window.act(UserAction::DismissDialog);
    assert_eq!(window.dialog(), None);
    assert_eq!(*window.office().phase(), Phase::Idle);

    window.act(UserAction::Start);
    window.act(UserAction::AcceptNotice);
    assert_eq!(window.dialog(), None);
    assert_eq!(*window.office().phase(), Phase::Running);
}

#[test]
fn stop_all_ends_the_run() {
    let mut window = TestWindow::new(3);
    window.start();
    window.run_until_the_agent_works();
    window.run_until(|window| window.received_texts() == 3);

    window.act(UserAction::StopAll);
    assert!(matches!(window.office().phase(), Phase::Stopping { .. }));
    window.run_until(|window| *window.office().phase() == Phase::Ended);
    assert_eq!(
        window.office().status_of(Role::Orchestrator),
        DeskStatus::Stopped
    );
    assert!(window.app.world().non_send::<Runner>().current.is_none());
}

/// The strip of notices tells why, until the panel of the result exists.
#[test]
fn a_run_without_its_agent_ends_with_a_reason_and_without_lists() {
    let mut window = TestWindow::with_agent(MissingAgent);
    window.start();
    window.run_until(|window| *window.office().phase() == Phase::Ended);

    let result = window.office().outcome_view().unwrap();
    assert_eq!(result.kind, OutcomeKind::Failed);
    assert_eq!(result.lists, ListsState::NotMade);
    assert!(result.messages[0].text().contains("orquestrador"));
    assert!(matches!(window.office().panel(), Panel::Result(_)));

    window.act(UserAction::ClosePanel);
    assert_eq!(window.office().panel(), Panel::Closed);
}

#[test]
fn without_a_run_the_window_closes_at_once() {
    let mut window = TestWindow::new(0);
    window.click_on_the_x();
    assert!(window.exits());
}

#[test]
fn closing_during_a_run_asks_and_then_waits_for_the_end() {
    let (end, ends_after_cancel) = sync_channel(1);
    let mut window = TestWindow::with_agent(TalkativeAgent {
        texts: 1,
        ends_after_cancel: Mutex::new(Some(ends_after_cancel)),
    });
    window.start();
    window.run_until_the_agent_works();
    window.run_until(|window| window.received_texts() == 1);

    window.click_on_the_x();
    assert_eq!(window.dialog(), Some(Dialog::CloseDuringRun));
    assert_eq!(*window.office().phase(), Phase::Running);

    window.act(UserAction::ConfirmClose);
    window.act(UserAction::ForceClose);
    assert!(!window.exits(), "it is too soon to force");
    window.act(UserAction::DismissDialog);
    assert_eq!(window.dialog(), Some(Dialog::CloseDuringRun));

    end.send(()).unwrap();
    window.run_until(|window| window.exits());
    assert!(!window.office().is_running());
}

#[test]
fn a_close_that_is_not_confirmed_changes_nothing() {
    let mut window = TestWindow::new(1);
    window.start();
    window.click_on_the_x();
    window.act(UserAction::DismissDialog);

    assert_eq!(window.dialog(), None);
    assert_eq!(*window.office().phase(), Phase::Running);
    assert!(!window.exits());
}

/// The question was about a run that is not there anymore, and the result is what the user wants to see.
#[test]
fn the_question_about_closing_leaves_with_the_run() {
    let mut window = TestWindow::new(1);
    window.start();
    window.click_on_the_x();
    window.act(UserAction::StopAll);
    window.run_until(|window| *window.office().phase() == Phase::Ended);
    window.frame();

    assert_eq!(window.dialog(), None);
    assert!(!window.exits());
}

#[test]
fn a_request_can_only_be_allowed_while_the_window_has_the_focus() {
    let mut window = TestWindow::new(0);
    window.start();
    let (id, _decision) = window.receive_readable_request();
    assert!(window.can_allow());

    window.focus(false);
    window.frame();
    assert!(!window.can_allow());
    window.show_request(id);
    assert!(!window.can_allow(), "it is still without the focus");

    window.focus(true);
    window.frame();
    assert!(!window.can_allow(), "it has to be shown again");
    window.show_request(id);
    assert!(window.can_allow());
}

/// A minimized window may draw no frame, and then both messages arrive in the first one after it.
#[test]
fn a_focus_that_was_lost_and_came_back_in_one_frame_also_counts() {
    let mut window = TestWindow::new(0);
    window.start();
    window.receive_readable_request();

    window.focus(false);
    window.focus(true);
    window.frame();
    assert!(!window.can_allow());
}

#[test]
fn a_request_cannot_be_allowed_under_a_dialog() {
    let mut window = TestWindow::new(0);
    window.start();
    let (id, _decision) = window.receive_readable_request();

    window.click_on_the_x();
    assert!(!window.can_allow());
    window.show_request(id);
    assert!(!window.can_allow());

    window.act(UserAction::DismissDialog);
    window.frame();
    window.show_request(id);
    assert!(window.can_allow());
}

#[test]
fn what_the_user_chooses_reaches_the_state() {
    let mut window = TestWindow::new(0);
    window.act(UserAction::AddImplementer);
    window.act(UserAction::AddReviewer);
    window.act(UserAction::ChangeMode(AgentMode::Manual));
    window.act(UserAction::OpenPerson(Role::Reviewer(2)));

    let office = window.office();
    assert_eq!(office.roles().len(), 5);
    assert_eq!(office.settings().team.mode, AgentMode::Manual);
    assert!(matches!(
        office.panel(),
        Panel::Person {
            role: Role::Reviewer(2),
            ..
        }
    ));
}

/// Nobody touches the window, and the orchestrator types.
#[test]
fn the_office_moves_by_itself_in_the_rhythm_of_the_scene() {
    let mut window = TestWindow::new(0);
    window.start();
    window.run_until_the_agent_works();
    window.settle();
    // "Salvo" also sets the alarm, to leave the screen.
    window.app.insert_resource(Toasts::default());
    window.assert_it_moves_by_itself();
}

#[test]
fn an_office_at_rest_sleeps_for_seconds() {
    let mut window = TestWindow::new(0);
    window.frame();
    assert!(window.next_frame().unwrap() > Duration::from_millis(500));
}

/// The invented office of the introduction has no agent, so nobody there says what the ones of the user told.
#[test]
fn the_words_of_an_agent_are_only_in_the_office_of_the_user() {
    let mut window = TestWindow::new(0);
    window.start();
    window.run_until_the_agent_works();
    window.office().receive(BridgeEvent::Run(RunEvent::Agent {
        role: Role::Orchestrator,
        event: AgentEvent::Text("The plan is ready.".to_owned()),
    }));
    window.frame();
    let has_words = |window: &TestWindow| {
        let living = window.app.world().resource::<LivingOffice>();
        !living.shown_office().unwrap().scene.spoken.is_empty()
    };
    assert!(has_words(&window));

    window.act(UserAction::PreparePrograms);
    window.frame();
    assert_eq!(window.office().panel(), Panel::Introduction);
    assert!(!has_words(&window));
}

#[test]
fn a_minimized_window_is_never_woken_by_the_scene() {
    let mut window = TestWindow::new(0);
    window.start();
    window.run_until_the_agent_works();
    window.settle();
    // "Salvo" also sets the alarm, to leave the screen.
    window.app.insert_resource(Toasts::default());
    window.minimize(true);
    let wakes_of_the_alarm = window.count_wakes_of_the_alarm();
    window.frame();
    assert_eq!(window.next_frame(), None);
    window.wakes_in(Duration::from_millis(600));
    assert_eq!(wakes_of_the_alarm.load(Ordering::SeqCst), 0);

    // The first frame after it comes back starts the rhythm again.
    window.minimize(false);
    window.frame();
    window.wakes_in(Duration::from_millis(600));
    assert!(wakes_of_the_alarm.load(Ordering::SeqCst) > 0);
}

/// The scene is drawn many times while a request waits, and only the window, a dialog and the focus may hide it.
#[test]
fn the_movement_of_the_office_does_not_touch_a_request() {
    let mut window = TestWindow::new(0);
    window.start();
    let (id, _decision) = window.receive_readable_request();
    for _ in 0..20 {
        window.frame();
        assert!(window.can_allow());
    }
    window.minimize(true);
    window.frame();
    window.focus(false);
    window.frame();
    assert!(!window.can_allow());
    window.minimize(false);
    window.focus(true);
    window.frame();
    window.show_request(id);
    assert!(window.can_allow());
}

/// Goes with the Tab key until the focus is on the button with these words.
fn tab_until(window: &mut DrawnWindow, words: &str) {
    for _ in 0..40 {
        window.press(Key::Tab);
        let focus = window.screen.place_of_the_focus();
        let place = window.drawn.place_of(words);
        if focus
            .zip(place)
            .is_some_and(|(focus, place)| focus.contains_rect(place) && focus.width() < 300.0)
        {
            return;
        }
    }
    panic!("the Tab key never gets to {words}");
}

#[test]
fn the_panel_and_its_tabs_open_with_the_keyboard() {
    let mut window = DrawnWindow::new(TestWindow::new(0));
    let person = |role, tab| Panel::Person { role, tab };
    window
        .window
        .act(UserAction::OpenPerson(Role::Orchestrator));
    window.frame(Vec::new());
    window.frame(Vec::new());
    let adjustments = PersonTab::Adjustments;
    assert_eq!(
        window.window.office().panel(),
        person(Role::Orchestrator, adjustments)
    );

    // The same words are on the plate of the office, which comes after the panel.
    tab_until(&mut window, "Implementador 1");
    window.press(Key::Enter);
    assert_eq!(
        window.window.office().panel(),
        person(Role::Implementer(1), adjustments)
    );
    window.frame(Vec::new());
    tab_until(&mut window, texts::MESSAGES);
    window.press(Key::Space);
    assert_eq!(
        window.window.office().panel(),
        person(Role::Implementer(1), PersonTab::Messages)
    );
    window.frame(Vec::new());
    tab_until(&mut window, texts::CLOSE);
    window.press(Key::Enter);
    assert_eq!(window.window.office().panel(), Panel::Closed);
}

#[test]
fn the_panel_takes_the_place_of_the_office_and_gives_it_back() {
    let mut window = DrawnWindow::new(TestWindow::new(0));
    assert!(window.drawn.place_of(texts::MESSAGES).is_none());
    window
        .window
        .act(UserAction::OpenPerson(Role::Orchestrator));
    window.frame(Vec::new());
    window.frame(Vec::new());
    let space = window.view.space.width();
    assert!(space > 550.0, "{space}");

    window.click(texts::ENLARGE);
    let middle = 0.4 * LEAST_SIZE.x;
    assert!(window.drawn.place_of(texts::MESSAGES).unwrap().left() < middle);
    assert!(window.drawn.place_of(texts::ADD_REVIEWER).is_none());
    assert!(window.drawn.place_of(texts::STOP_ALL).is_some());

    window.click(texts::REDUCE);
    assert!(window.drawn.place_of(texts::MESSAGES).unwrap().left() > middle);
    window.click(texts::CLOSE);
    assert!(window.drawn.place_of(texts::MESSAGES).is_none());
    assert!((window.view.space.width() - LEAST_SIZE.x).abs() < 1.0);
}

#[test]
fn the_window_tells_when_no_video_card_serves() {
    let no_card = RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            backends: Some(Backends::empty()),
            ..default()
        })),
        ..default()
    };
    // A test has no window of the system, and the log belongs to the whole process.
    let plugins = bevy_plugins(ThemeChoice::System)
        .set(no_card)
        .disable::<WinitPlugin>()
        .disable::<LogPlugin>();
    let mut told = String::new();
    run_window(
        None,
        |video| {
            App::new().insert_resource(video).add_plugins(plugins);
            AppExit::Success
        },
        |text| text.clone_into(&mut told),
    );
    assert_eq!(told, texts::NO_VIDEO_CARD_SERVES);
}
