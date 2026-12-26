//! Which agent has a role, with which model and which instructions. During a run it is only to read.

use bevy_egui::egui::{
    Label, Margin, Response, RichText, ScrollArea, TextEdit, Ui, WidgetInfo, WidgetType,
};
use botbullpen::agents::AgentKind;
use botbullpen::orchestration::{Role, RoleAssignment};
use botbullpen::presentation::agent_name;

use super::UserAction;
use super::pixel_frame::{PixelButton, cut_corners};
use super::theme::Tokens;
use crate::office_state::OfficeState;
use crate::texts;

const AGENTS: [AgentKind; 2] = [AgentKind::Claude, AgentKind::Gemini];
/// Before each part, and what is about it stays close.
const SPACE_BETWEEN_PARTS: f32 = 10.0;

/// The two texts are edited in place, as the request, and everything else is told as an action.
pub(super) fn adjustments(
    ui: &mut Ui,
    office: &mut OfficeState,
    role: Role,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let Some(assignment) = office.assignment_of(role).cloned() else {
        return;
    };
    ScrollArea::vertical()
        .id_salt(("adjustments", role))
        .auto_shrink(false)
        .show(ui, |ui| {
            // Out of the way of the scroll bar.
            ui.set_max_width(ui.available_width() - tokens.space);
            if office.is_running() {
                paragraph(ui, texts::ADJUSTMENTS_ARE_LOCKED);
            }
            agent(ui, office, role, &assignment, tokens, actions);
            let mut edited = assignment;
            let has_changed = model(ui, &mut edited, office.is_running(), tokens)
                | instructions(ui, &mut edited, office.is_running(), tokens);
            if has_changed {
                office.change_role(role, edited);
            }
            if !office.is_running() {
                restore_button(ui, office, role, tokens, actions);
                removal(ui, office, role, tokens, actions);
            }
        });
}

fn agent(
    ui: &mut Ui,
    office: &OfficeState,
    role: Role,
    assignment: &RoleAssignment,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    title(ui, texts::AGENT);
    if office.is_running() {
        ui.label(agent_name(assignment.agent));
    } else {
        ui.horizontal(|ui| {
            for kind in AGENTS {
                let is_chosen = kind == assignment.agent;
                let button = PixelButton::new(agent_name(kind), tokens).selected(is_chosen);
                if ui.add(button).clicked() && !is_chosen {
                    actions.push(UserAction::ChangeAgent(role, kind));
                }
            }
        });
    }
    if office.implements_and_reviews(role) {
        warning(ui, &texts::implements_and_reviews(assignment.agent));
    }
    if matches!(role, Role::Implementer(_)) && assignment.agent == AgentKind::Gemini {
        warning(ui, texts::GEMINI_ALWAYS_HAS_CONNECTORS);
    }
}

/// Tells whether the user changed it.
fn model(ui: &mut Ui, edited: &mut RoleAssignment, is_locked: bool, tokens: &Tokens) -> bool {
    title(ui, texts::MODEL);
    let mut name = edited.model.clone().unwrap_or_default();
    let field = TextEdit::singleline(&mut name).hint_text(texts::DEFAULT_MODEL);
    let response = text_field(ui, field, texts::MODEL, is_locked, tokens);
    let mut has_changed = response.changed() && !is_locked;
    // Only when the user leaves: the name of some models has a space in the middle.
    if response.lost_focus() && name.trim() != name {
        has_changed = !is_locked;
        edited.model = Some(name.trim().to_owned());
    } else if has_changed {
        edited.model = Some(name);
    }
    if !is_locked {
        ui.weak(texts::MODEL_EXPLAINED);
    }
    has_changed
}

fn instructions(
    ui: &mut Ui,
    edited: &mut RoleAssignment,
    is_locked: bool,
    tokens: &Tokens,
) -> bool {
    const LEAST_ROWS: usize = 6;
    title(ui, texts::INSTRUCTIONS);
    let field = TextEdit::multiline(&mut edited.instructions).desired_rows(LEAST_ROWS);
    text_field(ui, field, texts::INSTRUCTIONS, is_locked, tokens).changed() && !is_locked
}

/// A locked one can still be selected and copied: what is typed there is never kept.
fn text_field(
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

fn restore_button(
    ui: &mut Ui,
    office: &OfficeState,
    role: Role,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let button = PixelButton::new(texts::RESTORE_INSTRUCTIONS, tokens);
    let is_changed = !office.has_original_instructions(role);
    if ui.add_enabled(is_changed, button).clicked() {
        actions.push(UserAction::RestoreInstructions(role));
    }
}

fn removal(
    ui: &mut Ui,
    office: &OfficeState,
    role: Role,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    let Some(why_not) = texts::last_of_its_kind(role) else {
        return;
    };
    ui.add_space(SPACE_BETWEEN_PARTS);
    if office.can_remove(role) {
        let text = texts::remove_role(role);
        if ui.add(PixelButton::new(&text, tokens)).clicked() {
            actions.push(UserAction::RemoveRole(role));
        }
    } else {
        ui.weak(why_not);
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.add_space(SPACE_BETWEEN_PARTS);
    ui.label(RichText::new(text).strong());
}

fn paragraph(ui: &mut Ui, text: &str) {
    ui.add(Label::new(text).wrap());
}

fn warning(ui: &mut Ui, text: &str) {
    paragraph(ui, &format!("⚠ {text}"));
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use bevy_egui::egui::{Event, Key};

    use super::*;
    use crate::screen::drawn_screen::{Drawn, DrawnScreen};
    use crate::user_settings::UserSettings;

    const IMPLEMENTER: Role = Role::Implementer(1);

    fn office() -> OfficeState {
        let project = PathBuf::from("C:/projects/site");
        let mut office = OfficeState::new(UserSettings {
            informed_projects: vec![project.clone()],
            ..UserSettings::default()
        });
        office.choose_project(project);
        office
    }

    fn start(office: &mut OfficeState) {
        office.request_mut().unwrap().push_str("add");
        assert!(office.start().is_ok());
    }

    fn drawn(office: &mut OfficeState, role: Role) -> Drawn {
        DrawnScreen::new().drawn(|ui, tokens| {
            adjustments(ui, office, role, tokens, &mut Vec::new());
        })
    }

    /// Clicks on these words, types there, and gives the actions.
    fn click_and_type(
        office: &mut OfficeState,
        role: Role,
        words: &str,
        typed: &str,
    ) -> Vec<UserAction> {
        let screen = DrawnScreen::new();
        let mut actions = Vec::new();
        let mut draw = |ui: &mut Ui, tokens: &Tokens| {
            adjustments(ui, office, role, tokens, &mut actions);
        };
        let place = screen.drawn(&mut draw).place_of(words).unwrap();
        screen.click(place.center(), &mut draw);
        screen.frame(vec![Event::Text(typed.to_owned())], &mut draw);
        actions
    }

    #[test]
    fn the_model_and_the_instructions_are_typed_in_place() {
        let mut office = office();
        click_and_type(&mut office, IMPLEMENTER, texts::DEFAULT_MODEL, "opus");
        let model = |office: &OfficeState| office.assignment_of(IMPLEMENTER).unwrap().model.clone();
        assert_eq!(model(&office).as_deref(), Some("opus"));

        let first_words = office.assignment_of(IMPLEMENTER).unwrap().instructions[..12].to_owned();
        click_and_type(&mut office, IMPLEMENTER, &first_words, "[mine]");
        let now = office.assignment_of(IMPLEMENTER).unwrap();
        assert!(now.instructions.contains("[mine]"));
        assert_eq!(model(&office).as_deref(), Some("opus"));

        let actions = click_and_type(&mut office, IMPLEMENTER, texts::RESTORE_INSTRUCTIONS, "");
        assert_eq!(actions, [UserAction::RestoreInstructions(IMPLEMENTER)]);
    }

    /// The program would get it as a part of the name.
    #[test]
    fn a_space_around_the_model_leaves_with_the_focus() {
        let mut office = office();
        let screen = DrawnScreen::new();
        let mut draw = |ui: &mut Ui, tokens: &Tokens| {
            adjustments(ui, &mut office, IMPLEMENTER, tokens, &mut Vec::new());
        };
        let place = screen.drawn(&mut draw).place_of(texts::DEFAULT_MODEL);
        screen.click(place.unwrap().center(), &mut draw);
        for typed in ["Pro ", "High "] {
            screen.frame(vec![Event::Text(typed.to_owned())], &mut draw);
        }
        screen.press(Key::Tab, &mut draw);
        screen.frame(Vec::new(), &mut draw);
        let model = office.assignment_of(IMPLEMENTER).unwrap().model.clone();
        assert_eq!(model.as_deref(), Some("Pro High"));
    }

    #[test]
    fn another_agent_is_one_click() {
        let mut office = office();
        assert_eq!(
            click_and_type(&mut office, IMPLEMENTER, "Gemini", ""),
            [UserAction::ChangeAgent(IMPLEMENTER, AgentKind::Gemini)]
        );
        assert_eq!(click_and_type(&mut office, IMPLEMENTER, "Claude", ""), []);
    }

    #[test]
    fn during_a_run_everything_is_only_to_read() {
        let mut office = office();
        assert!(office.add_implementer());
        start(&mut office);
        let before = office.settings().clone();
        let screen = drawn(&mut office, IMPLEMENTER);
        assert!(screen.place_of(texts::ADJUSTMENTS_ARE_LOCKED).is_some());
        assert!(screen.place_of("Gemini").is_none());
        assert!(screen.place_of(texts::RESTORE_INSTRUCTIONS).is_none());
        assert!(screen.place_of(&texts::remove_role(IMPLEMENTER)).is_none());

        let first_words = before.team.implementers[0].instructions[..12].to_owned();
        for words in [texts::DEFAULT_MODEL, &first_words] {
            assert_eq!(click_and_type(&mut office, IMPLEMENTER, words, "no"), []);
        }
        assert_eq!(*office.settings(), before);
    }

    #[test]
    fn the_last_one_of_each_kind_has_no_button_to_remove_it() {
        let mut office = office();
        while office.can_remove(Role::Reviewer(1)) {
            office.remove_role(Role::Reviewer(1));
        }
        for role in [IMPLEMENTER, Role::Reviewer(1)] {
            let screen = drawn(&mut office, role);
            assert!(screen.place_of(&texts::remove_role(role)).is_none());
            assert!(screen.place_of("precisa de pelo menos um").is_some());
        }
        assert!(office.add_implementer());
        let role = Role::Implementer(2);
        let button = texts::remove_role(role);
        assert_eq!(
            click_and_type(&mut office, role, &button, ""),
            [UserAction::RemoveRole(role)]
        );
        let screen = drawn(&mut office, Role::Orchestrator);
        assert!(screen.place_of("Remover").is_none());
    }

    #[test]
    fn the_two_warnings_appear_only_where_they_are_true() {
        let mut office = office();
        let warnings = |office: &mut OfficeState, role| {
            let screen = drawn(office, role);
            let has = |words| screen.place_of(words).is_some();
            (
                has("implementa e revisa"),
                has("sempre carrega os conectores"),
            )
        };
        assert_eq!(warnings(&mut office, IMPLEMENTER), (false, false));
        assert_eq!(warnings(&mut office, Role::Reviewer(1)), (false, false));
        assert!(office.change_agent(IMPLEMENTER, AgentKind::Gemini));
        assert_eq!(warnings(&mut office, IMPLEMENTER), (true, true));
        assert_eq!(warnings(&mut office, Role::Reviewer(1)), (true, false));
        assert_eq!(warnings(&mut office, Role::Orchestrator), (false, false));
    }
}
