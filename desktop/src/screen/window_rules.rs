//! What each frame does besides drawing: reads the run, follows the window, applies what the user did and
//! closes the program.
//!
//! No system here needs a window or draws, so the tests run them without one.

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, RequestRedraw, WindowCloseRequested, WindowFocused};
use bevy::winit::{UpdateMode, WINIT_WINDOWS, WinitSettings};
use bevy_egui::EguiPostUpdateSet;
use botbullpen::agents::{AgentKind, AgentMode, PermissionId};
use botbullpen::orchestration::{Role, RunFailure};
use botbullpen::presentation::run_failure;

use super::living_office::IsMinimized;
use super::record_folder_opening::{RecordFolderOpening, tell_when_the_folder_did_not_open};
use super::{AgentSource, Office};
use crate::agent_factory::{FindAgents, real_agents};
use crate::office_state::{
    BridgeEvent, CancelRun, CloseAnswer, OfficeState, Panel, PersonTab, ResultTab, StartOrder,
    StartRefusal,
};
use crate::run_bridge::RunHandle;

/// The rest waits for the next frame, so that agents that write a lot do not hold the window.
pub(super) const MOST_EVENTS_IN_A_FRAME: usize = 128;

/// While the user waits for the program to close. Nothing else would draw the frame that offers to close
/// anyway.
const WAIT_WHILE_CLOSING: Duration = Duration::from_secs(1);

/// What the user did in this frame. The screen only tells it, and [`apply_actions`] is the single place that
/// changes the state because of it.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserAction {
    Start,
    /// Accepts the notice of the first run in a project, and starts.
    AcceptNotice,
    StopAll,
    /// Closes the program as soon as the agents end.
    ConfirmClose,
    /// Closes the program now. It does nothing before the state offers it.
    ForceClose,
    DismissDialog,
    DismissNotice,
    OpenPerson(Role),
    /// The agent of this role has no usage left.
    ChooseAnotherAgent(Role),
    OpenTab(Role, PersonTab),
    /// Also the way back to the last result after its panel was closed.
    OpenResultTab(ResultTab),
    /// Shows the folder with the record of the run in the file manager of the system.
    OpenRecordFolder,
    /// Puts what the reviewers rejected in the bar, for the user to edit. Only "Começar" starts the correction.
    PrepareCorrection,
    CancelCorrection,
    OpenSettings,
    /// Or back to its place beside the office.
    EnlargePanel(bool),
    ClosePanel,
    /// The three things that the mouse does with "Permitir", in the order in which they happened. Only the request
    /// that was drawn when the button went down can be allowed.
    PressAllow(PermissionId),
    ReleaseAllow(PermissionId),
    CancelAllow,
    Deny(PermissionId),
    AddImplementer,
    AddReviewer,
    RemoveRole(Role),
    ChangeAgent(Role, AgentKind),
    RestoreInstructions(Role),
    ChangeMode(AgentMode),
}

/// A question that has to be answered before anything else in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    FirstRunNotice,
    /// Before and after the user confirms: then it tells that the program is waiting.
    CloseDuringRun,
}

#[derive(Resource, Default)]
pub(super) struct OpenDialog(pub(super) Option<Dialog>);

/// Makes the window draw a frame. It is called in the threads of the run.
pub(super) type Wake = Arc<dyn Fn() + Send + Sync>;

/// The run that is going on. The handle can only be used in one thread, which is the one of the window.
pub(super) struct Runner {
    pub(super) current: Option<RunHandle>,
    agents: AgentSource,
    wake: Wake,
}

impl Runner {
    fn start(&mut self, order: StartOrder, office: &OfficeState) -> io::Result<()> {
        let wake = Arc::clone(&self.wake);
        let agents = self.find_agents(&order, office);
        self.current = Some(RunHandle::start(order, agents, move || wake())?);
        Ok(())
    }

    /// Searching the programs reads the disk, so it is left for the thread of the run.
    fn find_agents(&self, order: &StartOrder, office: &OfficeState) -> FindAgents {
        match &self.agents {
            AgentSource::Fixed(agents) => {
                let agents = Arc::clone(agents);
                Box::new(move || Ok(agents))
            }
            AgentSource::Real => {
                let settings = office.settings().clone();
                let project = order.project.clone();
                Box::new(move || real_agents(&settings, &project))
            }
        }
    }

    fn cancel(&self, order: CancelRun) {
        if let Some(run) = &self.current {
            run.cancel(order);
        }
    }
}

/// Puts the state in the application, with everything that changes it.
pub(super) fn add_office(app: &mut App, office: OfficeState, agents: AgentSource, wake: Wake) {
    app.insert_resource(Office(office))
        .init_resource::<OpenDialog>()
        .insert_non_send(RecordFolderOpening::new(Arc::clone(&wake)))
        .insert_non_send(Runner {
            current: None,
            agents,
            wake,
        })
        .add_message::<UserAction>()
        .add_systems(
            Update,
            (
                receive_events,
                tell_when_the_folder_did_not_open,
                answer_close_request,
                follow_visibility,
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            (apply_actions, close_when_ready, draw_while_closing)
                .chain()
                // The user acts in the pass of egui, which ends there.
                .after(EguiPostUpdateSet::EndPass),
        );
}

fn receive_events(
    mut office: ResMut<Office>,
    mut runner: NonSendMut<Runner>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    for _ in 0..MOST_EVENTS_IN_A_FRAME {
        let Some(event) = runner.current.as_ref().and_then(RunHandle::next_event) else {
            return;
        };
        let is_the_last = matches!(event, BridgeEvent::Ended(_));
        office.0.receive(event);
        if is_the_last {
            runner.current = None;
            return;
        }
    }
    // Several wake-ups can give a single frame. Without another one, what is left, maybe a permission
    // request, would wait for the next input.
    redraw.write(RequestRedraw);
}

fn answer_close_request(
    mut requests: MessageReader<WindowCloseRequested>,
    window: Single<Entity, With<PrimaryWindow>>,
    office: Res<Office>,
    mut dialog: ResMut<OpenDialog>,
    mut exit: MessageWriter<AppExit>,
    _main_thread: NonSendMarker,
) {
    if requests.read().count() == 0 {
        return;
    }
    match office.0.close_requested() {
        CloseAnswer::CloseNow => {
            exit.write(AppExit::Success);
        }
        CloseAnswer::AskFirst => {
            dialog.0 = Some(Dialog::CloseDuringRun);
            bring_to_front(*window);
        }
    }
}

/// Tells the state whether the user can be reading a permission request.
///
/// A window that lost the focus may draw no frame until it comes back, and then both messages arrive
/// together. So a loss counts by itself, whatever the window is now.
pub(super) fn follow_visibility(
    mut focus_changes: MessageReader<WindowFocused>,
    window: Single<(Entity, &Window), With<PrimaryWindow>>,
    is_minimized: Res<IsMinimized>,
    dialog: Res<OpenDialog>,
    mut office: ResMut<Office>,
    _main_thread: NonSendMarker,
) {
    let (entity, window) = *window;
    let lost_the_focus = focus_changes.read().any(|change| !change.focused);
    let is_visible = dialog.0.is_none() && window.focused && !is_minimized.0 && has_focus(entity);
    if lost_the_focus || !is_visible {
        office.0.requests_hidden();
    }
    if is_visible {
        office.0.requests_visible_again();
    }
}

/// Asks the system, because Bevy takes a window that opened without the focus as focused. Without a window of the
/// system, as in the tests, only Bevy tells it.
fn has_focus(window: Entity) -> bool {
    WINIT_WINDOWS.with_borrow(|windows| {
        windows
            .get_window(window)
            .is_none_or(|window| window.has_focus())
    })
}

/// A window that is minimized or behind another one can be closed from the bar of the system, and then nobody
/// would see the question.
///
/// It talks to the system and not to the `Window` of Bevy, which asks for the focus only when it believes that the
/// window does not have it.
fn bring_to_front(window: Entity) {
    WINIT_WINDOWS.with_borrow(|windows| {
        let Some(window) = windows.get_window(window) else {
            return;
        };
        if window.is_minimized() == Some(true) {
            window.set_minimized(false);
        }
        // It does nothing when the window is already in front.
        window.focus_window();
    });
}

pub(super) fn apply_actions(
    mut actions: MessageReader<UserAction>,
    mut office: ResMut<Office>,
    mut runner: NonSendMut<Runner>,
    mut folder_opening: NonSendMut<RecordFolderOpening>,
    mut dialog: ResMut<OpenDialog>,
    mut exit: MessageWriter<AppExit>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let office = &mut office.0;
    for action in actions.read() {
        // This frame was drawn before the change.
        redraw.write(RequestRedraw);
        match *action {
            UserAction::Start => start(office, &mut runner, &mut dialog),
            UserAction::AcceptNotice => {
                if dialog
                    .0
                    .take_if(|open| *open == Dialog::FirstRunNotice)
                    .is_some()
                {
                    office.accept_notice();
                    start(office, &mut runner, &mut dialog);
                }
            }
            UserAction::StopAll => runner.cancel(office.stop(Instant::now())),
            UserAction::ConfirmClose => runner.cancel(office.confirm_close(Instant::now())),
            UserAction::ForceClose => {
                if office.can_force_close(Instant::now()) {
                    exit.write(AppExit::Success);
                }
            }
            // There is no way back after the user confirmed to close, and the dialog tells what is missing.
            UserAction::DismissDialog if office.is_closing() => {}
            UserAction::DismissDialog => dialog.0 = None,
            UserAction::DismissNotice => office.dismiss_notice(),
            UserAction::OpenPerson(role) => office.open_person(role),
            UserAction::ChooseAnotherAgent(role) => office.choose_another_agent(role),
            UserAction::OpenTab(role, tab) => office.show_panel(Panel::Person { role, tab }),
            UserAction::OpenResultTab(tab) => office.show_panel(Panel::Result(tab)),
            UserAction::OpenRecordFolder => folder_opening.start(office.record_folder()),
            UserAction::PrepareCorrection => office.prepare_correction(),
            UserAction::CancelCorrection => office.cancel_correction(),
            UserAction::EnlargePanel(is_enlarged) => office.enlarge_panel(is_enlarged),
            UserAction::OpenSettings => office.show_panel(Panel::Settings),
            UserAction::ClosePanel => office.close_panel(),
            UserAction::PressAllow(id) => office.allow_pressed(id, Instant::now()),
            // The state tells in the messages what became of the two answers.
            UserAction::ReleaseAllow(id) => {
                office.allow_released(id, Instant::now());
            }
            UserAction::CancelAllow => office.allow_cancelled(),
            UserAction::Deny(id) => {
                office.deny(id, Instant::now());
            }
            // During a run these change nothing, and the screen does not offer them.
            UserAction::AddImplementer => {
                office.add_implementer();
            }
            UserAction::AddReviewer => {
                office.add_reviewer();
            }
            UserAction::RemoveRole(role) => {
                office.remove_role(role);
            }
            UserAction::ChangeAgent(role, agent) => {
                office.change_agent(role, agent);
            }
            UserAction::RestoreInstructions(role) => {
                office.restore_instructions(role);
            }
            UserAction::ChangeMode(mode) => {
                office.change_mode(mode);
            }
        }
    }
}

fn start(office: &mut OfficeState, runner: &mut Runner, dialog: &mut OpenDialog) {
    match office.start() {
        Ok(order) => {
            if let Err(error) = runner.start(order, office) {
                let failure =
                    RunFailure::Other(format!("could not start a thread: {}", error.kind()));
                office.start_failed(run_failure(&failure));
            }
        }
        Err(StartRefusal::NeedsNotice) => dialog.0 = Some(Dialog::FirstRunNotice),
        // The bar always shows the reason.
        Err(_) => {}
    }
}

fn close_when_ready(
    office: Res<Office>,
    mut dialog: ResMut<OpenDialog>,
    mut exit: MessageWriter<AppExit>,
) {
    if office.0.should_close() {
        exit.write(AppExit::Success);
    } else if dialog.0 == Some(Dialog::CloseDuringRun) && !office.0.is_running() {
        // The run ended while the user was deciding, and its result is what matters now.
        dialog.0 = None;
    }
}

fn draw_while_closing(office: Res<Office>, settings: Option<ResMut<WinitSettings>>) {
    let Some(mut settings) = settings else {
        return;
    };
    if office.0.is_closing() && settings.focused_mode != closing_mode() {
        settings.focused_mode = closing_mode();
        settings.unfocused_mode = closing_mode();
    }
}

fn closing_mode() -> UpdateMode {
    UpdateMode::reactive(WAIT_WHILE_CLOSING)
}
