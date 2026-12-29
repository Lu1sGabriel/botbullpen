//! The panel beside the office. It is only the place, with the two buttons that change it: each kind of panel draws what
//! is inside.

use bevy_egui::egui::{CentralPanel, Frame, Id, Margin, Panel, Rect, Ui};

use super::UserAction;
use super::check_panel::check_panel;
use super::introduction::introduction;
use super::living_office::ShownOffice;
use super::look_panel::{forget_the_look, look_panel};
use super::panel_slide::PanelSlide;
use super::person_panel::person_panel;
use super::pixel_frame::{PixelButton, border_of_a_panel};
use super::result_panel::{forget_result, result_panel};
use super::seen_panel::was_seen_by_the_click;
use super::settings_panel::settings_panel;
use super::theme::Tokens;
use crate::office_state::{OfficeState, Panel as OpenPanel};
use crate::texts;

/// How much of the window it takes, between the two limits. The office keeps more than half of the smallest window.
const PART_OF_THE_WINDOW: f32 = 0.44;
const LEAST_WIDTH: f32 = 440.0;
const MOST_WIDTH: f32 = 640.0;

/// Drawn after the bars and before the office, which gets what is left.
pub(super) fn side_panel(
    ui: &mut Ui,
    office: &mut OfficeState,
    shown: Option<ShownOffice<'_>>,
    slide: &mut PanelSlide,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    if office.outcome_view().is_none() {
        forget_result(ui);
    }
    if !matches!(office.panel(), OpenPanel::Look { .. }) {
        forget_the_look(ui);
    }
    if is_drawn(office) {
        slide.panel(ui, |ui| {
            place_with_its_content(ui, office, shown, tokens, actions);
        });
    }
}

fn place_with_its_content(
    ui: &mut Ui,
    office: &mut OfficeState,
    shown: Option<ShownOffice<'_>>,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let frame = Frame::new().fill(tokens.panel).inner_margin(Margin {
        left: 16,
        // The scroll bar is close to the end of a narrow one. A wide one ends where the bars end.
        right: if is_the_whole_space(office) { 16 } else { 12 },
        top: 10,
        bottom: 10,
    });
    let place = if is_the_whole_space(office) {
        let content = |ui: &mut Ui| open_panel(ui, office, shown, tokens, actions);
        CentralPanel::default().frame(frame).show(ui, content)
    } else {
        Panel::right("side panel")
            .exact_size(width_beside_the_office(ui.max_rect()))
            .resizable(false)
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| open_panel(ui, office, shown, tokens, actions))
    };
    border_of_a_panel(ui.painter(), place.response.rect, tokens);
}

fn width_beside_the_office(space: Rect) -> f32 {
    (space.width() * PART_OF_THE_WINDOW)
        .clamp(LEAST_WIDTH, MOST_WIDTH)
        .round()
}

/// The end of the space without a panel.
pub(super) fn left_of_the_panel(office: &OfficeState, space: Rect) -> f32 {
    if is_the_whole_space(office) {
        space.left()
    } else if is_drawn(office) {
        space.right() - width_beside_the_office(space)
    } else {
        space.right()
    }
}

fn is_drawn(office: &OfficeState) -> bool {
    match office.panel() {
        OpenPanel::Person { .. }
        | OpenPanel::Look { .. }
        | OpenPanel::Result(_)
        | OpenPanel::Check
        | OpenPanel::Introduction
        | OpenPanel::Settings => true,
        OpenPanel::Closed => false,
    }
}

fn open_panel(
    ui: &mut Ui,
    office: &mut OfficeState,
    shown: Option<ShownOffice<'_>>,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    match office.panel() {
        OpenPanel::Person { role, tab } => person_panel(ui, office, role, tab, tokens, actions),
        OpenPanel::Look { role, tab } => look_panel(ui, office, role, tab, tokens, actions),
        OpenPanel::Result(tab) => result_panel(ui, office, tab, tokens, actions),
        OpenPanel::Check => check_panel(ui, office, tokens, actions),
        OpenPanel::Settings => settings_panel(ui, office, tokens, actions),
        OpenPanel::Introduction => introduction(ui, office, shown, tokens, actions),
        OpenPanel::Closed => {}
    }
}

/// The panel is enlarged, or it is the introduction, and there is no place for the office. The bars stay: "Parar tudo" is always one click away.
pub(super) fn is_the_whole_space(office: &OfficeState) -> bool {
    let is_large = office.is_panel_enlarged() || office.panel() == OpenPanel::Introduction;
    is_large && is_drawn(office)
}

/// Between the other things of the row with [`size_and_close`] and these two buttons, in this frame. `None` when it cannot be
/// seen.
pub(super) fn take_empty_part_of_the_row(ui: &Ui) -> Option<Rect> {
    ui.data_mut(|data| data.remove_temp::<Option<Rect>>(empty_part_of_the_row()))
        .flatten()
}

/// For [`take_empty_part_of_the_row`], in this same frame.
pub(super) fn remember_empty_part_of_the_row(ui: &Ui, empty_part: Rect) {
    // The first row of the result leaves when the user scrolls a small window.
    let is_seen = ui.clip_rect().contains_rect(empty_part);
    ui.data_mut(|data| data.insert_temp(empty_part_of_the_row(), is_seen.then_some(empty_part)));
}

fn empty_part_of_the_row() -> Id {
    Id::new("empty part of the row of the panel")
}

/// The two last buttons of the first row of a panel, at its right.
pub(super) fn size_and_close(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let is_enlarged = office.is_panel_enlarged();
    let size = if is_enlarged {
        texts::REDUCE
    } else {
        texts::ENLARGE
    };
    let [size, close] = [size, texts::CLOSE].map(|text| PixelButton::new(text, tokens).small());
    // From left to right, which is also the way of the Tab key.
    let both = size.width(ui) + close.width(ui) + ui.spacing().item_spacing.x;
    let left = ui.cursor().left();
    ui.add_space((ui.available_width() - both).floor().max(0.0));
    let size = ui.add(size);
    let empty_part = size.rect.with_min_x(left).with_max_x(size.rect.left());
    remember_empty_part_of_the_row(ui, empty_part);
    if size.clicked() {
        actions.push(UserAction::EnlargePanel(!is_enlarged));
    }
    let close = ui.add(close);
    if close.clicked() && was_seen_by_the_click(&close) {
        actions.push(UserAction::ClosePanel);
    }
}
