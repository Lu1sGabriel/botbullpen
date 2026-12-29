//! The zoom of the whole window: the one that its size asks for, and with Ctrl and `+`, `-` or `0` the one that the user
//! wants.
//!
//! egui has these shortcuts, but it reads them at the end of a frame and keeps the new zoom to itself until the next one
//! begins, so a limit from outside would come one frame late, with "Parar tudo" out of the window. Here the shortcuts are
//! read by the program, and what egui receives already has the limit.

use bevy::prelude::{Result, Single, Window, With};
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use bevy_egui::egui::gui_zoom::kb_shortcuts::{ZOOM_IN, ZOOM_IN_SECONDARY, ZOOM_OUT, ZOOM_RESET};
use bevy_egui::egui::{Context, Id, Vec2, vec2};

/// What the window has to have, in points: with this, "Parar tudo", "Negar" and what the user can do about a request that
/// does not fit are whole, with any team, notice and limits. A larger window takes a larger zoom.
pub(super) const LEAST_SPACE: Vec2 = vec2(720.0, 450.0);
/// How many steps of the keyboard take the zoom from 1 to 2.
const STEPS: f32 = 10.0;
/// The one of egui.
const SMALLEST: f32 = 0.2;
/// A large monitor is seen from farther, and has space left. These are steps that Windows has too.
const ZOOMS_OF_A_LARGE_WINDOW: [f32; 4] = [1.25, 1.5, 1.75, 2.0];
/// What has to be left with one of them, in points: almost a maximized window of a monitor of 1920x1080.
const SPACE_FOR_A_LARGER_ZOOM: Vec2 = vec2(1900.0, 980.0);

/// In every frame, because the window can also get smaller after the zoom.
///
/// The size comes from Bevy: egui learns a new scale of the monitor and a new size in different frames, and between them
/// its window is smaller than the real one.
pub(super) fn follow_the_keyboard(
    mut contexts: EguiContexts,
    window: Single<&Window, With<PrimaryWindow>>,
) -> Result {
    let size = window.size();
    zoom_with_the_keyboard(contexts.ctx_mut()?, vec2(size.x, size.y));
    Ok(())
}

/// `window` is its size without the zoom.
pub(super) fn zoom_with_the_keyboard(context: &Context, window: Vec2) {
    context.options_mut(|options| options.zoom_with_keyboard = false);
    let zoom = context.zoom_factor();
    // A minimized window has no size on Windows, so there is nothing to follow and no limit to give: the zoom stays, and the
    // shortcuts read meanwhile do nothing.
    let is_minimized = window.min_elem() < 1.0;
    let of_the_window = if is_minimized { zoom } else { zoom_of(window) };
    let last = context.data(|data| data.get_temp::<LastZoom>(last_zoom()));
    let last = last.unwrap_or_default();
    let has_another_size = (of_the_window - last.of_the_window).abs() > 0.001;
    let (wanted, was_chosen) = context.input_mut(|input| {
        if input.consume_shortcut(&ZOOM_RESET) {
            (of_the_window, false)
        } else if input.consume_shortcut(&ZOOM_IN) || input.consume_shortcut(&ZOOM_IN_SECONDARY) {
            (in_steps(zoom + 1.0 / STEPS, f32::round), true)
        } else if input.consume_shortcut(&ZOOM_OUT) {
            (in_steps(zoom - 1.0 / STEPS, f32::round), true)
        } else if has_another_size && !last.was_chosen {
            (of_the_window, false)
        } else {
            (zoom, last.was_chosen)
        }
    });
    if is_minimized {
        return;
    }
    let now = LastZoom {
        of_the_window,
        was_chosen,
    };
    context.data_mut(|data| data.insert_temp(last_zoom(), now));
    context.set_zoom_factor(wanted.clamp(SMALLEST, largest_zoom(window)));
}

/// What one frame leaves for the next one.
#[derive(Clone, Copy)]
struct LastZoom {
    /// The one that the window had by itself.
    of_the_window: f32,
    /// By the user, and it may be equal to the one of the window. Ctrl and `0` give the choice back to the window.
    was_chosen: bool,
}

impl Default for LastZoom {
    /// egui begins without zoom.
    fn default() -> Self {
        Self {
            of_the_window: 1.0,
            was_chosen: false,
        }
    }
}

fn last_zoom() -> Id {
    Id::new("last zoom of the window")
}

/// The one that a window of this size has by itself.
fn zoom_of(window: Vec2) -> f32 {
    let fits = (window / SPACE_FOR_A_LARGER_ZOOM).min_elem();
    let zooms = ZOOMS_OF_A_LARGE_WINDOW.into_iter();
    zooms.rev().find(|zoom| *zoom <= fits).unwrap_or(1.0)
}

/// The window without zoom always fits: the program does not let it be smaller than that.
fn largest_zoom(window: Vec2) -> f32 {
    let fits = (window / LEAST_SPACE).min_elem();
    // The size comes from a division by the scale of the monitor, and 1.3999 is still 1.4.
    in_steps(fits + 0.001, f32::floor).max(1.0)
}

fn in_steps(zoom: f32, rounded: fn(f32) -> f32) -> f32 {
    rounded(zoom * STEPS) / STEPS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The letters of a small window do not serve a large one, which is seen from farther.
    #[test]
    fn a_large_window_has_larger_letters() {
        for (window, expected) in [
            (vec2(1024.0, 640.0), 1.0),
            (vec2(1920.0, 1010.0), 1.0),
            // Maximized in a monitor of 2560x1440, and in one of 3840x2160 at 100% and at 150%.
            (vec2(2560.0, 1369.0), 1.25),
            (vec2(3840.0, 2089.0), 2.0),
            (vec2(2560.0, 1369.33), 1.25),
            // A wide one is not farther.
            (vec2(3440.0, 1010.0), 1.0),
        ] {
            let zoom = zoom_of(window);
            assert!((zoom - expected).abs() < 0.001, "{window}: {zoom}");
        }
    }

    #[test]
    fn the_largest_zoom_follows_the_smaller_side() {
        for (window, expected) in [
            (vec2(1024.0, 640.0), 1.4),
            (vec2(1008.0, 630.0), 1.4),
            (vec2(1280.0, 800.0), 1.7),
            (vec2(1920.0, 1080.0), 2.4),
            (vec2(3840.0, 640.0), 1.4),
            (vec2(1024.0, 2160.0), 1.4),
            // A monitor too small for the window.
            (vec2(640.0, 400.0), 1.0),
        ] {
            let largest = largest_zoom(window);
            assert!((largest - expected).abs() < 0.001, "{window}: {largest}");
        }
    }
}
