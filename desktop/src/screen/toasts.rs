//! The short words about a small thing that the user did, such as "Copiado". They leave by themselves, so an error, a
//! request or how a run ended never comes here.

use std::time::{Duration, Instant};

use bevy::prelude::Resource;
use bevy_egui::egui::accesskit::Live;
use bevy_egui::egui::{Align2, Area, Context, Frame, Id, Label, Margin, Order, Rect, Shape, vec2};

use super::pixel_frame::{FRAME_WIDTH, FrameColors, pixel_frame};
use super::theme::Tokens;
use crate::texts;

const TIME_ON_THE_SCREEN: Duration = Duration::from_millis(2_500);
/// From the corner of the office.
const MARGIN: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Toast {
    /// The settings are in the file.
    Saved,
    Copied,
}

/// The one on the screen. A new one takes its place, because only the last thing that the user did matters.
#[derive(Resource, Default)]
pub(super) struct Toasts {
    current: Option<ShownToast>,
    count: u64,
}

#[derive(Clone, Copy)]
pub(super) struct ShownToast {
    toast: Toast,
    /// The same words again are another toast, for the screen reader to say them again.
    number: u64,
    until: Instant,
}

impl Toasts {
    pub(super) fn show(&mut self, toast: Toast, now: Instant) {
        self.count += 1;
        self.current = Some(ShownToast {
            toast,
            number: self.count,
            until: now + TIME_ON_THE_SCREEN,
        });
    }

    pub(super) fn current(&self, now: Instant) -> Option<ShownToast> {
        self.current.filter(|shown| now < shown.until)
    }

    /// When the window has to draw a frame without it.
    pub(super) fn next_moment(&self, now: Instant) -> Option<Instant> {
        self.current(now).map(|shown| shown.until)
    }
}

/// Where nothing important is below it.
#[derive(Clone, Copy)]
pub(super) enum ToastPlace {
    /// The one at the bottom and at the left of this space.
    Corner(Rect),
    /// The part of a row of buttons that none of them uses. The toast is as low as the row.
    EmptyPartOfARow(Rect),
}

/// Over what is there. It takes no click, no focus and no space from anything, and it neither fades nor moves.
pub(super) fn toast(context: &Context, place: ToastPlace, shown: ShownToast, tokens: &Tokens) {
    let (position, pivot, space_around_the_words) = match place {
        ToastPlace::Corner(space) => (
            space.left_bottom() + vec2(MARGIN, -MARGIN),
            Align2::LEFT_BOTTOM,
            Margin::symmetric(14, 9),
        ),
        ToastPlace::EmptyPartOfARow(space) => (
            space.center(),
            Align2::CENTER_CENTER,
            Margin::symmetric(14, 3),
        ),
    };
    let words = match shown.toast {
        Toast::Saved => texts::SAVED,
        Toast::Copied => texts::COPIED,
    };
    Area::new(Id::new(("toast", shown.number)))
        .order(Order::Foreground)
        .fixed_pos(position)
        .pivot(pivot)
        .interactable(false)
        .fade_in(false)
        .show(context, |ui| {
            // Its size is known only after the words are there.
            let background = ui.painter().add(Shape::Noop);
            let frame = Frame::new().inner_margin(space_around_the_words);
            let inside = frame.show(ui, |ui| {
                let label = Label::new(format!("✔ {words}")).extend().selectable(false);
                let response = ui.add(label);
                // It has no focus, so the screen reader is told to say it.
                ui.ctx()
                    .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
            });
            let colors = FrameColors {
                outline: tokens.outline,
                edge: tokens.edge,
                fill: tokens.panel,
            };
            let area = inside.response.rect.expand(FRAME_WIDTH / 2.0);
            let painter = ui.painter();
            painter.set(background, pixel_frame(painter, area, colors));
        });
}
