//! Where somebody can have a break in the part of the office that belongs to everybody, and how they get there.
//!
//! Nothing is written down for each piece of furniture of each office: the places come from the furniture itself, so a new
//! thing with a front, or a new chair, is used by somebody without anything else.

use std::collections::{HashSet, VecDeque};

use super::floor_plan::{Direction, GridRect, Route, Tile};
use super::furniture::{Object, ObjectKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Spot {
    pub(super) at: Tile,
    /// Where they look.
    pub(super) facing: Direction,
    pub(super) pastime: Pastime,
    /// The free tile beside the chair, from where they sit down. Of who stands it is the same one.
    beside: Tile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pastime {
    Sit,
    /// Takes one from the machine, and drinks it there.
    Coffee,
    /// Looks at it, or plays.
    Look,
}

/// The free tiles of the corridor and of the common area that somebody can get to. Nothing is between two of them that touch
/// each other.
pub(super) struct OpenFloor {
    /// How many tiles each row has.
    width: i32,
    /// Row after row, from the tile `(0, 0)`.
    is_free: Vec<bool>,
}

/// In the place of the steps to a tile that nobody gets to.
const NO_WAY: u32 = u32::MAX;

const SIDES: [Direction; 4] = [
    Direction::NorthWest,
    Direction::NorthEast,
    Direction::SouthEast,
    Direction::SouthWest,
];

impl OpenFloor {
    pub(super) fn of(corridor: [GridRect; 2], common_area: GridRect, furniture: &[Object]) -> Self {
        let [one, other] = corridor;
        let parts = [one, other, common_area];
        let width = parts.map(GridRect::right).into_iter().fold(0, i32::max);
        let depth = parts.map(GridRect::front).into_iter().fold(0, i32::max);
        let mut floor = Self {
            width,
            is_free: vec![false; usize::try_from(width * depth).unwrap_or_default()],
        };
        for tile in parts.into_iter().flat_map(tiles_of) {
            floor.set(tile, true);
        }
        for object in furniture {
            for tile in tiles_of(object.kind.tiles_from(object.tile)) {
                floor.set(tile, false);
            }
        }
        // Between chairs, tables and walls there may be a free tile that nobody gets to.
        let start = Tile { x: one.x, y: one.y };
        let steps = floor.steps_to(start, None);
        floor.is_free = steps.into_iter().map(|count| count != NO_WAY).collect();
        floor
    }

    fn index(&self, Tile { x, y }: Tile) -> Option<usize> {
        if !(0..self.width).contains(&x) {
            return None;
        }
        usize::try_from(y * self.width + x).ok()
    }

    fn set(&mut self, tile: Tile, is_free: bool) {
        if let Some(place) = self
            .index(tile)
            .and_then(|index| self.is_free.get_mut(index))
        {
            *place = is_free;
        }
    }

    fn contains(&self, tile: Tile) -> bool {
        self.index(tile)
            .and_then(|index| self.is_free.get(index))
            .is_some_and(|is_free| *is_free)
    }

    /// Every place for a break, in the order of the furniture.
    pub(super) fn spots(&self, furniture: &[Object]) -> Vec<Spot> {
        let mut taken = HashSet::new();
        let trees: Vec<Tile> = furniture
            .iter()
            .filter(|object| object.kind == ObjectKind::Tree)
            .map(|tree| tree.tile)
            .collect();
        furniture
            .iter()
            .flat_map(|object| match object.kind {
                // From one of its sides: nobody climbs over the back, and a table is before it.
                ObjectKind::MeetingChair { facing, .. } => {
                    let sides = SIDES.into_iter().filter(|side| is_across(*side, facing));
                    vec![self.seat(object.tile, facing, sides)]
                }
                ObjectKind::Sofa { facing } => {
                    vec![self.seat(object.tile, facing, [facing])]
                }
                // It has no back, so who sits there looks to where there is space.
                ObjectKind::SoftSeat(_) => {
                    let sides = [Direction::SouthEast, Direction::SouthWest];
                    let to_the_space = sides
                        .into_iter()
                        .find_map(|side| self.seat(object.tile, side, [side]));
                    vec![to_the_space]
                }
                ObjectKind::Kitchenette => {
                    vec![self.before(object.tile, Direction::SouthWest, Pastime::Coffee)]
                }
                ObjectKind::WaterCooler | ObjectKind::StandingBoard | ObjectKind::Tree => {
                    vec![self.before(object.tile, Direction::SouthWest, Pastime::Look)]
                }
                ObjectKind::Curio { facing } | ObjectKind::Storage { facing } => {
                    vec![self.before(object.tile, facing, Pastime::Look)]
                }
                // One at each side of it, in the middle.
                ObjectKind::GameTable => {
                    let table = object.kind.tiles_from(object.tile);
                    let (farther, x) = (object.tile.y, object.tile.x + 1);
                    let closer = table.front() - 1;
                    vec![
                        self.before(Tile { x, y: farther }, Direction::NorthEast, Pastime::Look),
                        self.before(Tile { x, y: closer }, Direction::SouthWest, Pastime::Look),
                    ]
                }
                _ => Vec::new(),
            })
            .flatten()
            .filter(|spot| !is_behind_a_tree(spot.at, &trees))
            // Two things may have the same tile before them.
            .filter(|spot| taken.insert(spot.at))
            .collect()
    }

    /// `None` when nobody gets there from any of these sides.
    fn seat(
        &self,
        at: Tile,
        facing: Direction,
        sides: impl IntoIterator<Item = Direction>,
    ) -> Option<Spot> {
        let beside = sides
            .into_iter()
            .map(|side| at.next_to(side))
            .find(|tile| self.contains(*tile))?;
        Some(Spot {
            at,
            facing,
            pastime: Pastime::Sit,
            beside,
        })
    }

    /// On that side of a thing, looking at it.
    fn before(&self, thing: Tile, side: Direction, pastime: Pastime) -> Option<Spot> {
        let at = thing.next_to(side);
        self.contains(at).then_some(Spot {
            at,
            facing: opposite(side),
            pastime,
            beside: at,
        })
    }

    /// One of the shortest ways to a spot, with few corners. `None` when furniture is all around it.
    pub(super) fn way_to(&self, from: Tile, spot: &Spot) -> Option<Route> {
        let mut tiles = self.way(from, spot.beside)?;
        if spot.at != spot.beside {
            tiles.push(spot.at);
        }
        Some(Route::from_tiles(&tiles))
    }

    /// From the desk of somebody to a spot starts with the way to the corridor, and this is the rest.
    pub(super) fn way(&self, from: Tile, to: Tile) -> Option<Vec<Tile>> {
        let steps = self.steps_to(to, Some(from));
        let steps_of = |tile| self.index(tile).and_then(|index| steps.get(index)).copied();
        let mut left = steps_of(from).filter(|count| *count != NO_WAY)?;
        let mut way = vec![from];
        let mut tile = from;
        let mut ahead = None;
        while left > 0 {
            left -= 1;
            // Straight on, if that is as short as to turn.
            let side = ahead
                .into_iter()
                .chain(SIDES)
                .find(|side| steps_of(tile.next_to(*side)) == Some(left))?;
            ahead = Some(side);
            tile = tile.next_to(side);
            way.push(tile);
        }
        Some(way)
    }

    /// How far each tile is from that one, in the order of the floor. It looks at each tile once, from the closest one, and
    /// stops at `from`: every tile of a way from there already has its number.
    fn steps_to(&self, to: Tile, from: Option<Tile>) -> Vec<u32> {
        let mut steps = vec![NO_WAY; self.is_free.len()];
        let mut next = VecDeque::new();
        let mut reach = |tile: Tile, count, next: &mut VecDeque<(Tile, u32)>| {
            if self.contains(tile)
                && let Some(place) = self.index(tile).and_then(|index| steps.get_mut(index))
                && *place == NO_WAY
            {
                *place = count;
                next.push_back((tile, count));
            }
        };
        reach(to, 0, &mut next);
        while let Some((tile, count)) = next.pop_front() {
            if Some(tile) == from {
                break;
            }
            for side in SIDES {
                reach(tile.next_to(side), count + 1, &mut next);
            }
        }
        steps
    }
}

/// It is the only thing here that is higher than a person, and the user looks for who is there.
fn is_behind_a_tree(at: Tile, trees: &[Tile]) -> bool {
    trees
        .iter()
        .map(|tree| (tree.x - at.x, tree.y - at.y))
        .any(|(x, y)| (0..=3).contains(&x) && (0..=3).contains(&y) && (x - y).abs() <= 1)
}

fn tiles_of(rect: GridRect) -> impl Iterator<Item = Tile> {
    (rect.y..rect.front()).flat_map(move |y| (rect.x..rect.right()).map(move |x| Tile { x, y }))
}

fn is_across(one: Direction, other: Direction) -> bool {
    one != other && one != opposite(other)
}

fn opposite(side: Direction) -> Direction {
    match side {
        Direction::NorthWest => Direction::SouthEast,
        Direction::NorthEast => Direction::SouthWest,
        Direction::SouthEast => Direction::NorthWest,
        Direction::SouthWest => Direction::NorthEast,
    }
}
