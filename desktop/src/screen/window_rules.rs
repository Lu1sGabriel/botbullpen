//! What each frame does besides drawing: reads the run, follows the window, applies what the user did and
//! closes the program.
//!
//! No system here needs a window or draws, so the tests run them without one.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, RequestRedraw, WindowCloseRequested, WindowFocused};
use bevy::winit::{UpdateMode, WINIT_WINDOWS, WinitSettings};
use bevy_egui::EguiPostUpdateSet;
use botbullpen::agent_installation::{OfficialAddress, SetupProgram};
use botbullpen::agents::{AgentKind, AgentMode, PermissionId};
use botbullpen::orchestration::{Role, RunFailure};
use botbullpen::presentation::run_failure;

use super::folder_opening::{FolderOpening, tell_when_the_folder_did_not_open};
use super::introduction_jobs::{
    IntroductionJobs, SetupSource, follow_the_introduction, hear_from_the_introduction,
};
use super::living_office::IsMinimized;
use super::program_checks::{
    CheckSource, ProgramChecks, begin_what_is_not_checked, hear_from_the_checks,
};
use super::project_picker::{ProjectPicker, hear_from_the_picker};
use super::settings_saving::{hear_from_the_keeper, keep_the_settings, tell};
use super::toasts::{Toast, Toasts};
use super::{AgentSource, Office, only_when_something_happens};
use crate::agent_factory::{FindAgents, real_agents};
use crate::office_state::{
    BridgeEvent, CancelRun, CloseAnswer, LookTab, NoticeAction, OfficeState, Panel, PersonTab,
    ProjectChoice, ResultTab, StartOrder, StartRefusal,
};
use crate::office_style::OfficeStyle;
use crate::pixel_art::PersonLook;
use crate::run_bridge::RunHandle;
use crate::settings_keeper::{Leaving, SettingsKeeper};
use crate::user_settings::ThemeChoice;

/// The rest waits for the next frame, so that agents that write a lot do not hold the window.
pub(super) const MOST_EVENTS_IN_A_FRAME: usize = 128;

/// While the user waits for the program to close. Nothing else would draw the frame that offers to close
/// anyway.
const WAIT_WHILE_CLOSING: Duration = Duration::from_secs(1);

/// What the user did in this frame. The screen only tells it, and [`apply_actions`] is the single place that
/// changes the state because of it.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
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
    /// The other button of a notice. It does nothing when that notice is not the one on the screen anymore.
    ActOnNotice(NoticeAction),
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
    /// Opens the panel with what was found about the programs and the folder.
    OpenCheck,
    CheckAgain,
    ChangeTheme(ThemeChoice),
    ReduceMotion(bool),
    /// Whether the office stands still while the user is in another program.
    StopAnimationsInAnotherProgram(bool),
    ShowBalloons(bool),
    /// Or back to a maximized window.
    FullScreen(bool),
    ChangeOfficeStyle(OfficeStyle),
    /// Opens the panel where the user chooses how somebody looks.
    OpenLook(Role),
    OpenLookTab(Role, LookTab),
    /// Only the drawing of that panel changes: the office waits for "Salvar".
    DraftLook(Role, PersonLook),
    SaveLook(Role),
    /// Without saving it.
    LeaveLook(Role),
    /// Opens the notice of what they cost and reach. Only its answer turns them on.
    AskForConnectors,
    TurnConnectorsOn,
    TurnConnectorsOff,
    /// After the file of the settings could not be read.
    ReadSettingsAgain,
    /// Shows the folder of the log of failures.
    OpenDataFolder,
    /// Shows the folder with the notices of the licenses, which the installer puts next to the program.
    OpenLicensesFolder,
    /// Or back to its place beside the office.
    EnlargePanel(bool),
    ClosePanel,
    /// The three things that the mouse does with "Permitir", in the order in which they happened. Only the request
    /// that was drawn when the button went down can be allowed.
    PressAllow(PermissionId),
    ReleaseAllow(PermissionId),
    CancelAllow,
    Deny(PermissionId),
    /// Opens the dialog of the system.
    PickProject,
    /// One of the last ones.
    ChooseProject(PathBuf),
    /// The project of before stays.
    GiveUpChoice,
    /// The rejected work of the project of before is left.
    ConfirmChoice,
    AddImplementer,
    AddReviewer,
    RemoveRole(Role),
    ChangeAgent(Role, AgentKind),
    RestoreInstructions(Role),
    ChangeMode(AgentMode),
    /// Something was put in the clipboard.
    Copied,
    /// "Preparar os programas", in the settings and in the check.
    PreparePrograms,
    /// The main button of a step that installs nothing.
    ContinueIntroduction,
    LeaveIntroduction,
    MarkProgram(SetupProgram, bool),
    /// With the three below, the only action that leads to an installation.
    InstallPrograms,
    InstallAgain(SetupProgram),
    UpdateProgram(SetupProgram),
    /// The only one that removes a file, which the button names: one that an installation left in the middle.
    ReplaceProgram(SetupProgram),
    /// Shows where the file is that does not work.
    OpenProgramFolder(SetupProgram),
    CancelInstallation,
    CheckSetupAgain,
    SignIn(SetupProgram),
    SkipSignIn(SetupProgram),
    /// Only an address of the program itself can be here.
    OpenOfficialPage(OfficialAddress),
}

/// A question that has to be answered before anything else in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    FirstRunNotice,
    /// Also during an installation. Before and after the user confirms: then it tells that the program is waiting.
    CloseDuringRun,
    /// Another project was chosen, and the rejected work of this one could not be corrected anymore.
    LeaveRejectedWork,
    /// The user wants to turn them on.
    Connectors,
}

#[derive(Resource, Default)]
pub(super) struct OpenDialog(pub(super) Option<Dialog>);

impl OpenDialog {
    /// An answer only counts while its question is on the screen.
    fn close_for_its_answer(&mut self, dialog: Dialog) -> bool {
        self.0.take_if(|open| *open == dialog).is_some()
    }
}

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
pub(super) fn add_office(
    app: &mut App,
    office: OfficeState,
    agents: AgentSource,
    keeper: SettingsKeeper,
    checks: CheckSource,
    setup: SetupSource,
    wake: Wake,
) {
    let picker = ProjectPicker::new(Arc::clone(&checks.folder), Arc::clone(&wake));
    app.insert_non_send(picker)
        .insert_non_send(ProgramChecks::new(checks, &office, Arc::clone(&wake)))
        .insert_non_send(IntroductionJobs::new(setup, Arc::clone(&wake)))
        .insert_resource(Office(office))
        .insert_non_send(keeper)
        .init_resource::<OpenDialog>()
        .init_resource::<Toasts>()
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
                hear_from_the_keeper,
                hear_from_the_introduction,
                hear_from_the_checks,
                hear_from_the_picker,
                answer_close_request,
                follow_visibility,
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            (
                apply_actions,
                follow_the_introduction,
                begin_what_is_not_checked,
                keep_the_settings,
                close_when_ready,
                draw_while_closing,
            )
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

/// Puts on the screen the question of [`answer_close_request`] without bringing the window to the front, which takes the
/// focus from the program where the user is writing. Only for the demonstration, which goes through the screens by itself.
pub fn show_the_question_before_closing(world: &mut World) {
    world.resource_mut::<OpenDialog>().0 = Some(Dialog::CloseDuringRun);
}

fn answer_close_request(
    mut requests: MessageReader<WindowCloseRequested>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut office: ResMut<Office>,
    runner: NonSend<Runner>,
    mut dialog: ResMut<OpenDialog>,
    _main_thread: NonSendMarker,
) {
    if requests.read().count() == 0 {
        return;
    }
    match office.0.close_requested() {
        // As soon as the last change of the settings is saved.
        CloseAnswer::CloseNow => runner.cancel(office.0.confirm_close(Instant::now())),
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
    let is_visible =
        !has_dialog(&dialog, &office.0) && window.focused && !is_minimized.0 && has_focus(entity);
    if lost_the_focus || !is_visible {
        office.0.requests_hidden();
    }
    if is_visible {
        office.0.requests_visible_again();
    }
}

/// The one of the system, where the project is picked, is a dialog too. No run lives together with it today, so
/// this is a second protection: a request must never depend on the first one.
pub(super) fn has_dialog(dialog: &OpenDialog, office: &OfficeState) -> bool {
    dialog.0.is_some() || *office.project_choice() == ProjectChoice::InTheDialog
}

/// Asks the system, because Bevy takes a window that opened without the focus as focused. Without a window of the
/// system, as in the tests, only Bevy tells it.
pub(super) fn has_focus(window: Entity) -> bool {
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

#[expect(clippy::too_many_lines, reason = "one arm for each action")]
pub(super) fn apply_actions(
    mut actions: MessageReader<UserAction>,
    mut office: ResMut<Office>,
    mut runner: NonSendMut<Runner>,
    (mut folder_opening, mut keeper, mut picker, mut introduction): (
        NonSendMut<FolderOpening>,
        NonSendMut<SettingsKeeper>,
        NonSendMut<ProjectPicker>,
        NonSendMut<IntroductionJobs>,
    ),
    (mut dialog, mut toasts): (ResMut<OpenDialog>, ResMut<Toasts>),
    (mut exit, mut redraw): (MessageWriter<AppExit>, MessageWriter<RequestRedraw>),
    window: Single<Entity, With<PrimaryWindow>>,
) {
    let office = &mut office.0;
    for action in actions.read() {
        // This frame was drawn before the change.
        redraw.write(RequestRedraw);
        match action.clone() {
            UserAction::Start => start(office, &mut runner, &mut dialog),
            UserAction::AcceptNotice => {
                if dialog.close_for_its_answer(Dialog::FirstRunNotice) {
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
            UserAction::DismissDialog => {
                if dialog.0.take() == Some(Dialog::LeaveRejectedWork) {
                    picker.give_up(office);
                }
            }
            UserAction::DismissNotice => office.dismiss_notice(),
            UserAction::ActOnNotice(action) => act_on_notice(action, office, &mut keeper),
            UserAction::OpenPerson(role) => office.open_person(role),
            UserAction::ChooseAnotherAgent(role) => office.choose_another_agent(role),
            UserAction::OpenTab(role, tab) => office.show_panel(Panel::Person { role, tab }),
            UserAction::OpenResultTab(tab) => office.show_panel(Panel::Result(tab)),
            UserAction::OpenRecordFolder => folder_opening.open_record(office.record_folder()),
            UserAction::PrepareCorrection => office.prepare_correction(),
            UserAction::CancelCorrection => office.cancel_correction(),
            UserAction::EnlargePanel(is_enlarged) => office.enlarge_panel(is_enlarged),
            UserAction::OpenSettings => office.show_panel(Panel::Settings),
            UserAction::OpenCheck => office.show_panel(Panel::Check),
            UserAction::CheckAgain => office.check_everything_again(),
            UserAction::ChangeTheme(theme) => office.change_theme(theme),
            UserAction::ReduceMotion(is_reduced) => office.change_reduce_motion(is_reduced),
            UserAction::StopAnimationsInAnotherProgram(do_stop) => {
                office.change_stop_animations_in_another_program(do_stop);
            }
            UserAction::ShowBalloons(are_shown) => office.change_show_balloons(are_shown),
            UserAction::FullScreen(is_full) => office.change_full_screen(is_full),
            UserAction::ChangeOfficeStyle(style) => office.change_office_style(style),
            UserAction::OpenLook(role) => office.open_look(role),
            UserAction::OpenLookTab(role, tab) => office.show_panel(Panel::Look { role, tab }),
            UserAction::DraftLook(role, look) => office.draft_look(role, look),
            UserAction::SaveLook(role) => office.save_look(role),
            UserAction::LeaveLook(role) => office.leave_the_look(role),
            UserAction::AskForConnectors if office.is_running() => {}
            UserAction::AskForConnectors => dialog.0 = Some(Dialog::Connectors),
            UserAction::TurnConnectorsOn => {
                if dialog.close_for_its_answer(Dialog::Connectors) {
                    office.change_connectors(true);
                }
            }
            UserAction::TurnConnectorsOff => {
                office.change_connectors(false);
            }
            UserAction::ReadSettingsAgain => read_the_settings_again(office, &mut keeper),
            UserAction::OpenDataFolder => folder_opening.open_data_folder(),
            UserAction::OpenLicensesFolder => folder_opening.open_licenses_folder(),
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
            UserAction::PickProject => picker.open_dialog(*window, office),
            UserAction::ChooseProject(folder) => picker.choose(folder, office),
            UserAction::GiveUpChoice => picker.give_up(office),
            UserAction::ConfirmChoice => {
                if dialog.close_for_its_answer(Dialog::LeaveRejectedWork) {
                    office.confirm_choice();
                }
            }
            UserAction::Copied => toasts.show(Toast::Copied, Instant::now()),
            UserAction::PreparePrograms => office.prepare_programs(Instant::now()),
            UserAction::ContinueIntroduction => office.continue_introduction(Instant::now()),
            UserAction::LeaveIntroduction => office.leave_introduction(),
            UserAction::MarkProgram(program, is_marked) => office.mark_program(program, is_marked),
            UserAction::InstallPrograms => office.install_marked_programs(Instant::now()),
            UserAction::InstallAgain(program) => office.install_again(program, Instant::now()),
            UserAction::UpdateProgram(program) => office.update_program(program, Instant::now()),
            UserAction::ReplaceProgram(program) => office.replace_program(program, Instant::now()),
            UserAction::OpenProgramFolder(program) => {
                folder_opening.open_program_folder(office.folder_of_a_broken_program(program));
            }
            UserAction::CancelInstallation => office.cancel_installation(),
            UserAction::CheckSetupAgain => office.check_setup_again(),
            UserAction::SignIn(program) => introduction.sign_in(program, office),
            UserAction::SkipSignIn(program) => office.skip_sign_in(program, Instant::now()),
            UserAction::OpenOfficialPage(address) => introduction.open_page(address),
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

/// The notice leaves, and comes back if it did not work.
fn act_on_notice(action: NoticeAction, office: &mut OfficeState, keeper: &mut SettingsKeeper) {
    if office.notice_action() != Some(&action) {
        return;
    }
    match action {
        NoticeAction::SaveAgain => {
            office.dismiss_notice();
            keeper.save_again();
        }
        NoticeAction::ReadSettingsAgain => read_the_settings_again(office, keeper),
        NoticeAction::ForgetProject(project) => {
            office.dismiss_notice();
            office.forget_recent_project(&project);
        }
    }
}

/// The notice stays until the file tells something, because until then nothing is saved. What a run uses never changes in the
/// middle of it.
fn read_the_settings_again(office: &mut OfficeState, keeper: &mut SettingsKeeper) {
    if office.is_running() {
        return;
    }
    if let Some(event) = keeper.read_again() {
        tell(office, event);
    }
}

fn close_when_ready(
    window: Single<Entity, With<PrimaryWindow>>,
    mut office: ResMut<Office>,
    mut keeper: NonSendMut<SettingsKeeper>,
    mut dialog: ResMut<OpenDialog>,
    mut exit: MessageWriter<AppExit>,
    mut redraw: MessageWriter<RequestRedraw>,
    _main_thread: NonSendMarker,
) {
    if office.0.should_close() {
        match keeper.can_close(Instant::now()) {
            Leaving::Now => {
                exit.write(AppExit::Success);
            }
            Leaving::Wait => {}
            Leaving::Stay => {
                office.0.stay_open();
                dialog.0 = None;
                bring_to_front(*window);
                redraw.write(RequestRedraw);
            }
        }
    } else if dialog.0 == Some(Dialog::CloseDuringRun)
        && !office.0.is_running()
        && !office.0.is_installing()
    {
        // The run, or the installation, ended while the user was deciding, and its result is what matters now.
        dialog.0 = None;
    }
}

fn draw_while_closing(office: Res<Office>, settings: Option<ResMut<WinitSettings>>) {
    let Some(mut settings) = settings else {
        return;
    };
    let wanted = if office.0.is_closing() {
        WinitSettings {
            focused_mode: closing_mode(),
            unfocused_mode: closing_mode(),
        }
    } else {
        only_when_something_happens()
    };
    if settings.focused_mode != wanted.focused_mode {
        *settings = wanted;
    }
}

fn closing_mode() -> UpdateMode {
    UpdateMode::reactive(WAIT_WHILE_CLOSING)
}
