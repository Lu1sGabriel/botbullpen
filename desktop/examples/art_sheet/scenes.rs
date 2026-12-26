//! Some moments of a day in the office, asked from `office_life` like the window will do.

use std::time::{Duration, Instant};

use botbullpen_desktop::office_life::{Moment, OfficeFacts, OfficeLife, Pose, Scene, Situation};
use botbullpen_desktop::office_state::OutcomeKind;
use jiff::civil::{Time, time};

use crate::scene_painter::paint;
use crate::stage::Stage;

/// An office with a clock that goes only when it is told.
struct Office {
    life: OfficeLife,
    now: Instant,
    time_of_day: Time,
    facts: OfficeFacts,
}

impl Office {
    fn new(implementers: usize, reviewers: usize, time_of_day: Time) -> Self {
        let mut office = Self {
            life: OfficeLife::default(),
            now: Instant::now(),
            time_of_day,
            facts: OfficeFacts {
                orchestrator: Situation::Waiting,
                implementers: vec![Situation::Waiting; implementers],
                reviewers: vec![Situation::Waiting; reviewers],
                is_running: true,
                outcome: None,
                rejected_by: None,
                has_less_movement: false,
                has_balloons: true,
            },
        };
        office.scene();
        office
    }

    fn scene(&mut self) -> Scene {
        let moment = Moment {
            now: self.now,
            time_of_day: self.time_of_day,
            is_minimized: false,
        };
        self.life.update(self.facts.clone(), &moment)
    }

    fn after(&mut self, milliseconds: u64) -> Scene {
        self.now += Duration::from_millis(milliseconds);
        self.scene()
    }
}

/// The orchestrator takes the plan to the implementer, who already types, and the reviewer has a coffee.
pub fn small_team_by_day() -> Stage {
    let mut office = Office::new(1, 1, time(10, 40, 0, 0));
    office.facts.orchestrator = Situation::Working;
    let has_coffee = |scene: &Scene| {
        scene
            .characters
            .iter()
            .any(|character| character.pose == Pose::DrinkingCoffee && character.at.y > 4.0)
    };
    // What who waits does changes by itself after some time.
    for _ in 0..200 {
        if has_coffee(&office.after(5_000)) {
            break;
        }
    }
    office.facts.orchestrator = Situation::Finished;
    office.facts.implementers = vec![Situation::Working];
    office.scene();
    paint(&office.after(1_100), (420, 300))
}

/// Every state that is not a good one, and somebody who works late.
pub fn medium_team_at_night() -> Stage {
    let mut office = Office::new(3, 3, time(22, 15, 0, 0));
    office.facts.orchestrator = Situation::Reading;
    office.facts.implementers = vec![
        Situation::Failed,
        Situation::NeedsYou,
        Situation::OutOfWeeklyUsage,
    ];
    office.facts.reviewers = vec![
        Situation::OutOfWeeklyUsage,
        Situation::OutOfUsage,
        Situation::Working,
    ];
    office.scene();
    paint(&office.after(500), (700, 440))
}

/// The work was approved.
pub fn large_team_at_dusk() -> Stage {
    let mut office = Office::new(5, 4, time(17, 50, 0, 0));
    office.facts.orchestrator = Situation::Finished;
    office.facts.implementers = vec![Situation::Finished; 5];
    office.facts.reviewers = vec![Situation::Finished; 4];
    office.facts.is_running = false;
    office.facts.outcome = Some(OutcomeKind::Approved);
    office.scene();
    paint(&office.after(700), (960, 540))
}

/// The room of a second implementer is being built, and the first one rests.
pub fn new_room_in_the_morning() -> Stage {
    let mut office = Office::new(1, 1, time(6, 20, 0, 0));
    office.facts.is_running = false;
    office.facts.implementers = vec![Situation::Finished];
    office.facts.reviewers = vec![Situation::Stopped];
    office.scene();
    office.facts.implementers.push(Situation::Waiting);
    office.scene();
    paint(&office.after(850), (440, 320))
}

/// The desk of a second reviewer is being put in its place.
pub fn new_reviewer() -> Stage {
    let mut office = Office::new(1, 1, time(14, 0, 0, 0));
    office.facts.is_running = false;
    office.scene();
    office.facts.reviewers.push(Situation::Waiting);
    office.scene();
    paint(&office.after(850), (440, 340))
}

/// The sun goes behind the city, and then the moon comes from the other side.
pub fn sunset() -> Stage {
    row_of_hours(&[(17, 0), (17, 30), (17, 45), (17, 59), (18, 15), (18, 24)])
}

pub fn sunrise() -> Stage {
    row_of_hours(&[(5, 40), (5, 59), (6, 1), (6, 15), (6, 30), (7, 0)])
}

fn row_of_hours(hours: &[(i8, i8)]) -> Stage {
    let scenes = hours
        .iter()
        .map(|(hour, minute)| {
            let scene = Office::new(1, 1, time(*hour, *minute, 0, 0)).scene();
            paint(&scene, (420, 300))
        })
        .collect();
    Stage::side_by_side(scenes, 3)
}
