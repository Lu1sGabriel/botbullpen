//! The icon of the window, which Bevy does not set. Without it, Windows shows the one of the file only in the taskbar,
//! and a generic one in the title bar.

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;
use winit::window::{BadIcon, Icon, Window as WindowOfTheSystem};

use crate::pixel_art::program_icon;
use crate::window_end::LogOfTheWindow;

/// The side of the icon of a title bar with the display at 100 %.
const TITLE_BAR_SIDE: f32 = 16.0;

/// The same for the taskbar. Without an icon of its own, Windows would enlarge the one of the title bar there. Alt+Tab
/// shows this one too, reduced by Windows: only one of the two can be exact, and the taskbar is always on the screen.
#[cfg(windows)]
const TASKBAR_SIDE: f32 = 24.0;

/// Sets the icon when the window opens and when it goes to a display with another scale. Each size is a drawing of its
/// own, so the window gets the exact one that Windows shows.
pub(super) fn follow_the_scale(
    window: Single<(Entity, &Window), (With<PrimaryWindow>, Changed<Window>)>,
    log: Option<Res<LogOfTheWindow>>,
    mut last_side: Local<u32>,
    _main_thread: NonSendMarker,
) {
    let (entity, window) = window.into_inner();
    let scale = window.resolution.base_scale_factor();
    let side = side_at(TITLE_BAR_SIDE, scale);
    if side == *last_side {
        return;
    }
    WINIT_WINDOWS.with_borrow(|windows| {
        let Some(window) = windows.get_window(entity) else {
            return;
        };
        *last_side = side;
        if set_icons(window, scale).is_err()
            && let Some(log) = log
        {
            // The window works without its icon, and there is nobody else to tell.
            let _ = log.0.tell("the icon of the window could not be made");
        }
    });
}

fn set_icons(window: &WindowOfTheSystem, scale: f32) -> Result<(), BadIcon> {
    window.set_window_icon(Some(icon_of(side_at(TITLE_BAR_SIDE, scale))?));
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowExtWindows;
        window.set_taskbar_icon(Some(icon_of(side_at(TASKBAR_SIDE, scale))?));
    }
    Ok(())
}

/// In pixels of the display.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the scale of a display is a small positive number"
)]
fn side_at(side: f32, scale: f32) -> u32 {
    (side * scale).round() as u32
}

fn icon_of(side: u32) -> Result<Icon, BadIcon> {
    let image = program_icon(side);
    Icon::from_rgba(image.rgba, image.width, image.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_has_the_pixels_of_a_title_bar_at_each_scale() {
        for (scale, side) in [(1.0, 16), (1.25, 20), (1.5, 24), (1.75, 28), (2.0, 32)] {
            assert_eq!(side_at(TITLE_BAR_SIDE, scale), side);
            assert!(icon_of(side).is_ok());
        }
    }
}
