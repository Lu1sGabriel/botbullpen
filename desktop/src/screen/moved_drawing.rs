//! What every movement of the interface is made of.
//!
//! Only a drawing moves. What the user can click on is in its last place since the first frame, so while a drawing is not
//! there yet nobody can click on it: [`take_the_clicks`]. A menu is the only exception, because egui moves a whole layer
//! together with its clicks.

use bevy_egui::egui::emath::TSTransform;
use bevy_egui::egui::emath::easing::quadratic_out;
use bevy_egui::egui::layers::ShapeIdx;
use bevy_egui::egui::{AreaState, Id, Rect, Sense, Ui, Vec2, vec2};

use super::theme::{SOMETHING_APPEARS, Tokens};

/// How far above its place a menu begins.
const MENU_COMES_FROM: f32 = 6.0;

/// How much is left of a movement that began at that time of egui: it goes from 1 to 0, and asks for the next frame until
/// then. `time` is how long all of it takes, in seconds, and with zero nothing moves.
pub(super) fn left_to_go(ui: &Ui, began: f64, time: f32, easing: fn(f32) -> f32) -> f32 {
    let (now, next_frame) = ui.input(|input| (input.time, input.predicted_dt));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a time of seconds, and of a movement that ended long ago only that matters"
    )]
    // The first frame already moves, or the click would seem to do nothing.
    let passed = (now - began) as f32 + next_frame;
    if passed >= time {
        return 0.0;
    }
    ui.ctx().request_repaint();
    1.0 - easing(passed / time)
}

/// For the first line of a menu of egui, which already makes it appear. What is seen takes the click where it is seen.
pub(super) fn fall_into_place(ui: &Ui, tokens: &Tokens) {
    let layer = ui.layer_id();
    let opened = AreaState::load(ui.ctx(), layer.id).and_then(|menu| menu.last_became_visible_at);
    let left = opened.map_or(0.0, |opened| {
        let time = tokens.time_of(SOMETHING_APPEARS);
        left_to_go(ui, opened, time, quadratic_out)
    });
    let by = vec2(0.0, -in_pixels(ui, MENU_COMES_FROM * left));
    ui.ctx()
        .set_transform_layer(layer, TSTransform::from_translation(by));
}

/// The part of the window where the drawing is seen.
#[derive(Clone, Copy)]
pub(super) enum Clip {
    Follows,
    /// It follows too, as a field does with its text, but never out of this area.
    Inside(Rect),
    Is(Rect),
}

pub(super) fn move_drawing(ui: &Ui, begin: ShapeIdx, end: ShapeIdx, by: Vec2, clip: Clip) {
    ui.ctx().graphics_mut(|graphics| {
        let list = graphics.entry(ui.layer_id());
        for index in begin.0..end.0 {
            list.mutate_shape(ShapeIdx(index), |shape| {
                shape.shape.translate(by);
                match clip {
                    Clip::Follows => shape.clip_rect = shape.clip_rect.translate(by),
                    Clip::Inside(area) => {
                        shape.clip_rect = shape.clip_rect.translate(by).intersect(area);
                    }
                    Clip::Is(place) => shape.clip_rect = place,
                }
            });
        }
    });
}

/// What is drawn is not where the click would go, so for this moment it goes nowhere.
pub(super) fn take_the_clicks(ui: &Ui, place: Rect, name: &str) {
    ui.interact(place, Id::new(name), Sense::CLICK | Sense::DRAG);
}

pub(super) fn next_shape(ui: &Ui) -> ShapeIdx {
    ui.ctx()
        .graphics_mut(|graphics| graphics.entry(ui.layer_id()).next_idx())
}

/// Between two pixels of the monitor every letter would be blurred.
pub(super) fn in_pixels(ui: &Ui, length: f32) -> f32 {
    let pixels_per_point = ui.pixels_per_point();
    (length * pixels_per_point).round() / pixels_per_point
}
