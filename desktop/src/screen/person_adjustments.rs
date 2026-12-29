//! Which agent has a role, with which model and which instructions. During a run it is only to read.

use bevy_egui::egui::{ScrollArea, TextEdit, Ui};
use botbullpen::agents::AgentKind;
use botbullpen::orchestration::{Role, RoleAssignment};
use botbullpen::presentation::agent_name;

use super::UserAction;
use super::look_panel::look_button;
use super::panel_parts::{
    SPACE_BETWEEN_PARTS, one_of, paragraph, stay_beside_the_scroll_bar, text_field, title, warning,
};
use super::pixel_frame::PixelButton;
use super::theme::Tokens;
use crate::office_state::OfficeState;
use crate::texts;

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
    let width = ui.available_width();
    ScrollArea::vertical()
        .id_salt(("adjustments", role))
        .auto_shrink(false)
        .show(ui, |ui| {
            stay_beside_the_scroll_bar(ui, width, tokens);
            if office.is_running() {
                paragraph(ui, texts::ADJUSTMENTS_ARE_LOCKED);
            }
            let look = PixelButton::new(texts::looks::CHANGE_THE_LOOK, tokens);
            look_button(ui, role, look, actions);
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
        let options = AgentKind::ALL.map(|kind| (kind, agent_name(kind)));
        if let Some(kind) = one_of(ui, &options, assignment.agent, tokens) {
            actions.push(UserAction::ChangeAgent(role, kind));
        }
    }
    if office.implements_and_reviews(role) {
        warning(ui, &texts::implements_and_reviews(assignment.agent));
    }
    if matches!(role, Role::Implementer(_)) && assignment.agent == AgentKind::Gemini {
        warning(ui, texts::GEMINI_ALWAYS_HAS_CONNECTORS);
    }
    if assignment.agent == AgentKind::Codex {
        warning(ui, texts::CODEX_IS_NOT_TESTED);
        if matches!(role, Role::Implementer(_)) {
            warning(ui, texts::HOOKS_OF_CODEX);
        }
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
        assert_eq!(
            click_and_type(&mut office, IMPLEMENTER, "Codex", ""),
            [UserAction::ChangeAgent(IMPLEMENTER, AgentKind::Codex)]
        );
        assert_eq!(click_and_type(&mut office, IMPLEMENTER, "Claude", ""), []);
    }

    #[test]
    fn who_chooses_codex_knows_that_it_was_not_tested() {
        let mut office = office();
        let mut warns = |agent| {
            office.change_agent(IMPLEMENTER, agent);
            let screen = drawn(&mut office, IMPLEMENTER);
            screen.place_of(texts::CODEX_IS_NOT_TESTED).is_some()
        };
        assert!(!warns(AgentKind::Gemini));
        assert!(warns(AgentKind::Codex));
    }

    #[test]
    fn who_implements_with_codex_knows_that_a_hook_may_allow_alone() {
        let mut office = office();
        for (role, is_told) in [(IMPLEMENTER, true), (Role::Reviewer(1), false)] {
            office.change_agent(role, AgentKind::Codex);
            let screen = drawn(&mut office, role);
            let place = screen.place_of(texts::HOOKS_OF_CODEX);
            assert_eq!(place.is_some(), is_told, "{role:?}");
        }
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
