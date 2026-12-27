//! The panel that comes and goes: what moves is only a drawing, nothing moves under a permission request, and the
//! window sleeps again at the end.

use super::permission_card::{WHO, running};
use super::*;
use crate::screen::theme::{ActualTheme, tokens};

/// More than the longest movement, in frames of 1/60 of a second.
const FRAMES_OF_A_MOVEMENT: usize = 20;

fn assert_stands_still(lefts: &[f32]) {
    let is_still = |left: &f32| (left - lefts[0]).abs() < 0.01;
    assert!(lefts.iter().all(is_still), "{lefts:?}");
}

fn that_moves(mut window: DrawnWindow) -> DrawnWindow {
    window.screen.tokens = tokens(ActualTheme::Light, false);
    window.show();
    window
}

fn closed() -> DrawnWindow {
    that_moves(DrawnWindow::new(TestWindow::new(0)))
}

impl DrawnWindow {
    /// The drawing of a text of the panel, also of the part that is out of the window.
    fn left_of(&self, words: &str) -> f32 {
        let place = self.drawn.whole_place_of(words);
        place
            .unwrap_or_else(|| panic!("{words} is not on the screen"))
            .left()
    }

    fn lefts_in_the_next_frames(&mut self, words: &str) -> Vec<f32> {
        (0..FRAMES_OF_A_MOVEMENT)
            .map(|_| {
                self.frame(Vec::new());
                self.left_of(words)
            })
            .collect()
    }
}

#[test]
fn a_panel_comes_from_the_side_and_stops_in_its_place() {
    let mut window = closed();
    window.window.office().show_panel(Panel::Settings);
    let lefts = window.lefts_in_the_next_frames(texts::SETTINGS);
    let place = lefts[FRAMES_OF_A_MOVEMENT - 1];
    assert!(lefts[0] > place + 100.0, "{lefts:?}");
    assert!(lefts.is_sorted_by(|one, next| one >= next), "{lefts:?}");
    let node = window.drawn.node(texts::CLOSE).unwrap().1;
    let button = node.bounds().unwrap();
    let drawn = window.place_of(texts::CLOSE);
    assert!((button.x0..button.x1).contains(&f64::from(drawn.x)));
}

/// The place of a button is the last one since the first frame, so a click would answer where nobody sees it.
#[test]
fn a_click_during_the_movement_does_nothing() {
    let mut window = closed();
    let sky = window.place_of(texts::ADD_IMPLEMENTER);
    window.window.office().show_panel(Panel::Settings);
    window.frame(Vec::new());
    let node = window.drawn.node(texts::CLOSE).unwrap().1;
    let button = node.bounds().unwrap();
    #[expect(clippy::cast_possible_truncation, reason = "a place in the window")]
    let button = Pos2::new(button.x0 as f32 + 5.0, button.y0 as f32 + 5.0);
    for place in [button, sky] {
        window.click_at(place);
        assert_eq!(window.window.office().panel(), Panel::Settings);
    }
}

#[test]
fn a_panel_that_closed_leaves_as_a_drawing_that_nobody_can_use() {
    let mut window = closed();
    window.window.office().show_panel(Panel::Settings);
    let lefts = window.lefts_in_the_next_frames(texts::SETTINGS);
    window.click(texts::CLOSE);
    assert_eq!(window.window.office().panel(), Panel::Closed);
    assert!(window.left_of(texts::SETTINGS) > lefts[FRAMES_OF_A_MOVEMENT - 1]);
    assert!(window.drawn.node(texts::CLOSE).is_none());
    for _ in 0..FRAMES_OF_A_MOVEMENT {
        window.frame(Vec::new());
    }
    assert!(!window.sees_text(texts::SETTINGS));
}

/// The user can only answer what does not move.
#[test]
fn nothing_moves_while_a_permission_request_waits() {
    let mut window = that_moves(running());
    window.window.office().show_panel(Panel::Closed);
    for _ in 0..FRAMES_OF_A_MOVEMENT {
        window.frame(Vec::new());
    }
    let _asked = window.ask(WHO, "Bash", "rm a.txt");
    window.window.act(UserAction::OpenPerson(WHO));
    let lefts = window.lefts_in_the_next_frames(texts::DENY);
    assert_stands_still(&lefts);
}

#[test]
fn a_request_ends_a_movement_that_began_before_it() {
    let mut window = that_moves(running());
    window.window.office().show_panel(Panel::Closed);
    for _ in 0..FRAMES_OF_A_MOVEMENT {
        window.frame(Vec::new());
    }
    window.window.act(UserAction::OpenPerson(WHO));
    window.frame(Vec::new());
    let _asked = window.ask(WHO, "Bash", "rm a.txt");
    let lefts = window.lefts_in_the_next_frames(texts::DENY);
    assert_stands_still(&lefts);
}

#[test]
fn with_less_movement_the_panel_is_in_its_place_at_once() {
    let mut window = DrawnWindow::new(TestWindow::new(0));
    window.window.office().show_panel(Panel::Settings);
    let lefts = window.lefts_in_the_next_frames(texts::SETTINGS);
    assert_stands_still(&lefts);
}

#[test]
fn the_window_sleeps_again_after_the_movement() {
    let mut window = closed();
    window.window.office().show_panel(Panel::Check);
    window.frame(Vec::new());
    assert!(window.screen.wants_another_frame());
    for _ in 0..2 * FRAMES_OF_A_MOVEMENT {
        window.frame(Vec::new());
    }
    assert!(!window.screen.wants_another_frame());
}
