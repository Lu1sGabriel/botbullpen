//! The ways to close the panel in the whole screen: the button, a click in the office and Esc. A permission request is
//! never answered nor lost by any of them.

use bevy_egui::egui::{Vec2, pos2, vec2};
use botbullpen::orchestration::RunOutcome;

use super::permission_card::{WHO, long_details, running};
use super::result_panel::{evidence, started, unreviewed};
use super::*;

/// With enough sky for a click where nobody is.
const LARGE_WINDOW: Vec2 = vec2(1400.0, 1000.0);
/// Below the first bar.
const SKY: Pos2 = pos2(12.0, 90.0);

/// The field of the request has the focus when the program opens, and this click takes it away.
fn in_a_large_window(mut window: DrawnWindow) -> DrawnWindow {
    window.screen.window = LARGE_WINDOW;
    window.show();
    window.click_at(SKY);
    window.rest();
    assert_eq!(window.screen.place_of_the_focus(), None);
    window
}

fn with_panel(panel: Panel) -> DrawnWindow {
    let mut window = in_a_large_window(DrawnWindow::new(TestWindow::new(0)));
    window.window.office().show_panel(panel);
    window.show();
    assert_eq!(window.panel(), panel);
    window
}

fn with_a_run() -> DrawnWindow {
    in_a_large_window(running())
}

fn person(role: Role) -> Panel {
    let tab = PersonTab::Adjustments;
    Panel::Person { role, tab }
}

fn messages(role: Role) -> Panel {
    let tab = PersonTab::Messages;
    Panel::Person { role, tab }
}

impl DrawnWindow {
    fn panel(&mut self) -> Panel {
        self.window.office().panel()
    }

    /// The office is drawn after the panel, which may have the same name.
    fn plate_of(&self, role: Role) -> Pos2 {
        let name = texts::role_title(role);
        let mut texts = self.drawn.texts.iter();
        let found = texts.rfind(|(text, area)| text.ends_with(&name) && area.is_positive());
        found
            .unwrap_or_else(|| panic!("no plate of {name}"))
            .1
            .center()
    }

    fn has_the_focus_on(&self, place: Pos2) -> bool {
        let focus = self.screen.place_of_the_focus();
        focus.is_some_and(|focus| focus.contains(place))
    }

    fn focus_on(&mut self, words: &str) {
        for _ in 0..60 {
            if self.has_the_focus_on(self.place_of(words)) {
                return;
            }
            self.press(Key::Tab);
        }
        panic!("the focus never reaches {words}");
    }

    /// Long enough for the next click not to be the second one of a double click.
    fn rest(&mut self) {
        for _ in 0..40 {
            self.frame(Vec::new());
        }
    }

    /// The system repeats a key that stays down.
    fn hold_escape(&mut self) {
        for _ in 0..5 {
            self.frame(vec![key_event(Key::Escape, true)]);
        }
        self.frame(vec![key_event(Key::Escape, false)]);
    }
}

type Way = fn(&mut DrawnWindow);
const WAYS: [(&str, Way); 4] = [
    ("the button", |window| {
        window.click_at(window.place_of(texts::CLOSE));
    }),
    ("the person", |window| {
        window.click_at(window.plate_of(WHO));
    }),
    ("the sky", |window| window.click_at(SKY)),
    ("Esc", |window| window.press(Key::Escape)),
];

#[test]
fn a_panel_of_a_person_closes_in_every_way() {
    for (way, close) in WAYS {
        let mut window = with_panel(person(WHO));
        close(&mut window);
        assert_eq!(window.panel(), Panel::Closed, "{way}");
        window.rest();
        window.click_at(window.plate_of(WHO));
        assert_eq!(window.panel(), person(WHO), "{way}");
    }
}

/// The user may be reading while they look at the office.
#[test]
fn a_click_in_the_sky_keeps_the_other_panels() {
    for panel in [Panel::Settings, Panel::Check] {
        let mut window = with_panel(panel);
        window.click_at(SKY);
        assert_eq!(window.panel(), panel);
    }
    let mut window = in_a_large_window(started());
    window.end(RunOutcome::Approved(unreviewed(0)), evidence(), None);
    let result = window.panel();
    assert!(matches!(result, Panel::Result(_)));
    window.click_at(SKY);
    assert_eq!(window.panel(), result);
}

#[test]
fn the_name_that_is_open_in_the_tabs_of_the_panel_does_not_close_it() {
    let mut window = with_panel(person(WHO));
    let tab = window.place_of(&texts::role_title(WHO));
    assert!(tab.x > window.view.space.right());
    for _ in 0..2 {
        window.click_at(tab);
        window.rest();
        assert_eq!(window.panel(), person(WHO));
    }
}

#[test]
fn escape_closes_every_panel_also_a_large_one_and_the_focus_goes_to_who_opens_it() {
    for panel in [Panel::Settings, Panel::Check, person(Role::Reviewer(1))] {
        for is_enlarged in [false, true] {
            let mut window = with_panel(panel);
            window.window.act(UserAction::EnlargePanel(is_enlarged));
            window.show();
            assert_eq!(
                window.sees_text(texts::ADD_REVIEWER),
                !is_enlarged,
                "the office"
            );
            window.press(Key::Escape);
            assert_eq!(window.panel(), Panel::Closed, "{panel:?} {is_enlarged}");
            window.show();
            assert!(window.sees_text(texts::ADD_REVIEWER));
            assert!(!window.window.office().is_panel_enlarged());

            let opener = match panel {
                Panel::Person { role, .. } => window.plate_of(role),
                _ => window.place_of("⚙"),
            };
            assert!(window.has_the_focus_on(opener), "{panel:?} {is_enlarged}");
            window.press(Key::Enter);
            assert_ne!(window.panel(), Panel::Closed, "{panel:?}");
        }
    }
}

#[test]
fn escape_closes_the_result_and_the_focus_goes_to_the_way_back() {
    let mut window = in_a_large_window(started());
    window.end(RunOutcome::Approved(unreviewed(0)), evidence(), None);
    window.press(Key::Escape);
    assert_eq!(window.panel(), Panel::Closed);
    window.show();
    assert!(window.has_the_focus_on(window.place_of(texts::SEE_RESULT)));
}

/// Without a panel the key does nothing, and the focus goes nowhere when one opens later.
#[test]
fn escape_without_a_panel_does_nothing() {
    let mut window = with_panel(Panel::Closed);
    window.press(Key::Escape);
    window.window.act(UserAction::OpenSettings);
    window.show();
    assert_eq!(window.panel(), Panel::Settings);
    assert_eq!(window.screen.place_of_the_focus(), None);
}

/// Of the panel and of the bar. What was typed stays.
#[test]
fn in_a_field_escape_first_only_takes_the_focus_away() {
    for field in [texts::SEARCH_FOR_THE_PROGRAM, texts::REQUEST_HINT] {
        let mut window = with_panel(Panel::Settings);
        // The field is far down.
        window.screen.window.y = 1400.0;
        window.show();
        window.click(field);
        window.frame(vec![Event::Text("C:/typed".to_owned())]);
        window.frame(Vec::new());
        assert!(window.screen.place_of_the_focus().is_some(), "{field}");

        window.hold_escape();
        assert_eq!(window.screen.place_of_the_focus(), None, "{field}");
        assert_eq!(window.panel(), Panel::Settings, "{field}");
        assert!(window.sees_text("C:/typed"), "{field}");

        window.press(Key::Escape);
        assert_eq!(window.panel(), Panel::Closed, "{field}");
    }
}

/// The menu of the project and the list of the modes.
#[test]
fn an_open_menu_takes_escape_and_the_click_outside() {
    for (button, inside) in [
        ("botbullpen", texts::CHOOSE_FOLDER),
        ("Modo automático", "Manual"),
    ] {
        let closings: [Way; 2] = [DrawnWindow::hold_escape, |window| window.click_at(SKY)];
        for close in closings {
            let mut window = with_panel(person(WHO));
            window.click(button);
            window.show();
            assert!(window.sees_text(inside), "{inside}");
            close(&mut window);
            window.show();
            assert!(!window.sees_text(inside), "{inside}");
            assert_eq!(window.panel(), person(WHO), "{inside}");
            window.rest();
            close(&mut window);
            assert_eq!(window.panel(), Panel::Closed, "{inside}");
        }
    }
}

#[test]
fn an_open_dialog_takes_escape() {
    let mut window = with_panel(Panel::Settings);
    window.window.act(UserAction::AskForConnectors);
    window.show();
    window.hold_escape();
    assert_eq!(window.window.dialog(), None);
    assert_eq!(window.panel(), Panel::Settings);
    window.press(Key::Escape);
    assert_eq!(window.panel(), Panel::Closed);
}

/// The most important of all: the agent keeps waiting, and the user finds the request where it was.
#[test]
fn closing_never_answers_a_request_and_a_click_brings_it_back() {
    for (way, close) in WAYS {
        let mut window = with_a_run();
        let asked = window.ask_and_wait();
        let opened_by_itself = window.panel();
        let allow = window.place_of(texts::ALLOW);
        close(&mut window);
        assert_eq!(window.panel(), Panel::Closed, "{way}");
        asked.assert_waits();

        // Nothing opens it again by itself, and the desk goes on telling.
        window.receive(WHO, AgentEvent::Text("Working.".to_owned()));
        window.rest();
        assert_eq!(window.panel(), Panel::Closed, "{way}");
        assert!(!window.sees_text(texts::ALLOW), "{way}");
        let status = window.window.office().status_of(WHO);
        assert_eq!(status, DeskStatus::NeedsYou, "{way}");
        assert!(window.sees_text("Precisa de você"), "{way}");
        window.click_at(allow);
        asked.assert_waits();
        window.rest();

        // The time begins again.
        window.window.office().close_panel();
        window.show();
        window.click_at(window.plate_of(WHO));
        assert_eq!(window.panel(), opened_by_itself, "{way}");
        window.show();
        assert!(!window.is_enabled(), "{way}");
        window.click_at(window.place_of(texts::ALLOW));
        asked.assert_waits();
        window.wait();
        assert!(window.is_enabled(), "{way}");
        window.click_at(window.place_of(texts::ALLOW));
        asked.assert_received(Decision::Allow);
    }
}

/// A request opens the panel by itself, and the user may be closing what was there: before it comes, or in the very
/// frame in which it comes.
#[test]
fn a_request_is_not_closed_before_it_is_seen() {
    let nothing: Way = |_| {};
    let ways: [(&str, Way, Way); 7] = [
        (
            "the button, pressed before",
            |window| window.mouse(window.place_of(texts::CLOSE), true),
            |window| window.mouse(window.place_of(texts::CLOSE), false),
        ),
        (
            "the sky, pressed before",
            |window| window.mouse(SKY, true),
            |window| window.mouse(SKY, false),
        ),
        ("the button", nothing, WAYS[0].1),
        ("the person", nothing, WAYS[1].1),
        ("the sky", nothing, WAYS[2].1),
        ("Esc", nothing, WAYS[3].1),
        (
            "the button, by the keyboard",
            |window| window.focus_on(texts::CLOSE),
            |window| window.press(Key::Enter),
        ),
    ];
    let of_the_request = messages(WHO);
    let mut lost = Vec::new();
    for open in [messages(Role::Reviewer(1)), person(WHO), of_the_request] {
        for (way, begin, end) in ways {
            let mut window = with_a_run();
            window.window.office().show_panel(open);
            window.show();
            begin(&mut window);
            let asked = window.ask(WHO, "Bash", "rm a.txt");
            end(&mut window);
            asked.assert_waits();
            if window.panel() != of_the_request {
                lost.push(format!("{way} from {open:?}"));
                continue;
            }

            window.rest();
            assert!(window.sees_text(texts::ALLOW), "{way} from {open:?}");
            window.click_at(window.place_of(texts::CLOSE));
            assert_eq!(window.panel(), Panel::Closed, "{way} from {open:?}");
            asked.assert_waits();
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

/// Then there is nothing to lose, and the click or the key counts.
#[test]
fn a_request_that_ends_at_the_same_time_does_not_keep_the_panel_open() {
    // A notice about it comes in at the top, and pushes everything down.
    const LOW_SKY: Pos2 = pos2(SKY.x, SKY.y + 60.0);
    let ways: [(&str, Way, Way); 2] = [
        (
            "the sky",
            |window| window.mouse(LOW_SKY, true),
            |window| window.mouse(LOW_SKY, false),
        ),
        ("Esc", |_| {}, WAYS[3].1),
    ];
    for (way, begin, end) in ways {
        let mut window = with_a_run();
        let asked = window.ask_and_wait();
        begin(&mut window);
        window.receive(WHO, AgentEvent::PermissionEnded(asked.id()));
        end(&mut window);
        assert_eq!(window.panel(), Panel::Closed, "{way}");
    }
}

/// The desk says "Precisa de você", and the click is to see why.
#[test]
fn a_click_on_who_asks_brings_the_request_from_another_tab() {
    let mut window = with_a_run();
    let asked = window.ask_and_wait();
    window
        .window
        .act(UserAction::OpenTab(WHO, PersonTab::Adjustments));
    window.show();
    assert!(!window.sees_text(texts::ALLOW));
    window.click_at(window.plate_of(WHO));
    assert_eq!(window.panel(), messages(WHO));
    window.rest();
    assert!(window.sees_text(texts::ALLOW));
    asked.assert_waits();

    window.click_at(window.plate_of(WHO));
    assert_eq!(window.panel(), Panel::Closed);
    asked.assert_waits();
}

/// Also when it had been seen before: the user may come back much later.
#[test]
fn after_closing_the_end_of_the_request_has_to_be_seen_again() {
    let mut window = with_a_run();
    let asked = window.ask(WHO, "Bash", &long_details());
    window.show();
    let text = window.place_of("line 9;");
    window.wheel_at(text, -90_000.0);
    window.wait();
    assert!(window.is_enabled());
    window.wheel_at(text, 90_000.0);
    assert!(window.is_enabled());

    window.press(Key::Escape);
    window.show();
    window.click_at(window.plate_of(WHO));
    window.show();
    window.wait();
    assert!(!window.sees_text("line 200;"));
    assert!(!window.is_enabled());
    window.click_at(window.place_of(texts::ALLOW));
    asked.assert_waits();
    window.wheel_at(text, -90_000.0);
    window.wait();
    assert!(window.is_enabled());
    asked.assert_waits();
}

/// Esc in the middle of a click, and a click that closes and ends where "Permitir" was.
#[test]
fn a_click_that_began_as_something_else_never_allows() {
    let mut window = with_a_run();
    let asked = window.ask_and_wait();
    let allow = window.place_of(texts::ALLOW);
    window.mouse(allow, true);
    window.press(Key::Escape);
    assert_eq!(window.panel(), Panel::Closed);
    window.window.act(UserAction::OpenPerson(WHO));
    window.show();
    window.wait();
    assert!(window.is_enabled());
    window.mouse(allow, false);
    asked.assert_waits();

    for from in [window.place_of(texts::CLOSE), window.plate_of(WHO), SKY] {
        window.mouse(from, true);
        window.mouse(allow, false);
        window.rest();
        asked.assert_waits();
    }
}

/// Esc leaves the focus on the person, so the next keys open the request again.
#[test]
fn the_keys_after_escape_never_allow() {
    let mut window = with_a_run();
    let asked = window.ask_and_wait();
    window.press(Key::Escape);
    window.show();
    window.press(Key::Enter);
    window.show();
    window.wait();
    assert!(window.is_enabled());
    for key in [Key::Space, Key::Enter, Key::Escape, Key::Enter] {
        window.press(key);
        window.wait();
        asked.assert_waits();
    }
    let status = window.window.office().status_of(WHO);
    assert_eq!(status, DeskStatus::NeedsYou);
}
