//! What the mouse did with "Permitir", the only way to allow what an agent asks.
//!
//! It guarantees that:
//!
//! - only the primary button of a mouse counts. For egui, "Permitir" is a place and not a button, because the clicks of
//!   egui also come from the keyboard, from an accessibility tool and from a touch;
//! - a press and a release are told in the order in which they happened, also when a slow frame brings both;
//! - they are judged against [`LastCard`], the card that the user was looking at: its request, its place and whether it
//!   was enabled. They never count for a request that took that place in the meantime;
//! - what is over the button gets the click, and not the button.
//!
//! Whether the click then allows anything is decided by
//! [`PermissionQueue`](crate::permission_queue::PermissionQueue).

use bevy_egui::egui::{Event, Id, PointerButton, Pos2, Rect, Ui};
use botbullpen::agents::PermissionId;

use super::UserAction;

/// What the mouse did with "Permitir".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AllowInput {
    Press,
    Release,
    /// The button went up in another place, or the press does not count anymore.
    Cancel,
}

/// Every press and release of the primary button in one frame, in the order in which they happened: a slow frame
/// brings both together. Without an event of the mouse there is nothing, whatever the keyboard did.
///
/// A touch also comes as events of a mouse. It is not one, so its frame only cancels.
fn allow_inputs(events: &[Event], is_on_button: impl Fn(Pos2) -> bool) -> Vec<AllowInput> {
    if events
        .iter()
        .any(|event| matches!(event, Event::Touch { .. }))
    {
        return vec![AllowInput::Cancel];
    }
    events
        .iter()
        .filter_map(|event| match *event {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                ..
            } => Some(match (is_on_button(pos), pressed) {
                (true, true) => AllowInput::Press,
                (true, false) => AllowInput::Release,
                (false, _) => AllowInput::Cancel,
            }),
            Event::PointerGone => Some(AllowInput::Cancel),
            _ => None,
        })
        .collect()
}

/// The card of the frame before, which is what the user was looking at when the events of this frame happened.
#[derive(Clone, Copy)]
pub(super) struct LastCard {
    pub(super) request: PermissionId,
    frame: u64,
    /// Where "Permitir" was, only the part that could be seen.
    allow: Rect,
    is_enabled: bool,
}

impl LastCard {
    fn place() -> Id {
        Id::new("last permission card")
    }

    /// `None` when the frame before had no card.
    pub(super) fn take(ui: &Ui) -> Option<Self> {
        let last = ui.data_mut(|data| data.remove_temp::<Option<Self>>(Self::place()))??;
        (last.frame + 1 == ui.ctx().cumulative_frame_nr()).then_some(last)
    }

    /// Called at the end of each frame with a card. `allow` is where "Permitir" was drawn.
    pub(super) fn keep(ui: &Ui, request: PermissionId, allow: Rect, is_enabled: bool) {
        let last = Self {
            request,
            frame: ui.ctx().cumulative_frame_nr(),
            allow: allow.intersect(ui.clip_rect()),
            is_enabled,
        };
        ui.data_mut(|data| data.insert_temp(Self::place(), Some(last)));
    }

    /// Always about the request that was drawn, also if another one is the current now. Then they decide nothing.
    pub(super) fn inputs(&self, ui: &Ui) -> Vec<UserAction> {
        let is_on_button = |position: Pos2| {
            let layer = ui.ctx().layer_id_at(position);
            self.is_enabled
                && self.allow.contains(position)
                && layer.is_none_or(|layer| layer == ui.layer_id())
        };
        // A copy, because the closure asks egui, which waits forever for itself inside of `input`.
        let events = ui.input(|input| input.events.clone());
        allow_inputs(&events, is_on_button)
            .into_iter()
            .map(|input| match input {
                AllowInput::Press => UserAction::PressAllow(self.request),
                AllowInput::Release => UserAction::ReleaseAllow(self.request),
                AllowInput::Cancel => UserAction::CancelAllow,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use bevy_egui::egui::{Key, Modifiers, TouchDeviceId, TouchId, TouchPhase, pos2};

    use super::*;

    const BUTTON: Rect = Rect::from_min_max(pos2(100.0, 100.0), pos2(200.0, 130.0));
    const ON: Pos2 = pos2(150.0, 110.0);
    const OFF: Pos2 = pos2(50.0, 110.0);

    fn mouse(button: PointerButton, pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn inputs(events: &[Event]) -> Vec<AllowInput> {
        allow_inputs(events, |position| BUTTON.contains(position))
    }

    #[test]
    fn each_event_of_the_primary_button_counts_in_its_order() {
        use AllowInput::{Cancel, Press, Release};
        let primary = |pos, pressed| mouse(PointerButton::Primary, pos, pressed);
        assert_eq!(inputs(&[primary(ON, true)]), [Press]);
        assert_eq!(inputs(&[primary(ON, false)]), [Release]);
        assert_eq!(inputs(&[primary(OFF, true)]), [Cancel]);
        assert_eq!(inputs(&[primary(OFF, false)]), [Cancel]);
        // A slow frame.
        assert_eq!(
            inputs(&[primary(ON, true), primary(ON, false)]),
            [Press, Release]
        );
        assert_eq!(
            inputs(&[primary(OFF, true), primary(ON, false)]),
            [Cancel, Release]
        );
        assert_eq!(
            inputs(&[primary(ON, true), primary(OFF, false)]),
            [Press, Cancel]
        );
        assert_eq!(
            inputs(&[primary(ON, true), Event::PointerGone, primary(ON, false)]),
            [Press, Cancel, Release]
        );
    }

    #[test]
    fn nothing_else_is_an_event_of_the_primary_button() {
        assert_eq!(inputs(&[]), []);
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let events = [
            Event::PointerMoved(ON),
            key(Key::Enter),
            key(Key::Space),
            Event::Text(" ".to_owned()),
            mouse(PointerButton::Secondary, ON, true),
            mouse(PointerButton::Secondary, ON, false),
            mouse(PointerButton::Middle, ON, true),
        ];
        assert_eq!(inputs(&events), []);
    }

    #[test]
    fn a_touch_is_not_a_click_of_the_mouse() {
        let touch = Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(1),
            phase: TouchPhase::Start,
            pos: ON,
            force: None,
        };
        let press = mouse(PointerButton::Primary, ON, true);
        let release = mouse(PointerButton::Primary, ON, false);
        assert_eq!(
            inputs(&[touch.clone(), press.clone(), release.clone()]),
            [AllowInput::Cancel]
        );
        assert_eq!(inputs(&[press, release, touch]), [AllowInput::Cancel]);
    }
}
