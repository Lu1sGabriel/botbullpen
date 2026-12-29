//! What opens or changes with a short movement: the menus. Each one is readable and in its
//! place at once, and only its drawing arrives.

use bevy_egui::egui::vec2;

use super::panel_slide::{FRAMES_OF_A_MOVEMENT, closed};
use super::*;

/// The button of the mode, and the other choice in its menu.
const AUTOMATIC: &str = "Modo automático";
const MANUAL: &str = "Manual";

impl DrawnWindow {
    /// Of the frames where the words are drawn.
    fn tops_in_the_next_frames(&mut self, words: &str) -> Vec<f32> {
        let mut tops = Vec::new();
        for _ in 0..FRAMES_OF_A_MOVEMENT {
            self.frame(Vec::new());
            tops.extend(self.drawn.whole_place_of(words).map(|place| place.top()));
        }
        tops
    }
}

/// It goes down by a few points, and only down.
#[track_caller]
fn assert_comes_from_above(tops: &[f32], least: f32) {
    let end = tops[tops.len() - 1];
    assert!(tops[0] < end - least, "{tops:?}");
    assert!(tops.is_sorted(), "{tops:?}");
}

#[track_caller]
fn assert_stands_still(tops: &[f32]) {
    assert!(tops.len() >= FRAMES_OF_A_MOVEMENT - 2, "{tops:?}");
    let is_still = |top: &f32| (top - tops[0]).abs() < 0.01;
    assert!(tops.iter().all(is_still), "{tops:?}");
}

#[test]
fn a_menu_comes_from_a_little_above() {
    for words in [texts::CHOOSE_FOLDER, MANUAL] {
        let mut window = closed();
        let button = if words == MANUAL {
            AUTOMATIC.to_owned()
        } else {
            let project = window.window.office().project_name();
            project.unwrap().as_str().to_owned()
        };
        let button = window.place_of(&button);
        window.frame(vec![primary(button, true)]);
        window.frame(vec![primary(button, false)]);
        let tops = window.tops_in_the_next_frames(words);
        assert_comes_from_above(&tops, 2.0);
        window.wait_for_the_end_of_a_movement();
        assert!(!window.screen.wants_another_frame(), "{words}");
    }
}

/// The menu takes the click where it is seen.
#[test]
fn a_click_on_a_menu_that_still_moves_chooses_what_is_seen() {
    let mut window = closed();
    let button = window.place_of(AUTOMATIC);
    window.frame(vec![primary(button, true)]);
    window.frame(vec![primary(button, false)]);
    let row = loop {
        window.frame(Vec::new());
        if let Some(row) = window.drawn.place_of(MANUAL) {
            break row;
        }
    };
    window.frame(vec![primary(row.center_top() + vec2(0.0, 1.0), true)]);
    window.frame(vec![primary(row.center_top() + vec2(0.0, 1.0), false)]);
    assert_eq!(
        window.window.office().settings().team.mode,
        AgentMode::Manual
    );
}

#[test]
fn with_less_movement_a_menu_is_in_its_place_at_once() {
    let mut window = DrawnWindow::new(TestWindow::new(0));
    let button = window.place_of(AUTOMATIC);
    window.frame(vec![primary(button, true)]);
    window.frame(vec![primary(button, false)]);
    window.frame(Vec::new());
    assert_stands_still(&window.tops_in_the_next_frames(MANUAL));
}
