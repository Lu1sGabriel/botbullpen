//! The shell of the rooms, tile by tile, so that a room of any size needs only a few images. Each room has its own
//! colors: warm for the orchestrator and the review, and a cold one for each implementer.

use super::canvas::{Canvas, PixelImage};
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use super::street::FOUNDATION_HEIGHT;
use crate::office_life::{Direction, GridRect, RoomKind, Tile};

/// A little more than a person, for the windows to be large.
pub(super) const BACK_WALL_HEIGHT: i32 = 56;
/// Low enough to hide nothing behind it.
pub(super) const LOW_WALL_HEIGHT: i32 = 12;
const DOOR_HEIGHT: i32 = 23;
const POST_HEIGHT: i32 = 25;
const WALL_THICKNESS: i32 = 4;
const FLOOR_THICKNESS: i32 = FOUNDATION_HEIGHT;
/// The opening of a window, from the floor.
const SILL: i32 = 16;
const WINDOW_TOP: i32 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackWallPart {
    Plain,
    /// One tile of a window, which is as wide as its tiles.
    Window {
        /// Of the tiles of the window, the closest one to the corner of the office.
        is_first: bool,
        is_last: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ground {
    Room,
    Corridor,
}

/// The ones on the wall of one implementer after the other.
const IMPLEMENTER_WALLS: [(Material, Material); 4] = [
    (Material::Mist, Material::Ocean),
    (Material::Sage, Material::Foliage),
    (Material::Lavender, Material::Berry),
    (Material::Aqua, Material::Lagoon),
];

/// The colors of a room: the wall and the rug.
fn colors_of(room: RoomKind) -> (Material, Material) {
    match room {
        RoomKind::Orchestrator => (Material::Blush, Material::Plum),
        RoomKind::Implementer(number) => {
            IMPLEMENTER_WALLS[number.saturating_sub(1) % IMPLEMENTER_WALLS.len()]
        }
        RoomKind::Review => (Material::Butter, Material::Clay),
    }
}

/// After how many tiles along `x` and along `y` the boards of the floor are the same again.
pub const TILES_OF_THE_BOARDS: (i32, i32) = (6, 8);

/// The floor of one tile. The boards of neighbors are not the same, but they repeat after
/// [`TILES_OF_THE_BOARDS`].
#[must_use]
pub fn floor_tile(ground: Ground, tile: Tile) -> PixelImage {
    let mut floor = Canvas::new(32, 17, (16, 8));
    let ink_of = match ground {
        Ground::Room => wooden_board,
        Ground::Corridor => stone_slab,
    };
    square(0).paint_top(&mut floor, |a, b| {
        Some(ink_of(a + 8 + tile.x * 16, b + 8 + tile.y * 16))
    });
    floor.into_image()
}

/// All of the tile, on the floor.
fn square(margin: i32) -> IsoBox {
    IsoBox {
        a: margin - 8..8 - margin,
        b: margin - 8..8 - margin,
        h: 0..0,
    }
}

fn wooden_board(along: i32, across: i32) -> Ink {
    let oak = Material::Oak;
    let board = across.div_euclid(4);
    let shifted = along + board * 15;
    let piece = shifted.div_euclid(24) * 5 + board * 3;
    match piece.rem_euclid(4) {
        _ if across.rem_euclid(4) == 3 || shifted.rem_euclid(24) == 0 => oak.deep(),
        0 => oak.shade(),
        1 if across.rem_euclid(4) == 0 => oak.light(),
        _ => oak.base(),
    }
}

/// Large slabs, two tones like a board of chess, but calm.
fn stone_slab(along: i32, across: i32) -> Ink {
    let stone = Material::Stone;
    let is_dark = (along.div_euclid(16) + across.div_euclid(16)) % 2 == 0;
    match (along.rem_euclid(16), across.rem_euclid(16)) {
        (15, _) | (_, 15) => stone.deep(),
        (0, _) | (_, 0) => stone.light(),
        _ if is_dark => stone.shade(),
        _ => stone.base(),
    }
}

/// The thickness of the floor, where the office ends.
#[must_use]
pub fn floor_edge(side: Direction) -> PixelImage {
    let mut edge = Canvas::new(32, 32, (16, 8));
    let slab = IsoBox {
        h: -FLOOR_THICKNESS..0,
        ..square(0)
    };
    let ink_of = |h: i32| match h {
        -1 => Material::Walnut.light(),
        -4..=-2 => Material::Walnut.base(),
        _ => Material::Walnut.line(),
    };
    if side == Direction::SouthWest {
        slab.paint_left(&mut edge, |_, h| Some(ink_of(h)));
    } else {
        slab.paint_right(&mut edge, |_, h| Some(ink_of(h).darker()));
    }
    edge.into_image()
}

/// Over the floor of somebody who needs the user, so that this part is found at a glance. `borders` tells whether it ends
/// at each side of the tile, from the upper left one in the direction of a clock.
#[must_use]
pub fn highlighted_floor(borders: [bool; 4]) -> PixelImage {
    /// Wide enough to be seen behind the low walls.
    const BORDER: i32 = 3;
    let mut floor = Canvas::new(32, 17, (16, 8));
    square(0).paint_top(&mut floor, |a, b| {
        let from_side = [a + 8, b + 8, 7 - a, 7 - b];
        let is_border = |distance: i32| {
            borders
                .iter()
                .zip(from_side)
                .any(|(is_border, from_side)| *is_border && from_side == distance)
        };
        Some(if (0..BORDER).any(is_border) {
            Material::Glow.shade()
        } else if (a + b) % 4 == 0 {
            Material::Halo.shade()
        } else {
            Material::Halo.light()
        })
    });
    floor.into_image()
}

/// The rug of a room. It is only a drawing on the floor, and people walk over it. It goes on [`rug_tile`].
#[must_use]
pub fn rug(room: RoomKind) -> PixelImage {
    let mut rug = Canvas::new(106, 58, (48, 11));
    let (_, color) = colors_of(room);
    match room {
        RoomKind::Orchestrator => framed_rug(&mut rug, color),
        RoomKind::Implementer(_) => round_rug(&mut rug, color),
        RoomKind::Review => striped_rug(&mut rug, color),
    }
    rug.into_image()
}

/// Where the rug of a room goes, or of the part of a reviewer.
#[must_use]
pub fn rug_tile(room: RoomKind, area: GridRect) -> Tile {
    let (x, y) = match room {
        RoomKind::Orchestrator | RoomKind::Implementer(_) => (2, 1),
        RoomKind::Review => (2, 0),
    };
    Tile {
        x: area.x + x,
        y: area.y + y,
    }
}

/// Three tiles along `x` and two along `y`, with a fringe at the short sides.
fn framed_rug(rug: &mut Canvas, color: Material) {
    let (long, short) = (-4..36, -5..21);
    let shape = IsoBox {
        a: long.clone(),
        b: short.clone(),
        h: 0..0,
    };
    shape.paint_top(rug, |a, b| {
        let from_side = (b - short.start).min(short.end - 1 - b);
        let from_end = (a - long.start).min(long.end - 1 - a);
        let from_middle = (b - 8).abs() * 2 + (a - 16).abs();
        Some(match from_side.min(from_end) {
            0 if from_end == 0 && b % 2 == 0 => return None,
            0 if from_end == 0 => Material::Linen.shade(),
            2 => Material::Mustard.base(),
            0..=3 => color.shade(),
            _ if from_middle <= 6 => Material::Mustard.base(),
            _ if from_middle <= 12 => Material::Coral.base(),
            _ if from_middle <= 14 => color.light(),
            _ => color.base(),
        })
    });
}

/// Rings around the middle of four tiles.
fn round_rug(rug: &mut Canvas, color: Material) {
    let shape = IsoBox {
        a: -8..24,
        b: -8..24,
        h: 0..0,
    };
    shape.paint_top(rug, |a, b| {
        // Twice the distance, for the middle to be between two pixels.
        let (da, db) = (2 * a - 15, 2 * b - 15);
        Some(match da * da + db * db {
            0..=60 => Material::Linen.base(),
            61..=260 => color.base(),
            261..=360 => Material::Linen.shade(),
            361..=620 => color.shade(),
            621..=780 => color.deep(),
            _ => return None,
        })
    });
}

/// A long one, in front of the desk of a reviewer.
fn striped_rug(rug: &mut Canvas, color: Material) {
    let shape = IsoBox {
        a: -6..7,
        b: 0..40,
        h: 0..0,
    };
    shape.paint_top(rug, |a, b| {
        Some(match b % 10 {
            _ if (b == 0 || b == 39) && a % 2 == 0 => return None,
            _ if a == -6 || a == 6 => color.deep(),
            0 | 1 => Material::Linen.base(),
            4 | 5 => Material::Mustard.base(),
            _ => color.base(),
        })
    });
}

/// The wall behind one tile. In the opening of a window nothing is drawn, only the glass: what is behind it is seen.
#[must_use]
pub fn back_wall(room: RoomKind, side: Direction, part: BackWallPart) -> PixelImage {
    let mut wall = wall_canvas();
    let (color, _) = colors_of(room);
    if side == Direction::NorthWest {
        let shape = left_wall();
        shape.paint_top(&mut wall, |a, _| Some(cap(a - shape.a.start)));
        shape.paint_right(&mut wall, |b, h| {
            wall_pixel(color, part, b + 8, h).map(Ink::darker)
        });
    } else {
        let shape = IsoBox {
            a: -8..8,
            b: -8 - WALL_THICKNESS..-8,
            h: 0..BACK_WALL_HEIGHT,
        };
        shape.paint_top(&mut wall, |_, b| Some(cap(b - shape.b.start)));
        shape.paint_left(&mut wall, |a, h| wall_pixel(color, part, a + 8, h));
    }
    wall.into_image()
}

pub(super) fn wall_canvas() -> Canvas {
    Canvas::new(40, 82, (20, 70))
}

/// The wall at the back on the left side of the office.
pub(super) fn left_wall() -> IsoBox {
    IsoBox {
        a: -8 - WALL_THICKNESS..-8,
        b: -8..8,
        h: 0..BACK_WALL_HEIGHT,
    }
}

/// Where the two walls at the back meet. It goes on the farthest tile.
#[must_use]
pub fn wall_corner() -> PixelImage {
    let mut corner = wall_canvas();
    let start = -8 - WALL_THICKNESS;
    let post = IsoBox {
        a: start..-8,
        b: start..-8,
        h: 0..BACK_WALL_HEIGHT,
    };
    post.paint_top(&mut corner, |a, b| Some(cap((a - start).min(b - start))));
    corner.into_image()
}

fn cap(from_outside: i32) -> Ink {
    if from_outside == 0 {
        Material::Trim.line()
    } else {
        Material::Trim.light()
    }
}

/// `along` goes from 0 to 15, from the corner of the office. `None` is the open window.
pub(super) fn wall_pixel(color: Material, part: BackWallPart, along: i32, h: i32) -> Option<Ink> {
    if let BackWallPart::Window { is_first, is_last } = part {
        let start = if is_first { 2 } else { 0 };
        let end = if is_last { 14 } else { 16 };
        if (start..end).contains(&along) && (SILL..WINDOW_TOP).contains(&h) {
            // The frame is only at the ends of the whole window, so its sides count from there.
            return window_pixel(along - start, end - along, h);
        }
        let is_frame = (SILL - 2..WINDOW_TOP + 2).contains(&h);
        if is_frame && h == SILL - 1 {
            return Some(Material::Trim.light());
        }
        if is_frame {
            return Some(Material::Trim.base());
        }
    }
    Some(match h {
        0 => Material::Trim.line(),
        1..=3 => Material::Trim.base(),
        4 | 13 => Material::Trim.light(),
        5..=12 if along % 4 == 1 => color.deep(),
        5..=12 => color.shade(),
        _ if h >= BACK_WALL_HEIGHT - 2 => Material::Trim.shade(),
        _ if along % 8 == 3 && h % 8 == 2 => color.shade(),
        _ => color.base(),
    })
}

/// The thickness of the wall, the thin bars, and the reflections of the glass.
fn window_pixel(from_start: i32, to_end: i32, h: i32) -> Option<Ink> {
    let trim = Material::Trim;
    if from_start < 2 {
        Some(trim.shade())
    } else if h < SILL + 2 {
        Some(trim.light())
    } else if to_end == 1 || h == WINDOW_TOP - 11 {
        Some(trim.base())
    } else if h == WINDOW_TOP - 1 {
        Some(trim.deep())
    } else if (h - from_start * 2).rem_euclid(34) < 4 {
        Some(Material::Glass.shade())
    } else {
        None
    }
}

/// The wall at the front of a room or between two of them, over the edge of its tile. The room is the one that sees
/// the painted side.
#[must_use]
pub fn low_wall(room: RoomKind, side: Direction) -> PixelImage {
    if side == Direction::SouthWest {
        low_box(room, -8..8, 6..10)
    } else {
        low_box(room, 6..10, -8..8)
    }
}

/// Closes the corner of the two low walls that are at the front of a tile.
#[must_use]
pub fn low_wall_corner(room: RoomKind) -> PixelImage {
    low_box(room, 6..10, 6..10)
}

fn low_box(room: RoomKind, a: std::ops::Range<i32>, b: std::ops::Range<i32>) -> PixelImage {
    let mut wall = Canvas::new(40, 32, (20, 16));
    let (color, _) = colors_of(room);
    let shape = IsoBox {
        a,
        b,
        h: 0..LOW_WALL_HEIGHT,
    };
    let ink_of = |h: i32| match h {
        0 => Material::Trim.line(),
        1..=2 => Material::Trim.base(),
        _ => color.base(),
    };
    shape.paint_top(&mut wall, |_, _| Some(Material::Trim.light()));
    shape.paint_left(&mut wall, |_, h| Some(ink_of(h)));
    shape.paint_right(&mut wall, |_, h| Some(ink_of(h).darker()));
    wall.into_image()
}

/// The two images of a door. It is low like the walls beside it, and so it never hides a desk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoorPicture {
    /// The open leaf, inside of the room. It goes before who is on the tile.
    pub behind: Option<PixelImage>,
    /// The posts, and the closed leaf with its padlock. It goes where a low wall would go.
    pub front: PixelImage,
}

/// On that edge of its tile.
#[must_use]
pub fn door(side: Direction, is_locked: bool) -> DoorPicture {
    let mut front = door_canvas();
    let is_left = side == Direction::SouthWest;
    let post = |start: i32| {
        let (along, across) = (start..start + 3, 6..10);
        let h = 0..POST_HEIGHT;
        if is_left {
            IsoBox {
                a: along,
                b: across,
                h,
            }
        } else {
            IsoBox {
                a: across,
                b: along,
                h,
            }
        }
    };
    post(-8).paint(&mut front, Material::Trim);
    if is_locked {
        let leaf = if is_left {
            leaf(-5..5, 7..9)
        } else {
            leaf(7..9, -5..5)
        };
        paint_leaf(&leaf, &mut front);
    }
    post(5).paint(&mut front, Material::Trim);
    front.outline();
    if is_locked {
        let x = if is_left { -8 } else { 8 };
        front.put(&padlock(&front, (x, -4)), false);
    }
    let behind = (!is_locked).then(|| {
        let mut open = door_canvas();
        let leaf = if is_left {
            leaf(-8..-6, -5..6)
        } else {
            leaf(-5..6, -8..-6)
        };
        paint_leaf(&leaf, &mut open);
        open.outline();
        open.into_image()
    });
    DoorPicture {
        behind,
        front: front.into_image(),
    }
}

fn door_canvas() -> Canvas {
    Canvas::new(40, 48, (20, 33))
}

fn leaf(a: std::ops::Range<i32>, b: std::ops::Range<i32>) -> IsoBox {
    IsoBox {
        a,
        b,
        h: 1..DOOR_HEIGHT,
    }
}

/// Two panels of wood.
fn paint_leaf(leaf: &IsoBox, canvas: &mut Canvas) {
    let wood = Material::Oak;
    let ink_of = |h: i32| {
        if h % 10 == 2 || h % 10 == 1 {
            wood.shade()
        } else {
            wood.base()
        }
    };
    leaf.paint_top(canvas, |_, _| Some(wood.light()));
    leaf.paint_left(canvas, |_, h| Some(ink_of(h)));
    leaf.paint_right(canvas, |_, h| Some(ink_of(h).darker()));
}

/// The one of a reviewer who has to wait for the week to end, while the others of the same room go on. It goes on the
/// tile of the desk, and hangs on the drawers: over the desk it would hide the screen or the lamp.
#[must_use]
pub fn padlock_of_the_desk() -> PixelImage {
    let canvas = Canvas::new(32, 40, (36, 24));
    padlock(&canvas, (-20, 6)).into_image()
}

/// Its lower middle is there. The keyhole tells what it is at the smallest size.
fn padlock(like: &Canvas, (x, y): (i32, i32)) -> Canvas {
    const PADLOCK: [&str; 14] = [
        "...ssssss...",
        "..ssssssss..",
        "..ss....ss..",
        "..ss....ss..",
        "..ss....ss..",
        "bbbbbbbbbbbb",
        "bbbbbbbbbbbb",
        "bbbbbkkbbbbb",
        "bbbbkkkkbbbb",
        "bbbbbkkbbbbb",
        "bbbbbkkbbbbb",
        "bbbbbkkbbbbb",
        "bbbbbbbbbbbb",
        ".bbbbbbbbbb.",
    ];
    let mut padlock = like.another();
    padlock.grid(&PADLOCK, (x - 6, y - 14), |letter| match letter {
        's' => Some(Material::Steel.base()),
        'b' => Some(Material::Mustard.base()),
        'k' => Some(Material::Mustard.line()),
        _ => None,
    });
    padlock.light_from_upper_left();
    padlock.outline();
    padlock
}

/// Boxes and a cone, for the middle of a room that is being built: its furniture appears around them.
#[must_use]
pub fn building_site() -> PixelImage {
    let mut site = Canvas::new(48, 48, (24, 36));
    let paper = Material::Oak;
    let boxes = [
        IsoBox {
            a: -7..5,
            b: -7..5,
            h: 0..11,
        },
        IsoBox {
            a: -6..3,
            b: -6..3,
            h: 11..19,
        },
    ];
    for shape in boxes {
        let mut cardboard = site.another();
        shape.paint(&mut cardboard, paper);
        // The tape over the middle.
        let middle = i32::midpoint(shape.b.start, shape.b.end);
        shape.paint_top(&mut cardboard, |_, b| {
            ((b - middle).abs() <= 1).then(|| Material::Paper.light())
        });
        shape.paint_right(&mut cardboard, |b, h| {
            ((b - middle).abs() <= 1 && h > shape.h.end - 5).then(|| Material::Paper.shade())
        });
        site.put(&cardboard, true);
    }
    let mut cone = site.another();
    cone.grid(
        &[
            "...cc...", "...cc...", "..cccc..", "..wwww..", "..wwww..", ".cccccc.", ".wwwwww.",
            ".cccccc.", "cccccccc", "CCCCCCCC",
        ],
        (7, -5),
        |letter| match letter {
            'c' => Some(Material::Coral.base()),
            'C' => Some(Material::Coral.deep()),
            'w' => Some(Material::Paper.base()),
            _ => None,
        },
    );
    cone.light_from_upper_left();
    site.put(&cone, true);
    site.outline();
    site.into_image()
}
