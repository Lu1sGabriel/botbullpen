//! The bar at the top: where the agents work, how, and what is left of their limits.

use bevy_egui::egui::text::{LayoutJob, TextFormat};
use bevy_egui::egui::{
    Align, Button, ComboBox, FontId, Frame, Label, Layout, Margin, Panel, RichText, Stroke, Ui,
    WidgetInfo, WidgetType,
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
        // From the right, and the project is the last one: it gets what is left, and it can be cut. So nothing
        // covers "Parar tudo", whatever the agents tell about their limits.
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            settings_button(ui, office, actions);
            stop_button(ui, office, tokens, actions);
            ui.add_space(tokens.space);
            if office.settings().team.implementers_use_mcp_servers {
                connectors_sign(ui, tokens);
                ui.add_space(tokens.space);
            }
            for kind in agents_of_the_team(office).into_iter().rev() {
                limits(ui, office, kind, tokens);
                ui.add_space(tokens.space);
            }
            mode(ui, office, actions);
            ui.add_space(tokens.space);
            project(ui, office);
        });
    });
}

fn project(ui: &mut Ui, office: &OfficeState) {
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        let (Some(name), Some(path)) = (office.project_name(), office.project_text()) else {
            ui.label(texts::NO_PROJECT);
            return;
        };
        let name = drawable(ui.ctx(), name.as_str());
        ui.add(Label::new(RichText::new(name).size(17.0)).truncate());
        let path = drawable(ui.ctx(), path.as_str());
        ui.add(Label::new(RichText::new(path).small().weak()).truncate());
    });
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

fn limits(ui: &mut Ui, office: &OfficeState, kind: AgentKind, tokens: &Tokens) {
    let limits = office.limits_of(kind);
    let line = |color| TextFormat::simple(FontId::proportional(SMALL_TEXT_SIZE), color);
    let mut both_lines = LayoutJob::default();
    both_lines.append(agent_name(kind), 0.0, line(tokens.ink_muted));
    both_lines.append("\n", 0.0, line(tokens.ink_muted));
    both_lines.append(&texts::limits_text(limits), 0.0, line(tokens.ink));
    ui.add(Label::new(both_lines).halign(Align::Min).extend())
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use bevy_egui::egui::Rect;
    use botbullpen::agents::{AgentEvent, QuotaWindow, ResetTime, WindowKind};
    use botbullpen::orchestration::{Role, RunEvent};

    use super::*;
    use crate::office_state::BridgeEvent;
    use crate::screen::drawn_screen::{Drawn, DrawnScreen, LEAST_WINDOW};
    use crate::user_settings::UserSettings;

    fn office_in(project: &str) -> OfficeState {
        let project = PathBuf::from(project);
        let mut settings = UserSettings {
            informed_projects: vec![project.clone()],
            ..UserSettings::default()
        };
        settings.team.implementers_use_mcp_servers = true;
        let mut office = OfficeState::new(settings);
        office.choose_project(project);
        office
    }

    fn start(office: &mut OfficeState) {
        office.request_mut().unwrap().push_str("add a greeting");
        assert!(office.start().is_ok());
    }

    fn tell_limits(office: &mut OfficeState, role: Role, used_percent: u8) {
        let window = |kind| QuotaWindow {
            kind,
            used_percent,
            resets_at: Some(ResetTime::Iso8601("2030-01-02T15:00:00Z".to_owned())),
        };
        office.receive(BridgeEvent::Run(RunEvent::Agent {
            role,
            event: AgentEvent::Quota(vec![
                window(WindowKind::FiveHour),
                window(WindowKind::Weekly),
            ]),
        }));
    }

    fn drawn(office: &OfficeState) -> Drawn {
        DrawnScreen::new().drawn(|ui, tokens| top_bar(ui, office, tokens, &mut Vec::new()))
    }

    /// The first line at the left.
    fn title(drawn: &Drawn) -> (&str, Rect) {
        let left = |area: &Rect| area.left() < 20.0;
        let (text, area) = drawn
            .texts
            .iter()
            .filter(|(_, area)| left(area))
            .min_by(|(_, one), (_, other)| one.top().total_cmp(&other.top()))
            .unwrap();
        (text, *area)
    }

    /// Nothing covers anything: each text is inside of one box, or outside of all of them.
    fn assert_nothing_is_covered(drawn: &Drawn, case: &str) {
        let boxes: Vec<_> = drawn
            .boxes
            .iter()
            .filter(|area| area.width() > 1.0 && area.width() < LEAST_WINDOW.x)
            .collect();
        for (index, one) in boxes.iter().enumerate() {
            for other in &boxes[..index] {
                assert!(!one.intersects(**other), "{case}: {one} and {other}");
            }
        }
        for (index, (text, area)) in drawn.texts.iter().enumerate() {
            assert!(area.right() <= LEAST_WINDOW.x, "{case}: {text}");
            for around in &boxes {
                assert!(
                    around.contains_rect(*area) || !around.intersects(*area),
                    "{case}: {text}"
                );
            }
            for (other, other_area) in &drawn.texts[..index] {
                assert!(!area.intersects(*other_area), "{case}: {text}, {other}");
            }
        }
    }

    #[test]
    fn nothing_is_covered_in_the_smallest_window() {
        let long_path = format!("C:/Users/Someone/{}", "a very long folder/".repeat(12));
        for (claude, gemini) in [
            (Some(100), Some(100)),
            (Some(40), Some(22)),
            (Some(100), None),
            (None, Some(100)),
            (None, None),
        ] {
            for project in ["C:/a", &long_path] {
                let case = format!("{claude:?}, {gemini:?}, {project}");
                let mut office = office_in(project);
                start(&mut office);
                for (role, used) in [(Role::Orchestrator, claude), (Role::Reviewer(1), gemini)] {
                    if let Some(used) = used {
                        tell_limits(&mut office, role, used);
                    }
                }
                let drawn = drawn(&office);
                for words in [
                    texts::CONNECTORS_ON,
                    texts::STOP_ALL,
                    "Claude",
                    "Gemini",
                    "Modo",
                ] {
                    assert!(drawn.place_of(words).is_some(), "{case}: {words}");
                }
                assert_nothing_is_covered(&drawn, &case);
                if project == long_path {
                    let width = title(&drawn).1.width();
                    assert!(width >= 100.0, "{case}: the project has {width}");
                }
            }
        }
    }

    /// The code of a character has a `\`, which is not the end of a folder.
    #[test]
    fn a_folder_that_the_font_lacks_keeps_its_whole_name() {
        let drawn = drawn(&office_in("C:/projects/漢字"));
        assert_eq!(title(&drawn).0, "\\u{6f22}\\u{5b57}");
    }

    #[test]
    fn the_title_is_the_last_folder_or_the_whole_path() {
        assert_eq!(title(&drawn(&office_in("C:/projects/site/"))).0, "site");
        assert_eq!(title(&drawn(&office_in("/"))).0, "/");
    }
}
