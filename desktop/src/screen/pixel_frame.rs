//! The frame that everything in the window has, as in the menus of old games: thick, straight, and with a step instead
//! of a round corner.

use bevy_egui::egui::{Color32, Painter, Rect, vec2};

/// How thick each of the two lines is, in points.
const LINE: f32 = 2.0;

/// A dark line around everything, a line of the material, and the inside, whose place it gives.
pub(super) fn pixel_frame(
    painter: &Painter,
    area: Rect,
    outline: Color32,
    edge: Color32,
    fill: Color32,
) -> Rect {
    // The same number of pixels of the monitor everywhere, or the steps would have different sizes.
    let pixels_per_point = painter.pixels_per_point();
    let line = (LINE * pixels_per_point).round().max(1.0) / pixels_per_point;
    without_corners(painter, area, line, outline);
    without_corners(painter, area.shrink(line), line, edge);
    let inside = area.shrink(2.0 * line);
    painter.rect_filled(inside, 0, fill);
    inside
}

fn without_corners(painter: &Painter, area: Rect, step: f32, color: Color32) {
    painter.rect_filled(area.shrink2(vec2(step, 0.0)), 0, color);
    painter.rect_filled(area.shrink2(vec2(0.0, step)), 0, color);
}
