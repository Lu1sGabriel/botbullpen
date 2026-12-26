//! What the user reads about the file of the settings, and the settings that arrive late from it.

use std::io;

use botbullpen::agents::{AgentKind, AgentMode};
use botbullpen::orchestration::RunFailure;
use botbullpen::presentation::run_failure;

use super::*;
use crate::office_state::{NoticeAction, SettingsKeeping, SettingsTrouble};

fn told(trouble: SettingsTrouble) -> (OfficeState, String) {
    let mut office = ready_office();
    office.tell_about_settings(trouble);
    let notice = joined(office.notice().unwrap());
    (office, notice)
}

#[test]
fn a_broken_file_tells_where_its_copy_is_and_that_the_mode_is_automatic() {
    let copy = PathBuf::from("C:/data/settings.broken.json");

    let (office, notice) = told(SettingsTrouble::Broken { copy: Some(copy) });

    assert!(notice.contains("modo automático"), "{notice}");
    assert!(
        notice.ends_with("| C:/data/settings.broken.json"),
        "{notice}"
    );
    assert_eq!(office.settings_keeping(), SettingsKeeping::Kept);

    let (_, notice) = told(SettingsTrouble::Broken { copy: None });
    assert!(notice.contains("modo automático"), "{notice}");
}

#[test]
fn a_file_that_nothing_replaces_says_so() {
    for (trouble, keeping, action) in [
        (
            SettingsTrouble::Unreadable,
            SettingsKeeping::WaitingForTheFile,
            Some(NoticeAction::ReadSettingsAgain),
        ),
        (
            SettingsTrouble::NewerVersion,
            SettingsKeeping::NotKept,
            None,
        ),
        (
            SettingsTrouble::NoDataFolder,
            SettingsKeeping::NotKept,
            None,
        ),
    ] {
        let (office, notice) = told(trouble);
        assert!(notice.contains("guardad"), "{notice}");
        assert_eq!(office.settings_keeping(), keeping);
        assert_eq!(office.notice_action(), action.as_ref());
    }
}

/// The user would never know about it if a run took it away, or if there were many others.
#[test]
fn a_notice_about_the_settings_stays_until_the_user_acts() {
    let mut office = ready_office();
    for _ in 0..20 {
        office.start_failed(run_failure(&RunFailure::EmptyPlan));
    }
    office.tell_about_settings(SettingsTrouble::NotSaved(io::ErrorKind::StorageFull));
    begin(&mut office);

    assert_eq!(office.waiting_notices(), 1);
    assert_eq!(office.notice_action(), Some(&NoticeAction::SaveAgain));

    // The newest failure takes the place of the one before.
    office.tell_about_settings(SettingsTrouble::NotSaved(io::ErrorKind::PermissionDenied));
    assert_eq!(office.waiting_notices(), 1);
    assert!(joined(office.notice().unwrap()).ends_with("| permission denied"));

    office.settings_were_saved();
    assert_eq!(office.waiting_notices(), 0);
}

/// It would stay behind the others, and the user would not know that the mode is automatic, or that nothing is saved.
#[test]
fn the_notices_about_the_settings_come_before_the_others() {
    let mut office = ready_office();
    office.start_failed(run_failure(&RunFailure::EmptyPlan));
    let of_the_run = joined(office.notice().unwrap());

    office.tell_about_settings(SettingsTrouble::Broken { copy: None });
    let of_the_file = joined(office.notice().unwrap());
    assert!(of_the_file.contains("estragado"), "{of_the_file}");

    // The older one of the two is still the first.
    office.tell_about_settings(SettingsTrouble::NotSaved(io::ErrorKind::StorageFull));
    assert_eq!(joined(office.notice().unwrap()), of_the_file);
    office.dismiss_notice();
    assert_eq!(office.notice_action(), Some(&NoticeAction::SaveAgain));
    office.dismiss_notice();
    assert_eq!(
        joined(office.notice().unwrap()),
        of_the_run,
        "it comes back"
    );
}

#[test]
fn what_the_file_says_takes_the_place_of_what_was_changed_meanwhile() {
    let mut office = ready_office();
    office.tell_about_settings(SettingsTrouble::Unreadable);
    office.change_connectors(true);
    office.add_reviewer();
    office.open_person(Role::Reviewer(2));
    let _order = office.begin_agent_check(AgentKind::Claude);
    let mut settings = UserSettings {
        recent_projects: vec![PathBuf::from("C:/projects/of the file")],
        ..UserSettings::default()
    };
    settings.team.mode = AgentMode::Manual;

    office.use_settings_of_the_file(settings.clone());

    settings.remember_project(PathBuf::from(PROJECT));
    settings.remember_informed_project(PathBuf::from(PROJECT));
    assert_eq!(office.settings(), &settings);
    assert_eq!(office.project(), Some(Path::new(PROJECT)));
    assert_eq!(office.request(), REQUEST);
    assert_eq!(office.panel(), Panel::Closed);
    assert_eq!(office.settings_keeping(), SettingsKeeping::Kept);
    assert_eq!(office.waiting_notices(), 0);
    assert!(matches!(
        office.agent_check(AgentKind::Claude),
        CheckState::NotChecked
    ));
}

#[test]
fn the_project_of_the_file_is_chosen_when_there_is_none() {
    let mut office = OfficeState::new(UserSettings::default());

    office.use_settings_of_the_file(UserSettings {
        recent_projects: vec![PathBuf::from(PROJECT)],
        ..UserSettings::default()
    });

    assert_eq!(office.project(), Some(Path::new(PROJECT)));
}

#[test]
fn a_run_goes_on_with_the_team_that_it_started_with() {
    let mut office = running_office();
    let before = office.settings().clone();
    let mut settings = UserSettings::default();
    settings.team.mode = AgentMode::Manual;

    office.use_settings_of_the_file(settings);

    assert_eq!(office.settings(), &before);
}

/// The settings could not be written, and the user can still do something about it.
#[test]
fn the_window_can_stay_open_after_the_user_wanted_to_close_it() {
    let mut office = ready_office();
    let _nothing_to_cancel = office.confirm_close(Instant::now());
    assert!(office.should_close());

    office.stay_open();

    assert!(!office.should_close());
    begin(&mut office);
}
