//! The bar at the bottom: the request and the button that starts the run.
//!
//! While the user prepares a correction, the field has what to correct, and the request of the first run is above it only
//! to be read.
//!
//! During a run nothing here can be changed, so the bar is as low as it can be: a permission request needs the height, and
//! the user may have written a long text. It is low for the whole run, so that nothing moves when an agent asks.

use std::sync::Arc;

use bevy_egui::egui::text::{LayoutJob, TextFormat};
use bevy_egui::egui::{
    Align, Frame, Galley, Id, Label, Layout, Margin, Panel, RichText, ScrollArea, TextBuffer,
    TextEdit, TextStyle, Ui, WidgetInfo, WidgetType, vec2,
};

use super::UserAction;
use super::agent_text::clean_message;
use super::escape_key::take_the_focus_after;
use super::lettering::reading_font;
use super::pixel_frame::{PixelButton, border_of_a_bar, cut_corners};
use super::theme::{SMALL_TEXT_SIZE, Tokens};
use crate::office_state::{OfficeState, Panel as OpenPanel, StartRefusal};
use crate::texts;

const LINES: usize = 2;
const MARGIN_OF_THE_FIELD: i8 = 7;
/// During a run, when the height is for a permission request.
const MARGIN_OF_THE_LOCKED_FIELD: i8 = 4;
/// What the sentence of the lock leaves, for it to be in one row.
const LEAST_WIDTH_OF_THE_FIELD: f32 = 400.0;
const WIDTH_OF_THE_LOCK_IN_TWO_ROWS: f32 = 150.0;
/// A longer request scrolls, so that the office always has its space.
const MOST_HEIGHT: f32 = 132.0;
/// The same while a correction is prepared, when the bar also has the first request: the result stays readable above it.
const MOST_HEIGHT_OF_A_CORRECTION: f32 = 96.0;
const MARGIN_OF_THE_FIRST_REQUEST: i8 = 4;
/// With the one below it, not higher than the field and its line: the bar keeps its height when the second one appears.
const HEIGHT_OF_START: f32 = 41.0;
const HEIGHT_OF_ANOTHER_BUTTON: f32 = 26.0;

pub(super) fn request_bar(
    ui: &mut Ui,
    office: &mut OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let frame = Frame::new().fill(tokens.panel).inner_margin(Margin {
        left: 16,
        right: 16,
        top: 8,
        bottom: 6,
    });
    let bar = Panel::bottom("request bar")
        .frame(frame)
        .show_separator_line(false)
        .show(ui, |ui| {
            let is_running = office.is_running();
            let is_correcting = !is_running && office.request_under_correction().is_some();
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                // The button has its place before the field, and comes after it, also for the Tab key.
                let space = ui.spacing().item_spacing.x;
                let why_it_is_locked = why_it_is_locked(ui, tokens);
                let beside = if is_running {
                    why_it_is_locked.size().x
                } else {
                    width_of_the_buttons(ui, is_correcting, office.is_installing(), tokens)
                };
                let width = ui.available_width() - beside - 2.0 * space;
                let size = vec2(width, 0.0);
                ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if is_correcting {
                        first_request(ui, office, tokens);
                    }
                    request_field(ui, office, tokens);
                    if !is_running {
                        what_to_know(ui, office, tokens);
                    }
                });
                ui.add_space(space);
                if is_running {
                    // In the place of a button that could do nothing.
                    let height = height_of_lines(ui, MARGIN_OF_THE_LOCKED_FIELD);
                    let middle = Layout::left_to_right(Align::Center);
                    ui.allocate_ui_with_layout(vec2(beside, height), middle, |ui| {
                        ui.add(Label::new(why_it_is_locked));
                    });
                } else {
                    let size = vec2(beside, 0.0);
                    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        buttons(ui, office, beside, is_correcting, tokens, actions);
                    });
                }
            });
        });
    border_of_a_bar(ui.painter(), bar.response.rect, Align::Min, tokens);
}

/// In one row, or in two of them with a zoom that leaves too little for the field.
fn why_it_is_locked(ui: &Ui, tokens: &Tokens) -> Arc<Galley> {
    let font = reading_font(ui.ctx(), SMALL_TEXT_SIZE);
    let in_rows_of = |width: f32| {
        let text = texts::REQUEST_IS_LOCKED.to_owned();
        ui.painter()
            .layout(text, font.clone(), tokens.ink_muted, width)
    };
    let whole = in_rows_of(f32::INFINITY);
    if ui.available_width() - whole.size().x >= LEAST_WIDTH_OF_THE_FIELD {
        whole
    } else {
        in_rows_of(WIDTH_OF_THE_LOCK_IN_TWO_ROWS)
    }
}

/// What was asked in the first run, which goes again to the agents, and then the title of the field.
fn first_request(ui: &mut Ui, office: &OfficeState, tokens: &Tokens) {
    let Some(mut request) = office.request_under_correction() else {
        return;
    };
    let font = reading_font(ui.ctx(), SMALL_TEXT_SIZE);
    let small = |color| TextFormat::simple(font.clone(), color);
    let title = RichText::new(texts::FIRST_REQUEST).small();
    ui.label(title.color(tokens.ink_muted));
    ScrollArea::vertical()
        .id_salt("first request")
        .max_height(height_of_lines(ui, MARGIN_OF_THE_FIRST_REQUEST))
        .show(ui, |ui| {
            let text = TextEdit::multiline(&mut request)
                .background_color(ui.visuals().panel_fill)
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, MARGIN_OF_THE_FIRST_REQUEST));
            ui.add(text).widget_info(|| {
                WidgetInfo::labeled(WidgetType::TextEdit, false, texts::FIRST_REQUEST)
            });
        });
    let mut title = LayoutJob::default();
    title.append(texts::WHAT_TO_CORRECT, 0.0, small(tokens.ink));
    title.append(
        texts::EDITS_ARE_ALSO_IN_THE_DIFF,
        2.0 * tokens.space,
        small(tokens.ink_muted),
    );
    ui.add(Label::new(title).wrap());
}

fn height_of_lines(ui: &Ui, margin: i8) -> f32 {
    let row = ui.text_style_height(&TextStyle::Body);
    #[expect(clippy::cast_precision_loss, reason = "they are two")]
    let rows = LINES as f32 * row;
    rows + 2.0 * f32::from(margin)
}

fn request_field(ui: &mut Ui, office: &mut OfficeState, tokens: &Tokens) {
    let purpose = if office.request_under_correction().is_some() {
        Purpose::Correction
    } else {
        Purpose::Request
    };
    let most_height = match purpose {
        Purpose::Request => MOST_HEIGHT,
        Purpose::Correction => MOST_HEIGHT_OF_A_CORRECTION,
    };
    let mut area = ScrollArea::vertical()
        .id_salt("request")
        .max_height(most_height)
        // Otherwise it would only have what the bar had in the frame before.
        .min_scrolled_height(most_height);
    if office.is_running() {
        let height = height_of_lines(ui, MARGIN_OF_THE_LOCKED_FIELD);
        area = area.max_height(height).min_scrolled_height(height);
    }
    let field = area.show(ui, |ui| {
        if let Some(request) = office.request_mut() {
            show_request(ui, request, purpose, false);
        } else {
            // Locked, and it can still be selected and copied.
            show_request(ui, &mut office.request(), purpose, true);
        }
    });
    cut_corners(ui.painter(), field.inner_rect, tokens.panel);
}

/// What the field has.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Request,
    Correction,
}

fn show_request(ui: &mut Ui, request: &mut dyn TextBuffer, purpose: Purpose, is_locked: bool) {
    let (background, margin) = if is_locked {
        (ui.visuals().panel_fill, MARGIN_OF_THE_LOCKED_FIELD)
    } else {
        (ui.visuals().text_edit_bg_color(), MARGIN_OF_THE_FIELD)
    };
    let field = TextEdit::multiline(request)
        // The same one with or without something above it, for the focus and the cursor.
        .id(Id::new("text of the request"))
        .background_color(background)
        .hint_text(texts::REQUEST_HINT)
        .desired_rows(LINES)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(10, margin));
    let response = ui.add(field);
    if is_ready_to_write(ui, purpose) {
        response.request_focus();
    }
    let name = match purpose {
        Purpose::Request => texts::REQUEST,
        Purpose::Correction => texts::WHAT_TO_CORRECT,
    };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, !is_locked, name));
}

/// The program opens ready to write a request, and "Mandar corrigir" leads to what has to be corrected.
fn is_ready_to_write(ui: &Ui, purpose: Purpose) -> bool {
    let last = ui.data_mut(|data| {
        let last = data.get_temp_mut_or_default::<Option<Purpose>>(Id::new("purpose of the bar"));
        last.replace(purpose)
    });
    last.is_none_or(|last| last != purpose && purpose == Purpose::Correction)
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
    PixelButton::new(texts::START, tokens)
        .padding(vec2(22.0, 12.0))
        .lights_up_when_new()
}

/// The ones below "Começar" have their place also before they are there, so that the field keeps its width.
fn width_of_the_buttons(ui: &Ui, is_correcting: bool, is_installing: bool, tokens: &Tokens) -> f32 {
    let width_of = |text| PixelButton::new(text, tokens).small().width(ui);
    let mut width = [texts::SEE_RESULT, texts::SEE_THE_REASON]
        .map(width_of)
        .into_iter()
        .fold(start(tokens).width(ui), f32::max);
    if is_installing {
        width = width.max(width_of(texts::introduction::SEE_THE_INSTALLATION));
    }
    if is_correcting {
        width = width.max(width_of(texts::GIVE_UP_CORRECTION));
    }
    width.ceil() + 1.0
}

fn buttons(
    ui: &mut Ui,
    office: &OfficeState,
    width: f32,
    is_correcting: bool,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    start_button(ui, office, width, tokens, actions);
    let another = |text| {
        PixelButton::new(text, tokens)
            .small()
            .fills(vec2(width, HEIGHT_OF_ANOTHER_BUTTON))
            .lights_up_when_new()
    };
    if is_correcting && ui.add(another(texts::GIVE_UP_CORRECTION)).clicked() {
        actions.push(UserAction::CancelCorrection);
    }
    let has_reason = matches!(
        office.start_refusal(),
        Some(
            StartRefusal::ProjectWithProblem(_)
                | StartRefusal::ProgramWithProblem(_)
                | StartRefusal::GitWithProblem
        )
    );
    if has_reason
        && office.panel() != OpenPanel::Check
        && ui.add(another(texts::SEE_THE_REASON)).clicked()
    {
        actions.push(UserAction::OpenCheck);
    }
    let see = texts::introduction::SEE_THE_INSTALLATION;
    if office.is_installing() && ui.add(another(see)).clicked() {
        actions.push(UserAction::PreparePrograms);
    }
    // The way back to the result after its panel was closed, or gave its place to a person.
    let result = office
        .first_result_tab()
        .filter(|_| !matches!(office.panel(), OpenPanel::Result(_)));
    if let Some(tab) = result {
        let response = ui.add(another(texts::SEE_RESULT));
        take_the_focus_after(&response, |panel| matches!(panel, OpenPanel::Result(_)));
        if response.clicked() {
            actions.push(UserAction::OpenResultTab(tab));
        }
    }
}

fn start_button(
    ui: &mut Ui,
    office: &OfficeState,
    width: f32,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let is_ready = blocking_refusal(office).is_none();
    let colors = if is_ready {
        tokens.primary
    } else {
        tokens.common
    };
    let button = start(tokens)
        .colors(colors)
        .fills(vec2(width, HEIGHT_OF_START));
    if ui.add_enabled(is_ready, button).clicked() {
        actions.push(UserAction::Start);
    }
}
