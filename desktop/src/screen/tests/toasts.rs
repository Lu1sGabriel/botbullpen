//! The toasts: what makes one, how long it stays, and that nothing important is below it.

use bevy_egui::egui::accesskit::{Live, Role as NodeRole};
use bevy_egui::egui::{MouseWheelUnit, TouchPhase, vec2};
use botbullpen::orchestration::{RunOutcome, Unreviewed};

use super::result_panel::{evidence, started};
use super::*;
use crate::office_state::tests::new_baseline;
use crate::office_state::{PersonTab, ResultTab};
use crate::screen::drawn_screen::LEAST_WINDOW;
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
fn place_of_the_toast(window: &DrawnWindow) -> Rect {
    let words = window.drawn.place_of(texts::COPIED).expect("the toast");
    let mut around = window.drawn.boxes.iter();
    let area = around.rfind(|area| area.contains_rect(words));
    *area.expect("the frame of the toast")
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
    show(&mut window.window, Toast::Copied);
    window.frame(Vec::new());
    window.frame(Vec::new());
    let toast = place_of_the_toast(window);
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
