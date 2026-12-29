//! What the panels with titles, fields and buttons are made of.

use bevy_egui::egui::{
    Id, Label, Margin, Response, RichText, ScrollArea, TextEdit, Ui, WidgetInfo, WidgetType,
};

use super::UserAction;
use super::lettering::{name_font, title_font};
use super::panel_slide::content_that_arrives;
use super::pixel_frame::{PixelButton, cut_corners};
use super::scroll_keys::keyboard_scroll;
use super::side_panel::size_and_close;
use super::theme::{TEXT_SIZE, TITLE_SIZE, Tokens};
use crate::office_state::OfficeState;

/// Before each part, and what is about it stays close.
pub(super) const SPACE_BETWEEN_PARTS: f32 = 10.0;

/// The first row of a panel, with the two buttons that every panel has.
pub(super) fn first_row(
    ui: &mut Ui,
    name: &str,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens.space_small;
        ui.label(RichText::new(name).font(title_font(ui.ctx(), TITLE_SIZE)));
        size_and_close(ui, office, tokens, actions);
    });
}

/// Everything below the first row. It scrolls with the mouse and, when there is more than what is seen, with the keyboard.
pub(super) fn scrolling(ui: &mut Ui, name: &str, tokens: &Tokens, content: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    let area = ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink(false)
        .show(ui, |ui| {
            stay_beside_the_scroll_bar(ui, width, tokens);
            content_that_arrives(ui, content);
        });
    let furthest = area.content_size.y - area.inner_rect.height();
    if furthest <= 1.0 {
        return;
    }
    let keys = Id::new((name, "keys"));
    let moved = keyboard_scroll(ui, area.inner_rect, keys, name, tokens);
    if moved != 0.0 {
        let mut state = area.state;
        state.offset.y = (state.offset.y + moved).clamp(0.0, furthest);
        state.store(ui.ctx(), area.id);
    }
}

/// The first thing inside of a place that scrolls. `width` is the one outside of it: only with a scroll bar the content is
/// narrower than that, and then it stays out of its way.
pub(super) fn stay_beside_the_scroll_bar(ui: &mut Ui, width: f32, tokens: &Tokens) {
    let left = ui.available_width();
    if left < width {
        ui.set_max_width(left - tokens.space);
    }
}

pub(super) fn title(ui: &mut Ui, text: &str) {
    ui.add_space(SPACE_BETWEEN_PARTS);
    let font = name_font(ui.ctx(), TEXT_SIZE);
    ui.label(RichText::new(text).font(font).strong());
}

pub(super) fn paragraph(ui: &mut Ui, text: &str) {
    ui.add(Label::new(text).wrap());
}

/// Something about what is above it.
pub(super) fn explanation(ui: &mut Ui, text: &str, tokens: &Tokens) {
    let text = RichText::new(text).small().color(tokens.ink_muted);
    ui.add(Label::new(text).wrap());
}

pub(super) fn warning(ui: &mut Ui, text: &str) {
    paragraph(ui, &format!("⚠ {text}"));
}

/// A button that the keyboard brings to what is seen of the panel.
pub(super) fn add_button(ui: &mut Ui, button: PixelButton) -> Response {
    let response = ui.add(button);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    response
}

/// One button for each option, with the one that is chosen down. Gives another one when the user chooses it.
pub(super) fn one_of<T: Copy + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str)],
    chosen: T,
    tokens: &Tokens,
) -> Option<T> {
    let options = options.iter().map(|(option, text)| (*option, *text, *text));
    one_of_named(ui, options, chosen, tokens)
}

/// As [`one_of`], where the text says little without the title above it: the last part of each option is what the screen
/// reader says. It begins with the text, for who speaks to click.
pub(super) fn one_of_named<'a, T: Copy + PartialEq>(
    ui: &mut Ui,
    options: impl IntoIterator<Item = (T, &'a str, &'a str)>,
    chosen: T,
    tokens: &Tokens,
) -> Option<T> {
    let mut another = None;
    ui.horizontal_wrapped(|ui| {
        for (option, text, name) in options {
            let is_chosen = option == chosen;
            let button = PixelButton::new(text, tokens)
                .name(name)
                .selected(is_chosen);
            if add_button(ui, button).clicked() && !is_chosen {
                another = Some(option);
            }
        }
    });
    another
}

/// A locked one can still be selected and copied: what is typed there is never kept.
pub(super) fn text_field(
    ui: &mut Ui,
    field: TextEdit<'_>,
    name: &str,
    is_locked: bool,
    tokens: &Tokens,
) -> Response {
    let background = if is_locked {
        tokens.panel
    } else {
        tokens.field
    };
    let field = field
        .background_color(background)
        .desired_width(f32::INFINITY)
        .margin(Margin::symmetric(10, 7));
    let response = ui.add(field);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, !is_locked, name));
    cut_corners(ui.painter(), response.rect, tokens.panel);
    response
}
