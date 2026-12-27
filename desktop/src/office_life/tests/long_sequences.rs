//! Thousands of sequences of facts and times, also ones that no run would cause. The numbers look like chance and
//! are always the same, so a failure repeats.

use super::*;

/// The generator of Lehmer: enough to mix the cases, and it needs no library.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0 * 48_271 % 0x7fff_ffff;
        self.0 % sides
    }

    fn one_of<T: Copy>(&mut self, options: &[T]) -> T {
        let index = self.roll(u64::try_from(options.len()).unwrap());
        options[usize::try_from(index).unwrap()]
    }
}

const SITUATIONS: [Situation; 9] = [
    Situation::Waiting,
    Situation::Working,
    Situation::Reading,
    Situation::NeedsYou,
    Situation::Finished,
    Situation::Failed,
    Situation::Stopped,
    Situation::OutOfUsage,
    Situation::OutOfWeeklyUsage,
];
const OUTCOMES: [OutcomeKind; 6] = [
    OutcomeKind::Approved,
    OutcomeKind::Rejected,
    OutcomeKind::NotReviewed,
    OutcomeKind::NothingChanged,
    OutcomeKind::Failed,
    OutcomeKind::Stopped,
];

/// Changes one thing, as the user or a run could.
fn change_something(facts: &mut OfficeFacts, dice: &mut Dice) {
    let roles: Vec<Role> = facts.roles().collect();
    match dice.roll(14) {
        0 if facts.implementers.len() < 5 => facts.implementers.push(Situation::Waiting),
        1 if facts.reviewers.len() < 4 => facts.reviewers.push(Situation::Waiting),
        2 if facts.implementers.len() > 1 => {
            facts.implementers.truncate(facts.implementers.len() - 1);
        }
        3 if facts.reviewers.len() > 1 => facts.reviewers.truncate(facts.reviewers.len() - 1),
        // A new run.
        4 => {
            *facts = OfficeFacts {
                is_running: true,
                has_less_movement: facts.has_less_movement,
                has_balloons: facts.has_balloons,
                ..waiting_team(facts.implementers.len(), facts.reviewers.len())
            };
        }
        // The end of a run.
        5 => {
            facts.is_running = false;
            facts.outcome = Some(dice.one_of(&OUTCOMES));
            facts.rejected_by = if facts.outcome == Some(OutcomeKind::Rejected) {
                vec![1]
            } else {
                Vec::new()
            };
        }
        6 if dice.roll(6) == 0 => facts.has_less_movement ^= true,
        6 => facts.has_balloons ^= true,
        7..=9 => set(facts, dice.one_of(&roles), Situation::Finished),
        _ => set(facts, dice.one_of(&roles), dice.one_of(&SITUATIONS)),
    }
}

/// What has to be true in every frame, whatever happened before it.
fn assert_true_scene(scene: &Scene, facts: &OfficeFacts) {
    for role in facts.roles() {
        let of_role = |character: &&Character| character.role == role;
        let count = scene.characters.iter().filter(of_role).count();
        let situation = facts.situation_of(role).unwrap();
        let own = station(scene, role);
        assert_eq!(own.is_highlighted, situation == Situation::NeedsYou);
        assert_eq!(own.is_locked, situation == Situation::OutOfWeeklyUsage);
        assert!(own.occupancy.is_taken());
        assert!(count <= 1, "{role} is doubled");
        match situation {
            // They may be out of the office, on a break or on the way to somebody.
            Situation::Waiting | Situation::Finished | Situation::Failed | Situation::Stopped => {}
            // On the way in, or already at work.
            Situation::Working | Situation::Reading => {
                if count == 1 && !is_walking(scene, role) {
                    assert!(own.has(character(scene, role).at), "{role} is away");
                }
            }
            _ => {
                assert_eq!(count, 1, "{role}");
                assert!(!is_walking(scene, role), "{role} is {situation:?}");
                assert!(own.has(character(scene, role).at), "{role} is away");
            }
        }
        if count == 1 {
            let who = character(scene, role);
            let is_typing = who.pose == Pose::Typing;
            let is_at_work = situation == Situation::Working && !who.pose.is_walking();
            assert_eq!(is_typing, is_at_work, "{role}");
            // The sign of a state is only over who is in that state, and at the own place.
            assert!(who.balloon.is_none() || own.has(who.at));
        }
    }
    for character in &scene.characters {
        assert!(character.pose.directions().contains(&character.facing));
        assert!(character.frame < character.pose.frames());
        if character.pose == Pose::Celebrating {
            assert_eq!(facts.outcome, Some(OutcomeKind::Approved));
        }
    }
    assert!(scene.next_frame.is_none_or(|next| next >= FRAME));
    assert_everybody_is_on_free_floor(scene);
}

#[test]
fn no_sequence_loses_doubles_or_traps_anybody() {
    for seed in 1..=300 {
        let mut dice = Dice(seed);
        let mut office = TestOffice::new(waiting_team(2, 2));
        let mut before = office.draw();
        for _ in 0..80 {
            let rooms = office.facts.rooms();
            let changes = dice.one_of(&[0, 0, 1, 1, 1, 2, 5]);
            for _ in 0..changes {
                change_something(&mut office.facts, &mut dice);
            }
            office.is_minimized = dice.roll(10) == 0;
            let was_stopped = office.is_stopped_for_now;
            office.is_stopped_for_now = dice.roll(6) == 0;
            let wait = dice.one_of(&[0, 1, 84, 84, 84, 300, 1_000, 2_500, 3_600_000]);
            office.milliseconds += wait;
            if dice.roll(25) == 0 {
                office.milliseconds /= 2;
            }
            let scene = office.draw();
            assert_true_scene(&scene, &office.facts);
            assert_eq!(scene.next_frame.is_none(), office.is_minimized);
            if was_stopped && office.is_stopped_for_now && rooms == office.facts.rooms() {
                for who in &before.characters {
                    assert!(find(&scene, who.role).is_some(), "seed {seed}: {who:?}");
                }
            }
            let is_still = office.facts.has_less_movement || office.is_stopped_for_now;
            let is_the_next_one = wait <= 84 && !is_still && !was_stopped;
            if is_the_next_one && rooms == office.facts.rooms() {
                assert_nobody_jumps(&before, &scene, &office.facts);
            }
            before = scene;
        }

        office.is_minimized = false;
        office.is_stopped_for_now = false;
        office.draw();
        let scene = office.after(LONG_ENOUGH);
        assert!(office.life.works.is_empty(), "seed {seed}");
        assert_eq!(scene.stations.len(), office.facts.roles().count() + 2);
        for role in office.facts.roles() {
            let is_at_work = office.facts.situation_of(role) == Some(Situation::Working);
            let is_typing = find(&scene, role).is_some_and(|who| who.pose == Pose::Typing);
            assert_eq!(is_at_work, is_typing, "seed {seed}: {role}");
        }
    }
}

/// The poses that the images have to cover are exactly the ones that a scene can have.
#[test]
fn every_pose_is_used() {
    let mut seen = std::collections::HashSet::new();
    for seed in 1..=60 {
        let mut dice = Dice(seed);
        let mut office = TestOffice::new(waiting_team(2, 2));
        for _ in 0..200 {
            change_something(&mut office.facts, &mut dice);
            let scene = office.after(dice.one_of(&[84, 900, 2_000]));
            seen.extend(
                scene
                    .characters
                    .iter()
                    .map(|character| (character.pose, character.facing)),
            );
        }
    }

    // The small tables of the café are only in a larger office.
    let mut office = TestOffice::new(working_team(6, 5));
    for _ in 0..5_000 {
        let scene = office.after(7_000);
        let shown = scene.characters.iter();
        seen.extend(shown.map(|character| (character.pose, character.facing)));
    }

    for pose in Pose::ALL {
        for direction in pose.directions() {
            assert!(seen.contains(&(pose, *direction)), "{pose:?} {direction:?}");
        }
    }
}
