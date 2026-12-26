//! Scrolling with the keyboard. A scroll area of egui only listens to the mouse.

use bevy_egui::egui::{
    EventFilter, Id, Key, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType,
};

use super::theme::Tokens;

/// How far one touch on an arrow goes.
const STEP: f32 = 40.0;
/// What stays on the screen after a whole page, for the eyes to find where they were.
const KEPT_FROM_A_PAGE: f32 = 32.0;

/// Gives the focus of the keyboard to what is seen of a scroll area, and tells how far its keys move it now. An infinite
/// distance is one of the two ends.
pub(super) fn keyboard_scroll(ui: &Ui, area: Rect, id: Id, name: &str, tokens: &Tokens) -> f32 {
    let response = ui.interact(area, id, Sense::focusable_noninteractive());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, name));
    if !response.has_focus() {
        return 0.0;
    }
    let arrows_scroll = EventFilter {
        vertical_arrows: true,
        ..EventFilter::default()
    };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(id, arrows_scroll));
    let ring = Stroke::new(tokens.focus_width, tokens.focus);
    ui.painter().rect_stroke(area, 0, ring, StrokeKind::Inside);

    let page = (area.height() - KEPT_FROM_A_PAGE).max(STEP);
    let distances = [
        (Key::ArrowUp, -STEP),
        (Key::ArrowDown, STEP),
        (Key::PageUp, -page),
        (Key::PageDown, page),
        (Key::Home, f32::NEG_INFINITY),
        (Key::End, f32::INFINITY),
    ];
    let pressed = ui.input(|input| {
        distances
            .into_iter()
            .find(|(key, _)| input.key_pressed(*key))
    });
    let Some((_, distance)) = pressed else {
        return 0.0;
    };
    // The place of this frame was already decided.
    ui.request_repaint();
    distance
}
