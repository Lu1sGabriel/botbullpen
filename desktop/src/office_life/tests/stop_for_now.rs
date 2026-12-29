//! The office stops until the user is back: under a full screen, or with the setting for another program.

use std::collections::HashSet;

use super::*;

/// The run ended, everybody waits for nothing, and the time of the farewell is over in the next millisecond.
fn before_the_farewell(implementers: usize, reviewers: usize) -> TestOffice {
    let mut office = TestOffice::new(OfficeFacts {
        is_running: false,
        ..working_team(implementers, reviewers)
    });
    office.after(0);
    office.after(14_999);
    office
}

fn people(scene: &Scene) -> Vec<Role> {
    scene.characters.iter().map(|who| who.role).collect()
}

fn assert_everybody_is_at_their_own_place(scene: &Scene) {
    for who in &scene.characters {
        assert!(!who.pose.is_walking(), "{who:?}");
        assert_ne!(who.pose, Pose::SayingGoodbye, "{who:?}");
        assert!(station(scene, who.role).has(who.at), "{who:?} is away");
    }
    assert_everybody_is_on_free_floor(scene);
}

#[derive(Debug, PartialEq, Eq, Hash)]
enum Where {
    SaysGoodbyeInTheRoom,
    WalksInTheBuilding,
    OnThePavement,
    Gone,
}

fn where_they_are(scene: &Scene, facts: &OfficeFacts) -> HashSet<Where> {
    let outline = building_outline(scene);
    facts
        .roles()
        .filter(|role| *role != ORCHESTRATOR)
        .filter_map(|role| match find(scene, role) {
            None => Some(Where::Gone),
            Some(who) if who.pose == Pose::SayingGoodbye => Some(Where::SaysGoodbyeInTheRoom),
            Some(who) if !who.pose.is_walking() => None,
            Some(who) if outline.is_outside(who.at) => Some(Where::OnThePavement),
            Some(_) => Some(Where::WalksInTheBuilding),
        })
        .collect()
}

/// Under a full screen the window draws a frame each second, and in sight only one each minute.
#[test]
fn a_stop_in_the_middle_of_the_farewell_takes_nobody_away() {
    let mut seen = HashSet::new();
    for wait in (0..24_000).step_by(250) {
        for (is_covered, away, step) in [
            (true, 3_000, 1_000),
            (true, 600_000, 1_000),
            (false, 3_000, 3_000),
            (false, 600_000, 60_000),
        ] {
            let mut office = before_the_farewell(3, 2);
            let mut before = office.after(1);
            for _ in 0..wait / 250 {
                before = office.after(250);
            }
            seen.extend(where_they_are(&before, &office.facts));

            office.is_stopped_for_now = true;
            office.is_minimized = is_covered;
            let mut stopped = office.draw();
            for _ in 0..away / step {
                assert_eq!(people(&stopped), people(&before), "after {wait}");
                assert_everybody_is_at_their_own_place(&stopped);
                stopped = office.after(step);
            }

            office.is_stopped_for_now = false;
            office.is_minimized = false;
            // Nobody asked for a frame since the last one of the stop.
            let mut back = office.after(step);
            for _ in 0..14 {
                assert_eq!(people(&back), people(&before), "after {wait}");
                assert_everybody_is_at_their_own_place(&back);
                back = office.after(1_000);
            }
            for scene in office.frames_until_rest() {
                assert_everybody_is_on_free_floor(&scene);
            }
            office.after(2_000);
            office.frames_until_rest();
            assert_eq!(people(&office.draw()), [ORCHESTRATOR], "after {wait}");
        }
    }
    assert_eq!(seen.len(), 4, "{seen:?}");
}

/// Less movement does not end, so nobody has to be there when it does.
#[test]
fn less_movement_in_the_middle_of_the_farewell_takes_away_who_is_leaving() {
    let mut office = before_the_farewell(3, 2);
    office.after(1);
    assert_eq!(office.after(3_000).characters.len(), 6);
    let still = office.change(|facts| facts.has_less_movement = true);
    assert_eq!(people(&still), [ORCHESTRATOR]);
}

/// Who is called back is at work at once, and the others wait for the new run at their desks.
#[test]
fn a_run_that_begins_during_the_stop_finds_everybody_there() {
    for wait in (0..12_000).step_by(500) {
        let mut office = before_the_farewell(2, 2);
        office.after(1);
        let there = people(&office.after(wait));
        office.is_stopped_for_now = true;
        office.draw();
        office.change(|facts| {
            *facts = OfficeFacts {
                is_running: true,
                ..waiting_team(2, 2)
            };
        });
        let scene = office.set(Role::Implementer(1), Situation::Working);
        assert_eq!(
            character(&scene, Role::Implementer(1)).pose,
            Pose::Typing,
            "after {wait}"
        );

        office.after(60_000);
        office.is_stopped_for_now = false;
        office.after(84);
        let scene = office.after(20_000);
        for role in there {
            assert!(find(&scene, role).is_some(), "{role} after {wait}");
        }
    }
}

/// The room of who left the team waits for them, and is taken apart when they are gone.
#[test]
fn a_team_that_got_smaller_before_the_stop_keeps_who_is_still_leaving() {
    let mut is_anybody_without_a_room = false;
    for wait in (2_000..18_000).step_by(500) {
        for away in [3_000_u64, 600_000] {
            let mut office = before_the_farewell(4, 2);
            office.after(1);
            office.after(wait);
            let before = office.change(|facts| facts.implementers.truncate(1));
            let rooms = office.facts.rooms();
            is_anybody_without_a_room |= people(&before).iter().any(|role| !rooms.contains(role));

            office.is_stopped_for_now = true;
            office.draw();
            for _ in 0..3 {
                let stopped = office.after(away);
                assert_eq!(people(&stopped), people(&before), "after {wait}");
                assert_everybody_is_at_their_own_place(&stopped);
            }

            office.is_stopped_for_now = false;
            let mut before = office.after(away);
            assert_everybody_is_at_their_own_place(&before);
            for _ in 0..1_000 {
                let scene = office.after(84);
                assert_everybody_is_on_free_floor(&scene);
                for who in &before.characters {
                    assert!(
                        find(&scene, who.role).is_some() || is_out_of_sight(&scene, who.at),
                        "{who:?} disappears after {wait}"
                    );
                }
                before = scene;
            }
            assert_eq!(people(&before), [ORCHESTRATOR], "after {wait}");
            assert!(office.life.works.is_empty());
            assert_eq!(before.stations.len(), office.facts.rooms().len());
        }
    }
    assert!(is_anybody_without_a_room);
}

#[test]
fn a_team_that_changes_during_the_stop_loses_nobody() {
    let grow = |facts: &mut OfficeFacts| facts.implementers.push(Situation::Waiting);
    let shrink = |facts: &mut OfficeFacts| {
        facts.implementers.pop();
    };
    let changes: [fn(&mut OfficeFacts); 2] = [grow, shrink];
    for change in changes {
        for wait in (0..12_000).step_by(500) {
            let mut office = before_the_farewell(3, 2);
            office.after(1);
            let before = people(&office.after(wait));
            office.is_stopped_for_now = true;
            office.draw();
            let another_team = office.change(change);
            assert_eq!(people(&another_team), before, "after {wait}");
            assert_everybody_is_at_their_own_place(&another_team);
            assert_eq!(people(&office.after(60_000)), before, "after {wait}");

            office.is_stopped_for_now = false;
            assert_eq!(people(&office.after(84)), before, "after {wait}");
            for _ in 0..60 {
                office.after(1_000);
            }
            assert_eq!(people(&office.draw()), [ORCHESTRATOR], "after {wait}");
            assert!(office.life.works.is_empty());
        }
    }
}
