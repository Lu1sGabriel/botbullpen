//! What the user chooses for the whole program. What is about one person of the team is in the panel of that person, and
//! the mode is in the top bar.

use std::path::PathBuf;

use bevy_egui::egui::{TextEdit, Ui};
use botbullpen::agents::AgentKind;
use botbullpen::orchestration::Role;
use botbullpen::presentation::agent_name;

use super::UserAction;
use super::check_panel::result_of_agent;
use super::look_panel::look_button;
use super::panel_parts::{
    add_button, explanation, first_row, one_of, one_of_named, scrolling, text_field, title, warning,
};
use super::pixel_frame::PixelButton;
use super::style_cards::one_of_the_styles;
use super::theme::Tokens;
use crate::office_state::{OfficeState, SettingsKeeping};
use crate::texts;
use crate::texts::looks as words;
use crate::user_settings::ThemeChoice;

const THEMES: [(ThemeChoice, &str); 3] = [
    (ThemeChoice::System, texts::THEME_OF_THE_SYSTEM),
    (ThemeChoice::Light, texts::LIGHT_THEME),
    (ThemeChoice::Dark, texts::DARK_THEME),
];
const MOVEMENTS: [(bool, &str); 2] = [(false, texts::WHOLE_MOVEMENT), (true, texts::LESS_MOVEMENT)];
const IN_ANOTHER_PROGRAM: [(bool, &str, &str); 2] = [
    (
        false,
        texts::ANIMATIONS_GO_ON,
        texts::ANIMATIONS_GO_ON_IN_ANOTHER_PROGRAM,
    ),
    (
        true,
        texts::ANIMATIONS_STOP,
        texts::ANIMATIONS_STOP_IN_ANOTHER_PROGRAM,
    ),
];
const BALLOONS: [(bool, &str); 2] = [
    (true, texts::BALLOONS_ARE_SHOWN),
    (false, texts::BALLOONS_ARE_HIDDEN),
];
const FULL_SCREEN: [(bool, &str); 2] = [
    (false, texts::FULL_SCREEN_IS_OFF),
    (true, texts::FULL_SCREEN_IS_ON),
];
const CONNECTORS: [(bool, &str); 2] = [
    (false, texts::CONNECTORS_ARE_OFF),
    (true, texts::CONNECTORS_ARE_ON),
];

/// The two paths are edited in place, and everything else is told as an action.
pub(super) fn settings_panel(
    ui: &mut Ui,
    office: &mut OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    first_row(ui, texts::SETTINGS, office, tokens, actions);
    scrolling(ui, texts::SETTINGS, tokens, |ui| {
        whether_it_is_kept(ui, office, tokens, actions);
        appearance(ui, office, tokens, actions);
        programs(ui, office, tokens, actions);
        connectors(ui, office, tokens, actions);
        title(ui, texts::FAILURE_LOG);
        explanation(ui, texts::FAILURE_LOG_EXPLAINED, tokens);
        let open = PixelButton::new(texts::OPEN_FAILURE_LOG_FOLDER, tokens);
        if add_button(ui, open).clicked() {
            actions.push(UserAction::OpenDataFolder);
        }
        title(ui, texts::LICENSES);
        explanation(ui, texts::LICENSES_EXPLAINED, tokens);
        let open = PixelButton::new(texts::OPEN_LICENSES_FOLDER, tokens);
        if add_button(ui, open).clicked() {
            actions.push(UserAction::OpenLicensesFolder);
        }
    });
}

/// The notice about it can be dismissed, and this stays for as long as it is true.
fn whether_it_is_kept(
    ui: &mut Ui,
    office: &OfficeState,
    tokens: &Tokens,
    actions: &mut Vec<UserAction>,
) {
    match office.settings_keeping() {
        SettingsKeeping::Kept => {}
        SettingsKeeping::NotKept => warning(ui, texts::SETTINGS_ARE_NOT_KEPT),
        SettingsKeeping::WaitingForTheFile => {
            warning(ui, texts::SETTINGS_WAIT_FOR_THE_FILE);
            // What a run uses never changes in the middle of it.
            let again = ui.add_enabled(
                !office.is_running(),
                PixelButton::new(texts::TRY_AGAIN, tokens),
            );
            if again
                .on_disabled_hover_text(texts::ONLY_AFTER_THE_RUN)
                .clicked()
            {
                actions.push(UserAction::ReadSettingsAgain);
            }
        }
    }
}

fn appearance(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    let settings = office.settings();
    title(ui, texts::THEME);
    if let Some(theme) = one_of(ui, &THEMES, settings.theme, tokens) {
        actions.push(UserAction::ChangeTheme(theme));
    }
    title(ui, texts::MOVEMENT);
    if let Some(is_reduced) = one_of(ui, &MOVEMENTS, settings.reduce_motion, tokens) {
        actions.push(UserAction::ReduceMotion(is_reduced));
    }
    title(ui, texts::IN_ANOTHER_PROGRAM);
    let do_stop = settings.stop_animations_in_another_program;
    if let Some(do_stop) = one_of_named(ui, IN_ANOTHER_PROGRAM, do_stop, tokens) {
        actions.push(UserAction::StopAnimationsInAnotherProgram(do_stop));
    }
    explanation(ui, texts::IN_ANOTHER_PROGRAM_EXPLAINED, tokens);
    title(ui, texts::BALLOONS);
    if let Some(are_shown) = one_of(ui, &BALLOONS, settings.show_balloons, tokens) {
        actions.push(UserAction::ShowBalloons(are_shown));
    }
    explanation(ui, texts::BALLOONS_EXPLAINED, tokens);
    title(ui, texts::FULL_SCREEN);
    if let Some(is_full) = one_of(ui, &FULL_SCREEN, settings.full_screen, tokens) {
        actions.push(UserAction::FullScreen(is_full));
    }
    explanation(ui, texts::FULL_SCREEN_EXPLAINED, tokens);
    title(ui, texts::OFFICE_STYLE);
    if let Some(style) = one_of_the_styles(ui, settings.office_style, tokens) {
        actions.push(UserAction::ChangeOfficeStyle(style));
    }
    looks(ui, office, tokens, actions);
}

/// One button for each person of the team, also during a run: it is only a drawing.
fn looks(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    title(ui, words::LOOKS);
    ui.horizontal_wrapped(|ui| {
        for role in office.roles() {
            let text = texts::role_title(role);
            let name = words::change_the_look_of(&text);
            let button = PixelButton::new(&text, tokens).name(&name);
            look_button(ui, role, button, actions);
        }
    });
    explanation(ui, words::LOOKS_EXPLAINED, tokens);
}

fn programs(ui: &mut Ui, office: &mut OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    for kind in AgentKind::ALL {
        let name = texts::program_of(agent_name(kind));
        title(ui, &name);
        path(ui, office, kind, &name, tokens);
        result_of_agent(ui, office, kind, tokens);
    }
    let text = if office.is_running() {
        texts::PROGRAMS_ARE_LOCKED
    } else {
        texts::PROGRAMS_EXPLAINED
    };
    explanation(ui, text, tokens);
    ui.horizontal_wrapped(|ui| {
        if add_button(ui, PixelButton::new(texts::CHECK_AGAIN, tokens)).clicked() {
            actions.push(UserAction::CheckAgain);
        }
        if add_button(ui, PixelButton::new(texts::SEE_THE_CHECK, tokens)).clicked() {
            actions.push(UserAction::OpenCheck);
        }
        let prepare = PixelButton::new(texts::introduction::PREPARE_PROGRAMS, tokens);
        if add_button(ui, prepare).clicked() {
            actions.push(UserAction::PreparePrograms);
        }
    });
}

fn path(ui: &mut Ui, office: &mut OfficeState, kind: AgentKind, name: &str, tokens: &Tokens) {
    let is_locked = office.is_running();
    // A path of the settings is always valid Unicode, and so is what is typed.
    let current = office.program_path(kind);
    let mut text = current.map_or_else(String::new, |path| path.to_string_lossy().into_owned());
    let field = TextEdit::singleline(&mut text).hint_text(texts::SEARCH_FOR_THE_PROGRAM);
    let response = text_field(ui, field, name, is_locked, tokens);
    if is_locked {
        return;
    }
    let mut has_changed = response.changed();
    // Only when the user leaves: a path may have a space in the middle.
    if response.lost_focus() {
        let tidy = without_quotes(&text);
        if tidy != text {
            text = tidy;
            has_changed = true;
        }
    }
    if has_changed {
        let path = (!text.is_empty()).then(|| PathBuf::from(text));
        office.change_program_path(kind, path);
    }
}

/// "Copiar como caminho", of Windows, puts them around.
fn without_quotes(text: &str) -> String {
    text.trim().trim_matches('"').trim().to_owned()
}

fn connectors(ui: &mut Ui, office: &OfficeState, tokens: &Tokens, actions: &mut Vec<UserAction>) {
    title(ui, texts::CONNECTORS);
    let are_on = office.settings().team.implementers_use_mcp_servers;
    if office.is_running() {
        let text = if are_on {
            texts::CONNECTORS_ARE_ON
        } else {
            texts::CONNECTORS_ARE_OFF
        };
        ui.add_enabled(false, PixelButton::new(text, tokens))
            .on_disabled_hover_text(texts::ONLY_AFTER_THE_RUN);
    } else {
        match one_of(ui, &CONNECTORS, are_on, tokens) {
            Some(true) => actions.push(UserAction::AskForConnectors),
            Some(false) => actions.push(UserAction::TurnConnectorsOff),
            None => {}
        }
    }
    explanation(ui, texts::CONNECTORS_OF_THE_TEAM, tokens);
    if has_gemini_as_implementer(office) {
        warning(ui, texts::GEMINI_ALWAYS_HAS_CONNECTORS);
    }
}

fn has_gemini_as_implementer(office: &OfficeState) -> bool {
    let implementers = office.roles().into_iter().filter(|role| {
        let assignment = office.assignment_of(*role);
        matches!(role, Role::Implementer(_))
            && assignment.is_some_and(|assignment| assignment.agent == AgentKind::Gemini)
    });
    implementers.count() > 0
}
