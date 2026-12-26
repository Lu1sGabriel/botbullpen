//! The questions that a run needs an answer to before anything else in the window.

use std::time::Instant;

use bevy_egui::egui::{
    Align, Button, Context, Frame, Id, Label, Layout, Margin, Modal, RichText, Ui,
};
use botbullpen::agents::AgentKind;

use super::UserAction;
use super::theme::{TITLE_SIZE, Tokens};
use super::top_bar::agents_of_the_team;
use super::window_rules::Dialog;
use crate::office_state::OfficeState;
use crate::texts;

const WIDTH: f32 = 440.0;

/// Draws the open dialog, over everything else.
pub(super) fn dialog(
    context: &Context,
    open: Option<Dialog>,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let is_new = remember(context, open);
    let Some(open) = open else {
        return;
    };
    let frame = Frame::new()
        .fill(tokens.panel)
        .corner_radius(12)
        .inner_margin(Margin::same(24));
    let modal = Modal::new(Id::new("dialog")).frame(frame);
    let response = modal.show(context, |ui| {
        ui.set_width(WIDTH);
        ui.spacing_mut().item_spacing.y = 12.0;
        match open {
            Dialog::FirstRunNotice => first_run(ui, office, tokens, is_new, actions),
            Dialog::CloseDuringRun if office.is_closing() => closing(ui, office, tokens, actions),
            Dialog::CloseDuringRun => close_question(ui, tokens, is_new, actions),
        }
    });
    // Esc or a click outside. It never means yes.
    if response.should_close() {
        actions.push(UserAction::DismissDialog);
    }
}

/// Whether the dialog opened in this frame, to give the focus of the keyboard to its harmless button.
fn remember(context: &Context, open: Option<Dialog>) -> bool {
    context.data_mut(|data| {
        let last = data.get_temp_mut_or_default::<Option<Dialog>>(Id::new("last dialog"));
        let is_new = *last != open;
        *last = open;
        is_new
    })
}

fn first_run(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    is_new: bool,
    actions: &mut Vec<UserAction>,
) {
    title(ui, texts::FIRST_RUN_TITLE);
    paragraph(ui, &texts::first_run_notice(&agents_of_the_team(office)));
    buttons(ui, |ui| {
        if tokens.primary.button(ui, texts::ACCEPT_AND_START).clicked() {
            actions.push(UserAction::AcceptNotice);
        }
        harmless_button(ui, texts::CANCEL, is_new, actions);
    });
}

fn close_question(ui: &mut Ui, tokens: &Tokens, is_new: bool, actions: &mut Vec<UserAction>) {
    title(ui, texts::CLOSE_TITLE);
    paragraph(ui, texts::CLOSE_EXPLAINED);
    buttons(ui, |ui| {
        if tokens.danger.button(ui, texts::STOP_AND_CLOSE).clicked() {
            actions.push(UserAction::ConfirmClose);
        }
        harmless_button(ui, texts::KEEP_RUNNING, is_new, actions);
    });
}

/// The user confirmed, and the program waits for the agents.
fn closing(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    title(ui, texts::CLOSING_TITLE);
    paragraph(ui, texts::CLOSING_EXPLAINED);
    if !office.can_force_close(Instant::now()) {
        return;
    }
    paragraph(ui, texts::FORCE_CLOSE_EXPLAINED);
    if office.is_working(AgentKind::Gemini) {
        paragraph(ui, texts::GEMINI_MAY_GO_ON);
    }
    buttons(ui, |ui| {
        if tokens.danger.button(ui, texts::FORCE_CLOSE).clicked() {
            actions.push(UserAction::ForceClose);
        }
    });
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(TITLE_SIZE));
}

fn paragraph(ui: &mut Ui, text: &str) {
    ui.add(Label::new(text).wrap());
}

/// At the right, with the first one at the end.
fn buttons(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), content);
}

fn harmless_button(ui: &mut Ui, text: &str, is_new: bool, actions: &mut Vec<UserAction>) {
    let response = ui.add(Button::new(text));
    if is_new {
        response.request_focus();
    }
    if response.clicked() {
        actions.push(UserAction::DismissDialog);
    }
}
