//! The changes of the team.

use botbullpen::agents::{AgentKind, AgentMode};
use botbullpen::orchestration::RoleAssignment;

use super::*;
use crate::office_style::OfficeStyle;
use crate::user_settings::ThemeChoice;

fn with_model(office: &OfficeState, role: Role, model: &str) -> RoleAssignment {
    RoleAssignment {
        model: Some(model.to_owned()),
        ..office.assignment_of(role).unwrap().clone()
    }
}

#[test]
fn the_team_can_change_only_without_a_run() {
    let mut office = ready_office();
    let opus = with_model(&office, IMPLEMENTER, "opus");
    assert!(office.change_role(IMPLEMENTER, opus.clone()));
    assert!(office.add_implementer());
    assert!(office.add_reviewer());
    assert!(office.change_mode(AgentMode::Manual));
    assert!(office.change_connectors(true));
    assert_eq!(
        office.roles(),
        [
            ORCHESTRATOR,
            IMPLEMENTER,
            Role::Implementer(2),
            REVIEWER,
            Role::Reviewer(2)
        ]
    );
    assert_eq!(office.assignment_of(IMPLEMENTER), Some(&opus));

    let team = begin(&mut office).team;
    assert_eq!(team, office.settings().team);
    assert!(team.implementers_use_mcp_servers);
    for _ in 0..2 {
        let sonnet = with_model(&office, IMPLEMENTER, "sonnet");
        assert!(!office.change_role(IMPLEMENTER, sonnet));
        assert!(!office.add_implementer());
        assert!(!office.add_reviewer());
        assert!(!office.remove_role(Role::Reviewer(2)));
        assert!(!office.change_mode(AgentMode::Automatic));
        assert!(!office.change_connectors(false));
        assert_eq!(office.settings().team, team);
        let _cancel = office.stop(Instant::now());
    }
    end(&mut office, RunOutcome::Stopped);
    assert!(office.change_mode(AgentMode::Automatic));
}

#[test]
fn the_last_role_of_each_kind_stays() {
    let mut office = ready_office_with(team_with(2, 1));

    assert!(!office.remove_role(ORCHESTRATOR));
    assert!(!office.remove_role(REVIEWER));
    assert!(!office.remove_role(Role::Implementer(3)));
    assert!(office.remove_role(IMPLEMENTER));
    assert!(!office.remove_role(IMPLEMENTER));
}

/// The numbers follow the order of the team, so the ones after it change.
#[test]
fn a_removed_role_takes_its_messages_and_no_others() {
    let mut office = ready_office_with(team_with(3, 1));
    begin(&mut office);
    for number in 1..=3 {
        let role = Role::Implementer(number);
        send_text(&mut office, role, &number.to_string());
    }
    send_text(&mut office, REVIEWER, "review");
    end(&mut office, RunOutcome::Stopped);
    let third = Role::Implementer(3);
    office.open_person(third);

    assert!(office.remove_role(Role::Implementer(2)));

    assert_eq!(messages_of(&office, IMPLEMENTER), ["agent: 1"]);
    assert_eq!(messages_of(&office, Role::Implementer(2)), ["agent: 3"]);
    assert_eq!(messages_of(&office, third), NO_MESSAGES);
    assert_eq!(messages_of(&office, REVIEWER), ["agent: review"]);
    assert_eq!(
        office.panel(),
        Panel::Person {
            role: Role::Implementer(2),
            tab: PersonTab::Messages
        }
    );

    assert!(office.remove_role(Role::Implementer(2)));
    assert_eq!(office.panel(), Panel::Closed);
}

#[test]
fn an_empty_model_is_the_default_of_the_agent() {
    let mut office = ready_office();

    office.change_role(IMPLEMENTER, with_model(&office, IMPLEMENTER, "  "));

    assert_eq!(office.assignment_of(IMPLEMENTER).unwrap().model, None);
}

/// The limit was of the account of the other agent.
#[test]
fn a_new_agent_is_not_out_of_usage() {
    let mut office = running_office();
    send(
        &mut office,
        IMPLEMENTER,
        AgentEvent::Failed(AgentError::LimitReached(String::new())),
    );
    end(&mut office, RunOutcome::Stopped);

    office.change_role(IMPLEMENTER, with_model(&office, IMPLEMENTER, "opus"));
    assert!(office.offers_another_agent(IMPLEMENTER));

    let gemini = RoleAssignment {
        agent: AgentKind::Gemini,
        ..office.assignment_of(IMPLEMENTER).unwrap().clone()
    };
    office.change_role(IMPLEMENTER, gemini);
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Waiting);
    assert_eq!(messages_of(&office, IMPLEMENTER).len(), 1);
}

/// The name of a model means nothing to the other agent.
#[test]
fn another_agent_starts_with_its_default_model_and_the_same_instructions() {
    let mut office = ready_office();
    assert!(office.change_role(IMPLEMENTER, with_model(&office, IMPLEMENTER, "opus")));
    let before = office.assignment_of(IMPLEMENTER).unwrap().clone();

    assert!(
        !office.change_agent(IMPLEMENTER, before.agent),
        "it is the same one"
    );
    assert_eq!(office.assignment_of(IMPLEMENTER), Some(&before));
    assert!(office.change_agent(IMPLEMENTER, AgentKind::Gemini));
    let after = office.assignment_of(IMPLEMENTER).unwrap();
    assert_eq!(after.agent, AgentKind::Gemini);
    assert_eq!(after.model, None);
    assert_eq!(after.instructions, before.instructions);

    begin(&mut office);
    assert!(!office.change_agent(IMPLEMENTER, AgentKind::Claude));
}

#[test]
fn the_instructions_go_back_to_the_ones_of_the_program() {
    let mut office = ready_office();
    for role in office.roles() {
        let original = office.assignment_of(role).unwrap().clone();
        assert!(office.has_original_instructions(role));
        let edited = RoleAssignment {
            instructions: "mine".to_owned(),
            ..original.clone()
        };
        assert!(office.change_role(role, edited));
        assert!(!office.has_original_instructions(role));
        assert!(office.restore_instructions(role));
        assert_eq!(office.assignment_of(role), Some(&original));
    }
}

#[test]
fn the_look_can_change_at_any_time() {
    let mut office = running_office();

    office.change_theme(ThemeChoice::Dark);
    office.change_reduce_motion(true);
    office.change_stop_animations_in_another_program(true);
    office.change_full_screen(true);
    office.change_office_style(OfficeStyle::Corporate);

    assert_eq!(office.settings().theme, ThemeChoice::Dark);
    assert!(office.settings().reduce_motion);
    assert!(office.settings().stop_animations_in_another_program);
    assert!(office.settings().full_screen);
    assert_eq!(office.settings().office_style, OfficeStyle::Corporate);
}
