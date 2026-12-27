//! The part of the office that belongs to everybody, in the empty corner of the L: a kitchenette, a meeting table, places
//! to sit, to play and to read.
//!
//! It is made of cells of the same size, one for each implementer to the right and one for each reviewer to the front, so
//! a larger office has more of them and never an empty middle. A smaller floor is not possible: each desk needs its part
//! of the walls at the back, for its window and for the plate over it.
//!
//! Nobody has to walk through it: the paths between two desks only use the corridor.

use super::floor_plan::{Direction, END_OF_THE_CORNER, GridRect, ROOM_DEPTH, Tile};
use super::furniture::{Object, ObjectKind};

/// How many tiles a cell has along `x` and along `y`: as many as a room of an implementer and the part of a reviewer.
const CELL_WIDTH: i32 = 5;
const CELL_DEPTH: i32 = 4;
/// Before the first cells there is a row of furniture that is used from the front, and a free one.
const FIRST_CELLS: i32 = END_OF_THE_CORNER + 2;
/// The office is never smaller than the corridor and one cell.
pub(super) const LEAST_WIDTH: i32 = END_OF_THE_CORNER + CELL_WIDTH;
pub(super) const LEAST_DEPTH: i32 = FIRST_CELLS + CELL_DEPTH;

/// What a cell is for. Each one has its own furniture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AreaKind {
    Meeting,
    Lounge,
    Games,
    Library,
    Cafe,
    /// Chairs before a board.
    Talk,
    Garden,
    /// To talk on the telephone without disturbing anybody.
    Booths,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub kind: AreaKind,
    pub tiles: GridRect,
}

/// The floor in front of the corridor, for an office that ends there.
pub(super) fn floor_of_the_common_area(width: i32, depth: i32) -> GridRect {
    GridRect {
        x: END_OF_THE_CORNER,
        y: END_OF_THE_CORNER,
        width: width - END_OF_THE_CORNER,
        depth: depth - END_OF_THE_CORNER,
    }
}

/// What is before the review room when it is shorter than the office: a place to wait.
pub(super) fn hall(end_of_the_reviewers: i32, depth: i32) -> Option<GridRect> {
    (end_of_the_reviewers < depth).then_some(GridRect {
        x: 0,
        y: end_of_the_reviewers,
        width: ROOM_DEPTH,
        depth: depth - end_of_the_reviewers,
    })
}

pub(super) fn areas(floor: GridRect) -> Vec<Area> {
    cells(floor)
        .map(|cell| Area {
            kind: cell.kind(),
            tiles: GridRect {
                x: cell.x,
                y: cell.y,
                width: CELL_WIDTH,
                depth: CELL_DEPTH,
            },
        })
        .collect()
}

/// Everything that stands on that floor and in the hall.
pub(super) fn furniture(floor: GridRect, hall: Option<GridRect>, is_dark: bool) -> Vec<Object> {
    let mut furniture = Vec::new();
    for cell in cells(floor) {
        if cell.row == 0 {
            furniture.extend(before_the_cells(cell, hall.is_none()));
        }
        furniture.extend(match cell.kind() {
            AreaKind::Meeting => meeting(cell),
            AreaKind::Lounge => lounge(cell),
            AreaKind::Games => games(cell),
            AreaKind::Library => library(cell, is_dark),
            AreaKind::Cafe => cafe(cell),
            AreaKind::Talk => talk(cell),
            AreaKind::Garden => garden(cell),
            AreaKind::Booths => booths(cell),
        });
    }
    furniture.extend(hall.into_iter().flat_map(waiting));
    furniture
}

#[derive(Debug, Clone, Copy)]
struct Cell {
    /// Counted from the corner of the corridor.
    column: i32,
    row: i32,
    /// The farthest tile.
    x: i32,
    y: i32,
}

impl Cell {
    /// It depends only on the place, so a larger team changes nothing of what is already there. Each row starts three
    /// kinds after the one before it: two of the same kind are never side by side.
    fn kind(self) -> AreaKind {
        const KINDS: [AreaKind; 8] = [
            AreaKind::Meeting,
            AreaKind::Lounge,
            AreaKind::Games,
            AreaKind::Library,
            AreaKind::Cafe,
            AreaKind::Talk,
            AreaKind::Garden,
            AreaKind::Booths,
        ];
        let number = usize::try_from(self.column + 3 * self.row).unwrap_or(0);
        KINDS[number % KINDS.len()]
    }
}

fn cells(floor: GridRect) -> impl Iterator<Item = Cell> {
    let columns = floor.width / CELL_WIDTH;
    let rows = (floor.front() - FIRST_CELLS) / CELL_DEPTH;
    (0..columns).flat_map(move |column| {
        (0..rows).map(move |row| Cell {
            column,
            row,
            x: floor.x + CELL_WIDTH * column,
            y: FIRST_CELLS + CELL_DEPTH * row,
        })
    })
}

fn at(x: i32, y: i32, kind: ObjectKind) -> Object {
    Object {
        kind,
        tile: Tile { x, y },
    }
}

fn chair(x: i32, y: i32, facing: Direction, number: u8) -> Object {
    at(x, y, ObjectKind::MeetingChair { facing, number })
}

/// The row beside the corridor. People walk right behind it, so what is on its first tiles is low.
fn before_the_cells(cell: Cell, has_curio: bool) -> Vec<Object> {
    let (x, near, far) = (cell.x, END_OF_THE_CORNER + 1, END_OF_THE_CORNER);
    let facing = Direction::SouthWest;
    // Two boards in a line, or a sofa behind a high shelf, would be of no use to anybody.
    match cell.column % 8 {
        0 | 4 => vec![
            at(x + 1, far, ObjectKind::WaterCooler),
            at(x + 2, far, ObjectKind::Kitchenette),
        ],
        3 => vec![
            at(x + 1, near, ObjectKind::Plant),
            at(x + 4, near, ObjectKind::Plant),
        ],
        5 => vec![
            at(x, near, ObjectKind::Plant),
            at(x + 3, near, ObjectKind::Storage { facing }),
            at(x + 4, near, ObjectKind::Storage { facing }),
        ],
        2 | 6 => vec![
            at(x + 1, near, ObjectKind::Storage { facing }),
            at(x + 2, near, ObjectKind::Storage { facing }),
            at(x + 3, near, ObjectKind::Plant),
        ],
        7 => vec![
            at(x + 1, near, ObjectKind::Sofa { facing }),
            at(x + 3, near, ObjectKind::Plant),
        ],
        _ => {
            let mut row = vec![
                at(x + 1, near, ObjectKind::StandingBoard),
                at(x + 4, far, ObjectKind::Plant),
            ];
            if has_curio && cell.column == 1 {
                row.push(at(x + 4, near, ObjectKind::Curio { facing }));
            }
            row
        }
    }
}

/// A table for five, with a free tile at each end.
fn meeting(cell: Cell) -> Vec<Object> {
    let Cell { x, y, .. } = cell;
    let (behind, before) = (Direction::SouthWest, Direction::NorthEast);
    vec![
        chair(x + 1, y + 1, behind, 0),
        chair(x + 2, y + 1, behind, 1),
        chair(x + 3, y + 1, behind, 2),
        at(x + 1, y + 2, ObjectKind::MeetingTable),
        chair(x + 1, y + 3, before, 1),
        chair(x + 3, y + 3, before, 3),
    ]
}

fn lounge(cell: Cell) -> Vec<Object> {
    let Cell { x, y, .. } = cell;
    let facing = Direction::SouthWest;
    vec![
        at(x, y + 1, ObjectKind::SoftSeat(0)),
        at(x + 1, y + 1, ObjectKind::Sofa { facing }),
        at(x + 2, y + 3, ObjectKind::LowTable),
        at(x + 3, y + 3, ObjectKind::SoftSeat(1)),
        at(x + 4, y + 1, ObjectKind::Planter),
    ]
}

fn games(cell: Cell) -> Vec<Object> {
    let Cell { x, y, .. } = cell;
    vec![
        at(x + 1, y + 1, ObjectKind::GameTable),
        at(x, y + 3, ObjectKind::Plant),
        at(x + 4, y + 3, ObjectKind::SoftSeat(1)),
    ]
}

/// The shelves are away from the corridor, for them to hide nobody there.
fn library(cell: Cell, is_dark: bool) -> Vec<Object> {
    let Cell { x, y, .. } = cell;
    let shelf = ObjectKind::Storage {
        facing: Direction::SouthWest,
    };
    vec![
        at(x + 2, y + 1, shelf),
        at(x + 3, y + 1, shelf),
        at(x + 4, y + 1, shelf),
        at(x + 1, y + 3, ObjectKind::SoftSeat(0)),
        at(x + 2, y + 3, ObjectKind::StandingLight { is_on: is_dark }),
        at(x + 3, y + 3, ObjectKind::SoftSeat(1)),
    ]
}

/// Two small tables for two.
fn cafe(cell: Cell) -> Vec<Object> {
    let Cell { x, y, .. } = cell;
    let table = |x, y, number| {
        [
            chair(x, y, Direction::SouthEast, number),
            at(x + 1, y, ObjectKind::RoundTable),
            chair(x + 2, y, Direction::NorthWest, number + 1),
        ]
    };
    let mut cafe = Vec::from(table(x, y + 1, 0));
    cafe.extend(table(x + 2, y + 3, 1));
    // Low: the small table of a lounge may be right behind it, and would seem to stand on the leaves of a plant.
    cafe.push(at(x + 4, y + 1, ObjectKind::SoftSeat(0)));
    cafe
}

/// Two rows that look to a board, with a way between the chairs.
fn talk(cell: Cell) -> Vec<Object> {
    let Cell { x, y, .. } = cell;
    let to_the_board = Direction::NorthEast;
    vec![
        at(x + 1, y, ObjectKind::StandingBoard),
        chair(x + 1, y + 2, to_the_board, 0),
        chair(x + 3, y + 2, to_the_board, 1),
        chair(x + 1, y + 3, to_the_board, 2),
        chair(x + 3, y + 3, to_the_board, 3),
    ]
}

/// The tree is away from the corridor, for it to hide nobody there.
fn garden(cell: Cell) -> Vec<Object> {
    let Cell { x, y, .. } = cell;
    vec![
        at(x, y + 1, ObjectKind::Planter),
        at(x + 3, y + 1, ObjectKind::Tree),
        at(x + 2, y + 3, ObjectKind::SoftSeat(1)),
        at(x + 4, y + 3, ObjectKind::SoftSeat(0)),
    ]
}

fn booths(cell: Cell) -> Vec<Object> {
    let Cell { x, y, .. } = cell;
    let facing = Direction::SouthWest;
    vec![
        at(x + 3, y + 1, ObjectKind::PhoneBooth { facing }),
        at(x + 4, y + 1, ObjectKind::PhoneBooth { facing }),
        at(x + 1, y + 1, ObjectKind::Plant),
        chair(x, y + 3, Direction::SouthEast, 1),
        at(x + 1, y + 3, ObjectKind::RoundTable),
        chair(x + 2, y + 3, Direction::NorthWest, 3),
    ]
}

/// Along the outer wall, so nothing of it hides anybody.
fn waiting(hall: GridRect) -> [Object; 2] {
    let GridRect { x, y, .. } = hall;
    let facing = Direction::SouthEast;
    [
        at(x, y, ObjectKind::Sofa { facing }),
        // Some of them are longer than their tile.
        at(x, y + 3, ObjectKind::Curio { facing }),
    ]
}
