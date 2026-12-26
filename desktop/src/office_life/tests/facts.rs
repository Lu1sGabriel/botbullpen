//! The facts come from the real state, after the real events of the core.

use std::path::PathBuf;

use botbullpen::agents::{
    AgentError, AgentEvent, AgentKind, PermissionRequest, QuotaWindow, ResetTime, WindowKind,
};
use botbullpen::orchestration::{
    Evidence, Review, RunEvent, RunOutcome, RunReport, RunSettings, Unreviewed, Verdict,
};

use super::*;
use crate::office_state::{BridgeEvent, OfficeState};
use crate::user_settings::UserSettings;

const IMPLEMENTER: Role = Role::Implementer(1);
const REVIEWER: Role = Role::Reviewer(1);
const FIVE_HOUR_RENEWAL: &str = "2026-12-26T15:00:00Z";
const WEEKLY_RENEWAL: &str = "2026-12-30T15:00:00Z";

/// Claude implements and Gemini reviews.
fn running_office() -> OfficeState {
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

fn send(office: &mut OfficeState, role: Role, event: AgentEvent) {
    office.receive(BridgeEvent::Run(RunEvent::Agent { role, event }));
}

fn use_tool(office: &mut OfficeState, role: Role, name: &str) {
    let event = AgentEvent::ToolUse {
        name: name.to_owned(),
        summary: "src/main.rs".to_owned(),
    };
    send(office, role, event);
}

fn end(office: &mut OfficeState, outcome: RunOutcome, verdicts: &[Verdict]) {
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
        baseline: None,
    })));
}

fn situation(office: &OfficeState, role: Role) -> Situation {
    OfficeFacts::of(office).situation_of(role).unwrap()
}

#[test]
fn follows_a_run_from_the_start_to_the_approval() {
    let mut office = running_office();
    assert_eq!(
        OfficeFacts::of(&office),
        OfficeFacts {
            is_running: true,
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

    let facts = OfficeFacts::of(&office);
    assert!(!facts.is_running);
    assert_eq!(facts.outcome, Some(OutcomeKind::Approved));
    assert_eq!(facts.rejected_by, None);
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
fn the_first_reviewer_who_rejected_is_known() {
    let mut office = running_office();
    end(
        &mut office,
        RunOutcome::Rejected(Unreviewed::default()),
        &[Verdict::Approved, Verdict::Rejected, Verdict::Rejected],
    );

    assert_eq!(OfficeFacts::of(&office).rejected_by, Some(2));
}

#[test]
fn a_rejection_that_did_not_decide_the_outcome_does_not_count() {
    let mut office = running_office();
    end(&mut office, RunOutcome::Stopped, &[Verdict::Rejected]);

    assert_eq!(OfficeFacts::of(&office).rejected_by, None);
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

fn situation_after_limits(windows: Vec<QuotaWindow>) -> Situation {
    let mut office = running_office();
    send(
        &mut office,
        IMPLEMENTER,
        AgentEvent::Started { model: None },
    );
    send(&mut office, IMPLEMENTER, AgentEvent::Quota(windows));
    let error = AgentError::LimitReached("no usage left".to_owned());
    send(&mut office, IMPLEMENTER, AgentEvent::Failed(error));
    situation(&office, IMPLEMENTER)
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
        (vec![five_hour(100), weekly(100)], OutOfWeeklyUsage),
        (vec![window(Weekly, 100, None)], OutOfUsage),
    ] {
        let name = format!("{windows:?}");
        assert_eq!(situation_after_limits(windows), expected, "{name}");
    }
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

#[test]
fn the_team_and_less_movement_come_from_the_settings() {
    let mut office = OfficeState::new(UserSettings::default());
    office.add_implementer();
    office.add_reviewer();
    office.add_reviewer();
    office.change_reduce_motion(true);

    let expected = OfficeFacts {
        has_less_movement: true,
        ..waiting_team(2, 3)
    };
    assert_eq!(OfficeFacts::of(&office), expected);
    let roles: Vec<Role> = expected.roles().collect();
    assert_eq!(roles, office.roles());
}
