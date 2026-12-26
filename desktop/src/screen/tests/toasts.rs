//! The toasts: what makes one, how long it stays, and that nothing important is below it.

use bevy_egui::egui::accesskit::Live;

use super::*;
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
    let words = format!("✓ {}", texts::COPIED);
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
