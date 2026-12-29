//! What each situation looks like, and when the next frame is needed.

use super::*;

const IMPLEMENTER: Role = Role::Implementer(1);

fn scene_with(situation: Situation) -> Scene {
    let mut facts = waiting_team(1, 1);
    set(&mut facts, IMPLEMENTER, situation);
    TestOffice::new(facts).draw()
}

/// The table of the spec, line by line.
#[test]
fn each_situation_has_its_look() {
    use Situation::{
        Failed, Finished, NeedsYou, OutOfUsage, OutOfWeeklyUsage, Reading, Stopped, Working,
    };
    let lines = Screen::Lines { frame: 0 };
    let smoke = Screen::Smoking { frame: 0 };
    for (situation, pose, on_the_screen, balloon) in [
        (Working, Pose::Typing, lines, None),
        (Reading, Pose::Reading, Screen::On, None),
        (
            NeedsYou,
            Pose::RaisingHand,
            Screen::On,
            Some(Balloon::Exclamation),
        ),
        (Finished, Pose::Resting, Screen::On, None),
        (Failed, Pose::HoldingHead, smoke, Some(Balloon::Cross)),
        (Stopped, Pose::Sitting, Screen::Off, None),
        (
            OutOfUsage,
            Pose::Sleeping,
            Screen::Off,
            Some(Balloon::Sleep),
        ),
        (OutOfWeeklyUsage, Pose::Sleeping, Screen::Off, None),
    ] {
        let scene = scene_with(situation);
        let person = character(&scene, IMPLEMENTER);

        assert_eq!(person.pose, pose, "{situation:?}");
        assert_eq!(person.balloon, balloon, "{situation:?}");
        assert_eq!(screen(&scene, IMPLEMENTER), on_the_screen, "{situation:?}");
        let station = station(&scene, IMPLEMENTER);
        assert_eq!(station.is_highlighted, situation == NeedsYou);
        assert_eq!(station.is_locked, situation == OutOfWeeklyUsage);
    }
}

#[test]
fn who_waits_stands_drinks_coffee_and_looks_outside() {
    // Before a correction, for everybody to be there. Who is on a break is not looked at.
    let mut office = TestOffice::new(working_team(1, 1));
    let mut seen = std::collections::HashSet::new();
    office.change(|facts| {
        *facts = OfficeFacts {
            is_running: true,
            ..waiting_team(1, 1)
        }
    });
    for _ in 0..400 {
        let scene = office.after(20_000);
        for role in [IMPLEMENTER, Role::Reviewer(1)] {
            if office.life.people[&role] != Activity::AtTheDesk {
                continue;
            }
            let person = character(&scene, role);
            assert_eq!(screen(&scene, role), Screen::On);
            seen.insert((role, person.pose, person.facing));
        }
    }

    for (role, window) in [
        (IMPLEMENTER, Direction::NorthEast),
        (Role::Reviewer(1), Direction::NorthWest),
    ] {
        assert!(seen.contains(&(role, Pose::Standing, Direction::SouthEast)));
        assert!(seen.contains(&(role, Pose::DrinkingCoffee, Direction::SouthEast)));
        assert!(seen.contains(&(role, Pose::Standing, window)));
    }
    assert_eq!(seen.len(), 6);
}

#[test]
fn the_back_of_the_chair_is_in_front_of_who_faces_the_desk() {
    for (situation, is_in_front) in [
        (Situation::Working, true),
        (Situation::OutOfUsage, true),
        (Situation::Reading, false),
        (Situation::Finished, false),
    ] {
        let scene = scene_with(situation);
        let person = character(&scene, IMPLEMENTER);
        let chair = scene
            .objects
            .iter()
            .find(|object| GridPoint::from(object.tile) == person.at)
            .expect("the person is on a chair");

        assert_eq!(
            chair.kind,
            ObjectKind::Chair {
                facing: person.facing,
                role: IMPLEMENTER,
            }
        );
        let has_the_back_to_the_screen =
            matches!(person.facing, Direction::NorthWest | Direction::NorthEast);
        assert_eq!(has_the_back_to_the_screen, is_in_front);
    }
}

#[test]
fn who_types_moves_the_hands_and_the_lines() {
    let mut office = TestOffice::running(1, 1);
    office.set(IMPLEMENTER, Situation::Working);
    office.after(8_016);
    let scenes: Vec<Scene> = (0..8).map(|_| office.after(167)).collect();

    let hands: Vec<u8> = scenes
        .iter()
        .map(|scene| character(scene, IMPLEMENTER).frame)
        .collect();
    assert_eq!(hands, [1, 0, 1, 0, 1, 0, 1, 0]);
    for (scene, frame) in scenes.iter().zip([1, 2, 3, 0]) {
        assert_eq!(screen(scene, IMPLEMENTER), Screen::Lines { frame });
    }
}

#[test]
fn only_a_whole_room_without_weekly_usage_is_locked() {
    let is_review_locked = |scene: &Scene| {
        let review = |room: &&Room| room.kind == RoomKind::Review;
        scene
            .rooms
            .iter()
            .find(review)
            .map(|room| room.door.is_locked)
    };
    let mut office = TestOffice::new(waiting_team(1, 2));

    let one = office.set(Role::Reviewer(1), Situation::OutOfWeeklyUsage);
    assert_eq!(is_review_locked(&one), Some(false));
    assert!(station(&one, Role::Reviewer(1)).is_locked);
    assert!(!station(&one, Role::Reviewer(2)).is_locked);

    let both = office.set(Role::Reviewer(2), Situation::OutOfWeeklyUsage);
    assert_eq!(is_review_locked(&both), Some(true));

    let implementer = scene_with(Situation::OutOfWeeklyUsage);
    let locked: Vec<RoomKind> = implementer
        .rooms
        .iter()
        .filter(|room| room.door.is_locked)
        .map(|room| room.kind)
        .collect();
    assert_eq!(locked, [RoomKind::Implementer(1)]);
}

/// The rooms of the orchestrator, of who works, of nobody, of who is not here and of nobody.
#[test]
fn the_lamps_are_on_only_while_it_is_dark_and_somebody_is_there() {
    let lamps_at = |hour| {
        let moment = Moment {
            now: Instant::now(),
            time_of_day: time(hour, 0, 0, 0),
            is_minimized: false,
            is_stopped_for_now: false,
        };
        let mut facts = waiting_team(1, 1);
        set(&mut facts, IMPLEMENTER, Situation::Working);
        let scene = OfficeLife::default().update(facts, &moment);
        let lamps: Vec<bool> = scene
            .objects
            .iter()
            .filter_map(|object| match object.kind {
                ObjectKind::Lamp { is_on, .. } => Some(is_on),
                _ => None,
            })
            .collect();
        lamps
    };

    assert_eq!(lamps_at(12), [false; 5]);
    assert_eq!(lamps_at(22), [true, true, false, false, false]);
}

#[test]
fn an_office_at_rest_draws_once_in_five_seconds() {
    use Situation::{Failed, Finished, OutOfUsage, Stopped, Waiting};
    for situation in [Waiting, Finished, Failed, Stopped, OutOfUsage] {
        let mut facts = waiting_team(3, 3);
        for role in facts.clone().roles() {
            set(&mut facts, role, situation);
        }
        let mut office = TestOffice::new(facts);
        // They say goodbye and leave.
        for _ in 0..3 {
            office.after(LONG_ENOUGH);
        }
        let mut frames = 0;
        while office.milliseconds < 3 * LONG_ENOUGH + 3_600_000 {
            let next = office.draw().next_frame.expect("the window can be seen");
            assert!(next >= FRAME);
            office.milliseconds += u64::try_from(next.as_millis()).unwrap();
            frames += 1;
        }
        assert_eq!(frames, 720, "{situation:?}");
    }
}

#[test]
fn a_timer_that_comes_too_early_does_not_make_two_frames_in_a_row() {
    let mut office = TestOffice::new(waiting_team(1, 1));

    assert_eq!(office.after(4_999).next_frame, Some(FRAME));
    assert_eq!(
        office.after(84).next_frame,
        Some(Duration::from_millis(4_917))
    );
}

#[test]
fn a_run_draws_at_the_pace_of_what_moves() {
    let mut office = TestOffice::running(2, 1);

    let typing = office.set(ORCHESTRATOR, Situation::Working).next_frame;
    assert_eq!(typing, Some(FRAME * 2));

    let waving = office.set(ORCHESTRATOR, Situation::NeedsYou).next_frame;
    assert_eq!(waving, Some(Duration::from_millis(500)));

    let walking = office.set(ORCHESTRATOR, Situation::Finished).next_frame;
    assert_eq!(walking, Some(FRAME));

    assert_eq!(office.after(LONG_ENOUGH).next_frame, Some(REST_BEAT));
}

#[test]
fn nothing_is_drawn_while_minimized() {
    let mut office = TestOffice::running(1, 1);
    office.is_minimized = true;

    assert_eq!(
        office.set(ORCHESTRATOR, Situation::Working).next_frame,
        None
    );
    assert_eq!(
        office.set(ORCHESTRATOR, Situation::Finished).next_frame,
        None
    );
}

#[test]
fn less_movement_is_still_and_draws_once_in_a_minute() {
    let mut office = TestOffice::running(1, 1);
    office.facts.has_less_movement = true;
    office.set(ORCHESTRATOR, Situation::Working);
    let first = office.draw();

    for milliseconds in [84, 167, 500, 5_000, 20_000] {
        assert_eq!(office.after(milliseconds), first, "{milliseconds}");
    }
    assert_eq!(first.next_frame, Some(Duration::from_secs(60)));
    assert_eq!(character(&first, ORCHESTRATOR).pose, Pose::Typing);

    // No walk, no celebration and no room in pieces.
    let finished = office.set(ORCHESTRATOR, Situation::Finished);
    assert_eq!(character(&finished, ORCHESTRATOR).pose, Pose::Resting);
    let approved = office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Approved);
    });
    assert_eq!(character(&approved, ORCHESTRATOR).pose, Pose::Resting);
    let grown = office.change(|facts| facts.reviewers.push(Situation::Waiting));
    let never_moved = TestOffice::new(office.facts.clone()).draw();
    assert_eq!(grown.objects, never_moved.objects);
    let smaller = office.change(|facts| facts.reviewers.truncate(1));
    assert_eq!(smaller.stations.len(), 5);
}

#[test]
fn the_sky_of_less_movement_changes_with_the_minute() {
    let mut life = OfficeLife::default();
    let facts = OfficeFacts {
        has_less_movement: true,
        ..waiting_team(1, 1)
    };
    let mut at = |second, minute| {
        let moment = Moment {
            now: Instant::now(),
            time_of_day: time(10, minute, second, 0),
            is_minimized: false,
            is_stopped_for_now: false,
        };
        life.update(facts.clone(), &moment)
    };

    let start = at(0, 30);
    let end = at(45, 30);
    assert_eq!(start.sky, end.sky);
    assert_eq!(end.next_frame, Some(Duration::from_secs(15)));
    assert_ne!(at(0, 31).sky, start.sky);
}

#[test]
fn less_movement_stops_who_is_walking() {
    let mut office = TestOffice::running(1, 1);
    office.set(ORCHESTRATOR, Situation::Finished);
    assert!(is_walking(&office.after(1_000), ORCHESTRATOR));

    let still = office.change(|facts| facts.has_less_movement = true);
    assert_eq!(character(&still, ORCHESTRATOR).pose, Pose::Resting);

    let moving_again = office.change(|facts| facts.has_less_movement = false);
    assert!(!is_walking(&moving_again, ORCHESTRATOR));
}
