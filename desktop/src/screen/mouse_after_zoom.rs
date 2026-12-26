//! Keeps the place of the mouse right when the zoom or the scale of the monitor changes and the mouse does not move.
//!
//! A click has no place of its own: `bevy_egui` gives it the last place of the mouse, in points, and it only calculates
//! that when the mouse moves. After a change of the size of a point, a click would count in another place of the screen,
//! maybe on "Permitir".
//!
//! The clicks that arrive together with the change are right as they are. The user made them over the frame before, and
//! egui judges them against it, both in the old points. So the place is only corrected after they were read.
//!
//! A permission request also loses its time and its press, even with the right place: the card is now somewhere else under
//! the same mouse. This happens before the frame is drawn, so it also counts for the clicks of this frame.

use bevy::prelude::*;
use bevy::window::{PrimaryWindow, RequestRedraw};
use bevy_egui::egui::{Event, pos2};
use bevy_egui::input::{EguiContextPointerPosition, EguiInputEvent};
use bevy_egui::{EguiContext, PrimaryEguiContext};

use super::Office;

/// What a point is on the monitor: the scale that the window has, and how many pixels a point of egui has, which is the
/// zoom and the scale. egui learns another scale one frame after the window.
type SizeOfAPoint = (f32, f32);

/// It runs in the pass of egui, which already has the new zoom, and before anything is drawn.
pub(super) fn follow_the_size_of_a_point(
    context: Single<
        (Entity, &mut EguiContext, &mut EguiContextPointerPosition),
        With<PrimaryEguiContext>,
    >,
    window: Single<&Window, With<PrimaryWindow>>,
    mut last: Local<Option<SizeOfAPoint>>,
    mut office: ResMut<Office>,
    mut events: MessageWriter<EguiInputEvent>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let (context, mut egui, mut pointer) = context.into_inner();
    let pixels_per_point = egui.get_mut().pixels_per_point();
    let size = (window.scale_factor(), pixels_per_point);
    let before = last.replace(size);
    if before == Some(size) {
        return;
    }
    office.0.request_moved();
    let kept = Vec2::new(pointer.position.x, pointer.position.y);
    // The window forgets the mouse when something covers it, such as a notification of the system. If the mouse is then
    // uncovered in the same place, `winit` sends no movement, and the next click counts in the place that is kept.
    let pixel = match (window.physical_cursor_position(), before) {
        (Some(pixel), _) => pixel,
        (None, Some((_, pixels_per_point_before))) => kept * pixels_per_point_before,
        (None, None) => return,
    };
    let place = pixel / pixels_per_point;
    pointer.position = pos2(place.x, place.y);
    // For what egui does without a click: the wheel and the color of what is under the mouse. Without a mouse, or after a
    // touch, there is nothing under it.
    if !egui.get_mut().input(|input| input.pointer.has_pointer()) {
        return;
    }
    events.write(EguiInputEvent {
        context,
        event: Event::PointerMoved(pointer.position),
    });
    redraw.write(RequestRedraw);
}
