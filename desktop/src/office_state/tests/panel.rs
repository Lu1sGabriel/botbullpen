//! Which panel is open, and what opens it.

use botbullpen::orchestration::RunFailure;

use super::*;

fn messages_panel(role: Role) -> Panel {
    Panel::Person {
        role,
        tab: PersonTab::Messages,
    }
}

fn adjustments_panel(role: Role) -> Panel {
    Panel::Person {
        role,
        tab: PersonTab::Adjustments,
    }
}

#[test]
fn a_person_opens_in_adjustments_before_the_first_run_and_in_messages_after_it() {
    let mut office = ready_office();
    office.open_person(REVIEWER);
    assert_eq!(office.panel(), adjustments_panel(REVIEWER));

    begin(&mut office);
    office.open_person(REVIEWER);
    assert_eq!(office.panel(), messages_panel(REVIEWER));

    end(&mut office, approved());
    office.open_person(IMPLEMENTER);
    assert_eq!(office.panel(), messages_panel(IMPLEMENTER));
}

#[test]
fn the_panel_opens_by_itself_only_for_a_request_and_for_the_outcome() {
    let at = test_clock();
    let mut office = ready_office();
    office.show_panel(Panel::Settings);
    begin(&mut office);
    send_started(&mut office, IMPLEMENTER);
    send_text(&mut office, IMPLEMENTER, "Trabalhando.");
    send(&mut office, ORCHESTRATOR, AgentEvent::Finished);
    send(
        &mut office,
        ORCHESTRATOR,
        AgentEvent::Failed(AgentError::ExitedEarly),
    );
    assert_eq!(office.panel(), Panel::Settings);

    let first = ask(&mut office, IMPLEMENTER);
    assert_eq!(office.panel(), messages_panel(IMPLEMENTER));

    // One that waits behind another does not take the user away from it.
    let second = ask(&mut office, REVIEWER);
    assert_eq!(office.panel(), messages_panel(IMPLEMENTER));
    office.deny(first.id, at(0));
    assert_eq!(office.panel(), messages_panel(REVIEWER));

    office.close_panel();
    send_text(&mut office, REVIEWER, "Trabalhando.");
    office.deny(second.id, at(1000));
    assert_eq!(office.panel(), Panel::Closed);

    end(&mut office, approved());
    assert!(matches!(office.panel(), Panel::Result(_)));
}

#[test]
fn the_result_opens_in_the_tab_that_explains_it() {
    let nothing = Unreviewed::default;
    for (outcome, tab) in [
        (approved(), ResultTab::Diff),
        (RunOutcome::Rejected(nothing()), ResultTab::Reviews),
        (RunOutcome::NothingChanged(nothing()), ResultTab::Summary),
        (
            RunOutcome::Failed(RunFailure::EmptyPlan, nothing()),
            ResultTab::Diff,
        ),
    ] {
        let mut office = running_office();
        end(&mut office, outcome);
        assert_eq!(office.panel(), Panel::Result(tab));
    }
}

#[test]
fn a_panel_without_content_does_not_open() {
    let mut office = ready_office();
    office.show_panel(Panel::Result(ResultTab::Diff));
    assert_eq!(office.panel(), Panel::Closed);
    office.open_person(Role::Reviewer(2));
    assert_eq!(office.panel(), Panel::Closed);

    // A new run has no result yet.
    begin(&mut office);
    end(&mut office, RunOutcome::Stopped);
    begin(&mut office);
    assert_eq!(office.panel(), Panel::Closed);
}

#[test]
fn a_used_up_limit_offers_another_agent_for_the_role() {
    let mut office = running_office();
    assert!(!office.offers_another_agent(IMPLEMENTER));
    send(
        &mut office,
        IMPLEMENTER,
        AgentEvent::Failed(AgentError::LimitReached("words".to_owned())),
    );
    assert!(office.offers_another_agent(IMPLEMENTER));
    assert!(!office.offers_another_agent(REVIEWER));
    end(&mut office, RunOutcome::Stopped);
    let team = office.settings().team.clone();

    office.choose_another_agent(IMPLEMENTER);

    assert_eq!(office.panel(), adjustments_panel(IMPLEMENTER));
    assert_eq!(office.settings().team, team);
    assert!(office.offers_another_agent(IMPLEMENTER));
}

/// The result of before is not of this run, and what the agent asks comes first.
#[test]
fn a_request_opens_its_person_and_the_result_of_before_does_not_come_back() {
    let mut office = running_office();
    end(&mut office, approved());
    write_request(&mut office, REQUEST);
    begin(&mut office);
    office.show_panel(Panel::Result(ResultTab::Diff));
    assert_eq!(office.panel(), Panel::Closed);

    let _asking = ask(&mut office, IMPLEMENTER);
    assert_eq!(
        office.panel(),
        Panel::Person {
            role: IMPLEMENTER,
            tab: PersonTab::Messages
        }
    );
}
