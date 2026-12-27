//! The panel of the check: each result says what it is and what to do, and nothing in it acts on the computer.

use botbullpen::agents::AgentKind;
use botbullpen::program_check::TESTED_GEMINI_VERSION;

use super::introduction::click_the_button;
use super::*;
use crate::screen::drawn_screen::LEAST_WINDOW;

const PAGE_OF_CLAUDE: &str = "https://code.claude.com/docs/en/setup";

fn answer(kind: AgentKind, status: &CheckStatus) -> CheckSource {
    let status = status.clone();
    CheckSource {
        agent: Arc::new(move |checked, _, _| AgentCheck {
            program: ProgramCheck {
                version: Some("9.8.7".to_owned()),
                status: if checked == kind {
                    status.clone()
                } else {
                    CheckStatus::Ready
                },
            },
            quota: Vec::new(),
        }),
        ..everything_ready()
    }
}

fn panel_with(source: CheckSource) -> DrawnWindow {
    let window = TestWindow::new(0);
    panel_of(window, source)
}

fn panel_of(mut window: TestWindow, source: CheckSource) -> DrawnWindow {
    let wakes = Arc::clone(&window.wakes);
    let wake: Wake = Arc::new(move || {
        wakes.fetch_add(1, Ordering::SeqCst);
    });
    let checks = ProgramChecks::new(source, window.office(), wake);
    window.app.insert_non_send(checks);
    window.act(UserAction::OpenCheck);
    window.settle();
    DrawnWindow::new(window)
}

fn sees(window: &DrawnWindow, words: &str) -> bool {
    window.drawn.place_of(words).is_some()
}

#[test]
fn what_is_ready_says_its_version() {
    let window = panel_with(everything_ready());
    let ready = window.drawn.texts.iter();
    let ready = ready.filter(|(text, _)| text.contains(texts::READY));
    assert_eq!(ready.count(), 4, "Claude, Gemini, Git and the folder");
    assert!(sees(&window, "1.2.3"));
    assert!(sees(&window, &texts::tested_version(TESTED_GEMINI_VERSION)));
}

#[test]
fn the_address_of_a_missing_program_is_only_copied() {
    let missing = CheckStatus::Problem(AgentError::ProgramNotFound);
    let mut window = panel_with(answer(AgentKind::Claude, &missing));
    assert!(sees(&window, texts::HAS_PROBLEM) && sees(&window, PAGE_OF_CLAUDE));
    let place = window.place_of(texts::COPY);
    let mut copied = Vec::new();
    for event in [
        Event::PointerMoved(place),
        primary(place, true),
        primary(place, false),
    ] {
        window.frame(vec![event]);
        copied.append(&mut window.drawn.copied);
    }
    assert_eq!(copied, [PAGE_OF_CLAUDE]);
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(sees(&window, texts::COPIED));
}

/// The introduction does it with a click.
#[test]
fn an_update_or_a_login_leads_to_the_introduction_and_never_to_a_terminal() {
    let old = AgentError::UnsupportedVersion {
        found: Some("2.0.0".to_owned()),
        minimum: "2.1.295",
    };
    let no_session = "Falta entrar na conta";
    for (kind, error, what) in [
        (AgentKind::Claude, old, "A versão é antiga"),
        (AgentKind::Claude, AgentError::LoginRequired, no_session),
        (AgentKind::Gemini, AgentError::LoginRequired, no_session),
    ] {
        let mut window = panel_with(answer(kind, &CheckStatus::Problem(error)));
        assert!(sees(&window, texts::HAS_PROBLEM) && sees(&window, what));
        let mut shown = window.drawn.texts.iter();
        assert!(!shown.any(|(text, _)| text.contains("terminal")));
        assert!(!sees(&window, texts::COPY));
        // The rest of the panel may need the scroll.
        let mut cut = window.drawn.cut_texts.iter();
        assert!(!cut.any(|(text, _)| text.contains(what)));
        click_the_button(&mut window, texts::introduction::PREPARE_PROGRAMS);
        assert_eq!(window.window.office().panel(), Panel::Introduction);
    }
}

#[test]
fn a_path_without_a_program_leads_to_the_settings() {
    let missing = CheckStatus::Problem(AgentError::ProgramNotFound);
    let mut window = TestWindow::new(0);
    let gone = Some(PathBuf::from("C:/gone/claude.exe"));
    window.office().change_program_path(AgentKind::Claude, gone);
    let mut window = panel_of(window, answer(AgentKind::Claude, &missing));
    assert!(sees(&window, texts::CORRECT_THE_PATH));
    assert!(!sees(&window, PAGE_OF_CLAUDE) && !sees(&window, texts::COPY));

    window.click(texts::OPEN_THE_SETTINGS);
    assert_eq!(window.window.office().panel(), Panel::Settings);
}

#[test]
fn what_nobody_could_tell_stops_nothing() {
    let unknown = CheckStatus::Unknown(AgentError::NotReadyInTime);
    let mut window = panel_with(answer(AgentKind::Claude, &unknown));
    assert!(sees(&window, texts::COULD_NOT_CHECK) && sees(&window, texts::UNKNOWN_STOPS_NOTHING));
    assert!(!sees(&window, texts::SEE_THE_REASON));
    window.window.start();
}

/// The panel does not open by itself after the first use, so the bar leads to it.
#[test]
fn the_reason_that_stops_a_run_is_one_click_away() {
    let missing = CheckStatus::Problem(AgentError::ProgramNotFound);
    let mut window = panel_with(answer(AgentKind::Claude, &missing));
    assert!(!sees(&window, texts::SEE_THE_REASON), "it is already open");
    let request = window.window.office().request_mut().unwrap();
    request.push_str("add a greeting");
    window.window.act(UserAction::ClosePanel);
    window.frame(Vec::new());
    window.click(texts::SEE_THE_REASON);
    assert_eq!(window.window.office().panel(), Panel::Check);
    assert!(sees(&window, PAGE_OF_CLAUDE));
}

/// With the largest zoom there is no place for all of it, and the keyboard goes through it.
#[test]
fn everything_is_reached_with_the_keyboard_and_the_largest_zoom() {
    let missing = CheckStatus::Problem(AgentError::ProgramNotFound);
    let mut window = panel_with(answer(AgentKind::Claude, &missing));
    window.screen.zoom(1.4);
    window.frame(Vec::new());
    window.frame(Vec::new());
    // The words are also in what to do about the problem.
    let button = |window: &DrawnWindow| {
        let mut texts = window.drawn.texts.iter();
        let found = texts.find(|(text, area)| text == texts::CHECK_AGAIN && area.is_positive());
        found.map(|(_, area)| *area)
    };
    assert_eq!(button(&window), None);
    for _ in 0..30 {
        window.press(Key::Tab);
        window.frame(Vec::new());
        let focus = window.screen.place_of_the_focus();
        if let (Some(focus), Some(button)) = (focus, button(&window))
            && focus.contains_rect(button)
        {
            let width = LEAST_WINDOW.x / 1.4;
            for (text, place) in &window.drawn.texts {
                assert!(place.right() <= width, "{text}");
            }
            return;
        }
    }
    panic!("the last button was not reached");
}
