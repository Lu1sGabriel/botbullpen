//! The look that the user chooses for somebody of the team.

use super::*;
use crate::pixel_art::{Material, PersonLook};

fn look_panel(role: Role) -> Panel {
    Panel::Look {
        role,
        tab: LookTab::Body,
    }
}

fn adjustments_panel(role: Role) -> Panel {
    Panel::Person {
        role,
        tab: PersonTab::Adjustments,
    }
}

fn another_look(role: Role) -> PersonLook {
    PersonLook::by_chance(role, 11)
}

#[test]
fn the_office_changes_only_when_the_look_is_saved() {
    let mut office = ready_office();
    office.show_panel(Panel::Settings);
    office.open_look(REVIEWER);
    assert_eq!(office.panel(), look_panel(REVIEWER));
    assert_eq!(
        office.drafted_look(REVIEWER),
        Some(PersonLook::of(REVIEWER))
    );

    office.draft_look(REVIEWER, another_look(REVIEWER));
    assert_eq!(office.drafted_look(REVIEWER), Some(another_look(REVIEWER)));
    assert_eq!(
        office.settings().looks.of(REVIEWER),
        PersonLook::of(REVIEWER)
    );

    office.save_look(REVIEWER);
    assert_eq!(office.settings().looks.of(REVIEWER), another_look(REVIEWER));
    assert_eq!(
        office.settings().looks.of(IMPLEMENTER),
        PersonLook::of(IMPLEMENTER)
    );
    assert_eq!(office.panel(), Panel::Settings);
    assert_eq!(office.drafted_look(REVIEWER), None);
}

#[test]
fn giving_up_leaves_everything_as_it_was() {
    let mut office = ready_office();
    office.show_panel(adjustments_panel(IMPLEMENTER));
    office.open_look(IMPLEMENTER);
    office.draft_look(IMPLEMENTER, another_look(IMPLEMENTER));
    office.leave_the_look(IMPLEMENTER);
    assert_eq!(office.panel(), adjustments_panel(IMPLEMENTER));
    assert_eq!(*office.settings(), *ready_office().settings());
    office.open_look(IMPLEMENTER);
    assert_eq!(
        office.drafted_look(IMPLEMENTER),
        Some(PersonLook::of(IMPLEMENTER))
    );
}

#[test]
fn a_look_with_parts_that_do_not_go_together_is_not_accepted() {
    let mut office = ready_office();
    office.open_look(IMPLEMENTER);
    let light = PersonLook {
        pants: Material::Stone,
        ..PersonLook::of(IMPLEMENTER)
    };
    office.draft_look(IMPLEMENTER, light);
    assert_eq!(
        office.drafted_look(IMPLEMENTER),
        Some(PersonLook::of(IMPLEMENTER))
    );
}

#[test]
fn the_look_can_change_during_a_run_and_changes_nothing_of_it() {
    let mut office = ready_office();
    let team = begin(&mut office).team;
    send_started(&mut office, ORCHESTRATOR);
    office.open_look(ORCHESTRATOR);
    office.draft_look(ORCHESTRATOR, another_look(ORCHESTRATOR));
    office.save_look(ORCHESTRATOR);
    assert_eq!(
        office.settings().looks.of(ORCHESTRATOR),
        another_look(ORCHESTRATOR)
    );
    assert_eq!(office.settings().team, team);
    assert!(office.is_running());
    assert_eq!(office.status_of(ORCHESTRATOR), DeskStatus::Working);
}

/// The request takes the panel, and nothing that the user already chose is lost.
#[test]
fn a_permission_request_comes_before_the_look_and_the_draft_stays() {
    let at = test_clock();
    let mut office = running_office();
    office.open_look(REVIEWER);
    office.draft_look(REVIEWER, another_look(REVIEWER));

    let asked = ask(&mut office, IMPLEMENTER);
    let of_the_request = Panel::Person {
        role: IMPLEMENTER,
        tab: PersonTab::Messages,
    };
    assert_eq!(office.panel(), of_the_request);
    assert!(office.panel_shows_current_request());
    // What was already in the way does not take the panel from the request.
    office.save_look(REVIEWER);
    assert_eq!(office.panel(), of_the_request);
    assert_eq!(office.settings().looks.of(REVIEWER), another_look(REVIEWER));

    office.deny(asked.id, at(0));
    office.open_look(REVIEWER);
    office.draft_look(REVIEWER, PersonLook::by_chance(REVIEWER, 12));
    let _asked = ask(&mut office, IMPLEMENTER);
    office.open_look(REVIEWER);
    assert_eq!(
        office.drafted_look(REVIEWER),
        Some(PersonLook::by_chance(REVIEWER, 12))
    );
}

/// The user may look at somebody else, or close the panel, in the middle of a choice.
#[test]
fn everybody_has_a_draft_until_it_is_saved_or_given_up() {
    let mut office = ready_office();
    for role in [REVIEWER, IMPLEMENTER] {
        office.open_look(role);
        office.draft_look(role, another_look(role));
    }
    office.close_panel();
    office.open_look(REVIEWER);
    assert_eq!(office.drafted_look(REVIEWER), Some(another_look(REVIEWER)));
    office.leave_the_look(REVIEWER);
    assert_eq!(office.drafted_look(REVIEWER), None);
    assert_eq!(office.panel(), adjustments_panel(REVIEWER));

    office.open_look(IMPLEMENTER);
    office.save_look(IMPLEMENTER);
    let looks = &office.settings().looks;
    assert_eq!(looks.of(IMPLEMENTER), another_look(IMPLEMENTER));
    assert_eq!(looks.of(REVIEWER), PersonLook::of(REVIEWER));
}

#[test]
fn a_look_and_its_draft_go_with_the_person_who_gets_another_number() {
    let mut office = ready_office_with(team_with(3, 1));
    let (second, third) = (Role::Implementer(2), Role::Implementer(3));
    office.open_look(third);
    office.draft_look(third, another_look(third));
    office.save_look(third);
    office.open_look(third);
    office.draft_look(third, PersonLook::by_chance(third, 12));
    assert!(office.remove_role(IMPLEMENTER));
    assert_eq!(office.settings().looks.of(second), another_look(third));
    assert_eq!(
        office.drafted_look(second),
        Some(PersonLook::by_chance(third, 12))
    );
    assert_eq!(office.panel(), look_panel(second));

    assert!(office.remove_role(second));
    assert_eq!(office.drafted_look(second), None);
    assert_eq!(office.panel(), Panel::Closed);
    assert!(office.add_implementer());
    assert_eq!(office.settings().looks.of(second), PersonLook::of(second));
}

#[test]
fn nobody_out_of_the_team_has_a_look_to_choose() {
    let mut office = ready_office();
    office.open_look(Role::Reviewer(7));
    office.show_panel(look_panel(REVIEWER));
    assert_eq!(office.panel(), Panel::Closed);
}
