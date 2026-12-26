//! What the user changes gets to the file, and the window tells what it could not keep.

use std::io;

use super::*;
use crate::office_state::{NoticeAction, SettingsTrouble};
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

/// With and without the dialog that waited for the agents.
#[test]
fn a_slow_disk_is_told_while_the_window_waits_to_close() {
    for is_after_a_run in [false, true] {
        let mut window = TestWindow::new(0);
        let (allow, allowed) = std::sync::mpsc::channel::<()>();
        let allowed = Mutex::new(allowed);
        keeper(&mut window).saves_with(move |_, _| {
            // The test ended when nobody answers.
            let _ = allowed.lock().unwrap().recv();
            Ok(())
        });
        window.act(UserAction::AddReviewer);
        if is_after_a_run {
            window.start();
            window.click_on_the_x();
            window.act(UserAction::ConfirmClose);
            window.run_until(|window| !window.office().is_running());
        } else {
            window.click_on_the_x();
        }
        let mut window = DrawnWindow::new(window);
        window.frame(Vec::new());

        assert!(!window.window.exits());
        assert!(window.drawn.place_of(texts::CLOSING_EXPLAINED).is_none());
        let words = window.drawn.texts.iter();
        let count = words.filter(|(text, _)| text.contains(texts::SAVING_BEFORE_CLOSING));
        assert_eq!(count.count(), if is_after_a_run { 2 } else { 1 });
        drop(allow);
    }
}

/// Another version of the program, open at the same time, wrote the file.
#[test]
fn a_newer_file_found_while_closing_is_told_before_the_window_closes() {
    let mut window = TestWindow::new(0);
    keeper(&mut window).saves_with(|_, _| Err(io::ErrorKind::Unsupported.into()));
    window.act(UserAction::ChangeMode(AgentMode::Manual));
    window.click_on_the_x();
    window.run_until(|window| window.office().notice().is_some());

    assert!(!window.exits());
    let notice = window.office().notice().unwrap().text().to_owned();
    assert!(notice.contains("versão mais nova"), "{notice}");
    assert!(!notice.contains("padrão"), "{notice}");
    assert_eq!(window.office().settings().team.mode, AgentMode::Manual);

    window.click_on_the_x();
    assert!(window.exits(), "the user knows what is lost");
}

/// Nothing would be lost anymore. The way back may pass by something else that is not in the file either.
#[test]
fn going_back_to_what_the_file_has_takes_the_failure_away() {
    let mut window = TestWindow::new(0);
    window.act(UserAction::ChangeMode(AgentMode::Manual));
    window.run_until(is_saved);
    keeper(&mut window).saves_with(|_, _| Err(io::ErrorKind::StorageFull.into()));
    window.act(UserAction::AddReviewer);
    window.run_until(|window| window.office().notice().is_some());

    window.act(UserAction::ChangeMode(AgentMode::Automatic));
    window.act(UserAction::RemoveRole(Role::Reviewer(2)));
    assert!(window.office().notice().is_some());
    window.act(UserAction::ChangeMode(AgentMode::Manual));

    assert!(is_saved(&mut window));
    assert!(window.office().notice().is_none());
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

/// A window that opened without being able to read the file. The next try finds this.
fn window_with_an_unread_file(found: LoadedSettings) -> TestWindow {
    let mut window = TestWindow::new(0);
    let unreadable = LoadedSettings::Unreadable(io::ErrorKind::PermissionDenied);
    let folder = Some(window.data.path().to_owned());
    let wakes = Arc::clone(&window.wakes);
    let wake: Wake = Arc::new(move || {
        wakes.fetch_add(1, Ordering::SeqCst);
    });
    let (mut unread, _, trouble) = SettingsKeeper::new(folder, unreadable, wake);
    unread.loads_with(move |_| found.clone());
    *keeper(&mut window) = unread;
    window.office().tell_about_settings(trouble.unwrap());
    window
}

fn read_again(window: &mut TestWindow) {
    let read_again = NoticeAction::ReadSettingsAgain;
    window.act(UserAction::ActOnNotice(read_again.clone()));
    window.run_until(|window| window.office().notice_action() != Some(&read_again));
}

#[test]
fn a_file_that_can_be_read_again_brings_its_settings() {
    let of_the_file = UserSettings {
        theme: ThemeChoice::Dark,
        ..UserSettings::default()
    };
    let mut window = window_with_an_unread_file(LoadedSettings::Found(of_the_file));
    window.act(UserAction::AddReviewer);

    read_again(&mut window);

    assert!(window.office().notice().is_none());
    assert_eq!(window.office().settings().theme, ThemeChoice::Dark);
    assert_eq!(window.office().settings().team.reviewers.len(), 1);
}

/// The default is automatic, so the manual mode was chosen now, and no file can give the agents more than that.
#[test]
fn the_manual_mode_of_the_window_is_kept_whatever_the_file_says() {
    let mut window = window_with_an_unread_file(LoadedSettings::Found(UserSettings::default()));
    window.act(UserAction::ChangeMode(AgentMode::Manual));

    read_again(&mut window);

    assert_eq!(window.office().settings().team.mode, AgentMode::Manual);
    window.run_until(is_saved);
}

/// The file has nothing to take the place of what the user chose.
#[test]
fn a_file_without_settings_changes_nothing_in_the_window() {
    let copy = PathBuf::from("C:/data/settings.broken.json");
    for (found, words) in [
        (LoadedSettings::Missing, "não está mais lá"),
        (LoadedSettings::Broken { copy: Some(copy) }, "estragado"),
        (LoadedSettings::Broken { copy: None }, "estragado"),
        (LoadedSettings::NewerVersion, "versão mais nova"),
    ] {
        let is_newer = found == LoadedSettings::NewerVersion;
        let mut window = window_with_an_unread_file(found);
        window.act(UserAction::ChangeMode(AgentMode::Manual));
        window.act(UserAction::AddReviewer);
        let chosen = window.office().settings().clone();

        read_again(&mut window);

        assert_eq!(window.office().settings(), &chosen, "{words}");
        let notice = window.office().notice().unwrap().text().to_owned();
        assert!(notice.contains(words), "{notice}");
        assert!(!notice.contains("padrão"), "{notice}");
        assert_eq!(window.office().waiting_notices(), 1);
        if is_newer {
            window.settle();
            assert_eq!(settings_of_the_file(&window), None);
        } else {
            window.run_until(is_saved);
        }
    }
}

/// It takes the place of another notice, maybe in the middle of a click that was for that one.
#[test]
fn a_click_that_began_on_another_notice_does_not_dismiss_it() {
    let mut window = TestWindow::new(0);
    let failure = botbullpen::orchestration::RunFailure::EmptyPlan;
    let failure = botbullpen::presentation::run_failure(&failure);
    window.office().start_failed(failure);
    let mut window = DrawnWindow::new(window);
    let button = window.place_of(texts::DISMISS);
    window.frame(vec![Event::PointerMoved(button)]);
    window.frame(vec![primary(button, true)]);

    let not_saved = SettingsTrouble::NotSaved(io::ErrorKind::StorageFull);
    window.window.office().tell_about_settings(not_saved);
    window.frame(Vec::new());
    window.frame(vec![primary(button, false)]);
    window.frame(Vec::new());

    assert_eq!(window.window.office().waiting_notices(), 2);
}
