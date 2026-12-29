//! The panel that comes and goes: what moves is only a drawing, nothing moves under a permission request, and the
//! window sleeps again at the end.

use bevy_egui::egui::{MouseWheelUnit, TouchPhase, Vec2, vec2};
use botbullpen::orchestration::RunOutcome;

use super::permission_card::{WHO, running};
use super::result_panel::{ended, evidence, unreviewed};
use super::*;
use crate::office_state::ResultTab;
use crate::screen::drawn_screen::LEAST_WINDOW;
use crate::screen::theme::{ActualTheme, tokens};

/// More than the longest movement, in frames of 1/60 of a second.
pub(super) const FRAMES_OF_A_MOVEMENT: usize = 20;

fn assert_stands_still(lefts: &[f32]) {
    let is_still = |left: &f32| (left - lefts[0]).abs() < 0.01;
    assert!(lefts.iter().all(is_still), "{lefts:?}");
}

pub(super) fn that_moves(mut window: DrawnWindow) -> DrawnWindow {
    window.screen.tokens = tokens(ActualTheme::Light, false);
    window.show();
    window
}

pub(super) fn closed() -> DrawnWindow {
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

    /// Inside of a button, where it takes a click.
    pub(super) fn corner_of(&self, button: &str) -> Pos2 {
        let bounds = self.drawn.node(button).unwrap().1.bounds().unwrap();
        #[expect(clippy::cast_possible_truncation, reason = "a place in the window")]
        let corner = Pos2::new(bounds.x0 as f32, bounds.y0 as f32);
        corner + vec2(5.0, 5.0)
    }

    pub(super) fn wait_for_the_end_of_a_movement(&mut self) {
        for _ in 0..FRAMES_OF_A_MOVEMENT {
            self.frame(Vec::new());
        }
    }

    fn scroll_the_office(&mut self, by: Vec2) {
        let middle = self.view.space.center();
        self.frame(vec![
            Event::PointerMoved(middle),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: by,
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
            },
        ]);
        // egui gives the way in parts.
        self.wait_for_the_end_of_a_movement();
        self.wait_for_the_end_of_a_movement();
    }

    pub(super) fn lefts_in_the_next_frames(&mut self, words: &str) -> Vec<f32> {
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
    let buttons = [texts::LESS_MOVEMENT, texts::ENLARGE, texts::CLOSE];
    let buttons = buttons.map(|name| window.corner_of(name));
    for place in buttons.into_iter().chain([sky]) {
        window.window.office().show_panel(Panel::Closed);
        window.wait_for_the_end_of_a_movement();
        window.window.office().show_panel(Panel::Settings);
        window.frame(Vec::new());
        window.click_at(place);
        assert_eq!(window.window.office().panel(), Panel::Settings, "{place}");
        assert!(!window.window.office().is_panel_enlarged(), "{place}");
        assert!(!window.window.office().settings().reduce_motion, "{place}");
    }
}

/// It is drawn a little below the place of its buttons.
#[test]
fn a_click_on_the_content_of_another_tab_waits_for_it_to_arrive() {
    let mut window = closed();
    window.window.office().show_panel(Panel::Settings);
    window.wait_for_the_end_of_a_movement();
    let dark = window.corner_of(texts::DARK_THEME);
    window.window.office().show_panel(Panel::Check);
    window.wait_for_the_end_of_a_movement();
    let before = window.window.office().settings().theme;
    window.window.office().show_panel(Panel::Settings);
    window.frame(Vec::new());
    window.click_at(dark);
    assert_eq!(window.window.office().settings().theme, before);
    window.wait_for_the_end_of_a_movement();
    window.click_at(dark);
    assert_ne!(window.window.office().settings().theme, before);
}

#[test]
fn the_text_of_another_tab_of_the_result_arrives_too() {
    let plan = evidence().plan.unwrap();
    let top = |window: &DrawnWindow| window.drawn.whole_place_of(&plan).unwrap().top();
    for is_enlarged in [false, true] {
        let outcome = RunOutcome::Approved(unreviewed(1));
        let mut window = that_moves(ended(outcome, evidence()));
        window.window.act(UserAction::EnlargePanel(is_enlarged));
        window.wait_for_the_end_of_a_movement();
        window
            .window
            .act(UserAction::OpenResultTab(ResultTab::Plan));
        window.frame(Vec::new());
        let first = top(&window);
        window.wait_for_the_end_of_a_movement();
        assert!(first > top(&window) + 1.0, "{is_enlarged}: {first}");

        // The tabs do not move, and take a click at once.
        let reviews = window.corner_of(texts::REVIEWS);
        window
            .window
            .act(UserAction::OpenResultTab(ResultTab::Summary));
        window.frame(Vec::new());
        window.click_at(reviews);
        assert_eq!(
            window.window.office().panel(),
            Panel::Result(ResultTab::Reviews)
        );
    }
}

/// When the person of the panel left the team, for example. Half of the office would be without its plates.
#[test]
fn without_a_drawing_that_leaves_the_office_is_whole_at_once() {
    let mut window = closed();
    window.window.office().show_panel(Panel::Settings);
    window.wait_for_the_end_of_a_movement();
    window.window.office().show_panel(Panel::Closed);
    window.frame(Vec::new());
    let first = window.drawn.place_of(texts::ADD_IMPLEMENTER);
    assert!(first.is_some());
    window.wait_for_the_end_of_a_movement();
    assert_eq!(first, window.drawn.place_of(texts::ADD_IMPLEMENTER));
}

/// With the largest teams, everybody who cannot be seen would be drawn again in each frame of the movement.
#[test]
fn during_the_movement_only_the_plates_that_are_seen_are_drawn() {
    let mut window = closed();
    for _ in 0..6 {
        window.window.act(UserAction::AddImplementer);
        window.window.act(UserAction::AddReviewer);
    }
    window.wait_for_the_end_of_a_movement();
    let roles = window.window.office().roles();
    let is_drawn = |window: &DrawnWindow, name: &str| {
        let mut texts = window.drawn.texts.iter();
        texts.any(|(text, _)| text.contains(name))
    };
    for panel in [Panel::Settings, Panel::Closed] {
        window.window.office().show_panel(panel);
        let mut frames = Vec::new();
        for _ in 0..FRAMES_OF_A_MOVEMENT {
            window.frame(Vec::new());
            let end = window.drawn.place_of(texts::SETTINGS);
            let end = end.map_or(LEAST_WINDOW.x, |title| title.left());
            let places = roles.iter().map(|role| {
                let name = texts::role_title(*role);
                let place = window.drawn.whole_place_of(&name);
                (name, place)
            });
            frames.push((end, places.collect::<Vec<_>>()));
            let count = roles.iter();
            let count = count.filter(|role| is_drawn(&window, &texts::role_title(**role)));
            assert!(count.count() < roles.len(), "{panel:?}");
        }
        // Everybody moves by the same distance, so one tells where the others are.
        let (_, last) = frames[FRAMES_OF_A_MOVEMENT - 1].clone();
        for (frame, (end, places)) in frames.into_iter().enumerate() {
            let by = places.iter().zip(&last).find_map(|((_, now), (_, last))| {
                let (now, last) = ((*now)?, (*last)?);
                Some(now.left() - last.left())
            });
            let by = by.unwrap();
            for ((name, now), (_, last)) in places.iter().zip(&last) {
                let Some(place) = last.map(|place| place.translate(vec2(by, 0.0))) else {
                    continue;
                };
                let is_seen = place.left() > 0.0 && place.right() < end;
                assert!(!is_seen || now.is_some(), "{panel:?}, {frame}: {name}");
            }
        }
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

/// The sun, the moon and the clouds are in a part of its width.
#[test]
fn the_sky_goes_with_the_panel() {
    let mut window = closed();
    let mut widths = vec![window.view.space.width()];
    window.window.office().show_panel(Panel::Settings);
    for _ in 0..FRAMES_OF_A_MOVEMENT {
        window.frame(Vec::new());
        widths.push(window.view.space.width());
    }
    let whole_way = widths[0] - widths[FRAMES_OF_A_MOVEMENT];
    assert!(whole_way > 300.0, "{widths:?}");
    let is_a_step = |pair: &[f32]| (0.0..whole_way / 3.0).contains(&(pair[0] - pair[1]));
    assert!(widths.windows(2).all(is_a_step), "{widths:?}");
}

/// The left side of the panel goes to the end of the window and back, and nothing is ever empty between the two.
#[test]
fn a_panel_grows_over_the_office_and_shrinks_back() {
    let mut window = closed();
    window.window.office().show_panel(Panel::Settings);
    window.wait_for_the_end_of_a_movement();
    let beside = window.left_of(texts::SETTINGS);

    let who = texts::role_title(Role::Orchestrator);
    assert!(window.sees_text(&who));

    window.click(texts::ENLARGE);
    assert!(window.window.office().is_panel_enlarged());
    assert!(window.left_of(texts::SETTINGS) > 50.0);
    // The part of the office that is still seen has its plates.
    assert!(window.sees_text(&who));
    let lefts = window.lefts_in_the_next_frames(texts::SETTINGS);
    let whole = lefts[FRAMES_OF_A_MOVEMENT - 1];
    assert!(whole < 50.0 && whole < beside, "{lefts:?}");
    assert!(lefts.is_sorted_by(|one, next| one >= next), "{lefts:?}");
    assert!(!window.sees_text(&who));
    assert!(!window.screen.wants_another_frame());

    let end_of_the_window = Pos2::new(LEAST_WINDOW.x - 3.0, 400.0);
    window.click(texts::REDUCE);
    let mut lefts = vec![window.left_of(texts::SETTINGS)];
    let panel = window.screen.tokens.panel;
    for _ in 0..FRAMES_OF_A_MOVEMENT {
        let mut fills = window.drawn.fills.iter();
        let is_filled =
            fills.any(|(area, color)| *color == panel && area.contains(end_of_the_window));
        assert!(is_filled, "{lefts:?}");
        window.frame(Vec::new());
        lefts.push(window.left_of(texts::SETTINGS));
    }
    assert!(lefts[0] < beside - 50.0, "{lefts:?}");
    assert!(lefts.is_sorted(), "{lefts:?}");
    assert!((lefts[FRAMES_OF_A_MOVEMENT] - beside).abs() < 0.01);
}

#[test]
fn a_click_while_the_panel_grows_or_shrinks_does_nothing() {
    let mut window = closed();
    window.window.office().show_panel(Panel::Settings);
    window.wait_for_the_end_of_a_movement();
    for button in [texts::ENLARGE, texts::REDUCE] {
        window.click(button);
        let close = window.corner_of(texts::CLOSE);
        window.click_at(close);
        assert_eq!(window.window.office().panel(), Panel::Settings, "{button}");
        window.wait_for_the_end_of_a_movement();
    }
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
fn a_request_ends_the_growth_of_the_panel() {
    let mut window = that_moves(running());
    window.window.act(UserAction::OpenPerson(WHO));
    window.wait_for_the_end_of_a_movement();
    window.click(texts::ENLARGE);
    assert!(window.screen.wants_another_frame());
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
    for button in [texts::ENLARGE, texts::REDUCE] {
        window.click(button);
        let lefts = window.lefts_in_the_next_frames(texts::SETTINGS);
        assert_stands_still(&lefts);
    }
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

/// Where a pixel of the monitor has a part of two pixels of the art, the office only moves by whole pairs: on another place
/// of the grid its lines would change in each frame, and the plates would leave the walls.
#[test]
fn an_office_of_an_odd_size_goes_to_its_place_by_whole_pairs_with_its_plates() {
    let sizes = [(1.0, 2), (1.5, 3), (2.0, 4), (2.5, 5)];
    let cases = sizes
        .into_iter()
        .flat_map(|size| [(size, false), (size, true)]);
    for ((scale, physical), is_large) in cases {
        let mut window = closed();
        window.screen.scale = scale;
        window.show();
        if is_large {
            for _ in 0..6 {
                window.window.act(UserAction::AddImplementer);
                window.window.act(UserAction::AddReviewer);
            }
        }
        window.wait_for_the_end_of_a_movement();
        let corner = window.view.space.min;
        let who = texts::role_title(Role::Orchestrator);
        let mut plate_from_the_office = Vec::new();
        // The office moves when the panel comes and goes, and stands still behind one that grows or shrinks. A large one
        // is scrolled to its end beside the panel, and only comes back when there is space again.
        let clicks = [
            (None, !is_large),
            (Some(texts::ENLARGE), false),
            (Some(texts::REDUCE), false),
            (Some(texts::CLOSE), true),
        ];
        for (button, moves) in clicks {
            if let Some(button) = button {
                window.click(button);
            } else {
                window.window.office().show_panel(Panel::Settings);
            }
            let mut places = Vec::new();
            for _ in 0..FRAMES_OF_A_MOVEMENT {
                window.frame(Vec::new());
                let view = window.view;
                assert_eq!(view.pixel.physical, physical);
                assert_eq!(view.space.min, corner);
                let step = if physical % 2 == 0 {
                    1.0 / scale
                } else {
                    view.pixel.points
                };
                let steps = (view.origin - view.space.min) / step;
                let far = (steps - steps.round()).abs().max_elem();
                assert!(far < 0.01, "{far} of a step with {physical}, {button:?}");
                if let Some(plate) = window.drawn.whole_place_of(&who) {
                    plate_from_the_office.push(plate.left() - view.origin.x);
                }
                places.push(view.origin.x);
            }
            let has_moved = (places[0] - places[FRAMES_OF_A_MOVEMENT - 1]).abs() > f32::EPSILON;
            assert_eq!(has_moved, moves, "{physical}, {button:?}, {is_large}");
            if is_large && button.is_none() {
                window.scroll_the_office(vec2(-3_000.3, -21.7));
                assert!(window.view.origin.x < places[0] - 100.0);
            }
        }
        assert_stands_still(&plate_from_the_office);
    }
}
