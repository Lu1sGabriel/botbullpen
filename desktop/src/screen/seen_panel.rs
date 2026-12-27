//! What the user had in front of them when a click or a key began.
//!
//! A permission request opens its person by itself. Somebody who was closing what was there before must not close the
//! request, which they did not see yet, so everything that closes the panel asks here first.
//!
//! It also tells the second click of a double click, which was not meant for what the first one brought.

use bevy_egui::egui::{Context, Id, PointerButton, Popup, Response, Ui};
use botbullpen::agents::PermissionId;

use crate::office_state::{OfficeState, Panel};
use crate::permission_queue::LEAST_TIME_ON_SCREEN;

#[derive(Clone, Copy)]
struct SeenPanel {
    panel: Panel,
    request: Option<PermissionId>,
}

impl SeenPanel {
    /// A request that is over leaves nothing to lose.
    fn has_nothing_new_since(self, before: Self) -> bool {
        self.panel == before.panel && (self.request.is_none() || self.request == before.request)
    }
}

#[derive(Clone, Copy, Default)]
struct SeenPanels {
    in_this_frame: Option<SeenPanel>,
    in_the_frame_before: Option<SeenPanel>,
    /// The user pressed the button of the mouse because of what the frame before that one showed.
    at_the_press: Option<SeenPanel>,
    had_a_menu_at_the_press: bool,
    /// In the seconds of egui.
    last_click: f64,
    last_click_before_this_frame: f64,
}

/// Before anything of the frame is drawn.
pub(super) fn remember_what_is_seen(ui: &Ui, office: &OfficeState) {
    let is_pressed = ui.input(|input| input.pointer.any_pressed());
    let has_a_menu = Popup::is_any_open(ui.ctx());
    let mut seen = seen_panels(ui.ctx());
    seen.in_the_frame_before = seen.in_this_frame;
    seen.in_this_frame = Some(SeenPanel {
        panel: office.panel(),
        request: office.current_request().map(|request| request.id),
    });
    if is_pressed {
        seen.at_the_press = seen.in_the_frame_before;
        seen.had_a_menu_at_the_press = has_a_menu;
    }
    seen.last_click_before_this_frame = seen.last_click;
    seen.last_click =
        ui.input(|input| input.time - f64::from(input.pointer.time_since_last_click()));
    ui.data_mut(|data| data.insert_temp(id(), seen));
}

/// The time that egui also uses, but from the last click alone. For egui, a click is also the third one of a triple click
/// when the last one was long ago and only the one before it, in any place, was not. When a slow frame receives a whole
/// double click, what counts is the click before both.
pub(super) fn is_right_after_another_click(context: &Context) -> bool {
    let last_click = seen_panels(context).last_click_before_this_frame;
    context.input(|input| input.time - last_click) < LEAST_TIME_ON_SCREEN.as_secs_f64()
}

/// Whether the click was made with the open panel in sight.
pub(super) fn was_seen_by_the_click(response: &Response) -> bool {
    let seen = seen_panels(&response.ctx);
    if response.clicked_by(PointerButton::Primary) {
        has_nothing_new(seen.in_this_frame, seen.at_the_press)
    } else {
        was_seen_before_this_frame(&response.ctx)
    }
}

/// The same, for a key.
pub(super) fn was_seen_before_this_frame(context: &Context) -> bool {
    let seen = seen_panels(context);
    has_nothing_new(seen.in_this_frame, seen.in_the_frame_before)
}

/// Then the click of the mouse only closes the menu.
pub(super) fn began_with_a_menu(response: &Response) -> bool {
    response.clicked_by(PointerButton::Primary)
        && seen_panels(&response.ctx).had_a_menu_at_the_press
}

fn has_nothing_new(now: Option<SeenPanel>, before: Option<SeenPanel>) -> bool {
    now.zip(before)
        .is_some_and(|(now, before)| now.has_nothing_new_since(before))
}

fn seen_panels(context: &Context) -> SeenPanels {
    context.data(|data| data.get_temp(id())).unwrap_or_default()
}

fn id() -> Id {
    Id::new("panels that the user saw")
}
