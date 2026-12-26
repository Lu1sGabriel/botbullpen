//! The bar at the bottom: the request and the button that starts the run.
//!
//! During a run nothing here can be changed, so the bar is as low as it can be: a permission request needs the height, and
//! the user may have written a long text. It is low for the whole run, so that nothing moves when an agent asks.

use bevy_egui::egui::{
    Align, Frame, Id, Label, Layout, Margin, Panel, RichText, ScrollArea, TextBuffer, TextEdit,
    TextStyle, Ui, WidgetInfo, WidgetType, vec2,
};

use super::UserAction;
use super::agent_text::clean_message;
use super::pixel_frame::{PixelButton, border_of_a_bar, cut_corners};
use super::theme::Tokens;
use crate::office_state::{OfficeState, StartRefusal};
use crate::texts;

const LINES: usize = 2;
const MARGIN_OF_THE_FIELD: i8 = 8;
/// For its sentence to have two lines.
const WIDTH_OF_THE_LOCK: f32 = 150.0;
/// A longer request scrolls, so that the office always has its space.
const MOST_HEIGHT: f32 = 132.0;

pub(super) fn request_bar(
    ui: &mut Ui,
    office: &mut OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let frame = Frame::new().fill(tokens.panel).inner_margin(Margin {
        left: 16,
        right: 16,
        top: 12,
        bottom: 6,
    });
    let bar = Panel::bottom("request bar")
        .frame(frame)
        .show_separator_line(false)
        .show(ui, |ui| {
            let is_running = office.is_running();
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                // The button has its place before the field, and comes after it, also for the Tab key.
                let space = ui.spacing().item_spacing.x;
                let beside = if is_running {
                    WIDTH_OF_THE_LOCK
                } else {
                    start(tokens).width(ui).ceil()
                };
                let width = ui.available_width() - beside - 2.0 * space;
                let size = vec2(width, 0.0);
                ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    request_field(ui, office, tokens);
                    if !is_running {
                        what_to_know(ui, office, tokens);
                    }
                });
                ui.add_space(space);
                if is_running {
                    // In the place of a button that could do nothing.
                    let text = RichText::new(texts::REQUEST_IS_LOCKED).small();
                    ui.add(Label::new(text.color(tokens.ink_muted)).wrap());
                } else {
                    start_button(ui, office, tokens, actions);
                }
            });
        });
    border_of_a_bar(ui.painter(), bar.response.rect, Align::Min, tokens);
}

fn request_field(ui: &mut Ui, office: &mut OfficeState, tokens: &Tokens) {
    let mut area = ScrollArea::vertical()
        .id_salt("request")
        .max_height(MOST_HEIGHT);
    if office.is_running() {
        let row = ui.text_style_height(&TextStyle::Body);
        #[expect(clippy::cast_precision_loss, reason = "they are two")]
        let height = LINES as f32 * row + 2.0 * f32::from(MARGIN_OF_THE_FIELD);
        area = area.max_height(height).min_scrolled_height(height);
    }
    let field = area.show(ui, |ui| {
        if let Some(request) = office.request_mut() {
            show_request(ui, request, false);
        } else {
            // Locked, and it can still be selected and copied.
            show_request(ui, &mut office.request(), true);
        }
    });
    cut_corners(ui.painter(), field.inner_rect, tokens.panel);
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
        .margin(Margin::symmetric(10, MARGIN_OF_THE_FIELD));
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
        if let Some(refusal) = blocking_refusal(office) {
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

fn start(tokens: &Tokens) -> PixelButton<'_> {
    PixelButton::new(texts::START, tokens).padding(vec2(22.0, 12.0))
}

fn start_button(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    let is_ready = blocking_refusal(office).is_none();
    let colors = if is_ready {
        tokens.primary
    } else {
        tokens.common
    };
    let button = start(tokens).colors(colors);
    if ui.add_enabled(is_ready, button).clicked() {
        actions.push(UserAction::Start);
    }
}
