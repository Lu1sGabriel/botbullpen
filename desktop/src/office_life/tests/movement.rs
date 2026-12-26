//! Who walks, when, and what happens to them when the facts change on the way.

use super::super::floor_plan::{Route, place_of};
use super::super::rhythm::{CELEBRATION_TIME, LONGEST_WALK, STEP_TIME};
use super::*;

/// Where the messenger stops with the sheet, and how long everything took.
fn delivery(office: &mut TestOffice, role: Role) -> (GridPoint, usize) {
    let scenes = office.frames_until_rest();
    for scene in &scenes {
        assert_everybody_is_on_free_floor(scene);
    }
    let last_with_the_sheet = scenes
        .iter()
        .rfind(|scene| character(scene, role).pose == Pose::WalkingWithSheet)
        .unwrap_or_else(|| panic!("{role} took nothing"));
    let last = scenes.last().unwrap();
    assert_eq!(character(last, role).pose, Pose::Resting);
    assert_eq!(character(last, role).at, place_of(role).chair.into());
    assert!(
        scenes
            .iter()
            .any(|scene| character(scene, role).pose == Pose::Walking),
        "{role} did not come back"
    );
    (character(last_with_the_sheet, role).at, scenes.len())
}

#[test]
fn each_one_who_finishes_takes_the_work_to_the_next() {
    for (from, to) in [
        (ORCHESTRATOR, Role::Implementer(1)),
        (Role::Implementer(1), Role::Implementer(2)),
        (Role::Implementer(2), Role::Reviewer(1)),
    ] {
        let mut office = TestOffice::running(2, 2);
        office.set(from, Situation::Working);
        let scene = office.set(from, Situation::Finished);
        assert_eq!(character(&scene, from).pose, Pose::WalkingWithSheet);
        assert_eq!(character(&scene, from).at, place_of(from).chair.into());

        let (delivered_at, _) = delivery(&mut office, from);

        assert_eq!(delivered_at, place_of(to).visitor.into(), "{from} to {to}");
    }
}

#[test]
fn a_reviewer_who_finishes_stays() {
    let mut office = TestOffice::running(1, 2);
    office.set(Role::Reviewer(1), Situation::Working);

    let scene = office.set(Role::Reviewer(1), Situation::Finished);

    assert_eq!(character(&scene, Role::Reviewer(1)).pose, Pose::Resting);
}

#[test]
fn a_rejection_goes_back_to_the_last_implementer() {
    let mut office = finished_run(2, 3);

    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Rejected);
        facts.rejected_by = Some(2);
    });
    assert_eq!(office.life.activities.len(), 1, "only one walks");
    let (delivered_at, _) = delivery(&mut office, Role::Reviewer(2));

    assert_eq!(delivered_at, place_of(Role::Implementer(2)).visitor.into());
}

/// Nobody waits for it, so it does not hurry as the sheet of a run that ended does.
#[test]
fn a_rejection_walks_at_the_usual_pace() {
    let mut office = finished_run(1, 1);
    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Rejected);
        facts.rejected_by = Some(1);
    });

    let three_steps = u64::try_from(STEP_TIME.as_millis()).unwrap() * 3;
    let scene = office.after(three_steps);

    let (reviewer, implementer) = (place_of(Role::Reviewer(1)), place_of(Role::Implementer(1)));
    let route = Route::between(
        (&reviewer, reviewer.chair),
        (&implementer, implementer.visitor),
    );
    assert_eq!(character(&scene, Role::Reviewer(1)).at, route.after(3.0).0);
}

/// A run where everybody finished, and nobody walks anymore.
fn finished_run(implementers: usize, reviewers: usize) -> TestOffice {
    let mut office = TestOffice::running(implementers, reviewers);
    office.change(|facts| {
        for role in facts.clone().roles() {
            set(facts, role, Situation::Finished);
        }
    });
    office.after(LONG_ENOUGH);
    office
}

#[test]
fn only_an_approval_is_celebrated_and_only_for_a_while() {
    let celebrating = |scene: &Scene| {
        scene
            .characters
            .iter()
            .filter(|character| character.pose == Pose::Celebrating)
            .count()
    };
    for outcome in [
        OutcomeKind::Rejected,
        OutcomeKind::NotReviewed,
        OutcomeKind::NothingChanged,
        OutcomeKind::Failed,
        OutcomeKind::Stopped,
        OutcomeKind::Approved,
    ] {
        let mut office = finished_run(1, 1);
        let scene = office.change(|facts| {
            facts.is_running = false;
            facts.outcome = Some(outcome);
        });
        let expected = if outcome == OutcomeKind::Approved {
            3
        } else {
            0
        };
        assert_eq!(celebrating(&scene), expected, "{outcome:?}");

        let celebration = u64::try_from(CELEBRATION_TIME.as_millis()).unwrap();
        assert_eq!(celebrating(&office.after(celebration - 1)), expected);
        assert_eq!(celebrating(&office.after(1)), 0);
    }
}

#[test]
fn a_new_run_ends_the_celebration() {
    let mut office = finished_run(1, 1);
    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Approved);
    });

    let scene = office.change(|facts| {
        *facts = OfficeFacts {
            is_running: true,
            orchestrator: Situation::Working,
            ..waiting_team(1, 1)
        };
    });
    assert_eq!(character(&scene, ORCHESTRATOR).pose, Pose::Typing);

    let scene = office.set(ORCHESTRATOR, Situation::Finished);
    assert_eq!(character(&scene, ORCHESTRATOR).pose, Pose::WalkingWithSheet);
}

#[test]
fn nobody_moves_when_the_program_opens() {
    let mut facts = waiting_team(3, 3);
    facts.orchestrator = Situation::Finished;
    facts.outcome = Some(OutcomeKind::Approved);

    let office = TestOffice::new(facts);

    assert!(office.life.activities.is_empty());
    assert_eq!(office.life.celebrating_since, None);
}

#[test]
fn a_new_role_waits_for_its_room_and_enters_by_the_door() {
    for role in [Role::Implementer(2), Role::Reviewer(2)] {
        let mut office = TestOffice::new(waiting_team(1, 1));
        let first = office.change(|facts| match role {
            Role::Reviewer(_) => facts.reviewers.push(Situation::Waiting),
            _ => facts.implementers.push(Situation::Waiting),
        });
        let before = first.objects.len();
        assert_eq!(find(&first, role), None);

        let scenes = office.frames_until_rest();

        let mut objects = before;
        for scene in &scenes {
            assert_everybody_is_on_free_floor(scene);
            assert!(scene.objects.len() >= objects, "a piece went away");
            objects = scene.objects.len();
        }
        assert!(objects > before);
        let arrival = scenes
            .iter()
            .find_map(|scene| find(scene, role))
            .expect("somebody enters");
        assert_eq!(arrival.pose, Pose::Walking);
        let door = place_of(role).doorway;
        let outside = GridPoint::from(door.inside.next_to(door.side));
        assert!((arrival.at.x - outside.x).abs() + (arrival.at.y - outside.y).abs() < 0.5);
        let end = scenes.last().unwrap();
        assert_eq!(character(end, role).at, place_of(role).by_the_window.into());
        let never_moved = TestOffice::new(office.facts.clone()).draw();
        assert_eq!(end.rooms, never_moved.rooms);
        assert_eq!(end.windows, never_moved.windows);
        assert_eq!(end.objects, never_moved.objects);
    }
}

#[test]
fn who_leaves_goes_out_before_the_room_is_taken_apart() {
    let mut office = TestOffice::new(waiting_team(2, 1));
    let role = Role::Implementer(2);
    let first = office.change(|facts| facts.implementers.truncate(1));
    assert!(station(&first, role).is_leaving);
    assert_eq!(character(&first, role).pose, Pose::Walking);
    let whole = first.objects.len();

    let scenes = office.frames_until_rest();

    for scene in &scenes {
        assert_everybody_is_on_free_floor(scene);
        if find(scene, role).is_some() {
            assert_eq!(scene.objects.len(), whole);
        }
    }
    assert!(scenes.iter().any(|scene| find(scene, role).is_none()
        && scene.objects.len() < whole
        && scene.stations.len() == 4));
    let end = scenes.last().unwrap();
    assert_eq!(end.stations.len(), 3);
    assert_eq!(end.rooms.len(), 3);
}

#[test]
fn a_role_that_goes_and_comes_back_is_never_doubled() {
    let mut office = TestOffice::new(waiting_team(1, 2));
    for wait in [0, 100, 700, 1_500, 3_000, 5_000] {
        office.change(|facts| facts.reviewers.truncate(1));
        office.after(wait);
        let scene = office.change(|facts| facts.reviewers.push(Situation::Waiting));
        assert_eq!(scene.stations.len(), 4, "{wait}");
        office.after(wait);
    }
    let scene = office.after(LONG_ENOUGH);
    assert_eq!(scene.characters.len(), 4);
}

#[test]
fn a_role_that_comes_back_already_working_does_not_leave() {
    let mut office = TestOffice::new(waiting_team(1, 2));
    office.change(|facts| facts.reviewers.truncate(1));
    office.after(500);

    let scene = office.change(|facts| facts.reviewers.push(Situation::Working));

    assert_eq!(character(&scene, Role::Reviewer(2)).pose, Pose::Typing);
}

#[test]
fn a_role_that_works_does_not_wait_for_its_room() {
    let mut office = TestOffice::new(waiting_team(1, 1));
    office.change(|facts| facts.implementers.push(Situation::Waiting));

    let scene = office.set(Role::Implementer(2), Situation::Working);

    assert_eq!(character(&scene, Role::Implementer(2)).pose, Pose::Typing);
    assert_eq!(scene, office.draw());
}

#[test]
fn a_messenger_hurries_when_the_next_one_already_works() {
    let frames = |next: Situation| {
        let mut office = TestOffice::running(1, 1);
        office.set(ORCHESTRATOR, Situation::Working);
        office.set(ORCHESTRATOR, Situation::Finished);
        let before = office.after(500);
        let scene = office.set(Role::Implementer(1), next);
        assert_eq!(
            character(&before, ORCHESTRATOR),
            character(&scene, ORCHESTRATOR),
            "nobody jumps"
        );
        if next == Situation::Working {
            let working = character(&scene, Role::Implementer(1));
            assert_eq!(working.pose, Pose::Typing, "at once");
        }
        delivery(&mut office, ORCHESTRATOR).1
    };

    assert!(frames(Situation::Working) + 10 < frames(Situation::Waiting));
}

#[test]
fn many_events_in_one_frame_leave_only_the_walk_that_means_something() {
    let mut office = TestOffice::running(2, 1);

    let scene = office.change(|facts| {
        facts.orchestrator = Situation::Finished;
        facts.implementers = vec![Situation::Finished, Situation::Working];
    });

    assert_eq!(character(&scene, ORCHESTRATOR).pose, Pose::Resting);
    assert!(is_walking(&scene, Role::Implementer(1)));
    let typing = character(&scene, Role::Implementer(2));
    assert_eq!(typing.pose, Pose::Typing);
}

#[test]
fn a_whole_run_in_one_frame_only_celebrates() {
    let mut office = TestOffice::running(2, 2);

    let scene = office.change(|facts| {
        for role in facts.clone().roles() {
            set(facts, role, Situation::Finished);
        }
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Approved);
    });

    assert!(office.life.activities.is_empty());
    assert!(
        scene
            .characters
            .iter()
            .all(|character| character.pose == Pose::Celebrating)
    );
}

#[test]
fn who_has_to_do_something_else_is_at_the_desk_at_once() {
    for situation in [
        Situation::Waiting,
        Situation::Working,
        Situation::NeedsYou,
        Situation::Failed,
        Situation::Stopped,
        Situation::OutOfUsage,
    ] {
        let mut office = TestOffice::running(1, 1);
        office.set(ORCHESTRATOR, Situation::Finished);
        assert!(is_walking(&office.after(2_000), ORCHESTRATOR));

        let scene = office.set(ORCHESTRATOR, situation);

        assert!(!is_walking(&scene, ORCHESTRATOR), "{situation:?}");
        let area = station(&scene, ORCHESTRATOR).area;
        let [tile, _] = tiles_under(character(&scene, ORCHESTRATOR).at);
        assert!(area.contains(tile), "{situation:?}");
    }
}

#[test]
fn nobody_goes_into_a_locked_room() {
    let mut office = TestOffice::running(1, 1);
    office.set(ORCHESTRATOR, Situation::Finished);
    office.after(1_000);

    let scene = office.set(Role::Implementer(1), Situation::OutOfWeeklyUsage);

    assert_eq!(character(&scene, ORCHESTRATOR).pose, Pose::Resting);
}

#[test]
fn a_stopped_run_lets_the_messenger_end_the_walk() {
    let mut office = TestOffice::running(1, 1);
    office.set(ORCHESTRATOR, Situation::Finished);
    office.after(1_000);

    let scene = office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Stopped);
    });
    assert!(is_walking(&scene, ORCHESTRATOR));

    delivery(&mut office, ORCHESTRATOR);
}

#[test]
fn an_hour_without_frames_ends_every_movement() {
    let mut office = TestOffice::running(1, 1);
    office.set(ORCHESTRATOR, Situation::Finished);
    office.change(|facts| facts.reviewers.push(Situation::Waiting));
    office.is_minimized = true;

    let scene = office.after(3_600_000);

    assert!(office.life.activities.is_empty());
    assert_eq!(character(&scene, ORCHESTRATOR).pose, Pose::Resting);
    assert_eq!(scene.characters.len(), 4);
}

#[test]
fn a_clock_that_goes_back_stops_nobody() {
    let mut office = TestOffice::running(1, 1);
    office.milliseconds = 3_600_000;
    office.set(ORCHESTRATOR, Situation::Finished);
    let before = office.after(500);

    office.milliseconds = 1_000;
    let scene = office.draw();
    assert_eq!(
        character(&scene, ORCHESTRATOR),
        character(&before, ORCHESTRATOR)
    );

    assert_eq!(
        character(&office.after(LONG_ENOUGH), ORCHESTRATOR).pose,
        Pose::Resting
    );
}

#[test]
fn no_walk_is_too_long_in_a_large_team() {
    let mut office = TestOffice::running(60, 1);
    office.set(Role::Implementer(60), Situation::Finished);

    let longest = u64::try_from(LONGEST_WALK.as_millis()).unwrap();
    let arrived = office.after(longest);

    let person = character(&arrived, Role::Implementer(60));
    assert_eq!(person.at, place_of(Role::Reviewer(1)).visitor.into());
}
