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
        // Until they are at the desk.
        office.after(20_000);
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
    office.after(20_000);

    let scene = office.set(Role::Reviewer(1), Situation::Finished);

    assert_eq!(character(&scene, Role::Reviewer(1)).pose, Pose::Resting);
}

#[test]
fn a_rejection_goes_back_to_the_last_implementer() {
    let mut office = finished_run(2, 3);

    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Rejected);
        facts.rejected_by = vec![2];
    });
    let walking = office.life.people.values().filter(|one| one.is_moving());
    assert_eq!(walking.count(), 1, "only one walks");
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
        facts.rejected_by = vec![1];
    });

    let three_steps = u64::try_from(STEP_TIME.as_millis()).unwrap() * 3;
    let scene = office.after(three_steps);

    let (reviewer, implementer) = (place_of(Role::Reviewer(1)), place_of(Role::Implementer(1)));
    let route = Route::between(
        (&reviewer, reviewer.chair),
        (&implementer, implementer.visitor),
    );
    let fourth = tiles_of_the_way(&route)[3];
    assert_eq!(character(&scene, Role::Reviewer(1)).at, fourth.into());
}

/// A run where everybody finished, and all of them are at the own desk.
fn finished_run(implementers: usize, reviewers: usize) -> TestOffice {
    let mut office = TestOffice::running(implementers, reviewers);
    office.change(|facts| {
        for role in facts.clone().roles() {
            set(facts, role, Situation::Finished);
        }
    });
    for _ in 0..200 {
        office.after(1_000);
        if office
            .life
            .people
            .values()
            .all(|one| *one == Activity::AtTheDesk)
        {
            return office;
        }
    }
    panic!("somebody is always away");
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

    let mut office = TestOffice::new(facts);

    assert!(office.is_still());
    assert_eq!(office.life.celebrating_since, None);
    let scene = office.draw();
    let there: Vec<Role> = scene.characters.iter().map(|who| who.role).collect();
    assert_eq!(there, [ORCHESTRATOR], "the others have no work yet");
}

#[test]
fn a_free_room_is_always_ready_on_each_side_and_the_next_one_is_built() {
    for role in [Role::Implementer(2), Role::Reviewer(2)] {
        let next = match role {
            Role::Reviewer(number) => Role::Reviewer(number + 1),
            _ => Role::Implementer(3),
        };
        let mut office = TestOffice::new(waiting_team(1, 1));
        let start = office.draw();
        assert_eq!(station(&start, role).occupancy, Occupancy::Free);
        assert_eq!(screen(&start, role), Screen::Off);

        let first = office.change(|facts| match role {
            Role::Reviewer(_) => facts.reviewers.push(Situation::Waiting),
            _ => facts.implementers.push(Situation::Waiting),
        });
        assert_eq!(station(&first, role).occupancy, Occupancy::Empty);
        assert_eq!(station(&first, next).occupancy, Occupancy::BuildingSite);
        for object in &start.objects {
            assert!(first.objects.contains(object), "{object:?} went away");
        }

        let scenes = office.frames_until_rest();
        let mut objects = start.objects.len();
        for scene in &scenes {
            assert_everybody_is_on_free_floor(scene);
            assert!(scene.objects.len() >= objects, "a piece went away");
            objects = scene.objects.len();
        }
        assert!(objects > start.objects.len());
        let end = scenes.last().unwrap();
        assert_eq!(station(end, next).occupancy, Occupancy::Free);
        let never_moved = TestOffice::new(office.facts.clone()).draw();
        assert_eq!(end.rooms, never_moved.rooms);
        assert_eq!(end.windows, never_moved.windows);
        assert_eq!(end.objects, never_moved.objects);
    }
}

#[test]
fn a_role_that_leaves_the_team_goes_out_and_the_last_room_is_taken_apart() {
    let mut facts = waiting_team(2, 1);
    facts.implementers[1] = Situation::Finished;
    let mut office = TestOffice::new(facts);
    let role = Role::Implementer(2);
    let whole = office.draw().objects.len();
    let first = office.change(|facts| facts.implementers.truncate(1));
    assert_eq!(
        character(&first, role).at,
        place_of(role).by_the_window.into()
    );

    let scenes = office.frames_until_rest();

    for scene in &scenes {
        assert_everybody_is_on_free_floor(scene);
    }
    assert!(scenes.iter().any(|scene| is_walking(scene, role)));
    assert!(
        scenes
            .iter()
            .any(|scene| scene.objects.len() < whole && scene.stations.len() == 6)
    );
    let end = scenes.last().unwrap();
    assert_eq!(find(end, role), None);
    assert_eq!(end.stations.len(), 5);
    assert_eq!(station(end, role).occupancy, Occupancy::Free);
}

#[test]
fn a_role_that_goes_and_comes_back_is_never_doubled() {
    let mut office = TestOffice::new(waiting_team(1, 2));
    for wait in [0, 100, 700, 1_500, 3_000, 5_000] {
        office.change(|facts| facts.reviewers.truncate(1));
        office.after(wait);
        let scene = office.change(|facts| facts.reviewers.push(Situation::Waiting));
        assert_eq!(scene.stations.len(), 6, "{wait}");
        office.after(wait);
    }
    let scene = office.after(LONG_ENOUGH);
    assert_eq!(scene.characters.len(), 1);
}

/// From the street to the chair, through the door of the own room.
#[test]
fn who_begins_to_work_comes_in_from_the_street() {
    for role in [
        Role::Implementer(1),
        Role::Implementer(3),
        Role::Reviewer(2),
    ] {
        let mut office = TestOffice::running(3, 3);
        office.set(ORCHESTRATOR, Situation::Working);
        assert_eq!(find(&office.after(5_000), role), None);

        let scene = office.set(role, Situation::Working);

        let who = character(&scene, role);
        assert_eq!(who.pose, Pose::Walking);
        assert!(is_out_of_sight(&scene, who.at), "{who:?}");
        assert_eq!(station(&scene, role).occupancy, Occupancy::Empty);
        let mut was_in_the_dark = false;
        let mut was_at_the_door = false;
        loop {
            let scene = office.after(84);
            assert_everybody_is_on_free_floor(&scene);
            let who = character(&scene, role);
            was_at_the_door |= scene.entrance().tiles.contains(who.at.tile());
            let is_in_the_room = station(&scene, role).has(who.at);
            let is_lit = station(&scene, role).occupancy == Occupancy::InUse;
            assert_eq!(is_lit, is_in_the_room, "who comes in turns the light on");
            assert_eq!(screen(&scene, role) == Screen::Off, !is_lit);
            was_in_the_dark |= !is_lit;
            if !who.pose.is_walking() {
                assert_eq!(who.pose, Pose::Typing);
                assert_eq!(who.at, place_of(role).chair.into());
                break;
            }
        }
        assert!(was_in_the_dark && was_at_the_door);
    }
}

/// The door goes to its place with the end of the corridor.
#[test]
fn nobody_comes_in_before_the_door_has_its_place() {
    let role = Role::Implementer(1);
    let mut office = TestOffice::new(waiting_team(3, 1));
    office.change(|facts| facts.implementers.truncate(1));
    let mut scene = office.change(|facts| {
        facts.is_running = true;
        facts.implementers[0] = Situation::Working;
    });
    let mut frames = 0;
    while find(&scene, role).is_none() {
        scene = office.after(84);
        frames += 1;
        assert!(frames < 60, "nobody comes");
    }
    let place = character(&scene, role).at;
    assert_eq!(scene.built, scene.bounds);
    assert!(is_out_of_sight(&scene, place), "{place:?}");
}

/// One after the other, and the last one still gets there soon.
#[test]
fn many_who_begin_together_come_in_one_after_the_other() {
    let mut office = TestOffice::running(1, 10);
    office.change(|facts| facts.reviewers = vec![Situation::Working; 10]);
    let mut last_count = 0;
    let mut frames = 0;
    while last_count < 10 {
        let scene = office.after(84);
        assert_everybody_is_on_free_floor(&scene);
        let there: Vec<&Character> = scene
            .characters
            .iter()
            .filter(|who| who.role != ORCHESTRATOR)
            .collect();
        assert!(
            there.len() <= last_count + 1,
            "two through the door together"
        );
        last_count = there.len().max(last_count);
        frames += 1;
        for (index, one) in there.iter().enumerate() {
            for other in &there[..index] {
                let apart = (one.at.x - other.at.x).abs() + (one.at.y - other.at.y).abs();
                assert!(apart > 0.9, "{one:?} is over {other:?}");
            }
        }
    }
    assert!(frames * 84 < 8_000, "{frames}");
    office.after(14_000);
    let scene = office.draw();
    let typing = scene
        .characters
        .iter()
        .filter(|who| who.pose == Pose::Typing);
    assert_eq!(typing.count(), 10);
}

/// A permission, a failure or a limit is never told by somebody who is still in the street.
#[test]
fn what_the_user_has_to_see_does_not_wait_for_somebody_to_arrive() {
    for situation in [
        Situation::NeedsYou,
        Situation::Failed,
        Situation::Stopped,
        Situation::OutOfUsage,
        Situation::OutOfWeeklyUsage,
    ] {
        for is_on_the_way in [false, true] {
            let role = Role::Reviewer(2);
            let mut office = TestOffice::running(1, 2);
            if is_on_the_way {
                office.set(role, Situation::Working);
                assert!(is_walking(&office.after(1_000), role));
            }

            let scene = office.set(role, situation);

            let who = character(&scene, role);
            assert!(!who.pose.is_walking());
            assert!(station(&scene, role).has(who.at), "{situation:?}");
            assert_eq!(station(&scene, role).occupancy, Occupancy::InUse);
        }
    }
}

#[test]
fn who_already_did_the_own_part_stays_until_the_end_of_the_run() {
    let mut office = finished_run(2, 2);
    for _ in 0..200 {
        let scene = office.after(5_000);
        assert_eq!(scene.characters.len(), 5);
    }
}

fn who_is_there(scene: &Scene) -> Vec<Role> {
    scene.characters.iter().map(|who| who.role).collect()
}

/// They wave where they stand, go out one by one, and turn the light off.
#[test]
fn after_the_end_everybody_but_the_orchestrator_says_goodbye_and_leaves() {
    let mut office = finished_run(2, 2);
    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Approved);
    });
    office.after(14_000);
    let before = office.after(4_000);
    assert_eq!(before.characters.len(), 5, "the user still sees who did it");

    let mut goodbyes = std::collections::HashSet::new();
    let mut count = 5;
    for _ in 0..400 {
        let scene = office.after(84);
        assert_everybody_is_on_free_floor(&scene);
        for who in &scene.characters {
            if who.pose == Pose::SayingGoodbye {
                assert_eq!(who.at, place_of(who.role).by_the_window.into());
                goodbyes.insert(who.role);
            }
        }
        assert!(scene.characters.len() + 1 >= count, "two at the same time");
        count = scene.characters.len();
    }
    assert_eq!(goodbyes.len(), 4);
    let end = office.draw();
    assert_eq!(who_is_there(&end), [ORCHESTRATOR]);
    assert_eq!(
        station(&end, Role::Implementer(1)).occupancy,
        Occupancy::Empty
    );
    assert_eq!(end.next_frame.map(|next| next <= REST_BEAT), Some(true));
}

/// The correction may come, so who has to do it and who asked for it wait.
#[test]
fn after_a_rejection_who_waits_for_the_correction_stays() {
    let mut office = finished_run(2, 3);
    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Rejected);
        facts.rejected_by = vec![2];
    });

    office.after(LONG_ENOUGH);
    let scene = office.after(LONG_ENOUGH);

    let stay = [
        ORCHESTRATOR,
        Role::Implementer(1),
        Role::Implementer(2),
        Role::Reviewer(2),
    ];
    assert_eq!(who_is_there(&scene), stay);

    // Who left comes in again, and who stayed is already there.
    office.change(|facts| {
        *facts = OfficeFacts {
            is_running: true,
            ..waiting_team(2, 3)
        };
    });
    assert_eq!(who_is_there(&office.after(5_000)), stay);
    let scene = office.change(|facts| facts.reviewers = vec![Situation::Working; 3]);
    let comes_in = |role| is_out_of_sight(&scene, character(&scene, role).at);
    assert!(comes_in(Role::Reviewer(1)) && !comes_in(Role::Reviewer(2)));
}

/// The user may ask for the same correction again, and it is not known who will be needed.
#[test]
fn after_a_correction_that_did_not_end_everybody_stays() {
    for outcome in [OutcomeKind::Failed, OutcomeKind::Stopped] {
        let mut office = finished_run(2, 2);
        office.change(|facts| {
            facts.is_running = false;
            facts.outcome = Some(outcome);
            facts.may_be_corrected = true;
        });

        office.after(LONG_ENOUGH);
        assert_eq!(who_is_there(&office.after(LONG_ENOUGH)).len(), 5);

        // Another project, for example.
        office.change(|facts| facts.may_be_corrected = false);
        office.after(LONG_ENOUGH);
        assert_eq!(who_is_there(&office.after(LONG_ENOUGH)), [ORCHESTRATOR]);
    }
}

#[test]
fn who_has_no_usage_waits_for_the_renewal() {
    let mut office = TestOffice::running(1, 1);
    office.set(Role::Implementer(1), Situation::OutOfUsage);
    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Failed);
    });

    office.after(LONG_ENOUGH);
    let scene = office.after(LONG_ENOUGH);

    assert_eq!(character(&scene, Role::Implementer(1)).pose, Pose::Sleeping);
}

/// With the window minimized the time of the goodbye does not pass.
#[test]
fn the_user_who_comes_back_to_the_window_still_sees_who_did_the_work() {
    let mut office = finished_run(1, 1);
    office.is_minimized = true;
    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Approved);
    });
    office.after(3_600_000);
    // The window does not ask for frames then, and the first one that is seen may come a minute later.
    office.is_minimized = false;

    assert_eq!(office.after(60_000).characters.len(), 3);
    assert_eq!(office.after(10_000).characters.len(), 3);
    office.after(LONG_ENOUGH);
    assert_eq!(office.after(LONG_ENOUGH).characters.len(), 1);
}

#[test]
fn who_is_called_on_the_way_out_turns_around_and_hurries() {
    let mut office = finished_run(1, 1);
    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Approved);
    });
    let role = Role::Implementer(1);
    let mut before = office.draw();
    while !is_walking(&before, role) {
        before = office.after(84);
    }
    let before = office.after(1_500);

    let scene = office.change(|facts| {
        *facts = OfficeFacts {
            is_running: true,
            ..waiting_team(1, 1)
        };
        facts.implementers[0] = Situation::Working;
    });

    assert_eq!(character(&scene, role).at, character(&before, role).at);
    office.after(1_500);
    assert_eq!(character(&office.draw(), role).pose, Pose::Typing);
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
        let scenes = office.frames_until_rest();
        // The other one may still be on the way to the own desk after that.
        let last_step = scenes
            .iter()
            .rposition(|scene| is_walking(scene, ORCHESTRATOR));
        last_step.unwrap()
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
    let entering = character(&scene, Role::Implementer(2));
    assert!(is_out_of_sight(&scene, entering.at));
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

    assert!(office.is_still());
    assert_eq!(scene.characters.len(), 5);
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
    let mut before = office.after(1_000);
    let locked = Role::Implementer(1);

    office.facts.implementers[0] = Situation::OutOfWeeklyUsage;
    for scene in office.frames_until_rest() {
        assert_nobody_jumps(&before, &scene, &office.facts);
        let messenger = character(&scene, ORCHESTRATOR);
        assert!(!station(&scene, locked).has(messenger.at), "{messenger:?}");
        assert_ne!(messenger.pose, Pose::WalkingWithSheet);
        before = scene;
    }
    assert_eq!(character(&before, ORCHESTRATOR).pose, Pose::Resting);
}

/// The next frame is the one that the scene asks for, as in the window, also when nobody else moves.
#[test]
fn nobody_jumps_in_the_frames_of_the_window() {
    let mut office = TestOffice::new(working_team(3, 3));
    let mut before = office.draw();
    let mut breaks = 0;
    while office.milliseconds < 3_600_000 {
        let wait = before.next_frame.unwrap();
        let scene = office.after(u64::try_from(wait.as_millis()).unwrap() + 1);
        assert_nobody_jumps(&before, &scene, &office.facts);
        let sits = |scene: &Scene| {
            let on_a_break = scene
                .characters
                .iter()
                .filter(|who| !who.pose.is_walking() && scene.common_area.contains(who.at.tile()));
            on_a_break.count()
        };
        breaks += usize::from(sits(&before) > sits(&scene));
        before = scene;
    }
    assert!(breaks > 20, "{breaks}");
}

/// Every frame until nobody walks, from the one before the change.
fn assert_all_walk(office: &mut TestOffice, mut before: Scene) -> Scene {
    for scene in office.frames_until_rest() {
        assert_nobody_jumps(&before, &scene, &office.facts);
        assert_everybody_is_on_free_floor(&scene);
        before = scene;
    }
    before
}

#[test]
fn who_ends_before_arriving_still_walks_to_the_desk_and_then_takes_the_work() {
    for (role, next) in [
        (Role::Implementer(1), Some(Role::Implementer(2))),
        (Role::Implementer(2), Some(Role::Reviewer(1))),
        (Role::Reviewer(2), None),
    ] {
        let mut office = TestOffice::running(2, 2);
        office.set(role, Situation::Working);
        let before = office.after(1_000);
        assert!(is_walking(&before, role));

        office.facts = {
            let mut facts = office.facts.clone();
            set(&mut facts, role, Situation::Finished);
            facts
        };
        let mut met = false;
        let mut last = before;
        for scene in office.frames_until_rest() {
            assert_nobody_jumps(&last, &scene, &office.facts);
            met |= next
                .is_some_and(|next| character(&scene, role).at == place_of(next).visitor.into());
            last = scene;
        }
        assert_eq!(met, next.is_some(), "{role}");
        assert_eq!(character(&last, role).at, place_of(role).chair.into());
    }
}

/// The reviewer who rejected may be on the sofa, and first gets the sheet at the own desk.
#[test]
fn who_rejected_walks_back_from_a_break_before_taking_the_work() {
    let mut office = finished_run(2, 2);
    let role = Role::Reviewer(1);
    for _ in 0..5_000 {
        office.after(1_000);
        if matches!(office.life.people[&role], Activity::OnABreak { .. }) {
            break;
        }
    }
    let before = office.draw();
    assert!(!station(&before, role).has(character(&before, role).at));

    office.facts.is_running = false;
    office.facts.outcome = Some(OutcomeKind::Rejected);
    office.facts.rejected_by = vec![1];
    let end = assert_all_walk(&mut office, before);

    assert_eq!(character(&end, role).pose, Pose::Resting);
    assert!(station(&end, role).has(character(&end, role).at));
}

/// The user asks for the correction while the sheet is still on its way.
#[test]
fn a_new_run_lets_the_messenger_walk_back() {
    let mut office = finished_run(1, 1);
    office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Rejected);
        facts.rejected_by = vec![1];
    });
    let before = office.after(1_500);
    assert!(is_walking(&before, Role::Reviewer(1)));

    office.facts = OfficeFacts {
        is_running: true,
        ..waiting_team(1, 1)
    };
    assert_all_walk(&mut office, before);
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

    assert!(office.life.works.is_empty());
    assert!(
        !is_walking(&scene, ORCHESTRATOR) || office.life.people[&ORCHESTRATOR].spot().is_some()
    );
    assert_eq!(scene.stations.len(), 6);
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

    office.after(LONG_ENOUGH);
    assert_eq!(office.life.people[&ORCHESTRATOR].receiver(), None);
}

#[test]
fn no_walk_is_too_long_in_a_large_team() {
    let mut office = TestOffice::running(60, 1);
    office.set(Role::Implementer(60), Situation::Finished);

    let longest = u64::try_from(LONGEST_WALK.as_millis()).unwrap();
    // The clock of the test only has whole milliseconds.
    let arrived = office.after(longest + 1);

    let person = character(&arrived, Role::Implementer(60));
    assert_eq!(person.at, place_of(Role::Reviewer(1)).visitor.into());
}

/// The office gets smaller while somebody comes in, and the old door to the street is not there anymore.
#[test]
fn nobody_walks_where_a_room_was_taken_away() {
    let mut office = TestOffice::new(waiting_team(3, 1));
    office.draw();
    office.set(Role::Implementer(1), Situation::Working);
    assert!(is_walking(&office.after(84), Role::Implementer(1)));

    let scene = office.change(|facts| facts.implementers.truncate(1));

    let who = character(&scene, Role::Implementer(1));
    assert!(station(&scene, Role::Implementer(1)).has(who.at));
    assert_everybody_is_on_free_floor(&scene);
}
