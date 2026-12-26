//! What the user changes gets to the file, and the window tells what it could not keep.

use std::io;

use super::*;
use crate::office_state::NoticeAction;
use crate::user_settings::{ThemeChoice, load};

fn keeper(window: &mut TestWindow) -> &mut SettingsKeeper {
    window
        .app
        .world_mut()
        .get_non_send_mut::<SettingsKeeper>()
        .unwrap()
        .into_inner()
}

fn settings_of_the_file(window: &TestWindow) -> Option<UserSettings> {
    match load(window.data.path()) {
        LoadedSettings::Found(settings) => Some(settings),
        _ => None,
    }
}

fn is_saved(window: &mut TestWindow) -> bool {
    let settings = window.office().settings().clone();
    settings_of_the_file(window) == Some(settings)
}

/// Only what the alarm and the jobs wake draws a frame here: nobody touches the window.
#[test]
fn a_change_is_saved_without_any_other_input() {
    let mut window = TestWindow::new(0);
    window.act(UserAction::ChangeMode(AgentMode::Manual));
    assert_eq!(settings_of_the_file(&window), None, "after a pause");

    window.run_until(is_saved);

    let mode = settings_of_the_file(&window).unwrap().team.mode;
    assert_eq!(mode, AgentMode::Manual);
}

#[test]
fn closing_right_after_a_change_keeps_it() {
    let mut window = TestWindow::new(0);
    window.act(UserAction::AddReviewer);
    window.click_on_the_x();

    window.run_until(|window| window.exits());

    assert_eq!(
        settings_of_the_file(&window).unwrap().team.reviewers.len(),
        2
    );
}

#[test]
fn what_cannot_be_saved_is_told_before_the_window_closes() {
    let mut window = TestWindow::new(0);
    keeper(&mut window).saves_with(|_, _| Err(io::ErrorKind::StorageFull.into()));
    window.act(UserAction::AddReviewer);
    window.click_on_the_x();
    window.run_until(|window| window.office().notice().is_some());

    assert!(!window.exits());
    assert_eq!(
        window.office().notice_action(),
        Some(&NoticeAction::SaveAgain)
    );
    assert!(!window.office().is_closing(), "the window works again");

    window.click_on_the_x();
    assert!(window.exits(), "the user knows what is lost");
}

#[test]
fn trying_again_saves_and_takes_the_notice_away() {
    let mut window = TestWindow::new(0);
    keeper(&mut window).saves_with(|_, _| Err(io::ErrorKind::StorageFull.into()));
    window.act(UserAction::AddReviewer);
    window.run_until(|window| window.office().notice().is_some());

    keeper(&mut window).saves_with(crate::user_settings::save);
    window.act(UserAction::ActOnNotice(NoticeAction::SaveAgain));
    window.run_until(is_saved);

    assert!(window.office().notice().is_none());
}

#[test]
fn a_file_that_can_be_read_again_brings_its_settings() {
    let of_the_file = UserSettings {
        theme: ThemeChoice::Dark,
        ..UserSettings::default()
    };
    let mut window = TestWindow::new(0);
    crate::user_settings::save(window.data.path(), &of_the_file).unwrap();
    let unreadable = LoadedSettings::Unreadable(io::ErrorKind::PermissionDenied);
    let folder = Some(window.data.path().to_owned());
    let wakes = Arc::clone(&window.wakes);
    let wake: Wake = Arc::new(move || {
        wakes.fetch_add(1, Ordering::SeqCst);
    });
    let (unread, _, trouble) = SettingsKeeper::new(folder, unreadable, wake);
    *keeper(&mut window) = unread;
    window.office().tell_about_settings(trouble.unwrap());
    window.act(UserAction::AddReviewer);

    window.act(UserAction::ActOnNotice(NoticeAction::ReadSettingsAgain));
    window.run_until(|window| window.office().notice().is_none());

    assert_eq!(window.office().settings().theme, ThemeChoice::Dark);
    assert_eq!(window.office().settings().team.reviewers.len(), 1);
}
