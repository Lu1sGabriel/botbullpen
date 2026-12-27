//! One group of tests for each question. The helpers of all of them are here.

mod balloons;
mod breaks;
mod distance;
mod facts;
mod floor_plan;
mod life;
mod long_sequences;
mod movement;
mod sky;
mod stop_for_now;

use std::time::{Duration, Instant};

use botbullpen::orchestration::Role;
use jiff::civil::{Time, time};

use super::floor_plan::Route;
use super::rhythm::STEP_TIME;
use super::*;

const ORCHESTRATOR: Role = Role::Orchestrator;
const NOON: Time = time(12, 0, 0, 0);
/// Longer than anything that ends by itself.
const LONG_ENOUGH: u64 = 60_000;

/// A team where everybody waits, before any run.
fn waiting_team(implementers: usize, reviewers: usize) -> OfficeFacts {
    OfficeFacts {
        orchestrator: Situation::Waiting,
        implementers: vec![Situation::Waiting; implementers],
        reviewers: vec![Situation::Waiting; reviewers],
        is_running: false,
        outcome: None,
        rejected_by: Vec::new(),
        may_be_corrected: false,
        has_less_movement: false,
        has_balloons: false,
    }
}

fn set(facts: &mut OfficeFacts, role: Role, situation: Situation) {
    match role {
        Role::Orchestrator => facts.orchestrator = situation,
        Role::Implementer(number) => facts.implementers[number - 1] = situation,
        Role::Reviewer(number) => facts.reviewers[number - 1] = situation,
    }
}

/// An office with a clock that the test moves.
struct TestOffice {
    life: OfficeLife,
    start: Instant,
    milliseconds: u64,
    facts: OfficeFacts,
    is_minimized: bool,
    is_stopped_for_now: bool,
}

impl TestOffice {
    /// The first frame is already drawn.
    fn new(facts: OfficeFacts) -> Self {
        let mut office = Self {
            life: OfficeLife::default(),
            start: Instant::now(),
            milliseconds: 0,
            facts,
            is_minimized: false,
            is_stopped_for_now: false,
        };
        office.draw();
        office
    }

    fn running(implementers: usize, reviewers: usize) -> Self {
        Self::new(OfficeFacts {
            is_running: true,
            ..waiting_team(implementers, reviewers)
        })
    }

    fn draw(&mut self) -> Scene {
        let moment = Moment {
            now: self.start + Duration::from_millis(self.milliseconds),
            time_of_day: NOON,
            is_minimized: self.is_minimized,
            is_stopped_for_now: self.is_stopped_for_now,
        };
        let mut facts = self.facts.clone();
        facts.has_less_movement |= self.is_stopped_for_now;
        self.life.update(facts, &moment)
    }

    /// Without any time in between.
    fn change(&mut self, change: impl FnOnce(&mut OfficeFacts)) -> Scene {
        change(&mut self.facts);
        self.draw()
    }

    fn set(&mut self, role: Role, situation: Situation) -> Scene {
        self.change(|facts| set(facts, role, situation))
    }

    fn after(&mut self, milliseconds: u64) -> Scene {
        self.milliseconds += milliseconds;
        self.draw()
    }

    fn is_still(&self) -> bool {
        self.life.works.is_empty() && !self.life.people.values().any(Activity::is_moving)
    }

    /// Draws when the scene asks for it, until nobody walks, and gives every scene.
    fn frames_until_rest(&mut self) -> Vec<Scene> {
        let mut scenes = vec![self.draw()];
        while !self.is_still() {
            assert!(scenes.len() < 1_000, "somebody never stops");
            scenes.push(self.after(84));
        }
        scenes
    }
}

fn find(scene: &Scene, role: Role) -> Option<&Character> {
    scene
        .characters
        .iter()
        .find(|character| character.role == role)
}

fn character(scene: &Scene, role: Role) -> &Character {
    find(scene, role).unwrap_or_else(|| panic!("{role} is not in the office"))
}

fn station(scene: &Scene, role: Role) -> &Station {
    scene
        .stations
        .iter()
        .find(|station| station.role == role)
        .unwrap_or_else(|| panic!("{role} has no station"))
}

fn is_walking(scene: &Scene, role: Role) -> bool {
    find(scene, role).is_some_and(|character| character.pose.is_walking())
}

fn screen(scene: &Scene, role: Role) -> Screen {
    let area = station(scene, role).area;
    scene
        .objects
        .iter()
        .find_map(|object| match object.kind {
            ObjectKind::Computer(screen) | ObjectKind::Laptop(screen)
                if area.contains(object.tile) =>
            {
                Some(screen)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{role} has no computer"))
}

fn tiles_of(object: &Object) -> Vec<Tile> {
    let tiles = object.kind.tiles_from(object.tile);
    (tiles.y..tiles.front())
        .flat_map(|y| (tiles.x..tiles.right()).map(move |x| Tile { x, y }))
        .collect()
}

/// Which floor a tile is on: the number of its room, or the one of everybody, which has no walls inside.
fn floor_of(scene: &Scene, tile: Tile) -> Option<usize> {
    let mut open_floors = scene.corridor.into_iter().chain([scene.common_area]);
    let is_of_everybody = open_floors.any(|floor| floor.contains(tile));
    scene
        .rooms
        .iter()
        .position(|room| room.floor.contains(tile))
        .or_else(|| is_of_everybody.then_some(scene.rooms.len()))
}

/// Whether nothing is between two tiles that touch each other: they are on the same floor, or at a door.
fn is_open_between(scene: &Scene, one: Tile, other: Tile) -> bool {
    let (Some(from), Some(to)) = (floor_of(scene, one), floor_of(scene, other)) else {
        return false;
    };
    let is_a_door = |room: &Room| {
        let outside = room.door.inside.next_to(room.door.side);
        [(one, other), (other, one)].contains(&(room.door.inside, outside))
    };
    from == to || scene.rooms.iter().any(is_a_door)
}

/// Every role of the team stays in the office: a run goes on, and each one already did something.
fn working_team(implementers: usize, reviewers: usize) -> OfficeFacts {
    OfficeFacts {
        orchestrator: Situation::Finished,
        implementers: vec![Situation::Finished; implementers],
        reviewers: vec![Situation::Finished; reviewers],
        is_running: true,
        ..waiting_team(implementers, reviewers)
    }
}

/// Something that nobody can walk through. A chair of a desk is for who works there.
fn has_furniture(scene: &Scene, tile: Tile) -> bool {
    scene.objects.iter().any(|object| {
        !matches!(
            object.kind,
            ObjectKind::Chair { .. } | ObjectKind::Armchair { .. }
        ) && !object.kind.is_on_a_wall()
            && tiles_of(object).contains(&tile)
    })
}

/// The one or two tiles that a character is over.
fn tiles_under(point: GridPoint) -> [Tile; 2] {
    let tile = |x: f64, y: f64| Tile {
        x: whole(x),
        y: whole(y),
    };
    [
        tile(point.x.floor(), point.y.floor()),
        tile(point.x.ceil(), point.y.ceil()),
    ]
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the test only uses small whole numbers"
)]
fn whole(number: f64) -> i32 {
    number.round() as i32
}

/// One place for each tile, from the start to the end.
fn tiles_of_the_way(route: &Route) -> Vec<Tile> {
    let steps = whole(route.time(STEP_TIME).div_duration_f64(STEP_TIME));
    (0..=steps.cast_unsigned())
        .map(|steps| {
            let (GridPoint { x, y }, _) = route.after(STEP_TIME * steps, STEP_TIME);
            Tile {
                x: whole(x),
                y: whole(y),
            }
        })
        .collect()
}

/// Between two frames that follow each other. Only who has to be seen at once may be somewhere else in the next one, and a
/// change of the rooms sends to their desks the ones whose way is not there anymore.
fn assert_nobody_jumps(before: &Scene, now: &Scene, facts: &OfficeFacts) {
    const LONGEST_STEP: f64 = 1.5;
    let distance = |one: GridPoint, other: GridPoint| {
        let (x, y) = ((one.x - other.x).abs(), (one.y - other.y).abs());
        x + y
    };
    for who in &before.characters {
        let has_to_be_seen = matches!(
            facts.situation_of(who.role),
            Some(
                Situation::NeedsYou
                    | Situation::Failed
                    | Situation::Stopped
                    | Situation::OutOfUsage
                    | Situation::OutOfWeeklyUsage
            )
        );
        let own = station(before, who.role);
        match find(now, who.role) {
            Some(later) => assert!(
                has_to_be_seen
                    || distance(who.at, later.at) <= LONGEST_STEP
                    || (own.has(who.at) && own.has(later.at)),
                "{who:?} jumps to {later:?}"
            ),
            None => assert!(is_out_of_sight(now, who.at), "{who:?} disappears"),
        }
    }
    for who in &now.characters {
        let is_new = find(before, who.role).is_none();
        assert!(
            !is_new || is_out_of_sight(now, who.at) || station(now, who.role).has(who.at),
            "{who:?} comes from nowhere"
        );
    }
}

/// In the part of everybody, for a break. Another test looks at from where they sit down.
fn is_a_seat(scene: &Scene, tile: Tile) -> bool {
    let is_it = |object: &Object| {
        let is_a_seat = matches!(
            object.kind,
            ObjectKind::MeetingChair { .. } | ObjectKind::Sofa { .. } | ObjectKind::SoftSeat(_)
        );
        is_a_seat && object.tile == tile
    };
    scene.common_area.contains(tile) && scene.objects.iter().any(is_it)
}

/// In the passage between two houses, behind the first one: where people come from and where they go.
fn is_out_of_sight(scene: &Scene, at: GridPoint) -> bool {
    let (a, b) = steps_of(at);
    b < -100 && a < building_outline(scene).right - 10
}

/// Nobody is inside of a wall or over furniture. Outside there is only the way along the building, and a test of the art
/// looks at what stands there.
fn assert_everybody_is_on_free_floor(scene: &Scene) {
    let building = building_outline(scene);
    for character in &scene.characters {
        let (a, b) = steps_of(character.at);
        let (door, end_of_the_door) = building.entrance;
        // From the middle of the last tile on.
        if a >= building.right - 8 && (door..end_of_the_door).contains(&b) {
            continue;
        }
        if building.is_outside(character.at) {
            let is_beside_the_building = a > building.right + 10 && b < end_of_the_door;
            assert!(
                is_beside_the_building || b < -100,
                "in a wall: {character:?}"
            );
            continue;
        }
        let [one, other] = tiles_under(character.at);
        assert!(
            (one.x == other.x || one.y == other.y)
                && (floor_of(scene, one).is_some() && is_open_between(scene, one, other)),
            "in a wall: {character:?}"
        );
        assert!(
            [one, other]
                .iter()
                .all(|tile| !has_furniture(scene, *tile) || is_a_seat(scene, *tile)),
            "over furniture: {character:?}"
        );
    }
}

/// `O` orchestrator, `I` implementer and `R` review room, `.` the floor of everybody, `d` desk, `h` chair, `t` table,
/// `s` sofa or soft seat, `g` table of a game, `a` tree, `b` phone booth, `o` any other furniture, `w` where who waits
/// stands, `v` where a messenger stops, `D` the tile inside of a door.
fn plan_in_text(scene: &Scene) -> String {
    let places: Vec<_> = scene
        .stations
        .iter()
        .map(|station| super::floor_plan::place_of(station.role))
        .collect();
    let letter_of = |tile: Tile| {
        let object = scene
            .objects
            .iter()
            .find(|object| !object.kind.is_on_a_wall() && tiles_of(object).contains(&tile));
        let room = scene.rooms.iter().find(|room| room.floor.contains(tile));
        match (object.map(|object| object.kind), room) {
            (Some(ObjectKind::Desk | ObjectKind::ExecutiveDesk | ObjectKind::Laptop(_)), _) => 'd',
            (
                Some(
                    ObjectKind::Chair { .. }
                    | ObjectKind::Armchair { .. }
                    | ObjectKind::MeetingChair { .. },
                ),
                _,
            ) => 'h',
            (Some(ObjectKind::MeetingTable | ObjectKind::RoundTable), _) => 't',
            (Some(ObjectKind::GameTable), _) => 'g',
            (Some(ObjectKind::Tree), _) => 'a',
            (Some(ObjectKind::PhoneBooth { .. }), _) => 'b',
            (Some(ObjectKind::Sofa { .. } | ObjectKind::SoftSeat(_)), _) => 's',
            (Some(_), _) => 'o',
            (None, Some(room)) if room.door.inside == tile => 'D',
            (None, Some(_)) if places.iter().any(|place| place.by_the_window == tile) => 'w',
            (None, Some(_)) if places.iter().any(|place| place.visitor == tile) => 'v',
            (None, Some(room)) => match room.kind {
                RoomKind::Orchestrator => 'O',
                RoomKind::Implementer(_) => 'I',
                RoomKind::Review => 'R',
            },
            (None, None) if floor_of(scene, tile).is_some() => '.',
            (None, None) => ' ',
        }
    };
    let row = |y| {
        let letters: String = (0..scene.bounds.right())
            .map(|x| letter_of(Tile { x, y }))
            .collect();
        letters.trim_end().to_owned()
    };
    (0..scene.bounds.front())
        .map(row)
        .collect::<Vec<_>>()
        .join("\n")
}
