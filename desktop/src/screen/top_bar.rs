//! The bar at the top: where the agents work, how, and what is left of their limits.

use std::sync::Arc;

use bevy_egui::egui::text::{LayoutJob, TextFormat, TextWrapping};
use bevy_egui::egui::{
    Align, Align2, Color32, ComboBox, Frame, Galley, Label, Layout, Margin, Panel, RichText, Sense,
    Ui, WidgetInfo, WidgetType, vec2,
};
use botbullpen::agents::{AgentKind, AgentMode};
use botbullpen::presentation::agent_name;
use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::UserAction;
use super::escape_key::take_the_focus_after;
use super::lettering::{name_font, reading_font};
use super::moved_drawing::fall_into_place;
use super::pixel_frame::{FrameColors, PixelButton, border_of_a_bar, cut_corners, pixel_frame};
use super::project_menu::project_button;
use super::theme::{SMALL_TEXT_SIZE, TEXT_SIZE, Tokens};
use crate::office_state::{OfficeState, Panel as OpenPanel, Phase};
use crate::texts;

/// The project has two lines, and everything else is in the middle of them.
const HEIGHT: f32 = 42.0;
const MODES: [AgentMode; 2] = [AgentMode::Automatic, AgentMode::Manual];
const SPACE_BETWEEN: f32 = 12.0;
/// In a wide window. What is left stays between what the user chooses and what the agents tell.
const MOST_WIDTH_OF_THE_PROJECT: f32 = 380.0;
/// It is a button, so with a large zoom it still has a place for a click.
const LEAST_WIDTH_OF_THE_PROJECT: f32 = 72.0;
const PADDING_OF_THE_SIGN: f32 = 8.0;

pub(super) fn top_bar(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let frame = Frame::new().fill(tokens.panel).inner_margin(Margin {
        left: 16,
        right: 16,
        top: 5,
        bottom: 9,
    });
    let bar = Panel::top("top bar")
        .frame(frame)
        .show_separator_line(false)
        .show(ui, |ui| {
            // From left to right, which is also the way of the Tab key. The project is the first one, and it can be cut:
            // it gets what is left after everything else has its place. With a large zoom the limits are cut too. So
            // nothing covers "Parar tudo", whatever the agents tell about their limits.
            ui.spacing_mut().item_spacing.x = SPACE_BETWEEN;
            let size = vec2(ui.available_width(), HEIGHT);
            let agents = agents_of_the_team(office);
            let left = size.x - width_of_the_rest(ui, office, tokens);
            let left_for_limits = left - LEAST_WIDTH_OF_THE_PROJECT;
            let limits_of_the_agents =
                limits_that_fit(ui, office, &agents, left_for_limits, tokens);
            let space = ui.spacing().item_spacing.x;
            let used: f32 = limits_of_the_agents
                .iter()
                .map(|text| width_of_a_place(text.size().x, space))
                .sum();
            let left = (left - used).max(0.0);
            let width_of_the_project = left.min(MOST_WIDTH_OF_THE_PROJECT);
            ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                let size = vec2(width_of_the_project, HEIGHT);
                project_button(ui, office, size, tokens, actions);
                mode(ui, office, tokens, actions);
                ui.add_space(left - width_of_the_project);
                for (kind, text) in agents.into_iter().zip(limits_of_the_agents) {
                    limits(ui, office, kind, text);
                }
                if office.settings().team.implementers_use_mcp_servers {
                    connectors_sign(ui, tokens);
                }
                // What is left of the places that were rounded: the last one ends where the bar ends.
                let last_two =
                    width_of_stop(ui, tokens) + space + settings(tokens, false).width(ui);
                ui.add_space((ui.available_width() - last_two).max(0.0));
                stop_button(ui, office, tokens, actions);
                settings_button(ui, office, tokens, actions);
            });
        });
    border_of_a_bar(ui.painter(), bar.response.rect, Align::Max, tokens);
}

/// Everything after the project that is never cut, with the space before each one. It has to follow what [`top_bar`]
/// draws.
fn width_of_the_rest(ui: &Ui, office: &OfficeState, tokens: &Tokens) -> f32 {
    let width_of = |job| ui.painter().layout_job(job).size().x;
    let mut widths = vec![
        width_of_the_mode(ui),
        width_of_stop(ui, tokens),
        settings(tokens, false).width(ui),
    ];
    if office.settings().team.implementers_use_mcp_servers {
        widths.push(width_of(text_of_the_sign(ui, tokens)) + 2.0 * PADDING_OF_THE_SIGN);
    }
    let space = ui.spacing().item_spacing.x;
    widths
        .into_iter()
        .map(|width| width_of_a_place(width, space))
        .sum()
}

/// The places of egui are rounded.
fn width_of_a_place(width: f32, space: f32) -> f32 {
    width.ceil() + 1.0 + space
}

/// All of them whole, or each one with its part of what is left.
fn limits_that_fit(
    ui: &Ui,
    office: &OfficeState,
    agents: &[AgentKind],
    left: f32,
    tokens: &Tokens,
) -> Vec<Arc<Galley>> {
    let space = ui.spacing().item_spacing.x;
    let laid_out = |most_width: f32| -> Vec<_> {
        let texts = agents.iter().map(|kind| {
            let mut text = text_of_limits(ui, office, *kind, tokens);
            text.wrap = TextWrapping {
                max_width: most_width,
                max_rows: 2,
                break_anywhere: true,
                ..TextWrapping::default()
            };
            ui.painter().layout_job(text)
        });
        texts.collect()
    };
    let whole = laid_out(f32::INFINITY);
    let widths = whole
        .iter()
        .map(|text| width_of_a_place(text.size().x, space));
    if widths.sum::<f32>() <= left {
        return whole;
    }
    #[expect(clippy::cast_precision_loss, reason = "there are few kinds of agents")]
    let part = left / agents.len() as f32;
    laid_out((part - width_of_a_place(0.0, space)).floor().max(0.0))
}

fn text_of_the_mode(mode: AgentMode) -> String {
    format!("Modo {}", texts::mode_name(mode).to_lowercase())
}

/// The same for each mode, with the arrow of the list. The letters do not grow in proportion to the scale of the monitor.
fn width_of_the_mode(ui: &Ui) -> f32 {
    let width_of = |mode| {
        let font = name_font(ui.ctx(), TEXT_SIZE);
        let text = ui
            .painter()
            .layout_no_wrap(text_of_the_mode(mode), font, Color32::PLACEHOLDER);
        text.size().x
    };
    let widest = MODES.map(width_of).into_iter().fold(0.0, f32::max);
    let spacing = ui.spacing();
    let around = 2.0 * spacing.button_padding.x + spacing.icon_spacing + spacing.icon_width;
    (widest + around).ceil()
}

fn mode(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    let current = office.settings().team.mode;
    let mut chosen = current;
    let text = text_of_the_mode(current);
    if office.is_running() {
        // It cannot change now, but it still tells what the agents may do. The one of egui would be translucent.
        let button = PixelButton::new(&text, tokens).fills(vec2(width_of_the_mode(ui), 32.0));
        ui.add_enabled(false, button)
            .on_disabled_hover_text(texts::MODE_EXPLAINED);
        return;
    }
    let response = ComboBox::from_id_salt("mode")
        .width(width_of_the_mode(ui))
        .selected_text(RichText::new(text).font(name_font(ui.ctx(), TEXT_SIZE)))
        .show_ui(ui, |ui| {
            fall_into_place(ui, tokens);
            for mode in MODES {
                ui.selectable_value(&mut chosen, mode, texts::mode_name(mode));
            }
        })
        .response
        .on_hover_text(texts::MODE_EXPLAINED);
    cut_corners(ui.painter(), response.rect, tokens.panel);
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

fn limits(ui: &mut Ui, office: &OfficeState, kind: AgentKind, text: Arc<Galley>) {
    let is_cut = text.elided;
    ui.add(Label::new(text).halign(Align::Min).extend())
        .on_hover_ui(|ui| {
            if is_cut {
                ui.label(texts::limits_text(office.limits_of(kind)));
            }
            ui.label(texts::renewals_text(
                office.limits_of(kind),
                &TimeZone::system(),
                Timestamp::now(),
            ));
        });
}

fn text_of_limits(ui: &Ui, office: &OfficeState, kind: AgentKind, tokens: &Tokens) -> LayoutJob {
    let font = reading_font(ui.ctx(), SMALL_TEXT_SIZE);
    let line = |color| TextFormat::simple(font.clone(), color);
    let mut both_lines = LayoutJob::default();
    both_lines.append(agent_name(kind), 0.0, line(tokens.ink_muted));
    both_lines.append("\n", 0.0, line(tokens.ink_muted));
    let limits = texts::limits_text(office.limits_of(kind));
    both_lines.append(&limits, 0.0, line(tokens.ink));
    both_lines
}

/// Without the color of what waits for the user: it is only something to keep in mind.
fn connectors_sign(ui: &mut Ui, tokens: &Tokens) {
    let text = ui.painter().layout_job(text_of_the_sign(ui, tokens));
    let size = text.size() + 2.0 * vec2(PADDING_OF_THE_SIGN, 5.0);
    let (area, response) = ui.allocate_exact_size(size, Sense::hover());
    let colors = FrameColors {
        outline: tokens.field_edge,
        edge: tokens.panel,
        fill: tokens.panel,
    };
    let painter = ui.painter();
    painter.add(pixel_frame(painter, area, colors));
    let place = Align2::CENTER_CENTER.anchor_size(area.center(), text.size());
    painter.galley(place.min, text, tokens.ink);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, texts::CONNECTORS_ON));
    response.on_hover_text(texts::CONNECTORS_EXPLAINED);
}

fn text_of_the_sign(ui: &Ui, tokens: &Tokens) -> LayoutJob {
    let text = format!("⚠ {}", texts::CONNECTORS_ON);
    LayoutJob::simple_singleline(text, name_font(ui.ctx(), SMALL_TEXT_SIZE), tokens.ink)
}

fn settings(tokens: &Tokens, is_open: bool) -> PixelButton<'_> {
    PixelButton::new("⚙", tokens)
        .name(texts::SETTINGS)
        .text_size(18.0)
        .padding(vec2(9.0, 5.0))
        .selected(is_open)
}

fn settings_button(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let button = settings(tokens, office.panel() == OpenPanel::Settings);
    let response = ui.add(button).on_hover_text(texts::SETTINGS);
    // The check and the introduction have no button that is always there, and the panel of the settings leads to them.
    take_the_focus_after(&response, |panel| {
        matches!(
            panel,
            OpenPanel::Settings | OpenPanel::Check | OpenPanel::Introduction
        )
    });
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
        text_of_stop()
    };
    let colors = if can_stop {
        tokens.danger
    } else {
        tokens.common
    };
    let place = vec2(width_of_stop(ui, tokens), 32.0);
    let button = PixelButton::new(&text, tokens).colors(colors).fills(place);
    if ui.add_enabled(can_stop, button).clicked() {
        actions.push(UserAction::StopAll);
    }
}

fn text_of_stop() -> String {
    format!("⏹  {}", texts::STOP_ALL)
}

/// The same for its two texts, so that nothing moves when the user stops a run.
fn width_of_stop(ui: &Ui, tokens: &Tokens) -> f32 {
    [text_of_stop().as_str(), texts::STOPPING]
        .map(|text| PixelButton::new(text, tokens).width(ui).ceil() + 1.0)
        .into_iter()
        .fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Instant;

    use bevy_egui::egui::{Key, Rect, Vec2};
    use botbullpen::agents::{AgentEvent, QuotaWindow, ResetTime, WindowKind};
    use botbullpen::orchestration::{Role, RunEvent};

    use super::*;
    use crate::office_state::BridgeEvent;
    use crate::screen::drawn_screen::{Drawn, DrawnScreen, LEAST_WINDOW};
    use crate::screen::zoom_that_fits_the_window::LEAST_SPACE;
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

    /// The list of the modes gives its place to a button that is off, and nothing beside it moves.
    #[test]
    fn the_bar_stays_still_when_a_run_starts() {
        let screen = DrawnScreen::new();
        let mut office = office_in("C:/Work/shop");
        let place_of_the_limits = |office: &OfficeState| {
            let drawn = screen.drawn(|ui: &mut Ui, tokens: &Tokens| {
                top_bar(ui, office, tokens, &mut Vec::new());
            });
            drawn.place_of("Gemini").unwrap()
        };
        let before = place_of_the_limits(&office);
        start(&mut office);
        assert_eq!(place_of_the_limits(&office), before);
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
        drawn_in(LEAST_WINDOW, office)
    }

    fn drawn_in(window: Vec2, office: &OfficeState) -> Drawn {
        let mut screen = DrawnScreen::new();
        screen.window = window;
        screen.drawn(|ui, tokens| top_bar(ui, office, tokens, &mut Vec::new()))
    }

    /// The first line at the left.
    fn title(drawn: &Drawn) -> (&str, Rect) {
        let left = |area: &Rect| area.left() < 30.0;
        let (text, area) = drawn
            .texts
            .iter()
            .filter(|(_, area)| left(area))
            .min_by(|(_, one), (_, other)| one.top().total_cmp(&other.top()))
            .unwrap();
        (text, *area)
    }

    /// Nothing covers anything: each text is inside of one box, or outside of all of them.
    fn assert_nothing_is_covered(drawn: &Drawn, width: f32, case: &str) {
        let boxes: Vec<_> = drawn
            .boxes
            .iter()
            .filter(|area| area.width() > 1.0 && area.width() < width)
            .collect();
        for (index, one) in boxes.iter().enumerate() {
            for other in &boxes[..index] {
                assert!(!one.intersects(**other), "{case}: {one} and {other}");
            }
        }
        for (index, (text, area)) in drawn.texts.iter().enumerate() {
            assert!(area.right() <= width, "{case}: {text}");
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

    /// The implementer is another agent, so the bar has the limits of the three.
    #[test]
    fn three_agents_fit_in_the_smallest_window() {
        for used in [None, Some(100)] {
            let mut office = office_in("C:/a");
            assert!(office.change_agent(Role::Implementer(1), AgentKind::Codex));
            start(&mut office);
            for role in [Role::Orchestrator, Role::Implementer(1), Role::Reviewer(1)] {
                if let Some(used) = used {
                    tell_limits(&mut office, role, used);
                }
            }
            let drawn = drawn_in(LEAST_WINDOW, &office);
            for agent in ["Claude", "Codex", "Gemini", texts::STOP_ALL] {
                assert!(drawn.place_of(agent).is_some(), "{used:?}: {agent}");
            }
            assert_nothing_is_covered(&drawn, LEAST_WINDOW.x, &format!("{used:?}"));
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
            // Also with the largest zoom that the smallest window takes.
            for (project, window) in [
                ("C:/a", LEAST_WINDOW),
                (long_path.as_str(), LEAST_WINDOW),
                (long_path.as_str(), LEAST_SPACE),
            ] {
                let case = format!("{claude:?}, {gemini:?}, {project}, {window}");
                let mut office = office_in(project);
                start(&mut office);
                for (role, used) in [(Role::Orchestrator, claude), (Role::Reviewer(1), gemini)] {
                    if let Some(used) = used {
                        tell_limits(&mut office, role, used);
                    }
                }
                let drawn = drawn_in(window, &office);
                for words in [
                    texts::CONNECTORS_ON,
                    texts::STOP_ALL,
                    "Claude",
                    "Gemini",
                    "Modo",
                ] {
                    assert!(drawn.place_of(words).is_some(), "{case}: {words}");
                }
                assert_nothing_is_covered(&drawn, window.x, &case);
                let is_cut = drawn
                    .texts
                    .iter()
                    .any(|(text, _)| text.starts_with("Claude\n") && text.ends_with('…'));
                assert!(!is_cut || window == LEAST_SPACE, "{case}");
                if project == long_path && window == LEAST_WINDOW {
                    let width = title(&drawn).1.width();
                    assert!(width >= 100.0, "{case}: the project has {width}");
                }
            }
        }
    }

    /// The bar has the same margin at both sides, and a wide window does not make the project wider without end.
    #[test]
    fn the_settings_end_where_the_bar_ends_and_the_project_has_a_limit() {
        let widths = [LEAST_WINDOW.x, 1280.0, 1920.0];
        let scales = [1.0, 1.25, 1.5, 1.75, 2.0];
        for (width, scale) in widths
            .into_iter()
            .flat_map(|width| scales.map(|scale| (width, scale)))
        {
            for has_limits in [false, true] {
                let mut office = office_in("C:/projects/site");
                if has_limits {
                    start(&mut office);
                    tell_limits(&mut office, Role::Orchestrator, 40);
                }
                let mut screen = DrawnScreen::new();
                screen.window = vec2(width, 640.0);
                screen.scale = scale;
                let drawn =
                    screen.drawn(|ui, tokens| top_bar(ui, &office, tokens, &mut Vec::new()));
                let inside = |area: &&Rect| area.width() > 1.0 && area.width() < width;
                let boxes: Vec<&Rect> = drawn.boxes.iter().filter(inside).collect();
                let right = boxes.iter().map(|area| area.right()).fold(0.0, f32::max);
                let margin = width - right;
                assert!((margin - 16.0).abs() < 1.1, "{width} at {scale}: {margin}");
                let first = boxes.iter().filter(|area| area.left() < 17.0);
                let project = first.map(|area| area.width()).fold(0.0, f32::max);
                assert!(
                    project <= MOST_WIDTH_OF_THE_PROJECT + 1.0,
                    "{width}: {project}"
                );
            }
        }
    }

    /// Tab goes the way that the eyes do: the project and the mode while they can change, "Parar tudo" while there is
    /// something to stop, and the settings.
    #[test]
    fn tab_goes_from_left_to_right() {
        let mut office = office_in("C:/projects/site");
        assert_eq!(stops_of_tab(&office), 3);
        start(&mut office);
        assert_eq!(stops_of_tab(&office), 2);
        // There is no agent here to cancel.
        let _ = office.stop(Instant::now());
        assert_eq!(stops_of_tab(&office), 1);
    }

    /// How many places have the focus until it comes back to the first one.
    fn stops_of_tab(office: &OfficeState) -> usize {
        let screen = DrawnScreen::new();
        let draw = |ui: &mut Ui, tokens: &Tokens| top_bar(ui, office, tokens, &mut Vec::new());
        screen.drawn(draw);
        let mut lefts: Vec<f32> = Vec::new();
        loop {
            screen.press(Key::Tab, draw);
            screen.frame(Vec::new(), draw);
            let left = screen.place_of_the_focus().unwrap().left();
            if lefts.first().is_some_and(|first| left <= *first) {
                return lefts.len();
            }
            assert!(
                lefts.last().is_none_or(|last| left > *last),
                "{lefts:?}, {left}"
            );
            lefts.push(left);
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
