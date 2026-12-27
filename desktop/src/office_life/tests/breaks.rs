//! Who has a break, where, and how they come back.

use std::collections::{HashMap, HashSet};

use super::super::break_spots::{OpenFloor, Pastime, Spot};
use super::super::floor_plan::{Route, place_of};
use super::*;

fn floor_and_spots(scene: &Scene) -> (OpenFloor, Vec<Spot>) {
    let furniture: Vec<Object> = scene
        .objects
        .iter()
        .copied()
        .filter(|object| scene.common_area.contains(object.tile))
        .collect();
    let floor = OpenFloor::of(scene.corridor, scene.common_area, &furniture);
    let spots = floor.spots(&furniture);
    (floor, spots)
}

#[test]
fn the_smallest_office_has_a_place_for_everybody_and_all_can_be_reached() {
    for (implementers, reviewers) in [(1, 1), (2, 3), (5, 4), (10, 10)] {
        let scene = TestOffice::new(waiting_team(implementers, reviewers)).draw();
        let (floor, spots) = floor_and_spots(&scene);
        assert!(spots.len() > implementers + reviewers, "{}", spots.len());
        let places: HashSet<Tile> = spots.iter().map(|spot| spot.at).collect();
        assert_eq!(places.len(), spots.len(), "one place twice");
        for pastime in [Pastime::Sit, Pastime::Coffee, Pastime::Look] {
            assert!(spots.iter().any(|spot| spot.pastime == pastime));
        }
        for spot in &spots {
            let door = place_of(ORCHESTRATOR).doorway;
            let way = floor.way_to(door.inside.next_to(door.side), spot);
            let way =
                way.unwrap_or_else(|| panic!("{implementers}+{reviewers}: no way to {spot:?}"));
            assert_eq!(way.last(), Some(spot.at));
            let tiles = tiles_of_the_way(&way);
            for tile in tiles[..tiles.len() - 1].iter().copied() {
                assert!(!has_furniture(&scene, tile), "{spot:?} through {tile:?}");
                assert!(floor_of(&scene, tile).is_some());
            }
            assert_eq!(has_furniture(&scene, spot.at), spot.pastime == Pastime::Sit);
        }
    }
}

/// Neither over the back of a seat nor over the table before a chair.
#[test]
fn nobody_climbs_over_a_chair_or_a_table_to_sit_down() {
    let scene = TestOffice::new(waiting_team(6, 6)).draw();
    let (floor, spots) = floor_and_spots(&scene);
    for spot in spots.iter().filter(|spot| spot.pastime == Pastime::Sit) {
        let door = place_of(ORCHESTRATOR).doorway;
        let way = floor.way_to(door.inside.next_to(door.side), spot).unwrap();
        let (_, last_step) = way.after(way.time(STEP_TIME), STEP_TIME);
        let along = |side| matches!(side, Direction::NorthWest | Direction::SouthEast);
        assert_ne!(last_step, spot.facing, "{spot:?}");
        let is_a_chair = scene.objects.iter().any(|object| {
            matches!(object.kind, ObjectKind::MeetingChair { .. }) && object.tile == spot.at
        });
        if is_a_chair {
            assert_ne!(along(last_step), along(spot.facing), "{spot:?}");
        }
    }
}

/// An hour of a run where everybody already did the own part.
#[test]
fn who_waits_uses_the_common_area_and_never_two_the_same_place() {
    let mut office = TestOffice::new(working_team(3, 3));
    let mut poses = HashSet::new();
    let mut who_went = HashSet::new();
    let mut most_away = 0;
    for _ in 0..40_000 {
        let scene = office.after(90);
        assert_everybody_is_on_free_floor(&scene);
        assert_eq!(scene.characters.len(), 7);
        let mut places: HashMap<Tile, Role> = HashMap::new();
        let mut away = 0;
        for who in &scene.characters {
            if who.pose.is_walking() || station(&scene, who.role).has(who.at) {
                continue;
            }
            away += 1;
            who_went.insert(who.role);
            poses.insert((who.pose, who.facing));
            let other = places.insert(who.at.tile(), who.role);
            assert_eq!(other, None, "two at {:?}", who.at);
            assert_eq!(station(&scene, who.role).occupancy, Occupancy::InUse);
        }
        most_away = most_away.max(away);
    }
    assert_eq!(who_went.len(), 7, "{who_went:?}");
    assert!(most_away >= 2, "nobody ever meets anybody");
    assert!(poses.iter().any(|(pose, _)| *pose == Pose::Sitting));
    assert!(poses.iter().any(|(pose, _)| *pose == Pose::DrinkingCoffee));
    assert!(poses.iter().any(|(pose, _)| *pose == Pose::Standing));
}

/// Until somebody has a break.
fn office_with_a_break() -> (TestOffice, Role) {
    let mut office = TestOffice::new(working_team(2, 2));
    for _ in 0..1_000 {
        office.after(1_000);
        let on_a_break = office
            .life
            .people
            .iter()
            .find(|(role, one)| **role != ORCHESTRATOR && matches!(one, Activity::OnABreak { .. }))
            .map(|(role, _)| *role);
        if let Some(role) = on_a_break {
            return (office, role);
        }
    }
    panic!("nobody has a break");
}

#[test]
fn who_is_called_comes_back_at_once_without_a_jump() {
    let (mut office, role) = office_with_a_break();
    let before = office.draw();

    let scene = office.set(role, Situation::Working);

    assert_eq!(character(&scene, role).at, character(&before, role).at);
    let mut frames = 0;
    while character(&office.after(84), role).pose != Pose::Typing {
        assert!(is_walking(&office.draw(), role));
        frames += 1;
    }
    assert!(frames * 84 < 5_000, "{frames}");
}

#[test]
fn a_question_to_the_user_never_waits_for_a_break() {
    let (mut office, role) = office_with_a_break();

    let scene = office.set(role, Situation::NeedsYou);

    let who = character(&scene, role);
    assert_eq!(who.pose, Pose::RaisingHand);
    assert!(station(&scene, role).has(who.at));
}

/// Without a run the orchestrator waits for the request of the user, always in the same place.
#[test]
fn the_orchestrator_has_no_break_while_the_user_may_need_them() {
    let mut office = TestOffice::new(waiting_team(2, 2));
    for _ in 0..720 {
        let scene = office.after(5_000);
        let who = character(&scene, ORCHESTRATOR);
        assert!(station(&scene, ORCHESTRATOR).has(who.at));
        assert_eq!(scene.characters.len(), 1);
    }
}

#[test]
fn with_less_movement_nobody_has_a_break() {
    let mut facts = working_team(2, 2);
    facts.has_less_movement = true;
    let mut office = TestOffice::new(facts);
    let first = office.draw();
    for _ in 0..100 {
        assert_eq!(office.after(20_000).characters, first.characters);
    }
}

/// Whoever is away comes back to celebrate with the others, or to hear what is missing.
#[test]
fn the_end_of_the_run_ends_every_break() {
    let (mut office, role) = office_with_a_break();
    let before = office.draw();

    let scene = office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Approved);
    });

    assert_eq!(character(&scene, role).at, character(&before, role).at);
    assert!(is_walking(&office.after(84), role));
    let scene = office.after(5_000);
    assert!(station(&scene, role).has(character(&scene, role).at));
}

/// A new room changes the furniture of everybody.
#[test]
fn a_change_of_the_team_ends_every_break() {
    let (mut office, role) = office_with_a_break();
    let scene = office.change(|facts| {
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Rejected);
        facts.rejected_by = vec![1, 2];
        facts.implementers.push(Situation::Waiting);
    });
    assert!(station(&scene, role).has(character(&scene, role).at));
}

/// There is a sofa closer to everybody than the one of the other end.
#[test]
fn nobody_crosses_a_very_large_office_for_a_break() {
    let mut office = TestOffice::new(working_team(30, 30));
    office.draw();
    let mut breaks = 0;
    for _ in 0..120 {
        office.after(5_000);
        for (role, activity) in &office.life.people {
            let Some(at) = activity.spot() else {
                continue;
            };
            breaks += 1;
            // The reviewers share one, so it is where the way of all of them starts.
            let door = place_of(*role).doorway.inside;
            let distance = (door.x - at.x).abs() + (door.y - at.y).abs();
            assert!(distance < 45, "{role}: {distance}");
        }
    }
    assert!(breaks > 100, "{breaks}");
}

/// Everywhere but in two places there is already somebody, who does not go away.
#[test]
fn who_finds_no_place_for_a_break_stays_at_the_own_desk() {
    let mut office = TestOffice::new(working_team(3, 3));
    let (_, spots) = floor_and_spots(&office.draw());
    let of_others = (100..).map(Role::Reviewer).zip(&spots[2..]);
    office.life.people.extend(of_others.map(|(role, spot)| {
        let break_without_end = Activity::OnABreak {
            spot: *spot,
            since: Duration::ZERO,
            until: Duration::MAX,
            way: Route::to_the_corridor(&place_of(ORCHESTRATOR), place_of(ORCHESTRATOR).chair),
        };
        (role, break_without_end)
    }));

    let mut most_away = 0;
    for _ in 0..400 {
        let scene = office.after(5_000);
        let taken: Vec<Tile> = office
            .life
            .people
            .values()
            .filter_map(Activity::spot)
            .collect();
        let places: HashSet<Tile> = taken.iter().copied().collect();
        assert_eq!(places.len(), taken.len(), "two in one place");
        assert_eq!(scene.characters.len(), 7);
        most_away = most_away.max(taken.len() + 2 - spots.len());
    }
    assert_eq!(most_away, 2, "both free places are used");
}

/// A break is a small part of the time. The user has to find most people at their desks.
#[test]
fn most_of_the_time_everybody_is_at_the_own_desk() {
    let mut office = TestOffice::new(working_team(5, 5));
    let (mut away, mut all) = (0, 0);
    for _ in 0..4_000 {
        let scene = office.after(1_000);
        for who in &scene.characters {
            all += 1;
            away += usize::from(!station(&scene, who.role).has(who.at));
        }
    }
    let share = away * 100 / all;
    assert!((10..=45).contains(&share), "{share}% of the time");
}
