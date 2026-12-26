//! What the program has to tell and that no message of a person has, such as a run that could not start. It
//! stays until the user closes it.

use bevy_egui::egui::{Align, Button, Frame, Layout, Margin, Panel, RichText, Ui};

use super::UserAction;
use super::agent_text::clean_message;
use super::theme::Tokens;
use crate::office_state::OfficeState;
use crate::texts;

/// Below the bar at the top, and only when there is a notice.
pub(super) fn notice_strip(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let Some(notice) = office.notice() else {
        return;
    };
    let frame = Frame::new()
        .fill(tokens.attention)
        .inner_margin(Margin::symmetric(16, 8));
    Panel::top("notice").frame(frame).show(ui, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if ui.add(Button::new(texts::DISMISS)).clicked() {
                actions.push(UserAction::DismissNotice);
            }
            let others = office.waiting_notices().saturating_sub(1);
            if others > 0 {
                let text = RichText::new(texts::more_notices(others));
                ui.label(text.color(tokens.on_attention));
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.visuals_mut().override_text_color = Some(tokens.on_attention);
                clean_message(ui, notice, tokens);
            });
        });
    });
}
