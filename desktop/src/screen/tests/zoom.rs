//! The zoom of the keyboard, over the whole screen and with everything that takes space: what stops an agent, and what
//! denies a request, is always whole.

use bevy_egui::egui::{Vec2, vec2};
use botbullpen::agents::{QuotaWindow, WindowKind};

use super::permission_card::{WHO, crowded};
use super::*;
use crate::screen::drawn_screen::LEAST_WINDOW;

const WINDOWS: [Vec2; 6] = [
    LEAST_WINDOW,
    vec2(1024.0, 1400.0),
    vec2(1280.0, 720.0),
    vec2(1920.0, 1080.0),
    vec2(2560.0, 640.0),
    vec2(3840.0, 2160.0),
];
/// More than from the smallest zoom to the largest one of egui.
const MANY_TIMES: usize = 50;

/// The longest texts of the bar at the top, over a request that has everything.
fn full_screen() -> DrawnWindow {
    let (mut window, _) = crowded();
    for role in [WHO, Role::Reviewer(1)] {
        let full = |kind| QuotaWindow {
            kind,
            used_percent: 100,
            resets_at: None,
        };
        let limits = vec![full(WindowKind::FiveHour), full(WindowKind::Weekly)];
        window.receive(role, AgentEvent::Quota(limits));
    }
    window.show();
    window
}

impl DrawnWindow {
    fn press_with_control(&mut self, key: Key) {
        self.press_together_with_control(&[key]);
    }

    /// In one frame, as after a slow one.
    fn press_together_with_control(&mut self, keys: &[Key]) {
        let modifiers = Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::NONE
        };
        for pressed in [true, false] {
            let events = keys.iter().map(|key| Event::Key {
                key: *key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
            self.frame(events.collect());
        }
    }

    #[track_caller]
    fn assert_the_way_out_is_whole(&self, case: &str) {
        let zoom = self.screen.zoom_factor();
        let screen = Rect::from_min_size(Pos2::ZERO, self.screen.window / zoom);
        for name in [texts::STOP_ALL, texts::DENY] {
            let words = self.drawn.whole_place_of(name);
            let words = words.unwrap_or_else(|| panic!("{case}, zoom {zoom}: no {name}"));
            // The frame of the button is a little larger than its words.
            let button = words.expand2(vec2(10.0, 6.0));
            assert!(
                screen.contains_rect(button),
                "{case}, zoom {zoom}: {name} at {words}"
            );
        }
        let cut = self.drawn.cut_texts.iter().map(|(text, _)| text.as_str());
        let of_the_way_out = [texts::STOP_ALL, texts::DENY, "O pedido não cabe"];
        for text in cut {
            assert!(
                !of_the_way_out.iter().any(|part| text.contains(part)),
                "{case}, zoom {zoom}: {text}"
            );
        }
    }
}

#[test]
fn what_stops_and_what_denies_are_whole_with_every_zoom() {
    let mut screen = full_screen();
    for size in WINDOWS {
        screen.screen.window = size;
        screen.press_with_control(Key::Num0);
        screen.show();
        for _ in 0..MANY_TIMES {
            screen.press_with_control(Key::Plus);
            screen.assert_the_way_out_is_whole(&format!("{size}"));
        }
    }
}

/// Closing during a run is another way to stop the agents, and accepting the notice is the only way to start.
#[test]
fn the_buttons_of_a_dialog_are_whole_with_the_largest_zoom() {
    let mut closing = full_screen();
    closing.window.click_on_the_x();
    let mut starting = DrawnWindow::new(TestWindow::new(0));
    let request = starting.window.office().request_mut();
    request.unwrap().push_str("add a greeting");
    starting.window.act(UserAction::Start);
    for (mut window, button) in [
        (closing, texts::STOP_AND_CLOSE),
        (starting, texts::ACCEPT_AND_START),
    ] {
        for _ in 0..MANY_TIMES {
            window.press_with_control(Key::Plus);
        }
        window.show();
        let zoom = window.screen.zoom_factor();
        let screen = Rect::from_min_size(Pos2::ZERO, LEAST_WINDOW / zoom);
        let place = window.drawn.whole_place_of(button).unwrap();
        assert!(screen.contains_rect(place.expand(6.0)), "{button}: {place}");
        let mut cut = window.drawn.cut_texts.iter();
        assert!(!cut.any(|(text, _)| text.contains(button)), "{button}");
    }
}

#[test]
fn a_window_that_gets_smaller_takes_the_zoom_with_it() {
    for size in WINDOWS {
        let mut screen = full_screen();
        screen.screen.window = size;
        screen.show();
        for _ in 0..MANY_TIMES {
            screen.press_with_control(Key::Plus);
        }
        let before = screen.screen.zoom_factor();
        screen.screen.window = LEAST_WINDOW;
        screen.show();
        screen.assert_the_way_out_is_whole(&format!("from {size}"));
        assert!(screen.screen.zoom_factor() <= before);
    }
}

/// egui would read the second key, and it knows no limit.
#[test]
fn two_shortcuts_in_one_frame_do_not_pass_the_limit() {
    let mut screen = full_screen();
    for _ in 0..MANY_TIMES {
        screen.press_with_control(Key::Plus);
    }
    let largest = screen.screen.zoom_factor();
    screen.press_together_with_control(&[Key::Num0, Key::Plus]);
    assert!(screen.screen.zoom_factor() <= largest);
}

#[test]
fn a_larger_window_takes_a_larger_zoom() {
    let mut screen = full_screen();
    let mut largest = |size| {
        screen.screen.window = size;
        screen.show();
        for _ in 0..MANY_TIMES {
            screen.press_with_control(Key::Plus);
        }
        screen.screen.zoom_factor()
    };
    let smallest_window = largest(LEAST_WINDOW);
    assert!(smallest_window >= 1.4, "{smallest_window}");
    assert!(largest(vec2(1920.0, 1080.0)) >= 2.0);
}

/// Maximized in a monitor of 2560x1440.
const LARGE: Vec2 = vec2(2560.0, 1369.0);

#[test]
fn the_zoom_follows_the_window_until_the_user_chooses_another_one() {
    let mut screen = full_screen();
    let in_a_window = |screen: &mut DrawnWindow, size, expected: f32| {
        screen.screen.window = size;
        screen.show();
        let zoom = screen.screen.zoom_factor();
        assert!((zoom - expected).abs() < 0.001, "{size}: {zoom}");
    };
    in_a_window(&mut screen, LARGE, 1.25);
    in_a_window(&mut screen, LEAST_WINDOW, 1.0);
    in_a_window(&mut screen, LARGE, 1.25);
    screen.press_with_control(Key::Minus);
    in_a_window(&mut screen, LARGE, 1.2);
    in_a_window(&mut screen, LEAST_WINDOW, 1.2);
    in_a_window(&mut screen, LARGE, 1.2);
    // Back to the one of the window.
    screen.press_with_control(Key::Num0);
    in_a_window(&mut screen, LARGE, 1.25);
    in_a_window(&mut screen, LEAST_WINDOW, 1.0);

    // One that a smaller window has by itself is still the one that the user chose.
    in_a_window(&mut screen, LARGE, 1.25);
    for _ in 0..3 {
        screen.press_with_control(Key::Minus);
    }
    in_a_window(&mut screen, LARGE, 1.0);
    in_a_window(&mut screen, vec2(1280.0, 800.0), 1.0);
    in_a_window(&mut screen, LARGE, 1.0);
    screen.press_with_control(Key::Num0);
    in_a_window(&mut screen, LARGE, 1.25);
}

#[test]
fn the_other_two_shortcuts_still_work() {
    let mut screen = full_screen();
    for _ in 0..MANY_TIMES {
        screen.press_with_control(Key::Equals);
    }
    let largest = screen.screen.zoom_factor();
    screen.press_with_control(Key::Minus);
    let smaller = screen.screen.zoom_factor();
    assert!((largest - smaller - 0.1).abs() < 0.001, "{smaller}");
    screen.press_with_control(Key::Num0);
    assert!((screen.screen.zoom_factor() - 1.0).abs() < 0.001);
    screen.press_with_control(Key::Minus);
    assert!((screen.screen.zoom_factor() - 0.9).abs() < 0.001);
}
