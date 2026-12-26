//! How a project is chosen: from the dialog of the system or from the recent ones, always checked before it is accepted.

use botbullpen::orchestration::SnapshotError;

use super::*;
use crate::office_state::{NoticeAction, ProjectChoice};

const OTHER: &str = "C:/projects/other";

fn office_with_recent(projects: &[&str]) -> OfficeState {
    OfficeState::new(UserSettings {
        recent_projects: projects.iter().map(PathBuf::from).collect(),
        ..UserSettings::default()
    })
}

/// What the window does with a folder that was picked.
fn choose(office: &mut OfficeState, folder: &str, result: Result<(), SnapshotError>) {
    assert!(office.begin_choice(PathBuf::from(folder)));
    office.choice_checked(result);
}

fn recent_projects(office: &OfficeState) -> Vec<&Path> {
    let projects = &office.settings().recent_projects;
    projects.iter().map(PathBuf::as_path).collect()
}

fn is_choosing(office: &OfficeState) -> bool {
    !matches!(office.project_choice(), ProjectChoice::Nothing)
}

/// The office gets work that a correction can still cover.
fn office_with_rejected_work() -> OfficeState {
    let mut office = running_office();
    send_started(&mut office, IMPLEMENTER);
    let evidence = evidence_with(vec![review(1, "Falta o rodapé.", Verdict::Rejected)]);
    let outcome = RunOutcome::Rejected(Unreviewed::default());
    end_with(&mut office, outcome, evidence, Some(new_baseline()));
    assert!(office.can_correct());
    office
}

#[test]
fn a_recent_project_that_is_gone_leaves_the_list_only_when_the_user_asks() {
    let mut office = office_with_recent(&[PROJECT, OTHER]);

    choose(&mut office, OTHER, Err(SnapshotError::FolderNotReadable));

    assert_eq!(office.project(), Some(Path::new(PROJECT)));
    let notice = joined(office.notice().unwrap());
    assert!(
        notice.contains("não existe ou não pode ser lida"),
        "{notice}"
    );
    assert!(notice.ends_with("| C:/projects/other"), "{notice}");
    assert_eq!(
        recent_projects(&office),
        [Path::new(PROJECT), Path::new(OTHER)]
    );

    let action = NoticeAction::ForgetProject(PathBuf::from(OTHER));
    assert_eq!(office.notice_action(), Some(&action));
    office.forget_recent_project(Path::new(OTHER));
    assert_eq!(recent_projects(&office), [Path::new(PROJECT)]);
    assert_eq!(office.project(), Some(Path::new(PROJECT)));
}

#[test]
fn the_last_project_is_gone_when_the_program_opens() {
    let mut office = office_with_recent(&[PROJECT, OTHER]);
    let check = |office: &mut OfficeState| {
        let order = office.begin_project_check();
        office.project_checked(&order, Err(SnapshotError::FolderNotReadable));
    };

    check(&mut office);
    check(&mut office);

    assert_eq!(office.waiting_notices(), 1, "it was already told");
    write_request(&mut office, REQUEST);
    assert!(matches!(
        refusal(&mut office),
        Some(StartRefusal::ProjectWithProblem(_))
    ));
    assert_eq!(recent_projects(&office).len(), 2);

    office.forget_recent_project(Path::new(PROJECT));
    assert_eq!(recent_projects(&office), [Path::new(OTHER)]);
    assert_eq!(refusal(&mut office), Some(StartRefusal::NoProject));
}

/// It was never in the list, so there is nothing to take out of it.
#[test]
fn a_new_folder_that_does_not_serve_is_only_told() {
    let mut office = office_with_recent(&[PROJECT]);

    choose(&mut office, OTHER, Err(SnapshotError::NotAGitRepository));

    assert_eq!(office.project(), Some(Path::new(PROJECT)));
    let notice = joined(office.notice().unwrap());
    assert!(
        notice.contains("não está em um repositório Git"),
        "{notice}"
    );
    assert_eq!(office.notice_action(), None);
    assert_eq!(recent_projects(&office), [Path::new(PROJECT)]);
}

/// Without Git the folder is not the problem, and what may be only of that moment refuses nothing.
#[test]
fn only_a_certain_problem_of_the_folder_refuses_it() {
    let path = "a.txt".to_owned();
    for result in [
        Ok(()),
        Err(SnapshotError::GitNotFound),
        Err(SnapshotError::NotReadable { path }),
    ] {
        let mut office = office_with_recent(&[PROJECT]);
        choose(&mut office, OTHER, result);
        assert_eq!(office.project(), Some(Path::new(OTHER)));
        assert_eq!(office.notice().map(joined), None);
        assert!(!is_choosing(&office));
    }
}

#[test]
fn a_second_dialog_does_not_open() {
    let mut office = office_with_recent(&[PROJECT]);

    assert!(office.begin_folder_dialog());
    assert!(!office.begin_folder_dialog());
    assert!(
        !office.begin_choice(PathBuf::from(OTHER)),
        "the dialog is open"
    );

    office.folder_dialog_was_cancelled();
    assert!(!is_choosing(&office));
    assert!(office.begin_folder_dialog());
}

#[test]
fn a_project_that_is_being_chosen_and_a_run_never_meet() {
    let mut office = ready_office();
    assert!(office.begin_choice(PathBuf::from(OTHER)));
    assert_eq!(refusal(&mut office), Some(StartRefusal::ChoosingProject));
    office.give_up_choice();
    begin(&mut office);

    assert!(!office.can_choose_project());
    assert!(!office.begin_folder_dialog());
    assert!(!office.begin_choice(PathBuf::from(OTHER)));
    assert_eq!(office.project(), Some(Path::new(PROJECT)));
}

#[test]
fn nothing_is_chosen_after_the_user_gave_up() {
    let mut office = ready_office();
    assert!(office.begin_choice(PathBuf::from(OTHER)));
    office.give_up_choice();

    office.choice_checked(Ok(()));

    assert_eq!(office.project(), Some(Path::new(PROJECT)));
}

#[test]
fn work_that_can_still_be_corrected_is_only_left_after_a_question() {
    let mut office = office_with_rejected_work();

    choose(&mut office, PROJECT, Ok(()));
    assert!(!is_choosing(&office), "the same project loses nothing");
    assert!(office.can_correct());

    choose(&mut office, OTHER, Ok(()));
    assert!(matches!(
        office.project_choice(),
        ProjectChoice::NeedsConfirmation(_)
    ));
    assert_eq!(office.project(), Some(Path::new(PROJECT)));
    office.give_up_choice();
    office.confirm_choice();
    assert_eq!(office.project(), Some(Path::new(PROJECT)));
    assert!(office.can_correct());

    choose(&mut office, OTHER, Ok(()));
    office.confirm_choice();
    assert_eq!(office.project(), Some(Path::new(OTHER)));
    assert!(!office.can_correct());
}

/// Its work can still be corrected if the folder comes back.
#[test]
fn a_project_with_rejected_work_stays_chosen_out_of_the_list() {
    let mut office = office_with_rejected_work();

    office.forget_recent_project(Path::new(PROJECT));

    let nothing: [&Path; 0] = [];
    assert_eq!(recent_projects(&office), nothing);
    assert_eq!(office.project(), Some(Path::new(PROJECT)));
}

#[cfg(windows)]
#[test]
fn a_path_that_cannot_be_kept_works_only_in_this_session() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    let folder = PathBuf::from(OsString::from_wide(&[0x43, 0x3a, 0x5c, 0xd800]));
    let mut office = office_with_recent(&[PROJECT]);

    assert!(office.begin_choice(folder.clone()));
    office.choice_checked(Ok(()));

    assert_eq!(office.project(), Some(folder.as_path()));
    assert_eq!(recent_projects(&office), [Path::new(PROJECT)]);
    let notice = notice_text(&office).unwrap();
    assert!(notice.contains("só até você fechar"), "{notice}");
}
