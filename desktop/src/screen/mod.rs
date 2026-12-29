//! The window: Bevy draws the living office, and egui the bars, the dialogs and every text.
//!
//! Only this module knows Bevy and egui. It draws the state and tells what the user did; what a click means is
//! decided in [`office_state`](crate::office_state), without a window.

#![expect(
    clippy::needless_pass_by_value,
    reason = "a system of Bevy receives its parameters by value"
)]

mod agent_text;
mod check_panel;
mod dialogs;
mod diff_view;
#[cfg(test)]
mod drawn_screen;
mod enlarged_office;
mod escape_key;
mod folder_opening;
mod frame_alarm;
mod frames_until_drawn;
mod introduction;
mod introduction_jobs;
mod introduction_scene;
mod lettering;
mod living_office;
mod long_text;
mod look_panel;
mod minimized_window;
mod mouse_after_zoom;
mod mouse_clicks_on_allow;
mod moved_drawing;
mod notice_strip;
mod office_map;
mod office_people;
mod office_view;
mod panel_parts;
mod panel_slide;
mod permission_card;
mod person_adjustments;
mod person_messages;
mod person_panel;
mod pixel_frame;
mod pixel_scene;
mod program_checks;
mod project_menu;
mod project_picker;
mod render_settings;
#[cfg(test)]
mod renderer_without_a_window;
mod request_bar;
mod request_rows;
mod result_panel;
mod scroll_keys;
mod seen_panel;
mod settings_panel;
mod settings_saving;
mod side_panel;
mod speech_balloons;
mod style_cards;
#[cfg(test)]
mod tests;
mod theme;
mod toasts;
mod top_bar;
mod when_to_animate;
mod window_icon;
mod window_in_front;
mod window_rules;
mod window_size;
mod wrapped_rows;
mod zoom_that_fits_the_window;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::app::{PanicHandlerPlugin, PluginGroupBuilder};
use bevy::asset::AssetEventSystems;
use bevy::ecs::system::NonSendMarker;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowTheme};
use bevy::winit::converters::convert_winit_theme;
use bevy::winit::{
    EventLoopProxyWrapper, UpdateMode, WINIT_WINDOWS, WinitSettings, WinitUserEvent,
};
use bevy_egui::egui::{self, LayerId, Ui, UiBuilder};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPostUpdateSet, EguiPrimaryContextPass};

pub use agent_text::agent_text;
pub use introduction_jobs::SetupSource;
pub use living_office::TimeOfDay;
pub use program_checks::{CheckSource, CheckedPlaces};
pub use theme::{ActualTheme, Tokens, tokens};
pub use window_rules::{UserAction, show_the_question_before_closing};

use self::enlarged_office::add_enlarged_office;
use self::folder_opening::FolderOpening;
use self::frames_until_drawn::add_frames_until_drawn;
use self::living_office::{LivingOffice, ShownOffice, add_living_office};
use self::minimized_window::add_minimized_window;
use self::panel_slide::PanelSlide;
use self::pixel_scene::{OfficeView, add_pixel_scene};
use self::render_settings::light_on_memory;
use self::settings_saving::open_office;
use self::toasts::{ShownToast, ToastPlace, Toasts};
use self::window_rules::{Dialog, OpenDialog, Wake, add_office};
use self::window_size::{add_window_size, first_window};
use crate::agent_factory::AgentFactory;
use crate::office_state::{OfficeState, Panel};
use crate::permission_queue::LEAST_TIME_ON_SCREEN;
use crate::user_settings::{LoadedSettings, ThemeChoice};
use crate::window_end::watch_video_start;

/// Which agents the runs of the window use.
#[derive(Clone)]
pub enum AgentSource {
    /// The programs that the user has, searched at each start.
    Real,
    /// The ones of a test or of the demonstration.
    Fixed(AgentFactory),
}

#[derive(Resource)]
pub struct Office(pub OfficeState);

/// The whole window, with the plugins of Bevy that it needs. An application adds only this one.
///
/// Building it does not look at the disk: the caller read the settings before the window opens.
pub struct ScreenPlugin {
    /// Where the settings and the log of failures are. Without it, nothing that the user changes is kept.
    pub data_folder: Option<PathBuf>,
    pub settings: LoadedSettings,
    pub agents: AgentSource,
    pub checks: CheckSource,
    pub setup: SetupSource,
}

impl Plugin for ScreenPlugin {
    fn build(&self, app: &mut App) {
        let settings = self.settings.usable();
        app.add_plugins((bevy_plugins(settings.theme), EguiPlugin::default()))
            .insert_resource(only_when_something_happens())
            .insert_resource(tokens(ActualTheme::Light, settings.reduce_motion))
            .add_systems(Startup, add_camera)
            .add_systems(Update, window_icon::follow_the_scale);
        add_window_size(app);
        add_minimized_window(app);
        add_drawing(app);
        add_pixel_scene(app);
        let wake = wake_of(app);
        add_enlarged_office(app, Arc::clone(&wake));
        add_frames_until_drawn(app, Arc::clone(&wake));
        let (office, keeper) = open_office(
            self.data_folder.clone(),
            self.settings.clone(),
            Arc::clone(&wake),
        );
        add_living_office(app, Arc::clone(&wake));
        let checks = self.checks.clone();
        let folders = FolderOpening::new(self.data_folder.clone(), Arc::clone(&wake));
        app.insert_non_send(folders);
        let setup = self.setup.clone();
        add_office(
            app,
            office,
            self.agents.clone(),
            keeper,
            checks,
            setup,
            wake,
        );
    }
}

/// What egui draws in each frame.
fn add_drawing(app: &mut App) {
    app.add_systems(
        EguiPrimaryContextPass,
        (
            choose_theme,
            zoom_that_fits_the_window::follow_the_keyboard,
            mouse_after_zoom::follow_the_size_of_a_point,
            draw_screen,
        )
            .chain(),
    );
    // The letters that a frame uses for the first time have to get to the graphics card in this same frame. Without this
    // order Bevy may tell about them only in the next one, which may be seconds away: a permission request would have
    // letters missing until then. It can go when a version of bevy_egui brings it:
    // https://github.com/vladbat00/bevy_egui/issues/513
    app.configure_sets(
        PostUpdate,
        EguiPostUpdateSet::PostProcessOutput.before(AssetEventSystems),
    );
}

fn bevy_plugins(theme: ThemeChoice) -> PluginGroupBuilder {
    let plugins = watch_video_start(light_on_memory(DefaultPlugins.build()))
        // It would take the place of the hook that keeps the text of a panic out of the output.
        .disable::<PanicHandlerPlugin>()
        .set(WindowPlugin {
            primary_window: Some(first_window(chosen_theme(theme))),
            // During a run the program has to ask first, and then wait for the agents.
            close_when_requested: false,
            ..default()
        });
    // The warnings of Bevy may have what the user types, so they are never shown. In the final program the
    // error output may end in a file of the system, so nothing goes there.
    if cfg!(debug_assertions) {
        plugins.set(LogPlugin {
            level: Level::ERROR,
            ..default()
        })
    } else {
        plugins.disable::<LogPlugin>()
    }
}

/// `None` follows the system.
fn chosen_theme(choice: ThemeChoice) -> Option<WindowTheme> {
    match choice {
        ThemeChoice::System => None,
        ThemeChoice::Light => Some(WindowTheme::Light),
        ThemeChoice::Dark => Some(WindowTheme::Dark),
    }
}

fn wake_of(app: &App) -> Wake {
    // The wrapper cannot be cloned, and what is inside of it can.
    let proxy = (**app.world().resource::<EventLoopProxyWrapper>()).clone();
    Arc::new(move || {
        // It fails when the window is not there anymore, and then there is nothing to wake.
        let _ = proxy.send_event(WinitUserEvent::WakeUp);
    })
}

/// The window, the user, the agents and the alarm ask for each frame. The settings of Bevy for a desktop
/// application would add one every five seconds, and one for each movement of the mouse outside of the window.
fn only_when_something_happens() -> WinitSettings {
    const LONGEST_WAIT: Duration = Duration::from_secs(60);
    WinitSettings {
        focused_mode: UpdateMode::reactive_low_power(LONGEST_WAIT),
        unfocused_mode: UpdateMode::reactive_low_power(LONGEST_WAIT),
    }
}

/// egui draws over what this camera sees.
fn add_camera(mut commands: Commands) {
    // The art has no line that would get better, and each pixel would be painted four times.
    commands.spawn((Camera2d, Msaa::Off));
}

/// Follows the choice of the user, or the system, which can change while the window is open.
fn choose_theme(
    mut contexts: EguiContexts,
    office: Res<Office>,
    living: Res<LivingOffice>,
    window: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    mut current: ResMut<Tokens>,
    // `None` only in the first frame.
    mut last_choice: Local<Option<ThemeChoice>>,
    _main_thread: NonSendMarker,
) -> Result {
    let context = contexts.ctx_mut()?;
    let settings = office.0.settings();
    let (entity, mut window) = window.into_inner();
    let chosen = chosen_theme(settings.theme);
    let is_first_frame = last_choice.is_none();
    if last_choice.replace(settings.theme) != Some(settings.theme) {
        window.window_theme = chosen;
    }
    let theme = match chosen {
        Some(WindowTheme::Light) => ActualTheme::Light,
        Some(WindowTheme::Dark) => ActualTheme::Dark,
        None => system_theme(entity),
    };
    let wanted = tokens(theme, living.has_less_movement);
    let has_other_letters = lettering::has_other_letters(context);
    if is_first_frame {
        prepare(context);
    } else if *current == wanted && !has_other_letters {
        return Ok(());
    }
    context.set_theme(theme.of_egui());
    lettering::dress(context, &wanted);
    *current = wanted;
    Ok(())
}

/// Once, before the first text is drawn.
fn prepare(context: &egui::Context) {
    context.set_fonts(lettering::fonts());
    // The 0.3 s of egui is less than what Windows waits, and a slower double click would open a person and close it.
    context.options_mut(|options| {
        options.input_options.max_double_click_delay = LEAST_TIME_ON_SCREEN.as_secs_f64();
    });
}

/// Bevy only keeps the one of when the window opened.
fn system_theme(window: Entity) -> ActualTheme {
    let theme = WINIT_WINDOWS.with_borrow(|windows| windows.get_window(window)?.theme());
    match theme.map(convert_winit_theme) {
        Some(WindowTheme::Dark) => ActualTheme::Dark,
        Some(WindowTheme::Light) | None => ActualTheme::Light,
    }
}

fn draw_screen(
    mut contexts: EguiContexts,
    mut office: ResMut<Office>,
    tokens: Res<Tokens>,
    (dialog, toasts): (Res<OpenDialog>, Res<Toasts>),
    living: Res<LivingOffice>,
    mut view: ResMut<OfficeView>,
    mut writer: MessageWriter<UserAction>,
) -> Result {
    let context = contexts.ctx_mut()?;
    let office = &mut office.0;
    let mut actions = Vec::new();
    let whole_window = UiBuilder::new()
        .layer_id(LayerId::background())
        .max_rect(context.viewport_rect());
    let mut ui = Ui::new(context.clone(), "window".into(), whole_window);
    everything(
        &mut ui,
        office,
        living.shown_office(),
        OverTheScreen {
            dialog: dialog.0,
            toast: toasts.current(Instant::now()),
        },
        &tokens,
        &mut view,
        &mut actions,
    );
    writer.write_batch(actions);
    Ok(())
}

/// What is drawn over the rest of the window.
#[derive(Clone, Copy)]
struct OverTheScreen {
    dialog: Option<Dialog>,
    toast: Option<ShownToast>,
}

/// The office is the last one of what is not a dialog: it gets the space that the others leave.
fn everything(
    ui: &mut Ui,
    office: &mut OfficeState,
    shown: Option<ShownOffice<'_>>,
    over: OverTheScreen,
    tokens: &Tokens,
    view: &mut OfficeView,
    actions: &mut Vec<UserAction>,
) {
    // Nobody can answer to what moves, so nothing moves around a permission request.
    let still;
    let tokens = if office.current_request().is_some() {
        still = tokens.without_movement();
        &still
    } else {
        tokens
    };
    seen_panel::remember_what_is_seen(ui, office);
    office_view::remember_new_states(ui, office);
    escape_key::close_the_panel(ui, office, over.dialog.is_some(), actions);
    top_bar::top_bar(ui, office, tokens, actions);
    notice_strip::notice_strip(ui, office, tokens, actions);
    // Its button would be a second main one, for something that the introduction only prepares.
    if office.panel() != Panel::Introduction || office.is_running() {
        request_bar::request_bar(ui, office, tokens, actions);
    }
    let whole_space = ui.available_rect_before_wrap();
    let mut slide = PanelSlide::of(ui, office, whole_space, tokens);
    side_panel::side_panel(ui, office, shown, &mut slide, tokens, actions);
    let space_of_the_office = ui.available_rect_before_wrap();
    if let Some(shown) = shown
        && !side_panel::is_the_whole_space(office)
    {
        slide.office(ui, view, |ui, view| {
            office_view::office(ui, office, shown.scene, tokens, view, actions);
        });
    }
    // Nothing is ever over a permission request.
    if let Some(toast) = over.toast
        && office.current_request().is_none()
    {
        // A panel may have a button in any corner.
        let place = if side_panel::is_the_whole_space(office) {
            side_panel::take_empty_part_of_the_row(ui)
                .map_or(ToastPlace::Corner(whole_space), ToastPlace::EmptyPartOfARow)
        } else {
            ToastPlace::Corner(space_of_the_office)
        };
        toasts::toast(ui.ctx(), place, toast, tokens);
    }
    dialogs::dialog(ui.ctx(), over.dialog, office, tokens, actions);
    escape_key::remember_the_field(ui);
    slide.end(ui, actions);
}
