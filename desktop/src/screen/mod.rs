//! The window: Bevy draws the office, and egui the bars, the dialogs and every text.
//!
//! Only this module knows Bevy and egui. It draws the state and tells what the user did; what a click means is
//! decided in [`office_state`](crate::office_state), without a window.

#![expect(
    clippy::needless_pass_by_value,
    reason = "a system of Bevy receives its parameters by value"
)]

mod agent_text;
mod dialogs;
#[cfg(test)]
mod drawn_screen;
mod notice_strip;
mod office_layout;
mod office_people;
mod office_scene;
mod office_shapes;
mod request_bar;
#[cfg(test)]
mod tests;
mod theme;
mod top_bar;
mod window_rules;

use std::sync::Arc;

use bevy::app::{PanicHandlerPlugin, PluginGroupBuilder};
use bevy::ecs::system::NonSendMarker;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResizeConstraints, WindowTheme};
use bevy::winit::converters::convert_winit_theme;
use bevy::winit::{EventLoopProxyWrapper, WINIT_WINDOWS, WinitSettings, WinitUserEvent};
use bevy_egui::egui::{self, LayerId, Ui, UiBuilder};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass};

pub use agent_text::agent_text;
pub use theme::{ActualTheme, Tokens, tokens};
pub use window_rules::UserAction;

use self::office_shapes::{Drawing, bevy_color};
use self::window_rules::{OpenDialog, Wake, add_office};
use crate::agent_factory::AgentFactory;
use crate::office_state::OfficeState;
use crate::user_settings::{ThemeChoice, UserSettings};

const TITLE: &str = "BotBullpen";
const FIRST_SIZE: (u32, u32) = (1280, 800);
const LEAST_SIZE: Vec2 = Vec2::new(1024.0, 640.0);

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
/// Building it looks at the disk, to know whether the folder of the last project still exists. That happens
/// before the window opens, so a network drive that does not answer delays the start of the program and never
/// freezes the window.
pub struct ScreenPlugin {
    pub settings: UserSettings,
    pub agents: AgentSource,
}

impl Plugin for ScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((bevy_plugins(self.settings.theme), EguiPlugin::default()))
            // It draws only when something happens.
            .insert_resource(WinitSettings::desktop_app())
            .insert_resource(tokens(ActualTheme::Light, self.settings.reduce_motion))
            .add_systems(Startup, add_camera)
            .add_systems(EguiPrimaryContextPass, (choose_theme, draw_screen).chain());
        office_shapes::add_drawing(app);
        let wake = wake_of(app);
        let office = OfficeState::new(self.settings.clone());
        add_office(app, office, self.agents.clone(), wake);
    }
}

fn bevy_plugins(theme: ThemeChoice) -> PluginGroupBuilder {
    let window = Window {
        title: TITLE.to_owned(),
        resolution: FIRST_SIZE.into(),
        resize_constraints: WindowResizeConstraints {
            min_width: LEAST_SIZE.x,
            min_height: LEAST_SIZE.y,
            ..default()
        },
        window_theme: chosen_theme(theme),
        ..default()
    };
    let plugins = DefaultPlugins
        .build()
        // It would take the place of the hook that keeps the text of a panic out of the output.
        .disable::<PanicHandlerPlugin>()
        .set(WindowPlugin {
            primary_window: Some(window),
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

/// egui draws over what this camera sees.
fn add_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

/// Follows the choice of the user, or the system, which can change while the window is open.
fn choose_theme(
    mut contexts: EguiContexts,
    office: Res<Office>,
    window: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    mut current: ResMut<Tokens>,
    mut background: ResMut<ClearColor>,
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
    let wanted = tokens(theme, settings.reduce_motion);
    if is_first_frame {
        context.set_fonts(theme::fonts());
    } else if *current == wanted {
        return Ok(());
    }
    let egui_theme = match theme {
        ActualTheme::Light => egui::Theme::Light,
        ActualTheme::Dark => egui::Theme::Dark,
    };
    context.set_theme(egui_theme);
    context.set_style_of(egui_theme, wanted.style());
    background.0 = bevy_color(wanted.floor);
    *current = wanted;
    Ok(())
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
    dialog: Res<OpenDialog>,
    mut drawing: ResMut<Drawing>,
    mut writer: MessageWriter<UserAction>,
) -> Result {
    let context = contexts.ctx_mut()?;
    let office = &mut office.0;
    let mut actions = Vec::new();
    let whole_window = UiBuilder::new()
        .layer_id(LayerId::background())
        .max_rect(context.viewport_rect());
    let mut ui = Ui::new(context.clone(), "window".into(), whole_window);
    top_bar::top_bar(&mut ui, office, &tokens, &mut actions);
    notice_strip::notice_strip(&mut ui, office, &tokens, &mut actions);
    request_bar::request_bar(&mut ui, office, &tokens, &mut actions);
    office_scene::office(&mut ui, office, &tokens, &mut drawing, &mut actions);
    dialogs::dialog(context, dialog.0, office, &tokens, &mut actions);
    writer.write_batch(actions);
    Ok(())
}
