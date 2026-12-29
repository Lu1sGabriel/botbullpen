//! Some moments of a day in the office, asked from `office_life` like the window will do.

use std::time::{Duration, Instant};

use botbullpen::orchestration::Role;
use botbullpen_desktop::office_life::{
    Character, Direction, Moment, ObjectKind, OfficeFacts, OfficeLife, Pose, Scene, Situation,
};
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
                rejected_by: Vec::new(),
                may_be_corrected: false,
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
            is_stopped_for_now: false,
        };
        self.life.update(self.facts.clone(), &moment)
    }

    fn after(&mut self, milliseconds: u64) -> Scene {
        self.now += Duration::from_millis(milliseconds);
        self.scene()
    }

    /// With the facts of now, when who begins to work is already at the own desk.
    fn arrived(&mut self) -> Scene {
        self.scene();
        self.after(20_500)
    }
}

/// With nothing before it.
pub fn scene_of(facts: OfficeFacts, time_of_day: Time) -> Scene {
    let moment = Moment {
        now: Instant::now(),
        time_of_day,
        is_minimized: false,
        is_stopped_for_now: false,
    };
    OfficeLife::default().update(facts, &moment)
}

/// The orchestrator takes the plan to the implementer, who comes in at the same time. The reviewer has no work yet.
pub fn small_team_by_day(style: OfficeStyle) -> Stage {
    let mut office = Office::new(1, 1, time(10, 40, 0, 0));
    office.facts.orchestrator = Situation::Finished;
    office.facts.implementers = vec![Situation::Working];
    office.scene();
    paint(&office.after(2_000), style, (500, 350))
}

/// Everybody did the own part, and many of them wait for the end in the common area.
pub fn breaks(style: OfficeStyle) -> Stage {
    let mut office = Office::new(5, 4, time(15, 10, 0, 0));
    office.facts.orchestrator = Situation::Finished;
    office.facts.implementers = vec![Situation::Finished; 5];
    office.facts.reviewers = vec![Situation::Finished; 4];
    let on_a_break = |scene: &Scene| {
        let away = scene.characters.iter().filter(|who| {
            let is_there = scene.common_area.contains(who.at.tile());
            is_there && !who.pose.is_walking()
        });
        away.count()
    };
    let mut scene = office.arrived();
    for _ in 0..20_000 {
        if on_a_break(&scene) >= 4 {
            break;
        }
        scene = office.after(1_000);
    }
    paint(&scene, style, (1010, 610))
}

/// Somebody on every seat of the common area and of who visits the orchestrator, each one with the table before it: that is
/// where a leg may go through the wood.
pub fn every_seat_taken(style: OfficeStyle) -> Stage {
    let mut scene = Office::new(3, 3, time(10, 40, 0, 0)).scene();
    let team = (1..=6).flat_map(|number| [Role::Implementer(number), Role::Reviewer(number)]);
    let seats = scene.objects.iter().filter_map(|object| match object.kind {
        ObjectKind::MeetingChair { facing, .. } | ObjectKind::Sofa { facing } => {
            Some((object.tile, facing))
        }
        ObjectKind::SoftSeat(_) => Some((object.tile, Direction::SouthEast)),
        _ => None,
    });
    let who = seats
        .zip(team.cycle())
        .map(|((tile, facing), role)| Character {
            role,
            at: tile.into(),
            facing,
            pose: Pose::Sitting,
            frame: 0,
            balloon: None,
        });
    scene.characters = who.collect();
    paint(&scene, style, (790, 480))
}

/// The run is over, and who waits for nothing goes home.
pub fn going_home(style: OfficeStyle) -> Stage {
    let mut office = Office::new(3, 3, time(17, 20, 0, 0));
    office.facts.orchestrator = Situation::Finished;
    office.facts.implementers = vec![Situation::Finished; 3];
    office.facts.reviewers = vec![Situation::Finished; 3];
    office.arrived();
    office.facts.is_running = false;
    office.facts.outcome = Some(OutcomeKind::Approved);
    office.scene();
    office.after(15_000);
    office.after(4_000);
    paint(&office.after(1_500), style, (790, 480))
}

/// Everybody works, and only the lamps and the screens give light.
pub fn small_team_at_night(style: OfficeStyle) -> Stage {
    let mut office = Office::new(1, 1, time(22, 15, 0, 0));
    office.facts.orchestrator = Situation::Working;
    office.facts.implementers = vec![Situation::Working];
    office.facts.reviewers = vec![Situation::Reading];
    paint(&office.arrived(), style, (500, 350))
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
        paint(&office.arrived(), style, (500, 350)).part((138, 38), (280, 190))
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
    paint(&office.arrived(), style, (1010, 610))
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
    paint(&office.arrived(), style, (790, 480))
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
    paint(&office.after(700), style, (1010, 610))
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
    paint(&office.after(850), style, (590, 390))
}

/// The desk of a second reviewer is being put in its place.
pub fn new_reviewer(style: OfficeStyle) -> Stage {
    let mut office = Office::new(1, 1, time(14, 0, 0, 0));
    office.facts.is_running = false;
    office.scene();
    office.facts.reviewers.push(Situation::Waiting);
    office.scene();
    paint(&office.after(850), style, (560, 390))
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
