//! Who passes in the street, and when. It is only a decoration: nothing here knows about a role, a run or a request.
//!
//! There is one vehicle at a time, so two of them are never close to each other, and one walk at a time. The two take
//! turns in front of the office, so nobody is on a crossing when a car comes. Where somebody is depends only on the clock
//! and on the [`StreetPlan`]: the same moment is always the same picture.
//!
//! A frame is asked for only while somebody is inside of the part of the street that the window shows. Before that the
//! program sleeps until they arrive.

use std::mem::{discriminant, replace};
use std::time::{Duration, Instant};

use super::floor_plan::Direction;
use super::rhythm::{FRAME, REST_BEAT};
use super::street_plan::{BuildingOutline, HORIZON, StreetPlan, Way};

/// Passages one after the other, that never overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Traffic {
    /// When the first one is in front of the office, after the window opens.
    first: Duration,
    /// From the middle of one to the middle of the next one. The slowest of them goes through a street of 2,200 steps in
    /// it, which is more than the widest window shows.
    every: Duration,
    /// Between two frames, while somebody of it is seen. Who goes faster needs more of them.
    beat: Duration,
    /// Every so many passages have a bit of everything, always with the next look of its kind and on another way.
    kinds: &'static [fn(usize) -> PasserKind],
}

const ON_THE_ROAD: Traffic = Traffic {
    first: Duration::from_secs(9),
    every: Duration::from_secs(40),
    beat: Duration::from_nanos(1_000_000_000 / 24),
    kinds: &[
        PasserKind::Car,
        PasserKind::Cyclist,
        PasserKind::Car,
        |_| PasserKind::Bus,
        PasserKind::Car,
        PasserKind::Car,
        PasserKind::Cyclist,
    ],
};
/// Always in the middle of the time between two vehicles.
const ON_THE_SIDEWALK: Traffic = Traffic {
    first: Duration::from_secs(29),
    every: Duration::from_secs(80),
    beat: FRAME,
    kinds: &[
        PasserKind::Walker,
        PasserKind::WalkerWithADog,
        PasserKind::Walker,
    ],
};
/// How long the street takes to follow a building that changed.
const STEPS_OF_A_CHANGE: u32 = 6;
/// How far on the screen the largest one goes, from the point where it is on the ground, in pixels of the art.
const REACH: i32 = 70;

/// The part of the street that is seen, in pixels of the art from the center of the tile `(0, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewOfTheStreet {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct StreetMoment {
    pub now: Instant,
    /// With less movement, or while nobody can see the window.
    pub is_still: bool,
    /// `None` before the first frame.
    pub view: Option<ViewOfTheStreet>,
}

/// The number says which look they have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PasserKind {
    Car(usize),
    Bus,
    Cyclist(usize),
    Walker(usize),
    WalkerWithADog(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passer {
    pub kind: PasserKind,
    pub heading: Direction,
    /// In the steps of the [`StreetPlan`].
    pub at: (i32, i32),
    /// Of the four that the legs and the pedals have.
    pub frame: u8,
}

impl Passer {
    /// On the screen, in pixels of the art from the center of the tile `(0, 0)`.
    fn place(&self) -> (i32, i32) {
        let (a, b) = self.at;
        (a - b, (a + b).div_euclid(2))
    }
}

/// The street around one building.
#[derive(Debug, Clone, PartialEq)]
pub struct Street {
    pub building: BuildingOutline,
    pub passers: Vec<Passer>,
    /// From 0 to 1. Less than 1 only while the street changes with the building.
    pub presence: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreetScene {
    /// What it was, while it is still seen.
    pub before: Option<Street>,
    pub now: Street,
    /// For what moves only with the frames that the office at rest already has.
    pub slow_frame: u8,
    /// When the next frame is needed, if nothing else happens. `None` when nothing moves.
    pub next_frame: Option<Duration>,
}

/// A building, and the street around it. It is made only once for each building, and not in each frame.
#[derive(Debug)]
struct KnownStreet {
    building: BuildingOutline,
    plan: StreetPlan,
}

impl KnownStreet {
    fn around(building: BuildingOutline) -> Self {
        Self {
            building,
            plan: StreetPlan::around(building),
        }
    }
}

#[derive(Debug, Default)]
pub struct StreetLife {
    last_frame: Option<Instant>,
    /// The time since the first frame. It never goes back.
    clock: Duration,
    street: Option<KnownStreet>,
    /// The one before, and when it changed.
    before: Option<(KnownStreet, Duration)>,
}

impl StreetLife {
    pub fn update(&mut self, building: BuildingOutline, moment: &StreetMoment) -> StreetScene {
        let last = self.last_frame.replace(moment.now).unwrap_or(moment.now);
        let passed = moment.now.saturating_duration_since(last);
        self.clock = self.clock.saturating_add(passed);
        let mut street = self
            .street
            .take()
            .unwrap_or_else(|| KnownStreet::around(building));
        if street.building != building {
            let old = replace(&mut street, KnownStreet::around(building));
            self.before = Some((old, self.clock));
        }
        let step_of_the_change = self.before.as_ref().map(|(_, since)| {
            let frames = self.clock.saturating_sub(*since).as_nanos() / FRAME.as_nanos();
            u32::try_from(frames).unwrap_or(u32::MAX)
        });
        let is_over = step_of_the_change.is_none_or(|step| step >= STEPS_OF_A_CHANGE - 1);
        if is_over || moment.is_still {
            self.before = None;
        }

        let passers_of = |plan: &StreetPlan| {
            if moment.is_still {
                return Vec::new();
            }
            [ON_THE_ROAD, ON_THE_SIDEWALK]
                .into_iter()
                .filter_map(|traffic| traffic.passer_at(plan, self.clock))
                .filter(|passer| passer.place().1 > HORIZON)
                .collect()
        };
        let part = step_of_the_change.filter(|_| self.before.is_some());
        let presence = part.map_or(1.0, |step| {
            #[expect(clippy::cast_precision_loss, reason = "both are less than ten")]
            let presence = (step + 1) as f32 / STEPS_OF_A_CHANGE as f32;
            presence
        });
        let now = Street {
            building,
            passers: passers_of(&street.plan),
            presence,
        };
        let before = self.before.as_ref().map(|(old, _)| Street {
            building: old.building,
            passers: passers_of(&old.plan),
            presence: 1.0 - presence,
        });
        let next_frame = (!moment.is_still).then(|| {
            if before.is_some() {
                FRAME
            } else {
                next_frame(&street.plan, self.clock, moment.view)
            }
        });
        let slow_frame = if moment.is_still {
            0
        } else {
            u8::from(self.clock.as_nanos() / REST_BEAT.as_nanos() % 2 == 1)
        };
        self.street = Some(street);
        StreetScene {
            before,
            now,
            slow_frame,
            next_frame,
        }
    }
}

impl PasserKind {
    /// How many steps they go in a second.
    fn speed(self) -> i64 {
        match self {
            Self::Car(_) => 84,
            Self::Bus => 60,
            Self::Cyclist(_) => 56,
            Self::Walker(_) | Self::WalkerWithADog(_) => 30,
        }
    }

    /// After how many steps the legs, or the pedals, are in the next picture.
    fn stride(self) -> i32 {
        match self {
            Self::Cyclist(_) => 8,
            _ => 6,
        }
    }
}

impl Traffic {
    /// Which passage is in the middle of its time the closest to that moment, and when that middle is.
    fn passage_at(&self, clock: Duration) -> (usize, Duration) {
        let from_the_first = (clock + self.every / 2).saturating_sub(self.first);
        let number = from_the_first.as_nanos() / self.every.as_nanos();
        let turns = u32::try_from(number).unwrap_or(u32::MAX);
        let middle = self.first + self.every.saturating_mul(turns);
        (usize::try_from(number).unwrap_or(0), middle)
    }

    /// How many of the same kind passed before that passage. With the number of the passage itself some looks would never
    /// be seen, because a kind always comes at the same places of the list.
    fn look(&self, number: usize) -> usize {
        let of_a_round = self.kinds.len();
        let kind_at = |place: usize| discriminant(&self.kinds[place](0));
        let own = kind_at(number % of_a_round);
        let count_until = |end: usize| (0..end).filter(|place| kind_at(*place) == own).count();
        number / of_a_round * count_until(of_a_round) + count_until(number % of_a_round)
    }

    /// Who passes, and on which way.
    fn passage(&self, number: usize, plan: &StreetPlan) -> (PasserKind, Way) {
        let kind = self.kinds[number % self.kinds.len()](self.look(number));
        let turn = number / 8 + number * 3;
        let way = match kind {
            PasserKind::Walker(_) | PasserKind::WalkerWithADog(_) => {
                plan.walkways[turn % plan.walkways.len()]
            }
            _ => plan.lanes[turn % plan.lanes.len()],
        };
        (kind, way)
    }

    fn passer_at(&self, plan: &StreetPlan, clock: Duration) -> Option<Passer> {
        let (number, middle) = self.passage_at(clock);
        let (kind, way) = self.passage(number, plan);
        let milliseconds = |time: Duration| i64::try_from(time.as_millis()).ok();
        let from_the_middle = milliseconds(clock)? - milliseconds(middle)?;
        // Two steps are a whole pixel down and two across, so nobody trembles on the way.
        let steps = i32::try_from((from_the_middle * kind.speed()).div_euclid(2000)).ok()? * 2;
        let frame = steps.div_euclid(kind.stride()).rem_euclid(4);
        Some(Passer {
            kind,
            heading: way.heading,
            at: way.at(steps),
            frame: u8::try_from(frame).unwrap_or(0),
        })
    }

    /// While somebody is seen, when they move. Otherwise a little before they arrive.
    fn next_frame(
        &self,
        plan: &StreetPlan,
        clock: Duration,
        view: Option<ViewOfTheStreet>,
    ) -> Duration {
        /// Short enough for nobody to go through the edge of the window in between.
        const LOOK: Duration = Duration::from_millis(250);
        let is_somebody_seen = |clock: Duration| {
            view.zip(self.passer_at(plan, clock))
                .is_some_and(|(view, passer)| is_seen(&passer, view))
        };
        if is_somebody_seen(clock) {
            return self.beat;
        }
        // With a window that shows no street, it is asked again after this.
        let longest = self.every * 2;
        let mut wait = LOOK;
        while wait < longest && !is_somebody_seen(clock + wait) {
            wait += LOOK;
        }
        wait.saturating_sub(LOOK).max(self.beat)
    }
}

fn is_seen(passer: &Passer, view: ViewOfTheStreet) -> bool {
    let (x, y) = passer.place();
    y > HORIZON
        && (view.left - REACH..view.right + REACH).contains(&x)
        && (view.top - REACH / 2..view.bottom + REACH).contains(&y)
}

fn next_frame(plan: &StreetPlan, clock: Duration, view: Option<ViewOfTheStreet>) -> Duration {
    let of = |traffic: Traffic| traffic.next_frame(plan, clock, view);
    of(ON_THE_ROAD).min(of(ON_THE_SIDEWALK))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUILDING: BuildingOutline = BuildingOutline {
        right: 168,
        front: 120,
        entrance: (56, 88),
    };
    const VIEW: ViewOfTheStreet = ViewOfTheStreet {
        left: -213,
        top: -90,
        right: 213,
        bottom: 180,
    };
    /// Longer than eight passages.
    const LONG: Duration = Duration::from_secs(600);

    struct TestStreet {
        life: StreetLife,
        start: Instant,
        building: BuildingOutline,
        is_still: bool,
        view: Option<ViewOfTheStreet>,
    }

    impl TestStreet {
        fn new() -> Self {
            let mut street = Self {
                life: StreetLife::default(),
                start: Instant::now(),
                building: BUILDING,
                is_still: false,
                view: Some(VIEW),
            };
            street.at(Duration::ZERO);
            street
        }

        fn at(&mut self, time: Duration) -> StreetScene {
            self.life.update(
                self.building,
                &StreetMoment {
                    now: self.start + time,
                    is_still: self.is_still,
                    view: self.view,
                },
            )
        }
    }

    /// Each moment at which the window draws, when nothing else happens.
    fn frames_until(end: Duration, view: ViewOfTheStreet) -> Vec<(Duration, StreetScene)> {
        let mut street = TestStreet::new();
        street.view = Some(view);
        let mut now = Duration::ZERO;
        let mut frames = Vec::new();
        while now < end {
            let scene = street.at(now);
            let wait = scene.next_frame.unwrap();
            frames.push((now, scene));
            now += wait;
        }
        frames
    }

    #[test]
    fn the_same_moment_is_the_same_picture() {
        let moment = Duration::from_millis(9_300);
        let mut calm = TestStreet::new();
        let mut busy = TestStreet::new();
        for millisecond in (0..9_300).step_by(83) {
            busy.at(Duration::from_millis(millisecond));
        }
        assert_eq!(calm.at(moment), busy.at(moment));
    }

    /// Two of the four ends of the street are in the mist. After them is the sky.
    #[test]
    fn nobody_goes_into_the_sky_nor_keeps_the_window_awake_there() {
        // Wide enough for the places where the roads meet the line.
        let wide = ViewOfTheStreet {
            left: -900,
            right: 900,
            ..VIEW
        };
        let highest = ViewOfTheStreet { top: -900, ..wide };
        let mut is_somebody_close_to_the_line = false;
        for (_, scene) in frames_until(LONG, highest) {
            for passer in &scene.now.passers {
                let (_, y) = passer.place();
                assert!(y > HORIZON, "{passer:?}");
                is_somebody_close_to_the_line |= y < HORIZON + 4;
            }
        }
        assert!(is_somebody_close_to_the_line);
        let frames = |view| frames_until(LONG, view).len();
        assert!(
            frames(highest)
                <= frames(ViewOfTheStreet {
                    top: HORIZON,
                    ..wide
                }) + 20
        );
    }

    #[test]
    fn everybody_goes_where_they_look() {
        let plan = StreetPlan::around(BUILDING);
        for traffic in [ON_THE_ROAD, ON_THE_SIDEWALK] {
            let mut kinds = Vec::new();
            for second in 0..LONG.as_secs() {
                let time = Duration::from_secs(second);
                let one = traffic.passer_at(&plan, time).unwrap();
                let other = time + Duration::from_millis(200);
                let other = traffic.passer_at(&plan, other).unwrap();
                if one.kind != other.kind {
                    continue;
                }
                let moved = (other.at.0 - one.at.0, other.at.1 - one.at.1);
                let is_right = match one.heading {
                    Direction::SouthEast => moved.0 > 0 && moved.1 == 0,
                    Direction::NorthWest => moved.0 < 0 && moved.1 == 0,
                    Direction::SouthWest => moved.0 == 0 && moved.1 > 0,
                    Direction::NorthEast => moved.0 == 0 && moved.1 < 0,
                };
                assert!(is_right, "{one:?} moved by {moved:?}");
                kinds.push(one.kind);
            }
            kinds.dedup();
            assert!(kinds.len() >= 7, "there is little variety: {kinds:?}");
        }
    }

    #[test]
    fn who_drives_is_on_the_lane_of_their_direction_and_who_walks_on_a_walkway() {
        let plan = StreetPlan::around(BUILDING);
        for number in 0..64 {
            let (kind, way) = ON_THE_ROAD.passage(number, &plan);
            assert!(plan.lanes.contains(&way), "{kind:?} is on {way:?}");
            let (kind, way) = ON_THE_SIDEWALK.passage(number, &plan);
            assert!(plan.walkways.contains(&way), "{kind:?} is on {way:?}");
        }
    }

    /// Two that never meet are also never close to each other. The dog goes before who walks with it.
    #[test]
    fn nobody_is_on_a_crossing_when_a_vehicle_comes() {
        const DOG: i32 = 40;
        const VEHICLE: i32 = 50;
        for front in [120, 696] {
            let plan = StreetPlan::around(BuildingOutline { front, ..BUILDING });
            for tick in 0..20_000 {
                let time = Duration::from_millis(tick * 100);
                let vehicle = ON_THE_ROAD.passer_at(&plan, time).unwrap();
                let walker = ON_THE_SIDEWALK.passer_at(&plan, time).unwrap();
                let (_, from_b, from_a) = plan.block_of(walker.at.0, walker.at.1);
                if from_b.min(from_a) < -4 {
                    let far =
                        (walker.at.0 - vehicle.at.0).abs() + (walker.at.1 - vehicle.at.1).abs();
                    assert!(far > 2 * (DOG + VEHICLE), "{walker:?} and {vehicle:?}");
                }
            }
        }
    }

    /// Whoever is seen comes from outside of the window and leaves it, whatever its size.
    #[test]
    fn nobody_appears_or_disappears_in_the_middle_of_the_street() {
        let plan = StreetPlan::around(BUILDING);
        for half in [213, 480, 960] {
            let view = ViewOfTheStreet {
                left: -half,
                right: half,
                top: -120,
                bottom: 420,
            };
            for traffic in [ON_THE_ROAD, ON_THE_SIDEWALK] {
                let mut before = None;
                for tick in 0..8000 {
                    let time = Duration::from_millis(tick * 250);
                    let passer = traffic.passer_at(&plan, time).unwrap();
                    let seen = is_seen(&passer, view);
                    if let Some((kind, was_seen)) = before
                        && kind != passer.kind
                    {
                        assert!(!was_seen && !seen, "{kind:?} or {:?} jumps", passer.kind);
                    }
                    before = Some((passer.kind, seen));
                }
            }
        }
    }

    fn is_somebody_seen(scene: &StreetScene, view: ViewOfTheStreet) -> bool {
        scene.now.passers.iter().any(|passer| is_seen(passer, view))
    }

    #[test]
    fn nothing_asks_for_a_frame_while_nobody_is_seen() {
        let mut asleep = Duration::ZERO;
        for (time, scene) in frames_until(LONG, VIEW) {
            let wait = scene.next_frame.unwrap();
            assert!(wait >= ON_THE_ROAD.beat, "{wait:?} at {time:?}");
            if !is_somebody_seen(&scene, VIEW) {
                asleep += wait;
            }
        }
        assert!(asleep > LONG / 3, "it sleeps for only {asleep:?}");
        assert!(asleep < LONG * 3 / 4, "the street is empty for {asleep:?}");
    }

    /// Or somebody would be in the middle of the window all of a sudden.
    #[test]
    fn the_window_wakes_up_before_somebody_arrives() {
        let frames = frames_until(LONG, VIEW);
        let inside = ViewOfTheStreet {
            left: VIEW.left + 44,
            top: VIEW.top + 44,
            right: VIEW.right - 44,
            bottom: VIEW.bottom - 44,
        };
        let mut arrivals = 0;
        for pair in frames.windows(2) {
            let [(_, before), (_, after)] = pair else {
                continue;
            };
            for passer in &after.now.passers {
                let was_seen = before
                    .now
                    .passers
                    .iter()
                    .any(|old| old.kind == passer.kind && is_seen(old, VIEW));
                if !was_seen && is_seen(passer, VIEW) {
                    arrivals += 1;
                    assert!(!is_seen(passer, inside), "{passer:?} was not seen to come");
                }
            }
        }
        assert!(arrivals >= 15, "only {arrivals} came");
    }

    #[test]
    fn nothing_moves_when_it_has_to_be_still() {
        let mut street = TestStreet::new();
        street.is_still = true;
        let first = street.at(Duration::from_secs(9));
        assert_eq!(first.now.passers, []);
        assert_eq!(first.next_frame, None);
        for second in [10, 60, 300] {
            assert_eq!(street.at(Duration::from_secs(second)), first);
        }
        // Not even when the building changes.
        street.building.right += 80;
        let after = street.at(Duration::from_secs(301));
        assert_eq!(after.before, None);
        assert_eq!(after.now.building, street.building);
        assert!((after.now.presence - 1.0).abs() < f32::EPSILON);
        assert_eq!(after.next_frame, None);
    }

    #[test]
    fn the_street_follows_a_new_room_in_half_a_second() {
        let mut street = TestStreet::new();
        let old = street.building;
        street.building.right += 80;
        let mut last = 0.0;
        for step in 0..STEPS_OF_A_CHANGE - 1 {
            let scene = street.at(FRAME * step + Duration::from_millis(1));
            let before = scene.before.unwrap();
            assert_eq!(
                (before.building, scene.now.building),
                (old, street.building)
            );
            assert!(scene.now.presence > last && scene.now.presence < 1.0);
            assert!((before.presence + scene.now.presence - 1.0).abs() < 0.001);
            assert_eq!(scene.next_frame, Some(FRAME));
            last = scene.now.presence;
        }
        let end = street.at(FRAME * STEPS_OF_A_CHANGE);
        assert_eq!(end.before, None);
        assert!((end.now.presence - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_window_without_any_street_sleeps() {
        let mut street = TestStreet::new();
        street.view = None;
        assert!(street.at(FRAME).next_frame.unwrap() > ON_THE_ROAD.every);
    }
}
