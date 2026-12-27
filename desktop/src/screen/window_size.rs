//! How the window opens and which part of the monitor it takes: maximized, or the full screen when the user chose it.
//!
//! Bevy has no way to create a window that is already maximized: it asks the system at the end of the first frame. So the
//! window is created hidden, and nobody sees it small. It has to be shown in that same frame: winit shows a hidden window
//! while it maximizes it, and hides it again, which blinks.

use bevy::prelude::*;
use bevy::window::{
    MonitorSelection, PrimaryWindow, WindowMode, WindowResizeConstraints, WindowTheme,
};

use super::Office;

const TITLE: &str = "BotBullpen";
/// When the user restores the window.
const RESTORED_SIZE: (u32, u32) = (1280, 800);
pub(super) const LEAST_SIZE: Vec2 = Vec2::new(1024.0, 640.0);

pub(super) fn first_window(theme: Option<WindowTheme>) -> Window {
    let mut window = Window {
        title: TITLE.to_owned(),
        resolution: RESTORED_SIZE.into(),
        resize_constraints: WindowResizeConstraints {
            min_width: LEAST_SIZE.x,
            min_height: LEAST_SIZE.y,
            ..default()
        },
        window_theme: theme,
        visible: false,
        ..default()
    };
    window.set_maximized(true);
    window
}

pub(super) fn add_window_size(app: &mut App) {
    app.add_systems(Update, follow_the_full_screen);
}

/// Never the exclusive one, which changes the mode of the monitor. At the end of the frame Bevy changes the mode, then
/// maximizes, and then shows the window.
fn follow_the_full_screen(
    office: Res<Office>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    // `None` only in the first frame.
    mut was_full: Local<Option<bool>>,
) {
    let is_full = office.0.settings().full_screen;
    if *was_full == Some(is_full) {
        return;
    }
    let is_opening = was_full.is_none();
    *was_full = Some(is_full);
    if is_full {
        window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
    } else if !is_opening {
        window.mode = WindowMode::Windowed;
        // Otherwise it would go back to what it was before, which may be small.
        window.set_maximized(true);
    }
    if is_opening {
        if is_full {
            // One of the two sizes, not both.
            window.set_maximized(false);
        }
        window.visible = true;
    }
}
