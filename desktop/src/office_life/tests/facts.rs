//! The facts come from the real state, after the real events of the core.

use std::path::PathBuf;

use botbullpen::agents::{
    AgentError, AgentEvent, AgentKind, PermissionRequest, QuotaWindow, ResetTime, WindowKind,
};
use botbullpen::orchestration::{
    Baseline, Evidence, Review, RunEvent, RunOutcome, RunReport, RunSettings, Unreviewed, Verdict,
};

use super::*;
use crate::office_state::tests::new_baseline;
use crate::office_state::{BridgeEvent, OfficeState};
use crate::user_settings::UserSettings;

const IMPLEMENTER: Role = Role::Implementer(1);
const REVIEWER: Role = Role::Reviewer(1);
const NOW: &str = "2026-12-26T12:00:00Z";
const FIVE_HOUR_RENEWAL: &str = "2026-12-26T15:00:00Z";
const WEEKLY_RENEWAL: &str = "2026-12-30T15:00:00Z";

/// Claude implements and Gemini reviews.
pub(super) fn running_office() -> OfficeState {
    let project = PathBuf::from("C:/projects/site");
    let mut office = OfficeState::new(UserSettings {
        team: RunSettings::default(),
        informed_projects: vec![project.clone()],
        ..UserSettings::default()
    });
    office.choose_project(project);
    "Crie a página.".clone_into(office.request_mut().unwrap());
    assert!(office.start().is_ok());
    office
}

pub(super) fn send(office: &mut OfficeState, role: Role, event: AgentEvent) {
    office.receive(BridgeEvent::Run(RunEvent::Agent { role, event }));
}

fn use_tool(office: &mut OfficeState, role: Role, name: &str) {
    let event = AgentEvent::ToolUse {
        name: name.to_owned(),
        summary: "src/main.rs".to_owned(),
    };
    send(office, role, event);
}

pub(super) fn end(office: &mut OfficeState, outcome: RunOutcome, verdicts: &[Verdict]) {
    end_with(office, outcome, verdicts, None);
}

fn end_with(
    office: &mut OfficeState,
    outcome: RunOutcome,
    verdicts: &[Verdict],
    baseline: Option<Baseline>,
) {
    let reviews = (1..)
        .zip(verdicts)
        .map(|(reviewer, verdict)| Review {
            reviewer,
            text: "a review".to_owned(),
            verdict: *verdict,
        })
        .collect();
    office.receive(BridgeEvent::Ended(Box::new(RunReport {
        outcome,
        evidence: Evidence {
            reviews,
            ..Evidence::default()
        },
        baseline,
    })));
}

pub(super) fn facts_of(office: &OfficeState) -> OfficeFacts {
    OfficeFacts::of(office, NOW.parse().unwrap())
}

fn situation(office: &OfficeState, role: Role) -> Situation {
    facts_of(office).situation_of(role).unwrap()
}

#[test]
fn follows_a_run_from_the_start_to_the_approval() {
    let mut office = running_office();
    assert_eq!(
        facts_of(&office),
        OfficeFacts {
            is_running: true,
            has_balloons: true,
            ..waiting_team(1, 1)
        }
    );

    for role in [ORCHESTRATOR, IMPLEMENTER, REVIEWER] {
        send(&mut office, role, AgentEvent::Started { model: None });
        assert_eq!(situation(&office, role), Situation::Working);
        send(&mut office, role, AgentEvent::Finished);
        assert_eq!(situation(&office, role), Situation::Finished);
    }
    end(
        &mut office,
        RunOutcome::Approved(Unreviewed::default()),
        &[Verdict::Approved],
    );

    let facts = facts_of(&office);
    assert!(!facts.is_running);
    assert_eq!(facts.outcome, Some(OutcomeKind::Approved));
    assert_eq!(facts.rejected_by, Vec::<usize>::new());
}

#[test]
fn tells_who_failed_who_stopped_and_who_needs_the_user() {
    let mut office = running_office();
    send(
        &mut office,
        ORCHESTRATOR,
        AgentEvent::Started { model: None },
    );
    let (reply, _decision) = std::sync::mpsc::sync_channel(1);
    let request = PermissionRequest::new("Bash".to_owned(), "cargo test".to_owned(), reply);
    send(&mut office, ORCHESTRATOR, AgentEvent::Permission(request));
    assert_eq!(situation(&office, ORCHESTRATOR), Situation::NeedsYou);

    let failure = AgentEvent::Failed(AgentError::ExitedEarly);
    send(&mut office, ORCHESTRATOR, failure);
    assert_eq!(situation(&office, ORCHESTRATOR), Situation::Failed);

    send(
        &mut office,
        IMPLEMENTER,
        AgentEvent::Started { model: None },
    );
    end(&mut office, RunOutcome::Stopped, &[]);
    assert_eq!(situation(&office, IMPLEMENTER), Situation::Stopped);
}

#[test]
fn the_reviewers_who_rejected_are_known() {
    let mut office = running_office();
    end(
        &mut office,
        RunOutcome::Rejected(Unreviewed::default()),
        &[Verdict::Approved, Verdict::Rejected, Verdict::Rejected],
    );

    assert_eq!(facts_of(&office).rejected_by, [2, 3]);
}

#[test]
fn a_rejection_that_did_not_decide_the_outcome_does_not_count() {
    let mut office = running_office();
    end(&mut office, RunOutcome::Stopped, &[Verdict::Rejected]);

    assert_eq!(facts_of(&office).rejected_by, Vec::<usize>::new());
}

/// "Mandar corrigir" is there again after a correction that was stopped, and the criticism in the bar is one too.
#[test]
fn rejected_work_waits_for_the_user_until_it_is_approved() {
    let mut office = running_office();
    assert!(!facts_of(&office).may_be_corrected);
    let rejected = RunOutcome::Rejected(Unreviewed::default());
    let baseline = Some(new_baseline());
    end_with(&mut office, rejected, &[Verdict::Rejected], baseline);
    assert!(facts_of(&office).may_be_corrected);

    office.prepare_correction();
    assert!(facts_of(&office).may_be_corrected);
    assert!(office.start().is_ok());
    let baseline = Some(new_baseline());
    end_with(&mut office, RunOutcome::Stopped, &[], baseline);
    assert!(office.can_correct());
    assert!(facts_of(&office).may_be_corrected);

    office.prepare_correction();
    assert!(office.start().is_ok());
    let approved = RunOutcome::Approved(Unreviewed::default());
    let baseline = Some(new_baseline());
    end_with(&mut office, approved, &[Verdict::Approved], baseline);
    assert!(!facts_of(&office).may_be_corrected);
}

#[test]
fn only_a_known_tool_as_the_last_message_is_reading() {
    for (role, tool, expected) in [
        (IMPLEMENTER, "Read", Situation::Reading),
        (IMPLEMENTER, "Glob", Situation::Reading),
        (IMPLEMENTER, "Grep", Situation::Reading),
        (IMPLEMENTER, "Bash", Situation::Working),
        (IMPLEMENTER, "mcp__files__Read", Situation::Working),
        // Each agent has its own names.
        (IMPLEMENTER, "read", Situation::Working),
        (REVIEWER, "read", Situation::Reading),
        (REVIEWER, "search", Situation::Reading),
        (REVIEWER, "execute", Situation::Working),
        (REVIEWER, "Read", Situation::Working),
    ] {
        let mut office = running_office();
        send(&mut office, role, AgentEvent::Started { model: None });
        use_tool(&mut office, role, tool);
        assert_eq!(situation(&office, role), expected, "{tool}");

        send(&mut office, role, AgentEvent::Text("Pronto.".to_owned()));
        assert_eq!(situation(&office, role), Situation::Working, "{tool}");
    }
}

fn window(kind: WindowKind, used_percent: u8, renewal: Option<&str>) -> QuotaWindow {
    QuotaWindow {
        kind,
        used_percent,
        resets_at: renewal.map(|date| ResetTime::Iso8601(date.to_owned())),
    }
}

/// The implementer reached a limit, after telling these windows.
fn office_out_of_usage(windows: Vec<QuotaWindow>) -> OfficeState {
    let mut office = running_office();
    let started = AgentEvent::Started { model: None };
    send(&mut office, IMPLEMENTER, started);
    send(&mut office, IMPLEMENTER, AgentEvent::Quota(windows));
    let error = AgentError::LimitReached("no usage left".to_owned());
    send(&mut office, IMPLEMENTER, AgentEvent::Failed(error));
    office
}

#[test]
fn a_room_is_only_locked_by_a_weekly_limit_that_is_certain() {
    use Situation::{OutOfUsage, OutOfWeeklyUsage};
    use WindowKind::{FiveHour, Weekly};
    let five_hour = |used| window(FiveHour, used, Some(FIVE_HOUR_RENEWAL));
    let weekly = |used| window(Weekly, used, Some(WEEKLY_RENEWAL));
    for (windows, expected) in [
        (vec![], OutOfUsage),
        (vec![five_hour(100)], OutOfUsage),
        (vec![five_hour(100), weekly(99)], OutOfUsage),
        (vec![weekly(100)], OutOfWeeklyUsage),
        (vec![five_hour(20), weekly(100)], OutOfWeeklyUsage),
        // The core rounds 99.6% to 100, so the other one may be what stopped the agent.
        (vec![five_hour(100), weekly(100)], OutOfUsage),
        (vec![weekly(100), five_hour(100)], OutOfUsage),
        // Both renew at the same moment, and only the one of five hours is used up.
        (
            vec![window(FiveHour, 100, Some(WEEKLY_RENEWAL)), weekly(99)],
            OutOfUsage,
        ),
        (vec![window(Weekly, 100, None)], OutOfUsage),
    ] {
        let name = format!("{windows:?}");
        let office = office_out_of_usage(windows);
        assert_eq!(situation(&office, IMPLEMENTER), expected, "{name}");
    }
}

#[test]
fn the_room_opens_when_the_weekly_limit_renews() {
    use Situation::{OutOfUsage, OutOfWeeklyUsage};
    // The program stays open the whole time, and nothing else tells that the limit renewed.
    let weekly = window(WindowKind::Weekly, 100, Some(WEEKLY_RENEWAL));
    let office = office_out_of_usage(vec![weekly]);
    for (now, expected) in [
        (NOW, OutOfWeeklyUsage),
        ("2026-12-30T14:59:59Z", OutOfWeeklyUsage),
        (WEEKLY_RENEWAL, OutOfUsage),
        ("2026-12-30T15:00:01Z", OutOfUsage),
        ("2027-01-09T15:00:00Z", OutOfUsage),
    ] {
        let facts = OfficeFacts::of(&office, now.parse().unwrap());
        assert_eq!(facts.situation_of(IMPLEMENTER), Some(expected), "{now}");
    }
}

/// The five hours that ended are still at 100 in the last thing that the agent told, and they hold nobody.
#[test]
fn a_window_that_already_renewed_does_not_hide_the_weekly_limit() {
    use Situation::{OutOfUsage, OutOfWeeklyUsage};
    let office = office_out_of_usage(vec![
        window(WindowKind::FiveHour, 100, Some(FIVE_HOUR_RENEWAL)),
        window(WindowKind::Weekly, 100, Some(WEEKLY_RENEWAL)),
    ]);
    for (now, expected) in [
        (NOW, OutOfUsage),
        (FIVE_HOUR_RENEWAL, OutOfWeeklyUsage),
        ("2026-12-30T14:59:59Z", OutOfWeeklyUsage),
        (WEEKLY_RENEWAL, OutOfUsage),
    ] {
        let facts = OfficeFacts::of(&office, now.parse().unwrap());
        assert_eq!(facts.situation_of(IMPLEMENTER), Some(expected), "{now}");
    }
}

/// Without its hour, nothing tells that the window of five hours ended.
#[test]
fn a_window_without_an_hour_may_still_be_the_one_that_stopped_the_agent() {
    let office = office_out_of_usage(vec![
        window(WindowKind::FiveHour, 100, None),
        window(WindowKind::Weekly, 100, Some(WEEKLY_RENEWAL)),
    ]);
    assert_eq!(situation(&office, IMPLEMENTER), Situation::OutOfUsage);
}

/// The weekly limit that is known came from a check of before, and the run told only the other one.
#[test]
fn an_older_weekly_limit_locks_nothing() {
    let mut office = running_office();
    let old = window(WindowKind::Weekly, 100, Some(WEEKLY_RENEWAL));
    send(&mut office, ORCHESTRATOR, AgentEvent::Quota(vec![old]));
    send(
        &mut office,
        IMPLEMENTER,
        AgentEvent::Started { model: None },
    );
    let new = window(WindowKind::FiveHour, 100, Some(FIVE_HOUR_RENEWAL));
    send(&mut office, IMPLEMENTER, AgentEvent::Quota(vec![new]));
    let error = AgentError::LimitReached("no usage left".to_owned());
    send(&mut office, IMPLEMENTER, AgentEvent::Failed(error));

    assert_eq!(office.limits_of(AgentKind::Claude).len(), 2);
    assert_eq!(situation(&office, IMPLEMENTER), Situation::OutOfUsage);
}

/// The limit did not renew, and there is usage again: the window says so before its time.
#[test]
fn a_weekly_limit_with_usage_again_locks_nothing() {
    let mut office =
        office_out_of_usage(vec![window(WindowKind::Weekly, 100, Some(WEEKLY_RENEWAL))]);
    assert_eq!(situation(&office, IMPLEMENTER), Situation::OutOfWeeklyUsage);

    let newer = window(WindowKind::Weekly, 40, Some(WEEKLY_RENEWAL));
    send(&mut office, ORCHESTRATOR, AgentEvent::Quota(vec![newer]));

    assert_eq!(situation(&office, IMPLEMENTER), Situation::OutOfUsage);
}

#[test]
fn the_team_and_less_movement_come_from_the_settings() {
    let mut office = OfficeState::new(UserSettings::default());
    office.add_implementer();
    office.add_reviewer();
    office.add_reviewer();
    office.change_reduce_motion(true);

    let expected = OfficeFacts {
        has_less_movement: true,
        has_balloons: true,
        ..waiting_team(2, 3)
    };
    assert_eq!(facts_of(&office), expected);
    let roles: Vec<Role> = expected.roles().collect();
    assert_eq!(roles, office.roles());
}
