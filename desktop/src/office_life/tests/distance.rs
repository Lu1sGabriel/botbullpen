//! Whether the user can count the people who come in or go out together.

use super::super::rhythm::{FAREWELL_TIME, GAP_AT_THE_DOOR};
use super::*;

/// Of a tile on the screen, in pairs of pixels of the art.
const HALF_A_TILE: (f64, f64) = (16.0, 8.0);
/// In pairs of pixels of the art, to one side or up. A person is about as wide, and with that much of the height the head
/// and the shoulders of the one behind are free.
const SHOWS_TWO_PEOPLE: f64 = 16.0;

/// How far apart they are on the screen, along the side where that is more.
fn apart_on_the_screen(one: GridPoint, other: GridPoint) -> f64 {
    let (x, y) = (one.x - other.x, one.y - other.y);
    let (across, down) = ((x - y) * HALF_A_TILE.0, (x + y) * HALF_A_TILE.1);
    across.abs().max(down.abs())
}

fn assert_everybody_who_walks_can_be_counted(scene: &Scene, team: (usize, usize)) {
    let walking: Vec<&Character> = scene
        .characters
        .iter()
        .filter(|who| who.pose.is_walking())
        .collect();
    for (index, one) in walking.iter().enumerate() {
        for other in &walking[..index] {
            let apart = apart_on_the_screen(one.at, other.at);
            assert!(
                apart >= SHOWS_TWO_PEOPLE,
                "{team:?}: {apart:.1} pixels between {one:?} and {other:?}"
            );
        }
    }
}

/// Every team up to 10 on each side, and two very large ones in larger steps of time.
fn teams() -> impl Iterator<Item = ((usize, usize), u64)> {
    let small = (1..=10).flat_map(|one| (1..=10).map(move |other| ((one, other), 84)));
    small.chain([((25, 25), 168), ((50, 50), 168)])
}

/// Everybody at once, which is more than any run asks for. Gives how long it took until the last one sat.
fn arrival(team: (usize, usize), step: u64) -> u64 {
    let mut office = TestOffice::running(team.0, team.1);
    office.change(|facts| {
        facts.implementers.fill(Situation::Working);
        facts.reviewers.fill(Situation::Working);
    });
    let start = office.milliseconds;
    while !office.is_still() {
        let scene = office.after(step);
        assert_everybody_who_walks_can_be_counted(&scene, team);
    }
    office.milliseconds - start
}

/// Gives how long it took from the end of the time of the farewell until the last one was gone.
fn farewell(team: (usize, usize), step: u64) -> u64 {
    let mut office = TestOffice::new(OfficeFacts {
        is_running: false,
        ..working_team(team.0, team.1)
    });
    // The first frame does not know yet that nothing goes on.
    office.after(0);
    office.after(u64::try_from(FAREWELL_TIME.as_millis()).unwrap() - 1);
    assert_eq!(office.draw().characters.len(), team.0 + team.1 + 1);
    let start = office.milliseconds;
    while office.life.people.len() > 1 {
        let scene = office.after(step);
        assert_everybody_who_walks_can_be_counted(&scene, team);
    }
    office.milliseconds - start
}

#[test]
fn who_comes_in_together_can_be_counted_on_the_whole_way() {
    for (team, step) in teams() {
        arrival(team, step);
    }
}

#[test]
fn who_leaves_together_can_be_counted_on_the_whole_way() {
    for (team, step) in teams() {
        farewell(team, step);
    }
}

/// So the first ones are not waited for by the others, and the office is empty sooner.
#[test]
fn who_sits_closest_to_the_door_goes_first() {
    let mut office = TestOffice::new(OfficeFacts {
        is_running: false,
        ..working_team(3, 2)
    });
    office.after(0);
    office.after(15_000);
    let mut order: Vec<Role> = Vec::new();
    for scene in office.frames_until_rest() {
        let outline = building_outline(&scene);
        for who in &scene.characters {
            if outline.is_outside(who.at) && !order.contains(&who.role) {
                order.push(who.role);
            }
        }
    }
    let expected = [
        Role::Implementer(3),
        Role::Implementer(2),
        Role::Implementer(1),
        Role::Reviewer(1),
        Role::Reviewer(2),
    ];
    assert_eq!(order, expected);
}

/// The one of the walk of the last one, and the gaps between all of them.
#[test]
fn fifty_on_each_side_do_not_take_longer_than_one_after_the_other() {
    let gaps = u64::try_from(GAP_AT_THE_DOOR.as_millis()).unwrap() * 99;
    let (comes, goes) = (arrival((50, 50), 168), farewell((50, 50), 168));
    assert!(comes < gaps + 18_000, "{comes}");
    assert!(goes < gaps + 18_000, "{goes}");
}

/// The team grows while everybody is on the way out, and the building and the street with it.
#[test]
fn a_change_of_the_team_makes_nobody_who_leaves_disappear() {
    let grow = |facts: &mut OfficeFacts| facts.implementers.push(Situation::Waiting);
    let shrink = |facts: &mut OfficeFacts| facts.implementers.truncate(1);
    let changes: [fn(&mut OfficeFacts); 2] = [grow, shrink];
    for change in changes {
        for wait in (2_000..18_000).step_by(500) {
            let mut office = TestOffice::new(OfficeFacts {
                is_running: false,
                ..working_team(3, 2)
            });
            office.after(0);
            office.after(15_000);
            let mut before = office.after(wait);
            let mut frames = vec![office.change(change)];
            frames.extend(office.frames_until_rest());
            for scene in frames {
                assert_everybody_is_on_free_floor(&scene);
                assert_everybody_who_walks_can_be_counted(&scene, (3, 2));
                for who in before.characters.iter().filter(|who| who.pose.is_walking()) {
                    let Some(later) = find(&scene, who.role) else {
                        assert!(is_out_of_sight(&scene, who.at), "{who:?} disappears");
                        continue;
                    };
                    assert!(
                        step_on_the_ground((&before, who.at), (&scene, later.at)) <= 1.5,
                        "{who:?} jumps to {later:?}"
                    );
                }
                before = scene;
            }
            let last = office.after(LONG_ENOUGH);
            assert_eq!(last.characters.len(), 1, "{wait}");
        }
    }
}

/// Until then the room is whole, and who goes out would walk through the boxes.
#[test]
fn a_room_has_no_boxes_before_it_is_taken_apart() {
    let mut office = TestOffice::new(OfficeFacts {
        is_running: false,
        ..working_team(4, 1)
    });
    office.after(0);
    office.after(15_000);
    office.after(2_500);
    let room = Role::Implementer(4);
    let sites = |scene: &Scene| {
        let of_all = scene.stations.iter();
        of_all
            .filter(|station| station.occupancy == Occupancy::BuildingSite)
            .count()
    };
    let first = office.change(|facts| facts.implementers.truncate(1));
    assert_eq!(station(&first, room).occupancy, Occupancy::Free);

    let mut has_begun = false;
    for scene in office.frames_until_rest() {
        let somebody_leaves = scene.characters.len() > 1;
        assert!(!somebody_leaves || sites(&scene) == 0);
        has_begun |= sites(&scene) > 0;
    }
    assert!(has_begun);
}

/// The room is still there for them, and is only taken apart after that.
#[test]
fn who_is_called_back_after_the_team_got_smaller_finds_the_way() {
    let role = Role::Implementer(1);
    for wait in (2_000..16_000).step_by(250) {
        let mut office = TestOffice::new(OfficeFacts {
            is_running: false,
            ..working_team(3, 1)
        });
        office.after(0);
        office.after(15_000);
        office.after(1_900);
        office.change(|facts| facts.implementers.truncate(1));
        let mut before = office.after(wait);
        let was_there = find(&before, role).is_some();
        office.facts.is_running = true;
        office.facts.implementers[0] = Situation::Working;
        let mut frames = vec![office.draw()];
        frames.extend(office.frames_until_rest());
        for scene in frames {
            assert_everybody_is_on_free_floor(&scene);
            if was_there {
                let (from, to) = (character(&before, role).at, character(&scene, role).at);
                let is_in_the_room =
                    station(&scene, role).has(to) && station(&before, role).has(from);
                assert!(
                    is_in_the_room || step_on_the_ground((&before, from), (&scene, to)) <= 1.5,
                    "{wait}: from {from:?} to {to:?}"
                );
            }
            before = scene;
        }
        assert_eq!(character(&before, role).pose, Pose::Typing);
        assert!(office.life.works.is_empty());
    }
}

/// It was still whole, for the ones who were on the way out.
#[test]
fn a_room_that_is_needed_again_before_it_is_taken_apart_stays() {
    let mut office = TestOffice::new(OfficeFacts {
        is_running: false,
        ..working_team(2, 1)
    });
    office.after(0);
    office.after(17_000);
    let whole = office.draw().objects;
    let changes: [fn(&mut OfficeFacts); 2] = [
        |facts| facts.implementers.truncate(1),
        |facts| facts.implementers.push(Situation::Waiting),
    ];
    for change in changes {
        let scene = office.change(change);
        assert_eq!(scene.objects.len(), whole.len());
        assert_eq!(office.after(500).objects.len(), whole.len());
    }
    assert!(office.life.works.is_empty());
}

/// In tiles, seen by who stands beside them. The door, the pavement and who is there move along with the building.
fn step_on_the_ground((before, from): (&Scene, GridPoint), (now, to): (&Scene, GridPoint)) -> f64 {
    let (old, new) = (building_outline(before).right, building_outline(now).right);
    let from_the_door_on = from.x >= f64::from(old - 8) / 16.0 || from.y < -1.0;
    let moved = if from_the_door_on {
        f64::from(new - old) / 16.0
    } else {
        0.0
    };
    (to.x - from.x - moved).abs() + (to.y - from.y).abs()
}
