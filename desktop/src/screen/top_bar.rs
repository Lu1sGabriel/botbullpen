//! The bar at the top: where the agents work, how, and what is left of their limits.

use bevy_egui::egui::{
    Align, Button, ComboBox, Frame, Label, Layout, Margin, Panel, RichText, Stroke, Ui, WidgetInfo,
    WidgetType,
};
use botbullpen::agents::{AgentKind, AgentMode};
use botbullpen::presentation::agent_name;
use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::UserAction;
use super::agent_text::drawable;
use super::theme::{SMALL_TEXT_SIZE, Tokens};
use crate::office_state::{OfficeState, Panel as OpenPanel, Phase};
use crate::texts;

const PROJECT_WIDTH: f32 = 220.0;

pub(super) fn top_bar(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let frame = Frame::new()
        .fill(tokens.panel)
        .inner_margin(Margin::symmetric(16, 10));
    Panel::top("top bar").frame(frame).show(ui, |ui| {
        ui.horizontal(|ui| {
            project(ui, office);
            ui.add_space(tokens.space);
            mode(ui, office, actions);
            ui.add_space(tokens.space);
            for kind in agents_of_the_team(office) {
                limits(ui, office, kind);
                ui.add_space(tokens.space);
            }
            if office.settings().team.implementers_use_mcp_servers {
                connectors_sign(ui, tokens);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                settings_button(ui, office, actions);
                stop_button(ui, office, tokens, actions);
            });
        });
    });
}

fn project(ui: &mut Ui, office: &OfficeState) {
    ui.scope(|ui| {
        ui.set_max_width(PROJECT_WIDTH);
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.vertical(|ui| {
            let Some(path) = office.project_text() else {
                ui.label(texts::NO_PROJECT);
                return;
            };
            let path = drawable(ui.ctx(), path.as_str());
            let name = folder_name(&path);
            ui.add(Label::new(RichText::new(name).size(17.0)).truncate());
            let path = Label::new(RichText::new(&*path).small().weak()).truncate();
            ui.add(path);
        });
    });
}

/// The end of a path that is already clean. A path that ends in a separator, such as `C:\`, stays whole.
fn folder_name(path: &str) -> &str {
    match path.rsplit(['/', '\\']).next() {
        Some(name) if !name.is_empty() => name,
        _ => path,
    }
}

fn mode(ui: &mut Ui, office: &OfficeState, actions: &mut Vec<UserAction>) {
    let current = office.settings().team.mode;
    let mut chosen = current;
    let modes = [AgentMode::Automatic, AgentMode::Manual];
    ui.add_enabled_ui(!office.is_running(), |ui| {
        ComboBox::from_id_salt("mode")
            .width(120.0)
            .selected_text(format!("Modo {}", texts::mode_name(current).to_lowercase()))
            .show_ui(ui, |ui| {
                for mode in modes {
                    ui.selectable_value(&mut chosen, mode, texts::mode_name(mode));
                }
            })
            .response
            .on_hover_text(texts::MODE_EXPLAINED);
    });
    if chosen != current {
        actions.push(UserAction::ChangeMode(chosen));
    }
}

/// Each kind once, in the order in which they work.
pub(super) fn agents_of_the_team(office: &OfficeState) -> Vec<AgentKind> {
    let mut kinds = Vec::new();
    for role in office.roles() {
        let kind = office.assignment_of(role).map(|role| role.agent);
        kinds.extend(kind.filter(|kind| !kinds.contains(kind)));
    }
    kinds
}

fn limits(ui: &mut Ui, office: &OfficeState, kind: AgentKind) {
    let limits = office.limits_of(kind);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.vertical(|ui| {
            ui.label(RichText::new(agent_name(kind)).small().weak());
            ui.label(RichText::new(texts::limits_text(limits)).size(SMALL_TEXT_SIZE));
        });
    })
    .response
    .on_hover_ui(|ui| {
        ui.label(texts::renewals_text(
            limits,
            &TimeZone::system(),
            Timestamp::now(),
        ));
    });
}

/// Without the color of what waits for the user: it is only something to keep in mind.
fn connectors_sign(ui: &mut Ui, tokens: &Tokens) {
    Frame::new()
        .stroke(Stroke::new(1.0, tokens.field_edge))
        .corner_radius(tokens.radius_small)
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            let text = format!("⚠ {}", texts::CONNECTORS_ON);
            ui.label(RichText::new(text).small());
        })
        .response
        .on_hover_text(texts::CONNECTORS_EXPLAINED);
}

fn settings_button(ui: &mut Ui, office: &OfficeState, actions: &mut Vec<UserAction>) {
    let is_open = office.panel() == OpenPanel::Settings;
    let button = Button::new(RichText::new("⚙").size(18.0)).selected(is_open);
    let response = ui.add(button).on_hover_text(texts::SETTINGS);
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Button, true, is_open, texts::SETTINGS));
    if response.clicked() {
        actions.push(UserAction::OpenSettings);
    }
}

fn stop_button(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    let is_stopping = matches!(office.phase(), Phase::Stopping { .. });
    let can_stop = office.is_running() && !is_stopping;
    let text = if is_stopping {
        texts::STOPPING.to_owned()
    } else {
        format!("⏹  {}", texts::STOP_ALL)
    };
    let clicked = if can_stop {
        tokens.danger.button(ui, &text).clicked()
    } else {
        ui.add_enabled(false, Button::new(text)).clicked()
    };
    if clicked {
        actions.push(UserAction::StopAll);
    }
}
