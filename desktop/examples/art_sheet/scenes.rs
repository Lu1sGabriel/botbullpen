//! Some moments of a day in the office, asked from `office_life` like the window will do.

use std::time::{Duration, Instant};

use botbullpen_desktop::office_life::{Moment, OfficeFacts, OfficeLife, Pose, Scene, Situation};
use botbullpen_desktop::office_state::OutcomeKind;
use botbullpen_desktop::office_style::OfficeStyle;
use jiff::civil::{Time, time};

use crate::scene_painter::paint;
use crate::stage::Stage;

/// An office with a clock that goes only when it is told.
pub struct Office {
    life: OfficeLife,
    now: Instant,
    time_of_day: Time,
    facts: OfficeFacts,
}

impl Office {
    pub fn new(implementers: usize, reviewers: usize, time_of_day: Time) -> Self {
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

    pub fn scene(&mut self) -> Scene {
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

/// With nothing before it.
pub fn scene_of(facts: OfficeFacts, time_of_day: Time) -> Scene {
    let moment = Moment {
        now: Instant::now(),
        time_of_day,
        is_minimized: false,
    };
    OfficeLife::default().update(facts, &moment)
}

/// The orchestrator takes the plan to the implementer, who already types, and the reviewer has a coffee.
pub fn small_team_by_day(style: OfficeStyle) -> Stage {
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
    paint(&office.after(1_100), style, (440, 330))
}

/// Everybody works, and only the lamps and the screens give light.
pub fn small_team_at_night(style: OfficeStyle) -> Stage {
    let mut office = Office::new(1, 1, time(22, 15, 0, 0));
    office.facts.orchestrator = Situation::Working;
    office.facts.implementers = vec![Situation::Working];
    office.facts.reviewers = vec![Situation::Reading];
    office.scene();
    paint(&office.after(500), style, (440, 330))
}

/// Beside an ordinary room, while the orchestrator works, reads and rests: is it known at once who leads?
pub fn room_of_the_orchestrator(style: OfficeStyle) -> Stage {
    let shots = [
        Situation::Working,
        Situation::Reading,
        Situation::Finished,
        Situation::Waiting,
    ]
    .map(|situation| {
        let mut office = Office::new(1, 1, time(10, 40, 0, 0));
        office.facts.orchestrator = situation;
        office.facts.implementers = vec![situation];
        office.scene();
        paint(&office.after(500), style, (440, 330)).part((138, 38), (280, 190))
    });
    Stage::side_by_side(Vec::from(shots), 4)
}

/// Every state in one picture.
pub fn large_team_by_day(style: OfficeStyle) -> Stage {
    let mut office = Office::new(5, 4, time(14, 30, 0, 0));
    office.facts.orchestrator = Situation::Finished;
    office.facts.implementers = vec![
        Situation::Working,
        Situation::Failed,
        Situation::Reading,
        Situation::NeedsYou,
        Situation::Stopped,
    ];
    office.facts.reviewers = vec![
        Situation::Reading,
        Situation::Working,
        Situation::OutOfUsage,
        Situation::OutOfWeeklyUsage,
    ];
    office.scene();
    paint(&office.after(500), style, (900, 560))
}

/// Every state that is not a good one, and somebody who works late.
pub fn medium_team_at_night(style: OfficeStyle) -> Stage {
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
    paint(&office.after(500), style, (720, 460))
}

/// The work was approved.
pub fn large_team_at_dusk(style: OfficeStyle) -> Stage {
    let mut office = Office::new(5, 4, time(17, 50, 0, 0));
    office.facts.orchestrator = Situation::Finished;
    office.facts.implementers = vec![Situation::Finished; 5];
    office.facts.reviewers = vec![Situation::Finished; 4];
    office.facts.is_running = false;
    office.facts.outcome = Some(OutcomeKind::Approved);
    office.scene();
    paint(&office.after(700), style, (900, 560))
}

/// The room of a second implementer is being built, and the first one rests.
pub fn new_room_in_the_morning(style: OfficeStyle) -> Stage {
    let mut office = Office::new(1, 1, time(6, 20, 0, 0));
    office.facts.is_running = false;
    office.facts.implementers = vec![Situation::Finished];
    office.facts.reviewers = vec![Situation::Stopped];
    office.scene();
    office.facts.implementers.push(Situation::Waiting);
    office.scene();
    paint(&office.after(850), style, (520, 360))
}

/// The desk of a second reviewer is being put in its place.
pub fn new_reviewer(style: OfficeStyle) -> Stage {
    let mut office = Office::new(1, 1, time(14, 0, 0, 0));
    office.facts.is_running = false;
    office.scene();
    office.facts.reviewers.push(Situation::Waiting);
    office.scene();
    paint(&office.after(850), style, (480, 360))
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
            paint(&scene, OfficeStyle::default(), (420, 330))
        })
        .collect();
    Stage::side_by_side(scenes, 3)
}
