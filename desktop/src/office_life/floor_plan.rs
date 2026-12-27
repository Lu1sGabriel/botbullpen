//! Where each thing of the office is, on a grid of tiles, and how somebody walks from one desk to another.
//!
//! The rooms are along the two walls at the back, where the windows are, and the corridor passes in front of
//! them, in the shape of an L:
//!
//! ```text
//!   +------------+----------+----------+
//!   |orchestrator|  impl. 1 |  impl. 2 |  -> grows with the implementers
//!   +-------+--  +-------  -+-------  -+
//!   |review    corridor
//!   |       |  +-----------------------
//!   |       |  |
//!       | grows with the reviewers
//!       v
//! ```
//!
//! So the place of a role depends only on the role: who comes or goes never moves the others, and no room is
//! drawn in front of another one. The empty corner of the L is of everybody: see
//! [`common_area`](super::common_area). Inside of every room there is a free lane from the back to the front, and the door is
//! on it. That is why a path between two rooms, or from the street, is only a few fixed corners, without any search.

use std::cmp::Ordering;
use std::time::Duration;

use botbullpen::orchestration::Role;

use super::rhythm::STEP_TIME;
use super::street_plan::way_out_of_sight;

/// One square of the floor. `x` grows to the lower right of the screen and `y` to the lower left, so the tile
/// `(0, 0)` is the farthest one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tile {
    pub x: i32,
    pub y: i32,
}

/// A place on the floor, in tiles. A whole number is the center of a tile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridPoint {
    pub x: f64,
    pub y: f64,
}

/// Some tiles together, from the farthest one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridRect {
    pub x: i32,
    pub y: i32,
    /// Along `x`.
    pub width: i32,
    /// Along `y`.
    pub depth: i32,
}

/// Where somebody looks, or on which side of a tile something is, as it is seen on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// To smaller `x`: away from who looks at the screen, to the left.
    NorthWest,
    /// To smaller `y`: away, to the right.
    NorthEast,
    /// To larger `x`: closer, to the right.
    SouthEast,
    /// To larger `y`: closer, to the left.
    SouthWest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoomKind {
    Orchestrator,
    Implementer(usize),
    /// The only one for every reviewer, with a desk for each.
    Review,
}

/// A window in one of the two walls at the back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// The tiles along the wall below it.
    pub tiles: GridRect,
    /// On which side of these tiles the wall is.
    pub side: Direction,
}

/// The passage between a room and the corridor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Doorway {
    pub(super) inside: Tile,
    pub(super) side: Direction,
}

/// Everything of one role. Its tiles are never the ones of another role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) room: RoomKind,
    /// The whole room, or the part of a reviewer in the review room.
    pub(super) area: GridRect,
    /// The desk is on this tile, with the computer, and on the next one along `y`.
    pub(super) desk: Tile,
    pub(super) chair: Tile,
    /// Where who sits there looks to work.
    pub(super) desk_is_to_the: Direction,
    /// Where who waits stands, with a window to look at. In the review room that is some steps before it: closer, the
    /// desk or the low wall would be in the way.
    pub(super) by_the_window: Tile,
    /// Where a messenger stops, beside the chair or before the desk of the orchestrator.
    pub(super) visitor: Tile,
    /// Where a messenger looks there.
    pub(super) visitor_faces: Direction,
    /// For something tall, with nothing behind it.
    pub(super) corner: Tile,
    /// On which tile the lamp of the wall ends.
    pub(super) lamp: Tile,
    pub(super) window: Window,
    pub(super) doorway: Doorway,
    /// The `x` of the free lane.
    lane: i32,
    /// The `y` along which who sits goes to the lane. It is not the one of the visitor, who may be there already.
    way_from_the_chair: i32,
}

/// How deep the rooms at the back are, and how wide the review room is. The corridor starts here.
pub(super) const ROOM_DEPTH: i32 = 4;
pub(super) const CORRIDOR_WIDTH: i32 = 2;
/// Wider than the others, because the review room takes the front of its first tiles.
const ORCHESTRATOR_WIDTH: i32 = 6;
const IMPLEMENTER_WIDTH: i32 = 5;
/// The part of each reviewer.
const REVIEWER_DEPTH: i32 = 4;
/// The first `x` and `y` after its corner.
pub(super) const END_OF_THE_CORNER: i32 = ROOM_DEPTH + CORRIDOR_WIDTH;
/// Where people walk in the corridor.
const CORRIDOR_CORNER: Tile = Tile {
    x: ROOM_DEPTH,
    y: ROOM_DEPTH,
};
const REVIEW_DOORWAY: Doorway = Doorway {
    inside: Tile {
        x: ROOM_DEPTH - 1,
        y: ROOM_DEPTH + 1,
    },
    side: Direction::SouthEast,
};

impl Tile {
    /// Without anything between the two.
    pub(super) fn steps_from(self, other: Self) -> u32 {
        self.x.abs_diff(other.x) + self.y.abs_diff(other.y)
    }

    pub(crate) fn next_to(self, side: Direction) -> Self {
        let Self { x, y } = self;
        match side {
            Direction::NorthWest => Self { x: x - 1, y },
            Direction::NorthEast => Self { x, y: y - 1 },
            Direction::SouthEast => Self { x: x + 1, y },
            Direction::SouthWest => Self { x, y: y + 1 },
        }
    }
}

impl From<Tile> for GridPoint {
    fn from(tile: Tile) -> Self {
        Self {
            x: f64::from(tile.x),
            y: f64::from(tile.y),
        }
    }
}

impl GridPoint {
    /// The one below most of who is there.
    #[must_use]
    pub fn tile(self) -> Tile {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a place in the office is far from the limits"
        )]
        let nearest = |place: f64| place.round() as i32;
        Tile {
            x: nearest(self.x),
            y: nearest(self.y),
        }
    }
}

impl GridRect {
    /// The first `x` after it.
    #[must_use]
    pub fn right(self) -> i32 {
        self.x + self.width
    }

    /// The first `y` after it.
    #[must_use]
    pub fn front(self) -> i32 {
        self.y + self.depth
    }

    #[must_use]
    pub fn contains(self, tile: Tile) -> bool {
        (self.x..self.right()).contains(&tile.x) && (self.y..self.front()).contains(&tile.y)
    }
}

/// Where a role is, whatever the rest of the team.
pub(super) fn place_of(role: Role) -> Place {
    match role {
        Role::Orchestrator => room_of_the_orchestrator(),
        Role::Implementer(number) => private_room(
            RoomKind::Implementer(number),
            ORCHESTRATOR_WIDTH + IMPLEMENTER_WIDTH * index_of(number),
            IMPLEMENTER_WIDTH,
        ),
        Role::Reviewer(number) => review_desk(ROOM_DEPTH + REVIEWER_DEPTH * index_of(number)),
    }
}

/// The roles count from 1. The limit only keeps the multiplications above from an overflow.
fn index_of(number: usize) -> i32 {
    i32::try_from(number.saturating_sub(1)).map_or(i32::MAX / 16, |index| index.min(i32::MAX / 16))
}

/// Who plans the work receives people: the desk is between the chair and the door, with two chairs before it, and who sits
/// behind it looks at who comes in. At the wall, in the place of the desk of the others, there is only a cabinet.
fn room_of_the_orchestrator() -> Place {
    Place {
        by_the_window: Tile { x: 3, y: 0 },
        visitor: Tile { x: 2, y: 3 },
        visitor_faces: Direction::NorthEast,
        desk_is_to_the: Direction::SouthEast,
        lamp: Tile { x: 2, y: 0 },
        way_from_the_chair: ROOM_DEPTH - 1,
        ..private_room(RoomKind::Orchestrator, 0, ORCHESTRATOR_WIDTH)
    }
}

fn private_room(room: RoomKind, x: i32, width: i32) -> Place {
    let lane = x + width - 2;
    Place {
        room,
        area: GridRect {
            x,
            y: 0,
            width,
            depth: ROOM_DEPTH,
        },
        desk: Tile { x, y: 1 },
        chair: Tile { x: x + 1, y: 1 },
        desk_is_to_the: Direction::NorthWest,
        by_the_window: Tile { x: x + 2, y: 0 },
        visitor: Tile { x: x + 2, y: 1 },
        visitor_faces: Direction::NorthWest,
        corner: Tile {
            x: x + width - 1,
            y: 0,
        },
        lamp: Tile { x: x + 3, y: 0 },
        window: Window {
            tiles: GridRect {
                x: x + 1,
                y: 0,
                width: width - 1,
                depth: 1,
            },
            side: Direction::NorthEast,
        },
        doorway: Doorway {
            inside: Tile {
                x: lane,
                y: ROOM_DEPTH - 1,
            },
            side: Direction::SouthWest,
        },
        lane,
        way_from_the_chair: 2,
    }
}

fn review_desk(y: i32) -> Place {
    Place {
        room: RoomKind::Review,
        area: GridRect {
            x: 0,
            y,
            width: ROOM_DEPTH,
            depth: REVIEWER_DEPTH,
        },
        desk: Tile { x: 0, y: y + 1 },
        chair: Tile { x: 1, y: y + 1 },
        desk_is_to_the: Direction::NorthWest,
        // Farther than the desk, which would be behind who stands before it.
        by_the_window: Tile { x: 2, y },
        visitor: Tile { x: 2, y: y + 1 },
        visitor_faces: Direction::NorthWest,
        corner: Tile { x: 0, y },
        lamp: Tile { x: 0, y: y + 2 },
        window: Window {
            tiles: GridRect {
                x: 0,
                y: y + 1,
                width: 1,
                depth: REVIEWER_DEPTH - 1,
            },
            side: Direction::NorthWest,
        },
        doorway: REVIEW_DOORWAY,
        lane: ROOM_DEPTH - 1,
        way_from_the_chair: y + 2,
    }
}

/// The two arms of the corridor, as long as the rooms beside them. `right` is the end of the last room at the
/// back, and `front` the one of the review room, and none is before [`END_OF_THE_CORNER`].
pub(super) fn corridor(right: i32, front: i32) -> [GridRect; 2] {
    let Tile { x, y } = CORRIDOR_CORNER;
    [
        GridRect {
            x,
            y,
            width: right - x,
            depth: CORRIDOR_WIDTH,
        },
        GridRect {
            x,
            y: y + CORRIDOR_WIDTH,
            width: CORRIDOR_WIDTH,
            depth: front - y - CORRIDOR_WIDTH,
        },
    ]
}

/// The corners of a walk, each one in line with the one before.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Route(Vec<Corner>);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Corner {
    at: GridPoint,
    is_on_the_street: bool,
}

impl From<Tile> for Corner {
    fn from(tile: Tile) -> Self {
        Self {
            at: tile.into(),
            is_on_the_street: false,
        }
    }
}

impl Route {
    /// From a tile of one place to a tile of another.
    pub(super) fn between(from: (&Place, Tile), to: (&Place, Tile)) -> Self {
        let mut corners = Self::to_the_corridor(from.0, from.1).0;
        let mut way_in = Self::to_the_corridor(to.0, to.1).reversed().0;
        if from.0.room == to.0.room {
            // Only the lane, without going out and in again.
            corners.truncate(3);
            way_in.drain(..2);
        } else if let (Some(out), Some(into)) = (corners.last(), way_in.first())
            && out != into
            && direction(out.at, into.at).is_none()
        {
            corners.push(CORRIDOR_CORNER.into());
        }
        corners.append(&mut way_in);
        Self(corners)
    }

    /// Through the door and along the building, up to where nobody sees them anymore. The ones of the review room walk in
    /// the closer lane of the corridor, and the others in the farther one.
    pub(super) fn to_the_street(place: &Place, from: Tile, end_of_the_corridor: i32) -> Self {
        let mut route = Self::to_the_corridor(place, from);
        route.go_out_from(Tile {
            x: end_of_the_corridor - 1,
            y: place.doorway.inside.next_to(place.doorway.side).y,
        });
        route
    }

    fn go_out_from(&mut self, at_the_door: Tile) {
        self.0.push(at_the_door.into());
        let outside = way_out_of_sight(at_the_door.x + 1, at_the_door.y);
        self.0.extend(outside.map(|at| Corner {
            at,
            is_on_the_street: true,
        }));
    }

    /// The same way out of the building after rooms were added at the end of the corridor. The door never comes closer.
    pub(super) fn with_a_longer_corridor(mut self, end_of_the_corridor: i32) -> Self {
        self.0.retain(|corner| !corner.is_on_the_street);
        if let Some(door) = self.0.pop() {
            let Tile { x, y } = door.at.tile();
            self.go_out_from(Tile {
                x: x.max(end_of_the_corridor - 1),
                y,
            });
        }
        self
    }

    /// Always five corners, some of them maybe equal: the tile, the way to the lane, the lane, the door and the corridor.
    pub(super) fn to_the_corridor(place: &Place, from: Tile) -> Self {
        let Doorway { inside, side } = place.doorway;
        let on_the_lane = |y| Tile { x: place.lane, y };
        let way = if from == place.chair {
            place.way_from_the_chair
        } else {
            from.y
        };
        Self::from_tiles(&[
            from,
            Tile { y: way, ..from },
            on_the_lane(way),
            on_the_lane(inside.y),
            inside.next_to(side),
        ])
    }

    /// This one, and then the other one from there on.
    pub(super) fn then(mut self, mut other: Self) -> Self {
        self.0.append(&mut other.0);
        self
    }

    pub(super) fn from_tiles(tiles: &[Tile]) -> Self {
        Self(tiles.iter().copied().map(Corner::from).collect())
    }

    /// The tile where it ends.
    pub(super) fn last(&self) -> Option<Tile> {
        self.0.last().map(|corner| corner.at.tile())
    }

    /// Who comes back from the window has one more step to the chair, along the wall and then to the front.
    pub(super) fn end_at(&mut self, chair: Tile) {
        if let Some(last) = self.last().filter(|last| *last != chair) {
            self.0.push(Tile { x: chair.x, ..last }.into());
            self.0.push(chair.into());
        }
    }

    pub(super) fn reversed(mut self) -> Self {
        self.0.reverse();
        self
    }

    /// How long one tile of the building takes, so that all of them together do not take longer than that.
    pub(super) fn step_within(&self, longest: Duration) -> Duration {
        let tiles: f64 = self
            .legs()
            .filter(|leg| !leg.is_on_the_street)
            .map(|leg| leg.length)
            .sum();
        STEP_TIME.min(longest.div_f64(tiles.max(1.0)))
    }

    /// How long the way out takes up to the door.
    pub(super) fn time_to_the_door(&self, step: Duration) -> Duration {
        self.legs()
            .take_while(|leg| !leg.is_on_the_street)
            .map(|leg| leg.time(step))
            .sum()
    }

    /// `step` is the time for one tile of the building. On the street everybody has the usual pace.
    pub(super) fn time(&self, step: Duration) -> Duration {
        self.legs().map(|leg| leg.time(step)).sum()
    }

    /// Where somebody is after that time, and where they look. After the end they stay there.
    pub(super) fn after(&self, time: Duration, step: Duration) -> (GridPoint, Direction) {
        let mut left = time;
        let first = self.0.first().map(|corner| corner.at);
        let mut last = (
            first.unwrap_or(CORRIDOR_CORNER.into()),
            Direction::SouthEast,
        );
        for leg in self.legs() {
            let time = leg.time(step);
            last = (leg.at(left.div_duration_f64(time)), leg.direction);
            if left < time {
                break;
            }
            left -= time;
        }
        last
    }

    /// The straight parts that are not empty.
    fn legs(&self) -> impl Iterator<Item = Leg> {
        self.0.windows(2).filter_map(|pair| match pair {
            [from, to] => Some(Leg {
                from: from.at,
                to: to.at,
                length: (from.at.x - to.at.x).abs() + (from.at.y - to.at.y).abs(),
                direction: direction(from.at, to.at)?,
                is_on_the_street: from.is_on_the_street || to.is_on_the_street,
            }),
            _ => None,
        })
    }
}

/// A straight part of a walk.
struct Leg {
    from: GridPoint,
    to: GridPoint,
    /// In tiles.
    length: f64,
    direction: Direction,
    is_on_the_street: bool,
}

impl Leg {
    fn time(&self, step: Duration) -> Duration {
        let step = if self.is_on_the_street {
            STEP_TIME
        } else {
            step
        };
        step.mul_f64(self.length)
    }

    fn at(&self, part: f64) -> GridPoint {
        let part = part.min(1.0);
        let (from, to) = (self.from, self.to);
        GridPoint {
            x: from.x + (to.x - from.x) * part,
            y: from.y + (to.y - from.y) * part,
        }
    }
}

/// `None` when they are the same place, or not in line with each other.
fn direction(from: GridPoint, to: GridPoint) -> Option<Direction> {
    match (to.x.total_cmp(&from.x), to.y.total_cmp(&from.y)) {
        (Ordering::Greater, Ordering::Equal) => Some(Direction::SouthEast),
        (Ordering::Less, Ordering::Equal) => Some(Direction::NorthWest),
        (Ordering::Equal, Ordering::Greater) => Some(Direction::SouthWest),
        (Ordering::Equal, Ordering::Less) => Some(Direction::NorthEast),
        _ => None,
    }
}
