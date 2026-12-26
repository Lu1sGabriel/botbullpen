//! The bar at the bottom: the request and the button that starts the run.

use bevy_egui::egui::{
    Align, Button, Frame, Id, Layout, Margin, Panel, RichText, ScrollArea, TextBuffer, TextEdit,
    Ui, WidgetInfo, WidgetType, vec2,
};

use super::UserAction;
use super::agent_text::clean_message;
use super::theme::Tokens;
use crate::office_state::{OfficeState, StartRefusal};
use crate::texts;

const LINES: usize = 3;
/// A longer request scrolls, so that the office always has its space.
const MOST_HEIGHT: f32 = 132.0;

pub(super) fn request_bar(
    ui: &mut Ui,
    office: &mut OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let frame = Frame::new()
        .fill(tokens.panel)
        .inner_margin(Margin::symmetric(16, 12));
    Panel::bottom("request bar").frame(frame).show(ui, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            start_button(ui, office, tokens, actions);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                request_field(ui, office);
                what_to_know(ui, office, tokens);
            });
        });
    });
}

fn request_field(ui: &mut Ui, office: &mut OfficeState) {
    ScrollArea::vertical()
        .id_salt("request")
        .max_height(MOST_HEIGHT)
        .show(ui, |ui| {
            if let Some(request) = office.request_mut() {
                show_request(ui, request, false);
            } else {
                // Locked, and it can still be selected and copied.
                show_request(ui, &mut office.request(), true);
            }
        });
}

fn show_request(ui: &mut Ui, request: &mut dyn TextBuffer, is_locked: bool) {
    let background = if is_locked {
        ui.visuals().panel_fill
    } else {
        ui.visuals().text_edit_bg_color()
    };
    let field = TextEdit::multiline(request)
        .background_color(background)
        .hint_text(texts::REQUEST_HINT)
        .desired_rows(LINES)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(10, 8));
    let response = ui.add(field);
    if is_the_first_time(ui) {
        response.request_focus();
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, !is_locked, texts::REQUEST));
}

/// The program opens ready to write a request.
fn is_the_first_time(ui: &Ui) -> bool {
    let was_drawn = Id::new("request was drawn");
    ui.data_mut(|data| !std::mem::replace(data.get_temp_mut_or_default(was_drawn), true))
}

/// Always visible, and not only after a click on a button that does nothing.
fn what_to_know(ui: &mut Ui, office: &OfficeState, tokens: &Tokens) {
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(tokens.ink_muted);
        if office.is_running() {
            ui.label(RichText::new(texts::REQUEST_IS_LOCKED).small());
        } else if let Some(refusal) = blocking_refusal(office) {
            clean_message(ui, &texts::start_refusal(&refusal), tokens);
        } else if let Some(warning) = office.start_warning() {
            ui.label(warning);
        } else {
            // The bar keeps its height when the reason leaves.
            ui.label("");
        }
    });
}

/// What the user has to do before the button works. The notice of a new project is asked by the click.
fn blocking_refusal(office: &OfficeState) -> Option<StartRefusal> {
    office
        .start_refusal()
        .filter(|refusal| *refusal != StartRefusal::NeedsNotice)
}

fn start_button(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    ui.spacing_mut().button_padding = vec2(24.0, 11.0);
    let clicked = if blocking_refusal(office).is_none() {
        tokens.primary.button(ui, texts::START).clicked()
    } else {
        ui.add_enabled(false, Button::new(texts::START)).clicked()
    };
    if clicked {
        actions.push(UserAction::Start);
    }
}
