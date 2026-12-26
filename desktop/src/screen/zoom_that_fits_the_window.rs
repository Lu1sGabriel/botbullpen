//! The zoom of the whole window with Ctrl and `+`, `-` or `0`, for who needs larger letters.
//!
//! egui has these shortcuts, but it reads them at the end of a frame and keeps the new zoom to itself until the next one
//! begins, so a limit from outside would come one frame late, with "Parar tudo" out of the window. Here the shortcuts are
//! read by the program, and what egui receives already has the limit.

use bevy::prelude::{Result, Single, Window, With};
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use bevy_egui::egui::gui_zoom::kb_shortcuts::{ZOOM_IN, ZOOM_IN_SECONDARY, ZOOM_OUT, ZOOM_RESET};
use bevy_egui::egui::{Context, Vec2, vec2};

/// What the window has to have, in points: with this, "Parar tudo", "Negar" and what the user can do about a request that
/// does not fit are whole, with any team, notice and limits. A larger window takes a larger zoom.
pub(super) const LEAST_SPACE: Vec2 = vec2(720.0, 450.0);
/// How many steps of the keyboard take the zoom from 1 to 2.
const STEPS: f32 = 10.0;
/// The one of egui.
const SMALLEST: f32 = 0.2;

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
    let wanted = context.input_mut(|input| {
        if input.consume_shortcut(&ZOOM_RESET) {
            1.0
        } else if input.consume_shortcut(&ZOOM_IN) || input.consume_shortcut(&ZOOM_IN_SECONDARY) {
            in_steps(zoom + 1.0 / STEPS, f32::round)
        } else if input.consume_shortcut(&ZOOM_OUT) {
            in_steps(zoom - 1.0 / STEPS, f32::round)
        } else {
            zoom
        }
    });
    // A minimized window has no size on Windows, so there is no limit to give: the zoom stays, and the shortcuts read
    // meanwhile do nothing.
    if window.min_elem() < 1.0 {
        return;
    }
    context.set_zoom_factor(wanted.clamp(SMALLEST, largest_zoom(window)));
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
