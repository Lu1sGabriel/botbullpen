//! What opens or changes with a short movement: the menus, the notice, the state of a person and a new button. Each one is
//! readable and in its place at once, and only its drawing arrives.

use bevy_egui::egui::{Color32, vec2};
use botbullpen::orchestration::{RunFailure, RunOutcome};
use botbullpen::presentation::run_failure;

use super::panel_slide::{FRAMES_OF_A_MOVEMENT, closed, that_moves};
use super::permission_card::{WHO, running};
use super::result_panel::{ended, evidence, unreviewed};
use super::*;
use crate::office_state::ResultTab;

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

    fn colors_behind_in_the_next_frames(&mut self, words: &str) -> Vec<Color32> {
        let mut colors = Vec::new();
        for _ in 0..FRAMES_OF_A_MOVEMENT {
            self.frame(Vec::new());
            colors.extend(self.drawn.color_behind(words));
        }
        colors
    }

    fn receive_a_notice(&mut self) {
        let failure = RunFailure::Other("an error".to_owned());
        self.window.office().start_failed(run_failure(&failure));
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

/// Its height is there at once, so the office is measured only once.
#[test]
fn a_notice_opens_from_the_bar_and_the_office_moves_only_once() {
    let mut window = closed();
    let bar = window.drawn.place_of(AUTOMATIC).unwrap().bottom();
    window.receive_a_notice();
    window.frame(Vec::new());
    let first = window.drawn.whole_place_of(texts::DISMISS).unwrap().top();
    let seen = window.drawn.place_of(texts::DISMISS);
    assert!(seen.is_none_or(|seen| seen.top() > bar), "{seen:?}");
    let sky = window.drawn.place_of(texts::ADD_IMPLEMENTER);
    let tops = window.tops_in_the_next_frames(texts::DISMISS);
    assert!(first <= tops[0]);
    assert_comes_from_above(&tops, 10.0);
    assert_eq!(sky, window.drawn.place_of(texts::ADD_IMPLEMENTER));
    window.wait_for_the_end_of_a_movement();
    assert!(!window.screen.wants_another_frame());
}

/// Without the size of a frame before, it would be cut in half, or not there.
#[test]
fn the_first_frame_already_has_the_notice() {
    let mut window = DrawnWindow::new(TestWindow::new(0));
    window.receive_a_notice();
    window.frame(Vec::new());
    let button = window.drawn.place_of(texts::DISMISS);
    assert!(button.is_some());
    let mut cut = window.drawn.cut_texts.iter();
    assert!(!cut.any(|(text, _)| text == texts::DISMISS || text.contains("an error")));
    window.frame(Vec::new());
    assert_eq!(button, window.drawn.place_of(texts::DISMISS));

    let mut window = closed();
    let bar = window.drawn.place_of(AUTOMATIC).unwrap().bottom();
    window.receive_a_notice();
    window.frame(Vec::new());
    let mut boxes = window.drawn.boxes.iter();
    let is_seen = boxes.any(|area| {
        area.width() >= LEAST_SIZE.x
            && area.top() > bar
            && area.height() > 5.0
            && area.bottom() < bar + 60.0
    });
    assert!(is_seen);
}

#[test]
fn a_click_on_a_notice_that_still_opens_does_nothing() {
    let mut window = closed();
    window.receive_a_notice();
    window.frame(Vec::new());
    let button = window.corner_of(texts::DISMISS);
    window.click_at(button);
    assert!(window.window.office().notice().is_some());
    window.wait_for_the_end_of_a_movement();
    window.click_at(button);
    assert!(window.window.office().notice().is_none());
}

/// Every point that the notice takes is one less for the request in the smallest window.
#[test]
fn a_long_notice_over_a_permission_request_has_60_points_of_words() {
    let mut window = running();
    let _asked = window.ask(Role::Orchestrator, "Bash", "ls");
    let reason = RunFailure::Other("a line of an error\n".repeat(200));
    window.window.office().start_failed(run_failure(&reason));
    assert!(window.window.office().current_request().is_some());
    window.show();
    let bar = window.drawn.place_of(AUTOMATIC).unwrap().bottom();
    let mut boxes = window.drawn.boxes.iter();
    let strip =
        boxes.find(|area| area.width() >= LEAST_SIZE.x && area.top() > bar && area.height() > 50.0);
    assert_eq!(strip.unwrap().height(), 60.0 + 8.0 + 12.0);
}

#[test]
fn a_notice_is_in_its_place_at_once_over_a_permission_request() {
    let mut window = that_moves(running());
    let _asked = window.ask(WHO, "Bash", "rm a.txt");
    window.wait_for_the_end_of_a_movement();
    window.receive_a_notice();
    assert_stands_still(&window.tops_in_the_next_frames(texts::DISMISS));
}

/// The agent of the test begins as soon as git ends, which takes seconds in a busy computer. What it tells then would take
/// the place of a state that the test invented before.
fn running_with_the_agent_at_work() -> DrawnWindow {
    let mut window = running();
    window.window.run_until_the_agent_works();
    window
}

/// Only the color takes its time: the words are the ones of the new state in the first frame.
#[test]
fn a_new_state_lights_up_and_settles() {
    let finished = texts::desk_status(&DeskStatus::Finished);
    let fill = tokens(ActualTheme::Light, false).plate.fill;
    let mut window = that_moves(running_with_the_agent_at_work());
    window.window.office().show_panel(Panel::Settings);
    window.wait_for_the_end_of_a_movement();
    assert!(window.drawn.place_of(finished).is_none());
    window.receive(WHO, AgentEvent::Finished);
    let colors = window.colors_behind_in_the_next_frames(finished);
    assert_eq!(colors.len(), FRAMES_OF_A_MOVEMENT);
    assert_ne!(colors[0], fill);
    assert_eq!(colors[FRAMES_OF_A_MOVEMENT - 1], fill);
}

#[test]
fn nobody_lights_up_while_a_permission_request_waits() {
    let mut window = that_moves(running());
    window.window.office().show_panel(Panel::Closed);
    let _asked = window.ask(WHO, "Bash", "rm a.txt");
    window.wait_for_the_end_of_a_movement();
    window.window.office().show_panel(Panel::Settings);
    let working = texts::desk_status(&DeskStatus::Working);
    assert!(window.drawn.place_of(working).is_none());
    window.receive(Role::Implementer(1), AgentEvent::Started { model: None });
    let fill = tokens(ActualTheme::Light, false).plate.fill;
    let colors = window.colors_behind_in_the_next_frames(working);
    assert_ne!(colors, []);
    assert!(colors.iter().all(|color| *color == fill), "{colors:?}");
}

/// The light is for the moment of the change, and not for when the plate is seen again.
#[test]
fn a_state_that_changed_behind_the_panel_does_not_light_up_later() {
    let finished = texts::desk_status(&DeskStatus::Finished);
    let fill = tokens(ActualTheme::Light, false).plate.fill;
    let mut window = that_moves(running_with_the_agent_at_work());
    window.window.office().show_panel(Panel::Settings);
    window.window.act(UserAction::EnlargePanel(true));
    window.wait_for_the_end_of_a_movement();
    window.receive(WHO, AgentEvent::Finished);
    window.wait_for_the_end_of_a_movement();
    window.window.act(UserAction::EnlargePanel(false));
    let colors = window.colors_behind_in_the_next_frames(finished);
    assert_ne!(colors, []);
    assert!(colors.iter().all(|color| *color == fill), "{colors:?}");
}

#[test]
fn only_a_new_button_of_the_bar_lights_up() {
    let common = tokens(ActualTheme::Light, false).common;
    let mut window = that_moves(ended(RunOutcome::Approved(unreviewed(1)), evidence()));
    // Each time that it comes.
    for _ in 0..2 {
        window
            .window
            .office()
            .show_panel(Panel::Result(ResultTab::Diff));
        window.wait_for_the_end_of_a_movement();
        window.window.office().show_panel(Panel::Closed);
        window.frame(Vec::new());
        let first = window.drawn.color_behind(texts::SEE_RESULT).unwrap();
        assert_ne!(first, common.fill);
        let start = window.drawn.color_behind(texts::START);
        let colors = window.colors_behind_in_the_next_frames(texts::SEE_RESULT);
        assert_eq!(colors[FRAMES_OF_A_MOVEMENT - 1], common.fill);
        assert_eq!(start, window.drawn.color_behind(texts::START));
        assert!(!window.screen.wants_another_frame());
    }
}

/// A menu has no place during a run, so it leaves when one starts, and the first request finds nothing that moves.
#[test]
fn a_request_takes_the_place_of_a_menu_that_still_opens() {
    let mut window = closed();
    let button = window.place_of(AUTOMATIC);
    window.frame(vec![primary(button, true)]);
    window.frame(vec![primary(button, false)]);
    window.frame(Vec::new());
    assert!(window.screen.wants_another_frame());
    window.window.start();
    window.frame(Vec::new());
    let _asked = window.ask(WHO, "Bash", "rm a.txt");
    assert_stands_still(&window.lefts_in_the_next_frames(texts::DENY));
    assert!(window.drawn.place_of(MANUAL).is_none());
}

/// Both wait for the user, and none of them moves.
#[test]
fn a_request_ends_the_movement_of_a_dialog() {
    let mut window = that_moves(running());
    window.window.click_on_the_x();
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(window.screen.wants_another_frame());
    let _asked = window.ask(WHO, "Bash", "rm a.txt");
    window.frame(Vec::new());
    let first = window.drawn.place_of(texts::KEEP_RUNNING);
    let tops = window.tops_in_the_next_frames(texts::DENY);
    assert_stands_still(&tops);
    assert!(first.is_some());
    assert_eq!(first, window.drawn.place_of(texts::KEEP_RUNNING));
}
