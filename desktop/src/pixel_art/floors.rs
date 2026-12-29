//! What people walk on: the floor of each kind of room, the color over it where something takes place, the lawn and the mat of
//! the entrance, and the side of the building below all of it.
//!
//! They have 64x32 pixels in each tile. A floor takes most of the screen, so it is calm: thin joints, and details that are
//! small, few and close to its color. A long part is a single picture, which starts on its first tile.

use std::ops::Range;

use super::PAIR;
use super::back_walls;
use super::canvas::Canvas;
use super::palette::{Ink, Material};
use super::rugs::rug;
use super::shapes::{canvas_for, cuboid, in_pixels, is_a_vein, length_of, paint_closer_side};
use super::shell::{FOUNDATION_HEIGHT, RoomLook, colors_of, scattered};
use crate::office_life::{AreaKind, Direction};
use crate::office_style::OfficeStyle;

/// The longest part of a floor or of a foundation, in tiles. Every pattern starts again after it.
pub(super) const LONGEST_PART: i32 = 6;
/// One side of a tile, in pixels.
const TILE: i32 = 32;
/// The same length as [`LONGEST_PART`], in pixels.
const PATTERN: i32 = LONGEST_PART * TILE;
/// The large slabs of concrete, and the parts of the foundation. Two of them are in a pattern.
const SLAB: i32 = PATTERN / 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ground {
    Room,
    /// Of the orchestrator: better than the one of the others.
    Orchestrator,
    Corridor,
    Common,
}

/// A part of the floor, up to [`LONGEST_PART`] on each side. `phase` is the place of its first tile in the pattern.
pub(super) fn floor(
    style: OfficeStyle,
    ground: Ground,
    (width, depth): (u8, u8),
    phase: (u8, u8),
) -> Canvas {
    let [a, b] = [width, depth].map(|tiles| in_pixels(&length_of(tiles)));
    let mut floor = canvas_for(a.clone(), b.clone(), 0..0);
    let [first_a, first_b] = [phase.0, phase.1].map(|tile| i32::from(tile) * TILE + TILE / 2);
    cuboid(a, b, 0..0).paint_top(&mut floor, |a, b| {
        let in_the_pattern = Spot {
            a: (a + first_a).rem_euclid(PATTERN),
            b: (b + first_b).rem_euclid(PATTERN),
        };
        Some(floor_ink(style, ground, in_the_pattern))
    });
    floor
}

/// One pixel of a floor, from the corner of the tile where the pattern starts.
#[derive(Clone, Copy)]
struct Spot {
    a: i32,
    b: i32,
}

impl Spot {
    /// Whether the tile is one of the dark ones of a chessboard.
    fn is_on_an_even_tile(self) -> bool {
        (self.a / TILE + self.b / TILE) % 2 == 0
    }

    fn in_the_tile(self) -> (i32, i32) {
        (self.a % TILE, self.b % TILE)
    }

    /// Across and along the pieces of a tile, when the ones of each tile are across the ones of the next one.
    fn turned_on_each_tile(self) -> (i32, i32) {
        let (in_a, in_b) = self.in_the_tile();
        if self.is_on_an_even_tile() {
            (in_a, in_b)
        } else {
            (in_b, in_a)
        }
    }

    /// Whether it is one of so many of each 997 pixels, without any order that can be seen.
    fn is_one_of(self, count: i32) -> bool {
        scattered(self.a, self.b) < count
    }
}

fn floor_ink(style: OfficeStyle, ground: Ground, spot: Spot) -> Ink {
    match (style, ground) {
        (OfficeStyle::Startup, Ground::Orchestrator) => parquet(Material::Oak, spot),
        (OfficeStyle::Corporate, Ground::Orchestrator) => parquet(Material::Walnut, spot),
        (OfficeStyle::GamerStudio, Ground::Orchestrator) => polished_stone(spot),
        (OfficeStyle::Startup, _) => slabs_of_concrete(spot),
        (OfficeStyle::Corporate, Ground::Corridor) => pale_tiles(spot),
        (OfficeStyle::Corporate, _) => {
            squares_with_lines((Material::Slate.base(), Material::Slate.shade()), spot)
        }
        (OfficeStyle::GamerStudio, Ground::Corridor) => dark_tiles(spot),
        (OfficeStyle::GamerStudio, Ground::Room) => rubber_mats(spot),
        (OfficeStyle::GamerStudio, Ground::Common) => dark_boards(spot),
    }
}

/// Polished, with a thin joint and some grains.
fn slabs_of_concrete(spot: Spot) -> Ink {
    let concrete = Material::Concrete;
    match (spot.a % SLAB, spot.b % SLAB) {
        (0, _) | (_, 0) => concrete.deep(),
        (1, _) | (_, 1) => concrete.light(),
        _ if spot.is_one_of(5) => concrete.shade(),
        _ if spot.is_one_of(11) => concrete.light(),
        _ => concrete.base(),
    }
}

fn pale_tiles(spot: Spot) -> Ink {
    let (in_a, in_b) = spot.in_the_tile();
    match () {
        () if in_a == TILE - 1 || in_b == TILE - 1 => Material::Fog.shade(),
        () if in_a == 0 || in_b == 0 || spot.is_one_of(7) => Material::Fog.light(),
        () => Material::Fog.base(),
    }
}

/// Squares of carpet, each one turned. Its lines have gaps, as the loops of a fabric.
fn squares_with_lines((fabric, line): (Ink, Ink), spot: Spot) -> Ink {
    let (across, along) = spot.turned_on_each_tile();
    let is_line = across % 4 == 3 && (along + across * 5) % 16 < 13;
    if is_line { line } else { fabric }
}

fn dark_tiles(spot: Spot) -> Ink {
    let (in_a, in_b) = spot.in_the_tile();
    match () {
        () if in_a == TILE - 1 || in_b == TILE - 1 => Material::Abyss.base(),
        () if in_a == 0 || in_b == 0 || spot.is_one_of(6) => Material::Dusk.deep(),
        () => Material::Abyss.light(),
    }
}

/// Soft squares that hold each other, each one with a tooth in the next ones.
fn rubber_mats(spot: Spot) -> Ink {
    const TOOTH: i32 = 4;
    let mat_at = |a: i32, b: i32| {
        let reach = |along: i32| {
            let is_tooth = (TILE / 2 - TOOTH..TILE / 2 + TOOTH).contains(&(along % TILE));
            if is_tooth { TOOTH } else { 0 }
        };
        ((a + reach(b)) / TILE, (b + reach(a)) / TILE)
    };
    let Spot { a, b } = spot;
    let mat = mat_at(a, b);
    match () {
        () if mat != mat_at(a + 1, b) || mat != mat_at(a, b + 1) => Material::Dusk.deep(),
        () if (mat.0 + mat.1) % 2 == 0 => Material::Dusk.shade(),
        () => Material::Dusk.base(),
    }
}

fn dark_boards(spot: Spot) -> Ink {
    const WIDTH: i32 = TILE / 2;
    const LENGTH: i32 = PATTERN / 2;
    let row = spot.b / WIDTH;
    let across = spot.b % WIDTH;
    // The ends of two rows are never side by side.
    let along = (spot.a + row * 40) % LENGTH;
    let is_joint = across == WIDTH - 1 || along == LENGTH - 1;
    if is_joint || is_a_vein(across, along + row * 23) {
        Material::Dusk.deep()
    } else {
        Material::Dusk.shade()
    }
}

/// Pieces of wood in fours, each four across the next ones.
fn parquet(wood: Material, spot: Spot) -> Ink {
    const PIECE: i32 = TILE / 4;
    let (across, along) = spot.turned_on_each_tile();
    let (piece, in_the_piece) = (across / PIECE, across % PIECE);
    let number = spot.a / TILE * 7 + spot.b / TILE * 13 + piece * 3;
    let is_vein = is_a_vein(in_the_piece, along + number * 11);
    match () {
        () if in_the_piece == PIECE - 1 || along == TILE - 1 => wood.deep(),
        () if (piece % 2 == 0) != is_vein => wood.base(),
        () => wood.shade(),
    }
}

/// Dark, with thin lines of gold and the reflections of the lamps.
fn polished_stone(spot: Spot) -> Ink {
    let (in_a, in_b) = spot.in_the_tile();
    let reflection = (spot.a - spot.b).rem_euclid(TILE);
    match () {
        () if in_a == TILE - 1 || in_b == TILE - 1 => Material::Mustard.deep(),
        () if reflection == 6 || (reflection == 10 && in_a + in_b < TILE) => Material::Ebony.base(),
        () if spot.is_on_an_even_tile() => Material::Ebony.shade(),
        () => Material::Ebony.deep(),
    }
}

/// What is over a part of the floor. People walk on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Carpet {
    /// Before the desk.
    Room(RoomLook),
    OfEverybody(AreaKind),
}

/// `None` in a style without that one.
pub(super) fn carpet(
    style: OfficeStyle,
    carpet: Carpet,
    (width, depth): (u8, u8),
) -> Option<Canvas> {
    let [a, b] = [width, depth].map(|tiles| in_pixels(&length_of(tiles)));
    if let Some(rug) = rug(style, carpet, (a.clone(), b.clone())) {
        return Some(rug);
    }
    if carpet == Carpet::OfEverybody(AreaKind::Garden) {
        return Some(lawn(style, (width, depth)));
    }
    let color = color_of_the_floor(style, carpet)?;
    let mut picture = canvas_for(a.clone(), b.clone(), 0..0);
    let first = (a.start, b.start);
    cuboid(a, b, 0..0).paint_top(&mut picture, |a, b| {
        let spot = Spot {
            a: a - first.0,
            b: b - first.1,
        };
        Some(match color {
            ColorOfTheFloor::Squares { dark, light } => {
                // Some loops of the fabric get another light.
                let is_dark = spot.is_on_an_even_tile() != spot.is_one_of(16);
                if is_dark { dark } else { light }
            }
            ColorOfTheFloor::Lines { fabric, line } => squares_with_lines((fabric, line), spot),
        })
    });
    Some(picture)
}

/// Squares of carpet that only tell where a part of the office is.
#[derive(Clone, Copy)]
enum ColorOfTheFloor {
    Squares { dark: Ink, light: Ink },
    Lines { fabric: Ink, line: Ink },
}

fn color_of_the_floor(style: OfficeStyle, carpet: Carpet) -> Option<ColorOfTheFloor> {
    let squares = |dark, light| Some(ColorOfTheFloor::Squares { dark, light });
    match (style, carpet) {
        (OfficeStyle::Startup, Carpet::Room(room)) => {
            let pale = colors_of(room).1;
            squares(pale.shade(), pale.base())
        }
        (OfficeStyle::Startup, Carpet::OfEverybody(AreaKind::Meeting)) => {
            squares(Material::Slate.base(), Material::Slate.light())
        }
        (OfficeStyle::Startup, Carpet::OfEverybody(AreaKind::Lounge)) => {
            squares(Material::Sage.shade(), Material::Sage.base())
        }
        (OfficeStyle::Startup, Carpet::OfEverybody(AreaKind::Talk)) => {
            squares(Material::Blush.shade(), Material::Blush.base())
        }
        (OfficeStyle::Corporate, Carpet::OfEverybody(AreaKind::Lounge)) => {
            Some(ColorOfTheFloor::Lines {
                fabric: Material::Navy.light(),
                line: Material::Navy.base(),
            })
        }
        _ => None,
    }
}

/// Low, for the plants, inside of a border.
fn lawn(style: OfficeStyle, (width, depth): (u8, u8)) -> Canvas {
    const BORDER: i32 = 4;
    // Free floor around it, for who walks beside it.
    let [a, b] = [width, depth].map(|tiles| {
        let whole = in_pixels(&length_of(tiles));
        whole.start + 6 * PAIR..whole.end - 6 * PAIR
    });
    let mut lawn = canvas_for(a.clone(), b.clone(), 0..0);
    let border = match style {
        OfficeStyle::Startup => Material::Birch,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Magenta,
    };
    cuboid(a.clone(), b.clone(), 0..0).paint_top(&mut lawn, |x, y| {
        let from_the_back = (x - a.start).min(y - b.start);
        let from_edge = from_the_back.min(a.end - 1 - x).min(b.end - 1 - y);
        Some(match from_edge {
            0 => border.deep(),
            1 => border.base(),
            _ if from_edge < BORDER => border.shade(),
            // The border is higher than the grass, and the light comes from the back.
            _ if from_the_back < BORDER + 2 => Material::Foliage.deep(),
            _ => blade_of_grass(x, y),
        })
    });
    lawn
}

/// Blades that stand: each one is two pixels wide and two high on the screen.
fn blade_of_grass(a: i32, b: i32) -> Ink {
    let grass = Material::Foliage;
    match scattered((a - b).div_euclid(2), (a + b).div_euclid(4)) {
        ..30 => grass.light(),
        30..150 => grass.shade(),
        _ => grass.base(),
    }
}

/// Inside, before the entrance, with the rail of the sliding doors.
pub(super) fn doormat(style: OfficeStyle) -> Canvas {
    let mut mat = canvas_for(-16..16, -16..48, 0..0);
    let (color, border) = match style {
        OfficeStyle::Startup => (Material::Lime, Material::Foliage),
        OfficeStyle::Corporate => (Material::Graphite, Material::Ebony),
        OfficeStyle::GamerStudio => (Material::Foam, Material::Cyan),
    };
    cuboid(12..16, -12..44, 0..0).paint_top(&mut mat, |a, _| {
        Some(match a {
            12 => Material::Steel.light(),
            15 => Material::Steel.shade(),
            _ => Material::Steel.deep(),
        })
    });
    let (a, b) = (-10..10, -6..38);
    cuboid(a.clone(), b.clone(), 0..0).paint_top(&mut mat, |x, y| {
        let from_edge = (x - a.start)
            .min(a.end - 1 - x)
            .min(y - b.start)
            .min(b.end - 1 - y);
        Some(match from_edge {
            0 => border.deep(),
            1 => border.shade(),
            // Ribs, for the dirt of the shoes.
            _ if y.rem_euclid(4) == 1 => color.shade(),
            _ => color.base(),
        })
    });
    mat
}

/// The side of the building that is seen below the floor, down to the ground.
pub(super) fn foundation(style: OfficeStyle, side: Direction, tiles: u8) -> Canvas {
    side_of_the_base(style, side, in_pixels(&length_of(tiles)))
}

/// The same below the end of a back wall, which is behind the first tile of that side.
pub(super) fn foot_of_a_wall(style: OfficeStyle, side: Direction) -> Canvas {
    side_of_the_base(style, side, back_walls::ACROSS)
}

fn side_of_the_base(style: OfficeStyle, side: Direction, along: Range<i32>) -> Canvas {
    /// One pixel into the ground, whose steps may be larger: what is below the building would be seen between them.
    const LOWEST: i32 = -FOUNDATION_HEIGHT * PAIR - 1;
    let across = TILE / 2 - PAIR..TILE / 2;
    let shape = if side == Direction::SouthWest {
        cuboid(along, across, LOWEST..0)
    } else {
        cuboid(across, along, LOWEST..0)
    };
    let mut edge = canvas_for(shape.a.clone(), shape.b.clone(), shape.h.clone());
    let material = match style {
        OfficeStyle::Startup => Material::Concrete,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Foam,
    };
    paint_closer_side(side, &shape, &mut edge, |along, h| {
        let in_the_slab = (along + TILE / 2).rem_euclid(SLAB);
        Some(match h {
            -1 => material.light(),
            -3..=-2 => material.base(),
            // Below the edge of the floor, which is a little farther out.
            -4 => material.deep(),
            LOWEST => material.line(),
            _ if in_the_slab == SLAB - 1 => material.deep(),
            _ if in_the_slab == 0 => material.base(),
            _ => material.shade(),
        })
    });
    edge
}
