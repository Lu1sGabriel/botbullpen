//! The toasts: what makes one, how long it stays, and that nothing important is below it.

use bevy_egui::egui::accesskit::{Live, Role as NodeRole};
use bevy_egui::egui::{MouseWheelUnit, TouchPhase, vec2};
use botbullpen::orchestration::{RunOutcome, Unreviewed};

use super::panel_slide::{FRAMES_OF_A_MOVEMENT, that_moves};
use super::result_panel::{evidence, started};
use super::*;
use crate::office_state::tests::new_baseline;
use crate::office_state::{PersonTab, ResultTab};
use crate::screen::drawn_screen::LEAST_WINDOW;
use crate::screen::theme::TOAST_LEAVES;
use crate::screen::toasts::{Toast, Toasts};

fn show(window: &mut TestWindow, toast: Toast) {
    let now = Instant::now();
    let mut toasts = window.app.world_mut().resource_mut::<Toasts>();
    toasts.show(toast, now);
}

fn is_shown(window: &TestWindow) -> bool {
    let toasts = window.app.world().resource::<Toasts>();
    toasts.current(Instant::now()).is_some()
}

fn window() -> DrawnWindow {
    let mut window = TestWindow::new(0);
    window.frame();
    window.settle();
    DrawnWindow::new(window)
}

/// What is seen of the frame of the toast while it comes, stays and leaves.
#[test]
fn it_rises_to_its_place_and_then_only_fades() {
    let mut window = that_moves(window());
    show(&mut window.window, Toast::Copied);
    let mut tops = Vec::new();
    for _ in 0..FRAMES_OF_A_MOVEMENT {
        window.frame(Vec::new());
        let words = window.drawn.whole_place_of(texts::COPIED);
        tops.extend(words.map(|place| place.top()));
    }
    let last = tops[tops.len() - 1];
    assert!(tops[0] > last + 5.0, "{tops:?}");
    assert!(tops.is_sorted_by(|one, next| one >= next), "{tops:?}");
    assert!(!window.screen.wants_another_frame());

    let start = Instant::now();
    let mut is_fading = false;
    while let Some(words) = window.drawn.place_of(texts::COPIED) {
        assert!(start.elapsed() < DEADLINE, "it never leaves");
        assert!((words.top() - last).abs() < 0.01, "{words}");
        // Almost gone, it has no color.
        let behind = window.drawn.color_behind(texts::COPIED);
        is_fading |= behind.is_none_or(|color| !color.is_opaque());
        thread::sleep(Duration::from_millis(2));
        window.frame(Vec::new());
    }
    assert!(is_fading);
}

/// Below it there are buttons, and the row of a panel is low.
#[test]
fn it_covers_no_button_while_it_rises() {
    for action in [
        None,
        Some(UserAction::OpenCheck),
        Some(UserAction::OpenSettings),
    ] {
        let mut window = that_moves(started());
        window.window.settle();
        if let Some(action) = action.clone() {
            window.window.act(action);
            window.window.act(UserAction::EnlargePanel(true));
        }
        window.wait_for_the_end_of_a_movement();
        show(&mut window.window, Toast::Copied);
        for _ in 0..FRAMES_OF_A_MOVEMENT {
            window.frame(Vec::new());
            // All of it may still be below its edge.
            let Some(toast) = place_of_the_toast(&window) else {
                continue;
            };
            for (name, place) in buttons(&window) {
                assert!(
                    !place.intersects(toast),
                    "{action:?}: {name} {place} {toast}"
                );
                // What is below the row of a panel is different for each one.
                let is_in_the_row = action.is_some() && name == texts::CLOSE;
                assert!(
                    !is_in_the_row || toast.bottom() <= place.bottom() + 1.0,
                    "{action:?}: {name} {place} {toast}"
                );
            }
        }
    }
}

#[test]
fn the_window_wakes_when_it_begins_to_leave_and_when_it_is_gone() {
    let mut toasts = Toasts::default();
    let now = Instant::now();
    toasts.show(Toast::Saved, now);
    let leaves = toasts.next_moment(now).unwrap();
    let gone = toasts.next_moment(leaves).unwrap();
    assert_eq!(gone - leaves, TOAST_LEAVES);
    assert_eq!(toasts.next_moment(gone), None);
}

#[test]
fn it_is_read_aloud_and_leaves_without_any_input() {
    let mut window = window();
    show(&mut window.window, Toast::Copied);
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(window.drawn.place_of(texts::COPIED).is_some());
    let words = format!("✔ {}", texts::COPIED);
    let (_, node) = window.drawn.node(&words).unwrap();
    assert_eq!(node.live(), Some(Live::Polite));

    // Only the alarm wakes the window.
    let start = Instant::now();
    while window.drawn.place_of(texts::COPIED).is_some() {
        assert!(start.elapsed() < DEADLINE, "nothing woke the window");
        if window.window.wakes.swap(0, Ordering::SeqCst) > 0 {
            window.frame(Vec::new());
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(!is_shown(&window.window));
}

#[test]
fn a_saved_change_says_so_once() {
    let mut window = TestWindow::new(0);
    window.act(UserAction::AddReviewer);
    assert!(!is_shown(&window));
    window.run_until(|window| is_shown(window));
    window.settle();
    let until = |window: &TestWindow| {
        let toasts = window.app.world().resource::<Toasts>();
        toasts.next_moment(Instant::now())
    };
    let first = until(&window);
    window.frame();
    assert_eq!(until(&window), first);
}

/// The place of the card is only for the card.
#[test]
fn nothing_is_shown_while_a_permission_request_waits() {
    let mut window = window();
    window.window.start();
    window.window.receive_readable_request();
    show(&mut window.window, Toast::Saved);
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(window.drawn.place_of(texts::SAVED).is_none());
}

/// It has no place of its own: what is below it still gets the click.
#[test]
fn a_click_goes_through_it() {
    let mut window = window();
    show(&mut window.window, Toast::Saved);
    window.frame(Vec::new());
    window.frame(Vec::new());
    let toast = window.place_of(texts::SAVED);
    window.frame(vec![Event::PointerMoved(toast)]);
    let layer = window.screen.layer_at(toast);
    assert_eq!(layer, Some(bevy_egui::egui::Order::Background));
}

/// All of the toast, with its frame.
fn place_of_the_toast(window: &DrawnWindow) -> Option<Rect> {
    let words = window.drawn.place_of(texts::COPIED)?;
    let mut around = window.drawn.boxes.iter();
    around.rfind(|area| area.contains_rect(words)).copied()
}

/// The part that can be seen of each button.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a place on the screen is small"
)]
fn buttons(window: &DrawnWindow) -> Vec<(String, Rect)> {
    let nodes = window.drawn.nodes.iter();
    let buttons = nodes.filter(|(_, _, node)| node.role() == NodeRole::Button);
    buttons
        .filter_map(|(name, _, node)| {
            let place = node.bounds()?;
            let place = Rect::from_x_y_ranges(
                place.x0 as f32..=place.x1 as f32,
                place.y0 as f32..=place.y1 as f32,
            );
            let mut seen = window.drawn.boxes.iter();
            let seen =
                seen.find(|area| area.is_positive() && place.expand(1.0).contains_rect(**area));
            Some((name.clone(), *seen?))
        })
        .collect()
}

fn assert_it_covers_no_button(window: &mut DrawnWindow, panel: &str) {
    // The first time that a panel is drawn it may paint pictures, such as the sample of each style in the settings. On a busy
    // computer that takes longer than a toast stays, and it would be gone before its place is looked at.
    window.frame(Vec::new());
    show(&mut window.window, Toast::Copied);
    window.frame(Vec::new());
    window.frame(Vec::new());
    let toast = place_of_the_toast(window).expect("the toast");
    let bar_above = window.drawn.place_of(texts::STOP_ALL).unwrap();
    assert!(toast.top() > bar_above.bottom(), "{panel}: {toast}");
    let buttons = buttons(window);
    assert!(buttons.len() > 5, "{panel}: {}", buttons.len());
    for (name, place) in buttons {
        assert!(!place.intersects(toast), "{panel}: {name} {place} {toast}");
    }
}

/// The panel takes the place of the office, and has buttons everywhere.
#[test]
fn it_covers_no_button_of_an_enlarged_panel() {
    for size in [LEAST_WINDOW, vec2(1280.0, 800.0)] {
        for zoom in [1.0, 1.4] {
            let mut window = started();
            // Otherwise "Salvo", of what `started` changed, could take the place of the toast on a slow computer.
            window.window.settle();
            window.screen.window = size;
            window.screen.zoom(zoom);
            let open = |window: &mut DrawnWindow, action: UserAction| {
                let panel = format!("{size} {zoom} {action:?}");
                window.window.act(action);
                window.window.act(UserAction::EnlargePanel(true));
                assert_it_covers_no_button(window, &panel);
            };
            for tab in [PersonTab::Messages, PersonTab::Adjustments] {
                open(&mut window, UserAction::OpenTab(Role::Orchestrator, tab));
            }
            open(&mut window, UserAction::OpenSettings);
            open(&mut window, UserAction::OpenCheck);
            let outcome = RunOutcome::Rejected(Unreviewed::default());
            window.end(outcome, evidence(), Some(new_baseline()));
            for tab in [
                ResultTab::Diff,
                ResultTab::Plan,
                ResultTab::Reviews,
                ResultTab::Summary,
            ] {
                open(&mut window, UserAction::OpenResultTab(tab));
            }

            // Its first row leaves with the wheel when the whole panel does not fit.
            window.frame(vec![Event::PointerMoved((size / zoom / 2.0).to_pos2())]);
            window.frame(vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, -2000.0),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
            }]);
            for _ in 0..60 {
                window.frame(Vec::new());
            }
            let is_the_row_seen = window.drawn.place_of(texts::REDUCE).is_some();
            assert_eq!(is_the_row_seen, size != LEAST_WINDOW || zoom < 1.4);
            assert_it_covers_no_button(&mut window, "the end of the result");
        }
    }
}
