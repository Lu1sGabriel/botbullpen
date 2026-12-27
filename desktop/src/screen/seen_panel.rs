//! What the user had in front of them when a click or a key began.
//!
//! A permission request opens its person by itself. Somebody who was closing what was there before must not close the
//! request, which they did not see yet, so everything that closes the panel asks here first.

use bevy_egui::egui::{Context, Id, PointerButton, Popup, Response, Ui};
use botbullpen::agents::PermissionId;

use crate::office_state::{OfficeState, Panel};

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
    ui.data_mut(|data| data.insert_temp(id(), seen));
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
