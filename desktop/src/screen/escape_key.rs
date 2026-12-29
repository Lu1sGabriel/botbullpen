//! What Esc does with the panel beside the office.
//!
//! One press does one thing. A dialog, an open menu and a field with the focus come first, in the places where each one is
//! drawn, and only without them the panel closes. The focus of the keyboard then goes to what opens that panel again, and
//! never to something that allows or starts.

use bevy_egui::egui::{Event, Id, Key, Popup, Response, Ui};

use super::UserAction;
use super::seen_panel::was_seen_before_this_frame;
use crate::office_state::{OfficeState, Panel, PersonTab};

/// Before anything of the frame is drawn, because a menu closes itself with the same key.
pub(super) fn close_the_panel(
    ui: &Ui,
    office: &OfficeState,
    has_dialog: bool,
    actions: &mut Vec<UserAction>,
) {
    let was_in_a_field = ui.data(|data| data.get_temp(field_had_the_focus()));
    let is_for_something_else =
        has_dialog || Popup::is_any_open(ui.ctx()) || was_in_a_field == Some(true);
    let closes = is_pressed(ui)
        && office.panel() != Panel::Closed
        && !is_for_something_else
        && was_seen_before_this_frame(ui.ctx());
    if !closes {
        return;
    }
    actions.push(UserAction::ClosePanel);
    let way_back = match office.panel() {
        // The button that opened it is in a panel that is closed too, and the person is in the office.
        Panel::Look { role, .. } => Panel::Person {
            role,
            tab: PersonTab::Adjustments,
        },
        panel => panel,
    };
    ui.data_mut(|data| data.insert_temp(closed_panel(), way_back));
}

/// Not while it is held: the first press may have been for something else.
fn is_pressed(ui: &Ui) -> bool {
    ui.input(|input| {
        input.events.iter().any(|event| {
            matches!(
                event,
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    repeat: false,
                    ..
                }
            )
        })
    })
}

/// After everything of the frame is drawn. egui takes the focus away before the next frame can see who had it.
pub(super) fn remember_the_field(ui: &Ui) {
    let is_in_a_field = ui.text_edit_focused();
    ui.data_mut(|data| data.insert_temp(field_had_the_focus(), is_in_a_field));
}

/// For what opens a panel, once for each time that Esc closed it.
pub(super) fn take_the_focus_after(response: &Response, opens: impl Fn(Panel) -> bool) {
    let id = closed_panel();
    let is_for_this_one = response
        .ctx
        .data(|data| data.get_temp(id))
        .is_some_and(opens);
    if is_for_this_one {
        response.ctx.data_mut(|data| data.remove::<Panel>(id));
        response.request_focus();
    }
}

/// The same way back, for a button of a panel that closes it, when the keyboard used it.
pub(super) fn give_the_focus_back_after(response: &Response, panel: Panel) {
    if response.has_focus() {
        response
            .ctx
            .data_mut(|data| data.insert_temp(closed_panel(), panel));
    }
}

fn field_had_the_focus() -> Id {
    Id::new("a field had the focus")
}

fn closed_panel() -> Id {
    Id::new("panel closed by the keyboard")
}
