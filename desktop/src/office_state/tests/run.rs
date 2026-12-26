//! Starting, stopping and closing.

use botbullpen::agents::{AgentKind, Notice};
use botbullpen::orchestration::{RunFailure, SettingsError};

use super::*;

#[test]
fn a_start_gives_the_request_the_project_and_the_team() {
    let mut office = ready_office();
    assert!(matches!(office.phase(), Phase::Idle));

    let StartOrder {
        order,
        project,
        team,
    } = begin(&mut office);

    assert!(matches!(order, WorkOrder::New { request } if request == REQUEST));
    assert_eq!(project, Path::new(PROJECT));
    assert_eq!(team, RunSettings::default());
    assert!(matches!(office.phase(), Phase::Running));
}

#[test]
fn a_second_start_is_refused_while_running_and_while_stopping() {
    let mut office = running_office();
    assert_eq!(refusal(&mut office), Some(StartRefusal::AlreadyRunning));

    let _cancel = office.stop(Instant::now());
    assert_eq!(refusal(&mut office), Some(StartRefusal::AlreadyRunning));

    end(&mut office, RunOutcome::Stopped);
    begin(&mut office);
}

#[test]
fn a_start_needs_a_project_a_request_and_a_valid_team() {
    let mut office = OfficeState::new(UserSettings::default());
    write_request(&mut office, REQUEST);
    assert_eq!(refusal(&mut office), Some(StartRefusal::NoProject));

    let mut office = ready_office();
    write_request(&mut office, " \n\t");
    assert_eq!(refusal(&mut office), Some(StartRefusal::EmptyRequest));

    let mut office = ready_office_with(team_with(1, 0));
    assert_eq!(
        refusal(&mut office),
        Some(StartRefusal::InvalidTeam(SettingsError::NoReviewer))
    );
    assert!(matches!(office.phase(), Phase::Idle));
}

#[test]
fn the_first_start_in_a_project_asks_for_the_notice() {
    let mut office = OfficeState::new(UserSettings::default());
    office.choose_project(PathBuf::from(PROJECT));
    write_request(&mut office, REQUEST);
    assert_eq!(refusal(&mut office), Some(StartRefusal::NeedsNotice));
    assert_eq!(refusal(&mut office), Some(StartRefusal::NeedsNotice));

    office.accept_notice();
    begin(&mut office);
    end(&mut office, approved());
    write_request(&mut office, REQUEST);
    begin(&mut office);
    end(&mut office, approved());

    // Another project has its own notice, and the answer of the first one is still known.
    office.choose_project(PathBuf::from("C:/projects/other"));
    write_request(&mut office, REQUEST);
    assert_eq!(refusal(&mut office), Some(StartRefusal::NeedsNotice));
    office.choose_project(PathBuf::from(PROJECT));

    // The program was opened again.
    let mut office = OfficeState::new(office.settings().clone());
    office.choose_project(PathBuf::from(PROJECT));
    write_request(&mut office, REQUEST);
    begin(&mut office);
}

/// The settings leave such a path out, so the answer is only in the memory.
#[cfg(windows)]
#[test]
fn the_notice_of_a_project_that_is_not_unicode_ends() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    let mut office = OfficeState::new(UserSettings::default());
    office.choose_project(PathBuf::from(OsString::from_wide(&[0x43, 0xd800])));
    write_request(&mut office, REQUEST);
    assert_eq!(refusal(&mut office), Some(StartRefusal::NeedsNotice));

    office.accept_notice();

    assert_eq!(office.settings().informed_projects, Vec::<PathBuf>::new());
    begin(&mut office);
}

#[test]
fn a_run_that_could_not_begin_can_be_started_again() {
    let mut office = running_office();
    send_text(&mut office, ORCHESTRATOR, "Da primeira.");
    end(&mut office, approved());
    write_request(&mut office, REQUEST);
    office.show_panel(Panel::Result(ResultTab::Plan));

    begin(&mut office);
    assert!(office.outcome_view().is_none());
    office.start_failed(Message {
        text: "o sistema recusou.".to_owned(),
        quote: Some("os error\u{202e}".to_owned()),
    });

    assert_eq!(
        office.notice().map(joined).unwrap(),
        "Não deu para começar: o sistema recusou. | os error\\u{202e}"
    );
    // Everything is as it was.
    assert_eq!(office.request(), REQUEST);
    assert!(matches!(office.phase(), Phase::Ended));
    assert_eq!(office.panel(), Panel::Result(ResultTab::Plan));
    assert_eq!(messages_of(&office, ORCHESTRATOR), ["agent: Da primeira."]);
    assert!(office.outcome_view().is_some());

    begin(&mut office);
    assert!(office.notice().is_none());
}

#[test]
fn the_first_run_that_could_not_begin_leaves_no_trace() {
    let mut office = running_office();

    office.start_failed(Message {
        text: "o sistema recusou.".to_owned(),
        quote: None,
    });

    assert!(matches!(office.phase(), Phase::Idle));
    assert_eq!(office.request(), REQUEST);
    office.open_person(ORCHESTRATOR);
    assert_eq!(
        office.panel(),
        Panel::Person {
            role: ORCHESTRATOR,
            tab: PersonTab::Adjustments
        }
    );
}

#[test]
fn the_newest_recent_project_is_chosen_at_the_start() {
    let mut settings = UserSettings::default();
    settings.remember_project(PathBuf::from("C:/projects/older"));
    settings.remember_project(PathBuf::from(PROJECT));

    // It is not known yet whether the folder is still there: a disk that does not answer would freeze the window.
    let office = OfficeState::new(settings);
    assert_eq!(office.project(), Some(Path::new(PROJECT)));
    assert_eq!(OfficeState::new(UserSettings::default()).project(), None);
}

#[test]
fn a_chosen_project_becomes_the_newest_recent_one() {
    let mut office = ready_office();
    office.choose_project(PathBuf::from("C:/projects/other"));

    assert_eq!(
        office.settings().recent_projects,
        [Path::new("C:/projects/other"), Path::new(PROJECT)]
    );
}

#[test]
fn nothing_of_the_order_changes_during_a_run() {
    let mut office = running_office();
    for _ in 0..2 {
        office.choose_project(PathBuf::from("C:/projects/other"));
        assert_eq!(office.project(), Some(Path::new(PROJECT)));
        assert!(office.request_mut().is_none());
        assert_eq!(office.request(), REQUEST);
        let _cancel = office.stop(Instant::now());
    }
}

/// The user may try again what did not get a verdict, and what got one is over.
#[test]
fn the_request_stays_in_the_bar_only_without_a_verdict() {
    for (outcome, expected) in [
        (approved(), ""),
        (RunOutcome::Rejected(Unreviewed::default()), ""),
        (RunOutcome::Stopped, REQUEST),
        (RunOutcome::NothingChanged(Unreviewed::default()), REQUEST),
        (
            RunOutcome::Failed(RunFailure::EmptyPlan, Unreviewed::default()),
            REQUEST,
        ),
    ] {
        let mut office = running_office();
        end(&mut office, outcome);
        assert_eq!(office.request(), expected);
    }
}

#[test]
fn stopping_keeps_its_first_moment() {
    let at = test_clock();
    let mut office = running_office();
    let _cancel = office.stop(at(0));
    let _cancel = office.stop(at(3000));

    assert!(matches!(office.phase(), Phase::Stopping { since } if *since == at(0)));
}

#[test]
fn a_stop_without_a_run_changes_nothing() {
    let mut office = ready_office();
    let _cancel = office.stop(Instant::now());
    assert!(matches!(office.phase(), Phase::Idle));

    begin(&mut office);
    end(&mut office, approved());
    let _cancel = office.stop(Instant::now());
    assert!(matches!(office.phase(), Phase::Ended));
}

/// The stop came after the core had decided, so the real outcome is the one to tell.
#[test]
fn a_run_can_still_be_approved_while_stopping() {
    let mut office = running_office();
    let _cancel = office.stop(Instant::now());

    end(&mut office, approved());

    assert_eq!(office.outcome_view().unwrap().kind, OutcomeKind::Approved);
}

#[test]
fn closing_during_a_run_asks_first() {
    let mut office = ready_office();
    assert_eq!(office.close_requested(), CloseAnswer::CloseNow);
    begin(&mut office);
    assert_eq!(office.close_requested(), CloseAnswer::AskFirst);
    let _cancel = office.stop(Instant::now());
    assert_eq!(office.close_requested(), CloseAnswer::AskFirst);

    end(&mut office, RunOutcome::Stopped);
    assert_eq!(office.close_requested(), CloseAnswer::CloseNow);
    // Asking is not closing.
    assert!(!office.should_close());
}

#[test]
fn closing_waits_for_the_end_of_the_run() {
    let mut office = running_office();
    let asking = ask(&mut office, IMPLEMENTER);

    let _cancel = office.confirm_close(Instant::now());

    assert!(asking.received(Decision::Deny));
    assert!(matches!(office.phase(), Phase::Stopping { .. }));
    assert!(!office.should_close());
    end(&mut office, RunOutcome::Stopped);
    assert!(office.should_close());
    assert_eq!(refusal(&mut office), Some(StartRefusal::Closing));
}

#[test]
fn a_run_that_ends_while_the_user_confirms_closes_at_once() {
    let mut office = running_office();
    end(&mut office, approved());

    let _cancel = office.confirm_close(Instant::now());

    assert!(office.should_close());
    assert!(matches!(office.phase(), Phase::Ended));
}

#[test]
fn force_close_is_offered_only_after_10_seconds() {
    let at = test_clock();
    let mut office = running_office();
    let _cancel = office.stop(at(0));
    assert!(!office.can_force_close(at(60_000)));

    let _cancel = office.confirm_close(at(60_000));
    assert!(!office.can_force_close(at(69_999)));
    assert!(office.can_force_close(at(70_000)));
    // A second confirmation does not start the time again.
    let _cancel = office.confirm_close(at(69_000));
    assert!(office.can_force_close(at(70_000)));

    end(&mut office, RunOutcome::Stopped);
    assert!(!office.can_force_close(at(80_000)));
}

/// The user confirmed to close, and only then the system told that the run did not begin.
#[test]
fn a_run_that_could_not_begin_does_not_hold_the_window() {
    let mut office = running_office();
    let _cancel = office.confirm_close(Instant::now());
    assert!(!office.should_close());

    office.start_failed(Message {
        text: "o sistema recusou.".to_owned(),
        quote: None,
    });

    assert!(office.should_close());
}

/// Only the report ends a run: it always comes, and has the evidence.
#[test]
fn the_last_event_of_the_core_does_not_end_the_run() {
    let mut office = running_office();

    office.receive(BridgeEvent::Run(RunEvent::Finished(approved())));

    assert!(matches!(office.phase(), Phase::Running));
    assert!(office.outcome_view().is_none());
}

#[test]
fn nothing_after_the_end_changes_the_office() {
    let mut office = running_office();
    office.receive(BridgeEvent::Run(RunEvent::RecordCreated("first".into())));
    end(&mut office, RunOutcome::Stopped);
    office.close_panel();

    let asking = ask(&mut office, IMPLEMENTER);
    send_started(&mut office, IMPLEMENTER);
    send(
        &mut office,
        IMPLEMENTER,
        AgentEvent::Notice(Notice::LimitReached),
    );
    office.receive(BridgeEvent::Run(RunEvent::RecordCreated("second".into())));
    end(&mut office, approved());

    assert!(asking.was_not_allowed());
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Waiting);
    assert_eq!(messages_of(&office, IMPLEMENTER), NO_MESSAGES);
    assert_eq!(office.record_folder(), Some(Path::new("first")));
    assert_eq!(office.outcome_view().unwrap().kind, OutcomeKind::Stopped);
    assert_eq!(office.panel(), Panel::Closed);
}

#[test]
fn an_end_without_a_run_is_ignored() {
    let mut office = ready_office();

    end(&mut office, approved());

    assert!(matches!(office.phase(), Phase::Idle));
    assert!(office.outcome_view().is_none());
}

#[test]
fn every_refusal_has_a_text() {
    for (refusal, expected) in [
        (StartRefusal::NoProject, "projeto"),
        // The dialog is open, the folder is being checked, or a question about it waits.
        (StartRefusal::ChoosingProject, "ainda não terminou"),
        (StartRefusal::EmptyRequest, "pedido"),
        (StartRefusal::AlreadyRunning, "execução"),
        (StartRefusal::Closing, "Guardando as suas configurações"),
        (
            StartRefusal::InvalidTeam(SettingsError::NoReviewer),
            "revisor",
        ),
        (
            StartRefusal::ProgramWithProblem(AgentKind::Gemini),
            "Gemini",
        ),
        (StartRefusal::GitWithProblem, "Git"),
        (StartRefusal::NeedsNotice, "serviços"),
    ] {
        let message = crate::texts::start_refusal(&refusal);
        assert!(message.text().contains(expected), "{}", message.text());
    }
}

#[test]
fn the_reason_not_to_start_is_known_before_the_click() {
    let mut office = OfficeState::new(UserSettings::default());
    assert_eq!(office.start_refusal(), Some(StartRefusal::NoProject));
    office.choose_project(PathBuf::from(PROJECT));
    assert_eq!(office.start_refusal(), Some(StartRefusal::EmptyRequest));
    write_request(&mut office, REQUEST);
    assert_eq!(office.start_refusal(), Some(StartRefusal::NeedsNotice));
    office.accept_notice();
    assert_eq!(office.start_refusal(), None);
    assert!(matches!(office.phase(), Phase::Idle), "it only looks");
}

#[test]
fn it_is_closing_only_after_the_user_confirmed() {
    let mut office = running_office();
    let _cancel = office.stop(Instant::now());
    assert!(!office.is_closing());
    let _cancel = office.confirm_close(Instant::now());
    assert!(office.is_closing());
}

/// Closing by force warns about an agent that may go on, also when it is waiting for an answer.
#[test]
fn an_agent_works_from_its_start_to_its_end() {
    let mut office = running_office();
    assert!(!office.is_working(AgentKind::Gemini));

    send_started(&mut office, IMPLEMENTER);
    assert!(office.is_working(AgentKind::Claude));
    assert!(!office.is_working(AgentKind::Gemini));

    send_started(&mut office, REVIEWER);
    assert!(office.is_working(AgentKind::Gemini));
    let _asking = ask(&mut office, REVIEWER);
    assert!(office.is_working(AgentKind::Gemini));

    send(&mut office, REVIEWER, AgentEvent::Finished);
    assert!(!office.is_working(AgentKind::Gemini));
}

#[test]
fn a_record_folder_that_did_not_open_is_told_with_its_path() {
    let mut office = running_office();
    let folder = PathBuf::from("C:/projects/site/.botbullpen/runs/1");
    office.receive(BridgeEvent::Run(RunEvent::RecordCreated(folder)));
    end(&mut office, RunOutcome::Stopped);
    office.record_folder_did_not_open();

    let notice = office.notice().unwrap();
    assert!(notice.text().contains("Não deu para abrir"));
    let path = notice.quote().unwrap().as_str();
    assert_eq!(path, "C:/projects/site/.botbullpen/runs/1");
}
