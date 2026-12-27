//! What the program asks from the system about the size of its window. Only a real window shows what the system does with it.

use bevy::window::{MonitorSelection, WindowMode, WindowTheme};

use super::*;
use crate::screen::window_size::{add_window_size, first_window};

const FULL: WindowMode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);

/// With the window as the program opens it.
fn opened(is_full: bool) -> TestWindow {
    let mut window = TestWindow::new(0);
    window.office().change_full_screen(is_full);
    let first = Window {
        focused: true,
        ..first_window(Some(WindowTheme::Dark))
    };
    window
        .app
        .world_mut()
        .entity_mut(window.window)
        .insert(first);
    add_window_size(&mut window.app);
    window
}

impl TestWindow {
    fn shown(&mut self) -> Mut<'_, Window> {
        self.app.world_mut().get_mut::<Window>(self.window).unwrap()
    }

    /// As Bevy takes it, at the end of each frame.
    fn asks_to_be_maximized(&mut self) -> Option<bool> {
        self.shown().internal.take_maximize_request()
    }

    fn open(&mut self) {
        self.frame();
        assert!(self.shown().visible);
        self.asks_to_be_maximized();
    }
}

/// Bevy maximizes before it shows. A window that is still hidden after it is maximized blinks: winit shows it for a moment.
#[test]
fn the_window_opens_maximized_and_keeps_the_usual_size_for_later() {
    let mut window = opened(false);
    let first = window.shown();
    assert!(!first.visible, "a small window would appear first");
    assert_eq!(first.resolution.size(), Vec2::new(1280.0, 800.0));
    let least = first.resize_constraints;
    assert_eq!((least.min_width, least.min_height), (1024.0, 640.0));
    assert_eq!(first.window_theme, Some(WindowTheme::Dark));

    window.frame();
    assert!(window.shown().visible);
    assert_eq!(window.shown().mode, WindowMode::Windowed);
    assert_eq!(window.asks_to_be_maximized(), Some(true));

    window.frame();
    assert_eq!(window.shown().mode, WindowMode::Windowed);
    assert_eq!(
        window.asks_to_be_maximized(),
        None,
        "the user may restore it"
    );
}

#[test]
fn the_window_opens_in_the_full_screen_of_the_settings() {
    let mut window = opened(true);
    assert!(!window.shown().visible);
    window.frame();
    assert!(window.shown().visible);
    assert_eq!(window.shown().mode, FULL);
    assert_ne!(window.asks_to_be_maximized(), Some(true));

    window.act(UserAction::FullScreen(false));
    window.frame();
    assert_eq!(window.shown().mode, WindowMode::Windowed);
    assert_eq!(window.asks_to_be_maximized(), Some(true));
}

#[test]
fn the_full_screen_changes_at_once_and_ends_in_a_maximized_window() {
    let mut window = opened(false);
    window.open();
    for _ in 0..2 {
        window.act(UserAction::FullScreen(true));
        assert!(window.asked_for_a_frame());
        window.frame();
        assert_eq!(window.shown().mode, FULL);
        assert_eq!(window.asks_to_be_maximized(), None);

        window.act(UserAction::FullScreen(false));
        window.frame();
        assert_eq!(window.shown().mode, WindowMode::Windowed);
        assert_eq!(window.asks_to_be_maximized(), Some(true));
    }
}

/// It is another change of the settings, saved as the others.
#[test]
fn the_full_screen_is_saved() {
    let mut window = opened(false);
    window.open();
    window.act(UserAction::FullScreen(true));
    let saved = |window: &TestWindow| match crate::user_settings::load(window.data.path()) {
        LoadedSettings::Found(settings) => settings.full_screen,
        _ => false,
    };
    window.run_until(|window| saved(window));
}
