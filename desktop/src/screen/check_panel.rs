//! What was found about the programs and the folder, and what the user can do about each problem. Nothing here installs,
//! updates or signs in: a button leads to the introduction, which does it, and the address of a page is a text to copy.

use bevy_egui::egui::{Align, Color32, Frame, Label, Layout, Margin, RichText, Stroke, Ui};
use botbullpen::agents::{AgentKind, CODEX_MINIMUM_VERSION};
use botbullpen::presentation::agent_name;
use botbullpen::program_check::TESTED_GEMINI_VERSION;

use super::UserAction;
use super::agent_text::{clean_message, drawable};
use super::lettering::name_font;
use super::panel_parts::{add_button, explanation, first_row, paragraph, scrolling};
use super::pixel_frame::PixelButton;
use super::theme::{TEXT_SIZE, Tokens};
use crate::clean_text::{CleanMessage, CleanText};
use crate::office_state::{CheckState, OfficeState, ShownProgram, ShownStatus, WhatToDo};
use crate::texts;

/// Small, so that the last one is seen in the smallest window with what to do about it.
const SPACE_BETWEEN_PROGRAMS: f32 = 6.0;
const SPACE_BETWEEN_LINES: f32 = 2.0;

pub(super) fn check_panel(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    first_row(ui, texts::CHECK, office, tokens, actions);
    scrolling(ui, texts::CHECK, tokens, |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_BETWEEN_PROGRAMS;
        explanation(ui, texts::CHECK_EXPLAINED, tokens);
        for kind in AgentKind::ALL {
            let help = |what| Some(texts::how_to_repair_agent(kind, what));
            let item = Item::of_program(agent_name(kind), office.agent_check(kind), help);
            item.draw(ui, tokens, actions, |ui, _| {
                let about_the_version = match kind {
                    AgentKind::Claude => return,
                    AgentKind::Gemini => texts::tested_version(TESTED_GEMINI_VERSION),
                    AgentKind::Codex => texts::codex_versions(CODEX_MINIMUM_VERSION),
                };
                explanation(ui, &about_the_version, tokens);
            });
        }
        let help = |what| (what == WhatToDo::Install).then_some(texts::HOW_TO_INSTALL_GIT);
        let git = Item::of_program(texts::GIT, office.git_check(), help);
        git.draw(ui, tokens, actions, |_, _| {});
        project(ui, office, tokens, actions);
        if add_button(ui, PixelButton::new(texts::CHECK_AGAIN, tokens)).clicked() {
            actions.push(UserAction::CheckAgain);
        }
    });
}

fn project(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    let Some(folder) = office.project_text() else {
        let item = Item::new(texts::PROJECT_FOLDER, Status::NotChosen);
        item.draw(ui, tokens, actions, |ui, actions| {
            let choose = PixelButton::new(texts::CHOOSE_FOLDER, tokens);
            if office.can_choose_project()
                && add_button(ui, choose.colors(tokens.primary)).clicked()
            {
                actions.push(UserAction::PickProject);
            }
        });
        return;
    };
    let status = Status::of(office.project_check(), |status| status);
    let item = Item::new(texts::PROJECT_FOLDER, status);
    item.draw(ui, tokens, actions, |ui, _| {
        let folder = drawable(ui.ctx(), folder.as_str()).into_owned();
        explanation(ui, &folder, tokens);
    });
}

/// How far a check is, for the screen.
#[derive(Clone, Copy)]
enum Status<'a> {
    Checking,
    NotChosen,
    Known(&'a ShownStatus),
}

impl<'a> Status<'a> {
    fn of<T>(state: &'a CheckState<T>, status_of: impl Fn(&'a T) -> &'a ShownStatus) -> Self {
        match state {
            // The check begins in the next frame, or after the user stops typing.
            CheckState::NotChecked | CheckState::Checking => Self::Checking,
            CheckState::Done(found) => Self::Known(status_of(found)),
        }
    }

    /// Never only the color.
    fn mark(self, tokens: &Tokens) -> (char, &'static str, Color32) {
        match self {
            Self::Checking => ('⌛', texts::CHECKING, tokens.ink_muted),
            Self::NotChosen => ('◻', texts::NOT_CHOSEN, tokens.ink),
            Self::Known(ShownStatus::Ready) => ('✔', texts::READY, tokens.good),
            Self::Known(ShownStatus::Problem(_)) => ('✖', texts::HAS_PROBLEM, tokens.bad),
            Self::Known(ShownStatus::Unknown(_)) => ('⚠', texts::COULD_NOT_CHECK, tokens.ink),
        }
    }
}

/// One line of the result of a check, as the settings also show it.
pub(super) fn result_of_agent(ui: &mut Ui, office: &OfficeState, kind: AgentKind, tokens: &Tokens) {
    let state = office.agent_check(kind);
    let (icon, words, color) = Status::of(state, |found| &found.status).mark(tokens);
    let version = match state {
        CheckState::Done(found) => version_of(ui, found),
        CheckState::NotChecked | CheckState::Checking => String::new(),
    };
    let text = format!("{icon} {words}{version}");
    ui.label(RichText::new(text).color(color));
    if let CheckState::Done(found) = state {
        reason(ui, &found.status, tokens);
    }
}

fn version_of(ui: &Ui, found: &ShownProgram) -> String {
    let version = found.version.as_ref().map(CleanText::as_str);
    version.map_or_else(String::new, |version| {
        format!(", {} {}", texts::VERSION, drawable(ui.ctx(), version))
    })
}

fn reason(ui: &mut Ui, status: &ShownStatus, tokens: &Tokens) {
    match status {
        ShownStatus::Ready => {}
        ShownStatus::Problem(reason) => clean_message(ui, &as_reason(reason), tokens),
        ShownStatus::Unknown(reason) => {
            clean_message(ui, &as_reason(reason), tokens);
            explanation(ui, texts::UNKNOWN_STOPS_NOTHING, tokens);
        }
    }
}

/// The words of the core are the middle of a sentence.
fn as_reason(reason: &CleanMessage) -> CleanMessage {
    reason.clone().after(texts::REASON)
}

struct Item<'a> {
    name: &'a str,
    version: Option<&'a CleanText>,
    status: Status<'a>,
    help: Option<texts::HowToRepair>,
}

impl<'a> Item<'a> {
    fn new(name: &'a str, status: Status<'a>) -> Self {
        Self {
            name,
            version: None,
            status,
            help: None,
        }
    }

    fn of_program(
        name: &'a str,
        state: &'a CheckState<ShownProgram>,
        help: impl Fn(WhatToDo) -> Option<texts::HowToRepair>,
    ) -> Self {
        let found = match state {
            CheckState::Done(found) => Some(found),
            CheckState::NotChecked | CheckState::Checking => None,
        };
        Self {
            name,
            version: found.and_then(|found| found.version.as_ref()),
            status: Status::of(state, |found| &found.status),
            help: found.and_then(|found| found.what_to_do).and_then(help),
        }
    }

    /// `more` is what only this one has, after the reason.
    fn draw(
        &self,
        ui: &mut Ui,
        tokens: &Tokens,
        actions: &mut Vec<UserAction>,
        more: impl FnOnce(&mut Ui, &mut Vec<UserAction>),
    ) {
        Frame::new()
            .stroke(Stroke::new(2.0, tokens.edge))
            .inner_margin(Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_BETWEEN_LINES;
                self.first_line(ui, tokens);
                if let Status::Known(status) = self.status {
                    reason(ui, status, tokens);
                }
                if let Some(help) = self.help {
                    how_to_repair(ui, help, tokens, actions);
                }
                more(ui, actions);
            });
    }

    fn first_line(&self, ui: &mut Ui, tokens: &Tokens) {
        ui.horizontal(|ui| {
            let font = name_font(ui.ctx(), TEXT_SIZE);
            ui.label(RichText::new(self.name).font(font).strong());
            if let Some(version) = self.version {
                let version = drawable(ui.ctx(), version.as_str()).into_owned();
                ui.label(RichText::new(version).color(tokens.ink_muted));
            }
            let (icon, words, color) = self.status.mark(tokens);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{icon} {words}")).color(color));
            });
        });
    }
}

fn how_to_repair(
    ui: &mut Ui,
    help: texts::HowToRepair,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    match help {
        texts::HowToRepair::ByCopying { what, to_copy } => {
            paragraph(ui, what);
            something_to_copy(ui, to_copy, tokens, actions);
            explanation(ui, texts::THEN_CHECK_AGAIN, tokens);
        }
        texts::HowToRepair::InTheSettings => {
            paragraph(ui, texts::CORRECT_THE_PATH);
            let open = PixelButton::new(texts::OPEN_THE_SETTINGS, tokens).small();
            if add_button(ui, open).clicked() {
                actions.push(UserAction::OpenSettings);
            }
        }
        texts::HowToRepair::InTheIntroduction { what } => {
            paragraph(ui, what);
            let prepare = PixelButton::new(texts::introduction::PREPARE_PROGRAMS, tokens).small();
            if add_button(ui, prepare).clicked() {
                actions.push(UserAction::PreparePrograms);
            }
        }
    }
}

pub(super) fn something_to_copy(
    ui: &mut Ui,
    to_copy: &str,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    ui.horizontal(|ui| {
        let copy = PixelButton::new(texts::COPY, tokens).small();
        let name = format!("{}: {}", texts::COPY, to_copy);
        let width = ui.available_width() - copy.width(ui) - ui.spacing().item_spacing.x - 24.0;
        Frame::new()
            .fill(tokens.field)
            .stroke(Stroke::new(1.0, tokens.field_edge))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.set_max_width(width);
                ui.add(Label::new(RichText::new(to_copy).monospace()).wrap());
            });
        if add_button(ui, copy.name(&name)).clicked() {
            ui.ctx().copy_text(to_copy.to_owned());
            actions.push(UserAction::Copied);
        }
    });
}
