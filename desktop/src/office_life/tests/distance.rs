//! Whether the user can count the people who come in or go out together.

use super::super::rhythm::{FAREWELL_TIME, GAP_AT_THE_DOOR};
use super::*;

/// Of a tile on the screen, in pixels of the art.
const HALF_A_TILE: (f64, f64) = (16.0, 8.0);
/// In pixels of the art, to one side or up. A person is about as wide, and with that much of the height the head and the
/// shoulders of the one behind are free.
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

/// The one of the walk of the last one, and the gaps between all of them.
#[test]
fn fifty_on_each_side_do_not_take_longer_than_one_after_the_other() {
    let gaps = u64::try_from(GAP_AT_THE_DOOR.as_millis()).unwrap() * 99;
    let (comes, goes) = (arrival((50, 50), 168), farewell((50, 50), 168));
    assert!(comes < gaps + 18_000, "{comes}");
    assert!(goes < gaps + 18_000, "{goes}");
}
