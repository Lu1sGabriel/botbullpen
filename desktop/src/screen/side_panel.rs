//! The panel beside the office. It is only the place: each kind of panel draws what is inside.
//!
//! For now only the one of a person exists. While the state says that another one is open, nothing is drawn here.

use bevy_egui::egui::{CentralPanel, Frame, Margin, Panel, Ui};

use super::UserAction;
use super::person_panel::person_panel;
use super::pixel_frame::border_of_a_panel;
use super::theme::Tokens;
use crate::office_state::{OfficeState, Panel as OpenPanel};

/// How much of the window it takes, between the two limits. The office keeps more than half of the smallest window.
const PART_OF_THE_WINDOW: f32 = 0.44;
const LEAST_WIDTH: f32 = 440.0;
const MOST_WIDTH: f32 = 640.0;

/// Drawn after the bars and before the office, which gets what is left.
pub(super) fn side_panel(
    ui: &mut Ui,
    office: &mut OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let OpenPanel::Person { role, tab } = office.panel() else {
        return;
    };
    let frame = Frame::new().fill(tokens.panel).inner_margin(Margin {
        left: 16,
        right: 12,
        top: 10,
        bottom: 10,
    });
    let place = if office.is_panel_enlarged() {
        let content = |ui: &mut Ui| person_panel(ui, office, role, tab, tokens, actions);
        CentralPanel::default().frame(frame).show(ui, content)
    } else {
        let width = (ui.max_rect().width() * PART_OF_THE_WINDOW).clamp(LEAST_WIDTH, MOST_WIDTH);
        Panel::right("side panel")
            .exact_size(width.round())
            .resizable(false)
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| {
                person_panel(ui, office, role, tab, tokens, actions);
            })
    };
    border_of_a_panel(ui.painter(), place.response.rect, tokens);
}

/// The panel is enlarged, and there is no place for the office. The bars stay: "Parar tudo" is always one click away.
pub(super) fn is_the_whole_space(office: &OfficeState) -> bool {
    office.is_panel_enlarged() && matches!(office.panel(), OpenPanel::Person { .. })
}
