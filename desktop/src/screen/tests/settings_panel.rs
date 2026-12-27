//! The panel of the settings, with the mouse and the keyboard.

use std::sync::mpsc::channel;

use bevy_egui::egui::accesskit::Role as NodeRole;
use bevy_egui::egui::{MouseWheelUnit, TouchPhase, vec2};
use botbullpen::agents::AgentKind;

use super::*;
use crate::office_state::{NoticeAction, SettingsTrouble};
use crate::office_style::OfficeStyle;
use crate::screen::drawn_screen::LEAST_WINDOW;
use crate::user_settings::ThemeChoice;

fn panel() -> DrawnWindow {
    let mut window = TestWindow::new(0);
    window.act(UserAction::OpenSettings);
    window.settle();
    DrawnWindow::new(window)
}

/// In a window where all of it can be seen without scrolling.
fn whole_panel() -> DrawnWindow {
    let mut window = panel();
    window.screen.window = vec2(1280.0, 1600.0);
    window.frame(Vec::new());
    window.frame(Vec::new());
    window
}

/// In the automatic mode, the one that decides about a connector is the agent, and not the user.
const NO_CLICK_FOR_A_CONNECTOR: &str =
    "o próprio agente pode aprovar o uso de um conector, sem o seu clique";
/// `computer-use` and `chrome` are plugins of Codex, and the plugins are on when the connectors are.
const A_PLUGIN_USES_THE_COMPUTER: &str =
    "Um plugin instalado no seu Codex pode usar o computador e o navegador";

fn texts_with(window: &DrawnWindow, words: &str) -> usize {
    let texts = window.drawn.texts.iter();
    texts.filter(|(text, _)| text.contains(words)).count()
}

fn sees(window: &DrawnWindow, words: &str) -> bool {
    window.drawn.place_of(words).is_some()
}

fn are_connectors_on(window: &mut DrawnWindow) -> bool {
    let settings = window.window.office().settings();
    settings.team.implementers_use_mcp_servers
}

/// The button with exactly these words, which other texts may have too.
fn click_button(window: &mut DrawnWindow, words: &str) {
    let mut texts = window.drawn.texts.iter();
    let found = texts.find(|(text, area)| text == words && area.is_positive());
    let place = found.unwrap_or_else(|| panic!("no {words}")).1.center();
    for event in [
        Event::PointerMoved(place),
        primary(place, true),
        primary(place, false),
    ] {
        window.frame(vec![event]);
    }
    for _ in 0..3 {
        window.frame(Vec::new());
    }
}

/// The fields, the first row and the scroll bar end at the same place, whether there is something to scroll or not.
#[test]
fn everything_ends_at_the_same_line_at_the_right() {
    let mut scrolls = panel();
    let mut whole = whole_panel();
    for (window, has_a_bar) in [(&mut scrolls, true), (&mut whole, false)] {
        let width = window.screen.window.x;
        let of_close = window.drawn.place_of(texts::CLOSE).unwrap();
        let of_the_panel = |area: &&Rect| area.left() > width / 2.0 && area.width() < 600.0;
        let boxes: Vec<&Rect> = window.drawn.boxes.iter().filter(of_the_panel).collect();
        let around_close = boxes
            .iter()
            .filter(|area| area.contains_rect(of_close) && area.width() < 200.0);
        let close = around_close.map(|area| area.right()).fold(0.0, f32::max);
        let below = boxes
            .iter()
            .filter(|area| area.top() > of_close.bottom() + 10.0);
        let below = below.filter(|area| area.bottom() < window.screen.window.y - 100.0);
        let others = below.map(|area| area.right()).fold(0.0, f32::max);
        assert!(
            (close - others).abs() < 1.0,
            "{has_a_bar}: {close} and {others}"
        );
    }
}

#[test]
fn the_appearance_changes_with_one_click() {
    let mut window = whole_panel();
    click_button(&mut window, texts::DARK_THEME);
    click_button(&mut window, texts::LESS_MOVEMENT);
    click_button(&mut window, texts::BALLOONS_ARE_HIDDEN);
    let settings = window.window.office().settings();
    assert_eq!(settings.theme, ThemeChoice::Dark);
    assert!(settings.reduce_motion);
    assert!(!settings.show_balloons);
    assert!(!settings.full_screen);
    click_button(&mut window, texts::FULL_SCREEN_IS_ON);
    assert!(window.window.office().settings().full_screen);
    click_button(&mut window, texts::THEME_OF_THE_SYSTEM);
    click_button(&mut window, texts::WHOLE_MOVEMENT);
    click_button(&mut window, texts::BALLOONS_ARE_SHOWN);
    click_button(&mut window, texts::FULL_SCREEN_IS_OFF);
    let settings = window.window.office().settings();
    assert_eq!(settings.theme, ThemeChoice::System);
    assert!(!settings.reduce_motion);
    assert!(settings.show_balloons);
    assert!(!settings.full_screen);
}

#[test]
fn the_animations_in_another_program_change_with_one_click() {
    let mut window = panel();
    let do_stop = |window: &mut DrawnWindow| {
        window
            .window
            .office()
            .settings()
            .stop_animations_in_another_program
    };
    assert!(!do_stop(&mut window), "off until the user asks for it");
    click_button(&mut window, texts::ANIMATIONS_STOP);
    assert!(do_stop(&mut window));
    assert!(!window.window.office().settings().reduce_motion);
    click_button(&mut window, texts::ANIMATIONS_GO_ON);
    assert!(!do_stop(&mut window));
}

/// A screen reader may go from button to button, without the title above them.
#[test]
fn the_buttons_about_another_program_say_all_of_it_to_the_screen_reader() {
    let window = panel();
    for name in [
        "Continuar as animações quando você estiver em outro programa",
        "Parar as animações quando você estiver em outro programa",
    ] {
        let (_, node) = window.drawn.node(name).expect(name);
        assert_eq!(node.role(), NodeRole::Button, "{name}");
    }
}

/// In the smallest window, where the panel is narrow and has to scroll.
#[test]
fn no_text_about_the_movement_is_cut_in_the_smallest_window() {
    let mut window = panel();
    assert_eq!(window.screen.window, LEAST_WINDOW);
    let mut missing: Vec<&str> = vec![
        texts::IN_ANOTHER_PROGRAM,
        texts::ANIMATIONS_GO_ON,
        texts::ANIMATIONS_STOP,
        texts::IN_ANOTHER_PROGRAM_EXPLAINED,
        texts::BALLOONS,
        texts::BALLOONS_ARE_SHOWN,
        texts::BALLOONS_ARE_HIDDEN,
        texts::BALLOONS_EXPLAINED,
    ];
    let middle = window.place_of(texts::THEME);
    window.frame(vec![Event::PointerMoved(middle)]);
    for _ in 0..200 {
        // A text that the edge of the panel cuts is seen whole after some more of the scroll.
        let is_whole = |words: &str| {
            let mut cut = window.drawn.cut_texts.iter();
            let mut whole = window.drawn.texts.iter();
            whole.any(|(text, _)| text == words) && !cut.any(|(text, _)| text == words)
        };
        missing.retain(|words| !is_whole(words));
        window.frame(vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -20.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        }]);
    }
    assert_eq!(missing, Vec::<&str>::new());
}

/// Also during a run: it changes only the drawing.
#[test]
fn the_style_of_the_office_changes_with_one_click() {
    let mut window = whole_panel();
    let style = |window: &mut DrawnWindow| window.window.office().settings().office_style;
    assert_eq!(style(&mut window), OfficeStyle::Startup);
    click_button(&mut window, texts::GAMER_STYLE);
    assert_eq!(style(&mut window), OfficeStyle::GamerStudio);
    click_button(&mut window, texts::CORPORATE_STYLE);
    assert_eq!(style(&mut window), OfficeStyle::Corporate);
}

#[test]
fn the_connectors_count_only_after_the_user_accepts_what_they_cost() {
    let mut window = whole_panel();
    window.window.act(UserAction::TurnConnectorsOn);
    assert!(!are_connectors_on(&mut window), "without the notice");
    for risk in [NO_CLICK_FOR_A_CONNECTOR, A_PLUGIN_USES_THE_COMPUTER] {
        assert_eq!(texts_with(&window, risk), 1, "{risk}");
    }

    click_button(&mut window, texts::CONNECTORS_ARE_ON);
    assert!(sees(&window, texts::CONNECTORS_COST));
    for risk in [NO_CLICK_FOR_A_CONNECTOR, A_PLUGIN_USES_THE_COMPUTER] {
        assert_eq!(texts_with(&window, risk), 2, "{risk}, in the question too");
    }
    assert!(!are_connectors_on(&mut window));
    click_button(&mut window, texts::CANCEL);
    assert!(!are_connectors_on(&mut window));

    click_button(&mut window, texts::CONNECTORS_ARE_ON);
    click_button(&mut window, texts::TURN_CONNECTORS_ON);
    assert!(are_connectors_on(&mut window));
    assert!(sees(&window, texts::CONNECTORS_ON), "the sign of the bar");
    // The harmless way needs no question.
    click_button(&mut window, texts::CONNECTORS_ARE_OFF);
    assert!(!are_connectors_on(&mut window));
}

#[test]
fn gemini_as_implementer_has_its_own_warning() {
    let mut window = whole_panel();
    assert!(!sees(&window, "O Gemini sempre carrega"));
    let implementer = Role::Implementer(1);
    window
        .window
        .act(UserAction::ChangeAgent(implementer, AgentKind::Gemini));
    window.frame(Vec::new());
    assert!(sees(&window, "O Gemini sempre carrega"));
}

/// What Windows gives as the path of a file has quotes, and an empty field searches for the program.
#[test]
fn a_path_is_typed_in_place_and_tidied_when_the_user_leaves() {
    let mut window = whole_panel();
    let path = |window: &mut DrawnWindow| {
        let path = window.window.office().program_path(AgentKind::Claude);
        path.map(Path::to_owned)
    };
    window.click(texts::SEARCH_FOR_THE_PROGRAM);
    window.frame(vec![Event::Text(" \"C:/my tools/claude.exe\" ".to_owned())]);
    window.press(Key::Tab);
    window.frame(Vec::new());
    assert_eq!(path(&mut window), Some("C:/my tools/claude.exe".into()));

    window.click("C:/my tools");
    for _ in 0..40 {
        window.press(Key::Backspace);
        window.press(Key::Delete);
    }
    assert_eq!(path(&mut window), None);
}

#[test]
fn during_a_run_the_paths_and_the_connectors_are_only_to_read() {
    let mut window = whole_panel();
    window.window.start();
    window.window.act(UserAction::OpenSettings);
    window.frame(Vec::new());
    window.frame(Vec::new());
    window.click(texts::SEARCH_FOR_THE_PROGRAM);
    window.frame(vec![Event::Text("C:/other.exe".to_owned())]);
    let office = window.window.office();
    assert_eq!(office.program_path(AgentKind::Claude), None);
    window.window.act(UserAction::AskForConnectors);
    assert_eq!(window.window.dialog(), None);
    assert!(sees(&window, texts::PROGRAMS_ARE_LOCKED));
}

#[test]
fn the_folder_of_the_log_opens_and_a_failure_is_told() {
    let mut window = panel();
    let (tell, opened) = channel();
    let tell = Mutex::new(tell);
    let mut folders = window
        .window
        .app
        .world_mut()
        .non_send_mut::<FolderOpening>();
    folders.opens_with(move |folder| {
        let _ = tell.lock().unwrap().send(folder.to_owned());
        Err(std::io::ErrorKind::NotFound.into())
    });
    window.window.act(UserAction::OpenDataFolder);
    let folder = opened.recv_timeout(DEADLINE).unwrap();
    assert_eq!(folder, window.window.data.path());
    window
        .window
        .run_until(|window| window.office().notice().is_some());
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(sees(&window, texts::DATA_FOLDER_DID_NOT_OPEN));
}

/// The folder only exists where the program was installed, and then it is next to it.
#[test]
fn the_folder_of_the_licenses_is_next_to_the_program_and_a_failure_is_told() {
    let mut window = panel();
    let (tell, opened) = channel();
    let tell = Mutex::new(tell);
    let mut folders = window
        .window
        .app
        .world_mut()
        .non_send_mut::<FolderOpening>();
    folders.opens_with(move |folder| {
        let _ = tell.lock().unwrap().send(folder.to_owned());
        Err(std::io::ErrorKind::NotFound.into())
    });
    window.window.act(UserAction::OpenLicensesFolder);
    let folder = opened.recv_timeout(DEADLINE).unwrap();
    let program = std::env::current_exe().unwrap();
    assert_eq!(folder, program.with_file_name("licencas"));
    window
        .window
        .run_until(|window| window.office().notice().is_some());
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(sees(&window, texts::LICENSES_FOLDER_DID_NOT_OPEN));
}

/// The notice at the top can be dismissed, and what it told is still true.
#[test]
fn the_panel_says_when_nothing_is_kept() {
    let mut window = panel();
    let office = window.window.office();
    office.tell_about_settings(SettingsTrouble::NewerVersion);
    office.dismiss_notice();
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(sees(&window, texts::SETTINGS_ARE_NOT_KEPT));

    let office = window.window.office();
    office.tell_about_settings(SettingsTrouble::Unreadable);
    assert_eq!(
        office.notice_action(),
        Some(&NoticeAction::ReadSettingsAgain)
    );
    office.dismiss_notice();
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(sees(&window, texts::SETTINGS_WAIT_FOR_THE_FILE) && sees(&window, texts::TRY_AGAIN));
    for told in [
        "não é guardado",
        "no lugar do que você mudar agora",
        "modo manual",
    ] {
        assert!(sees(&window, told), "{told}");
    }
}

/// Everything of the panel is reached by the Tab key, in both the smallest window and the largest zoom.
#[test]
fn the_last_button_is_reached_with_the_keyboard() {
    for zoom in [1.0, 1.4] {
        let mut window = panel();
        window.screen.zoom(zoom);
        window.frame(Vec::new());
        let mut is_reached = false;
        for _ in 0..40 {
            window.press(Key::Tab);
            window.frame(Vec::new());
            let focus = window.screen.place_of_the_focus();
            let button = window.drawn.place_of(texts::OPEN_LICENSES_FOLDER);
            is_reached |= matches!(
                (focus, button),
                (Some(focus), Some(button)) if focus.contains_rect(button)
            );
        }
        assert!(is_reached, "{zoom}");
    }
}
