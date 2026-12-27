//! Where somebody can have a break in the part of the office that belongs to everybody, and how they get there.
//!
//! Nothing is written down for each piece of furniture of each office: the places come from the furniture itself, so a new
//! thing with a front, or a new chair, is used by somebody without anything else.

use std::collections::{HashMap, HashSet, VecDeque};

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
pub(super) struct OpenFloor(HashSet<Tile>);

const SIDES: [Direction; 4] = [
    Direction::NorthWest,
    Direction::NorthEast,
    Direction::SouthEast,
    Direction::SouthWest,
];

impl OpenFloor {
    pub(super) fn of(corridor: [GridRect; 2], common_area: GridRect, furniture: &[Object]) -> Self {
        let [one, other] = corridor;
        let mut free: HashSet<Tile> = [one, other, common_area]
            .into_iter()
            .flat_map(tiles_of)
            .collect();
        for object in furniture {
            for tile in tiles_of(object.kind.tiles_from(object.tile)) {
                free.remove(&tile);
            }
        }
        // Between chairs, tables and walls there may be a free tile that nobody gets to.
        let start = Tile { x: one.x, y: one.y };
        Self(Self(free).steps_to(start).into_keys().collect())
    }

    /// Every place for a break, in the order of the furniture.
    pub(super) fn spots(&self, furniture: &[Object]) -> Vec<Spot> {
        let mut taken = HashSet::new();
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
                        .filter_map(|side| self.seat(object.tile, side, [side]))
                        .next();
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
            .filter(|spot| !is_behind_a_tree(spot.at, furniture))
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
            .find(|tile| self.0.contains(tile))?;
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
        self.0.contains(&at).then_some(Spot {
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
        Some(Route::from_tiles(tiles))
    }

    /// From the desk of somebody to a spot starts with the way to the corridor, and this is the rest.
    pub(super) fn way(&self, from: Tile, to: Tile) -> Option<Vec<Tile>> {
        let steps = self.steps_to(to);
        let mut left = *steps.get(&from)?;
        let mut way = vec![from];
        let mut tile = from;
        let mut ahead = None;
        while left > 0 {
            left -= 1;
            // Straight on, if that is as short as to turn.
            let side = ahead
                .into_iter()
                .chain(SIDES)
                .find(|side| steps.get(&tile.next_to(*side)) == Some(&left))?;
            ahead = Some(side);
            tile = tile.next_to(side);
            way.push(tile);
        }
        Some(way)
    }

    /// How far every tile is from that one. It looks at each tile once.
    fn steps_to(&self, to: Tile) -> HashMap<Tile, u32> {
        let mut steps = HashMap::new();
        if !self.0.contains(&to) {
            return steps;
        }
        steps.insert(to, 0);
        let mut next = VecDeque::from([(to, 0)]);
        while let Some((tile, count)) = next.pop_front() {
            for side in SIDES {
                let beside = tile.next_to(side);
                if self.0.contains(&beside) && !steps.contains_key(&beside) {
                    steps.insert(beside, count + 1);
                    next.push_back((beside, count + 1));
                }
            }
        }
        steps
    }
}

/// It is the only thing here that is higher than a person, and the user looks for who is there.
fn is_behind_a_tree(at: Tile, furniture: &[Object]) -> bool {
    furniture
        .iter()
        .filter(|object| object.kind == ObjectKind::Tree)
        .map(|tree| (tree.tile.x - at.x, tree.tile.y - at.y))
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
