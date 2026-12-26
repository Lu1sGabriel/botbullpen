//! The building: the walls at the back with their windows, the glass between two rooms, the doors, the floors, and the
//! low foundation on which all of it stands.
//!
//! A long part is a single picture, which starts on its first tile. It is found by its look and its length, so rooms of
//! the same kind have the same one.

use std::ops::Range;

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::palette::{Ink, Material, Tone};
use super::shapes::{Art, add_box, canvas_for, cuboid, cycle, length_of, paint_sides};
use super::signs::padlock;
use crate::office_life::{AreaKind, Direction, RoomKind};
use crate::office_style::OfficeStyle;

/// How high the walls at the back are.
const WALL_HEIGHT: i32 = 56;
/// Of what is before a room or between two of them: higher, it would hide the desk behind it.
const PARTITION_HEIGHT: i32 = 21;
const DOOR_HEIGHT: i32 = 24;
/// From the floor of the office down to the ground of the street.
pub const FOUNDATION_HEIGHT: i32 = 5;
/// The longest part of a floor or of a foundation, in tiles. Every pattern repeats inside of it.
pub(super) const LONGEST_PART: i32 = 6;

/// The colors of a room. After the fourth implementer they start again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoomLook {
    Orchestrator,
    Implementer(u8),
    Review,
    /// Of nobody: the part before the review room.
    Hall,
}

impl RoomLook {
    const IMPLEMENTERS: usize = 4;
}

impl From<RoomKind> for RoomLook {
    fn from(room: RoomKind) -> Self {
        match room {
            RoomKind::Orchestrator => Self::Orchestrator,
            RoomKind::Implementer(number) => {
                let look = number.saturating_sub(1) % Self::IMPLEMENTERS;
                Self::Implementer(u8::try_from(look).unwrap_or_default())
            }
            RoomKind::Review => Self::Review,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ground {
    Room,
    /// Of the orchestrator: better than the one of the others.
    Orchestrator,
    Corridor,
    Common,
}

/// The strong color of a room, and the pale one of its carpet.
fn colors_of(room: RoomLook) -> (Material, Material) {
    match room {
        RoomLook::Orchestrator => (Material::Plum, Material::Lavender),
        RoomLook::Implementer(look) => cycle(
            &[
                (Material::Ocean, Material::Mist),
                (Material::Mint, Material::Sage),
                (Material::Tangerine, Material::Blush),
                (Material::Lagoon, Material::Aqua),
            ],
            i32::from(look),
        ),
        RoomLook::Review => (Material::Mustard, Material::Butter),
        RoomLook::Hall => (Material::Coral, Material::Stone),
    }
}

/// The tube of light of a room in the studio of games, and the light around it.
pub(super) fn neon_of(room: RoomLook) -> (Material, Material) {
    match room {
        RoomLook::Orchestrator => (Material::Glow, Material::Halo),
        RoomLook::Implementer(0 | 2) | RoomLook::Hall => (Material::Cyan, Material::CyanLight),
        _ => (Material::Magenta, Material::MagentaLight),
    }
}

fn opening(style: OfficeStyle) -> Range<i32> {
    match style {
        OfficeStyle::Startup | OfficeStyle::Corporate => 14..48,
        OfficeStyle::GamerStudio => 17..44,
    }
}

/// Where the glass is along a wall of that length. The first tile of a room never has any, and there the wall is free for
/// something that hangs on it.
pub(super) fn glass(style: OfficeStyle, side: Direction, length: i32) -> Range<i32> {
    match (style, side) {
        (OfficeStyle::Startup, Direction::NorthEast) => 28..length - 5,
        (OfficeStyle::Corporate, Direction::NorthEast) => 18..length - 1,
        (OfficeStyle::GamerStudio, Direction::NorthEast) => 26..length - 20,
        (OfficeStyle::Startup, _) => 16..length - 4,
        (OfficeStyle::Corporate, _) => 16..length - 1,
        (OfficeStyle::GamerStudio, _) => 18..length - 10,
    }
}

/// The wall at the back of a room or of the hall. It goes on its first tile.
pub(super) fn back_wall(
    style: OfficeStyle,
    room: RoomLook,
    side: Direction,
    tiles: u8,
    has_window: bool,
) -> Art {
    let along = length_of(tiles);
    let start = along.start;
    let glass = has_window.then(|| glass(style, side, along.end - start));
    let is_left = side == Direction::NorthWest;
    let thickness = -12..-8;
    let (a, b) = if is_left {
        (thickness, along)
    } else {
        (along, thickness)
    };
    let mut wall = canvas_for(a.clone(), b.clone(), 0..WALL_HEIGHT);
    let shape = cuboid(a, b, 0..WALL_HEIGHT);
    let (inner_cap, outer_cap) = cap_of_the_wall(style);
    shape.paint_top(&mut wall, |a, b| {
        let across = if is_left { a } else { b };
        Some(if across == -12 { outer_cap } else { inner_cap })
    });
    let ink_of = |along, h| wall_ink(style, room, glass.clone(), along, h);
    if is_left {
        shape.paint_right(&mut wall, |b, h| {
            let ink = ink_of(b - start, h)?;
            let gives_light = matches!(
                ink.material,
                Material::Cyan | Material::Magenta | Material::Glow
            );
            Some(if gives_light { ink } else { ink.darker() })
        });
    } else {
        shape.paint_left(&mut wall, |a, h| ink_of(a - start, h));
    }
    if style != OfficeStyle::GamerStudio {
        return wall.into();
    }
    let mut light = wall.another();
    let light_of = |along: i32, h| {
        let is_open = glass.as_ref().is_some_and(|glass| glass.contains(&along))
            && opening(style).contains(&h);
        if is_open {
            None
        } else {
            light_of_the_tube(room, h)
        }
    };
    if is_left {
        shape.paint_right(&mut light, |b, h| light_of(b - start, h));
    } else {
        shape.paint_left(&mut light, |a, h| light_of(a - start, h));
    }
    Art::with_glow(wall, light)
}

/// The inner and the outer side of the top of a wall.
fn cap_of_the_wall(style: OfficeStyle) -> (Ink, Ink) {
    let material = match style {
        OfficeStyle::Startup => Material::Concrete,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Abyss,
    };
    (material.light(), material.line())
}

/// Where the two walls meet.
pub(super) fn wall_corner(style: OfficeStyle) -> Canvas {
    let mut corner = canvas_for(-12..-8, -12..-8, 0..WALL_HEIGHT);
    let (inner, outer) = cap_of_the_wall(style);
    let shape = cuboid(-12..-8, -12..-8, 0..WALL_HEIGHT);
    shape.paint_top(&mut corner, |a, b| {
        Some(if a == -12 || b == -12 { outer } else { inner })
    });
    corner
}

/// A tube along the top, and what it does to the wall below it.
fn light_of_the_tube(room: RoomLook, h: i32) -> Option<Ink> {
    let (tube, shine) = neon_of(room);
    match h {
        53 => Some(tube.light()),
        52 => Some(tube.base()),
        48..=51 => Some(shine.shade()),
        43..=47 => Some(shine.deep()),
        36..=42 => Some(shine.line()),
        _ => None,
    }
}

/// `None` where the city is seen.
fn wall_ink(
    style: OfficeStyle,
    room: RoomLook,
    glass: Option<Range<i32>>,
    along: i32,
    h: i32,
) -> Option<Ink> {
    let opening = opening(style);
    if let Some(glass) = &glass
        && glass.contains(&along)
        && opening.contains(&h)
    {
        return window_ink(style, along - glass.start, glass.end - glass.start, h);
    }
    if room == RoomLook::Orchestrator {
        return Some(wall_of_the_orchestrator(style, along, h));
    }
    let (color, _) = colors_of(room);
    Some(match style {
        OfficeStyle::Startup => startup_wall(color, glass, along, h),
        OfficeStyle::Corporate => corporate_wall(color, glass, along, h),
        OfficeStyle::GamerStudio => gamer_wall(room, glass, along, h),
    })
}

/// Wood up to the ceiling, or up to the windows, and lines of gold.
fn wall_of_the_orchestrator(style: OfficeStyle, along: i32, h: i32) -> Ink {
    let gold = Material::Mustard;
    match style {
        OfficeStyle::Startup => {
            let wood = Material::Walnut;
            match (h, along % 5) {
                (0..=1, _) => wood.line(),
                (13, _) => wood.light(),
                (..13, 4) => wood.deep(),
                (..13, 0) => wood.light(),
                (..13, _) => wood.base(),
                _ => Material::Plum.base(),
            }
        }
        // Raised panels, two rows of them.
        OfficeStyle::Corporate => {
            let wood = Material::Walnut;
            let across = along % 20;
            let up = if h < 25 { h - 3 } else { h - 27 };
            let last = if h < 25 { 20 } else { 21 };
            let is_groove = across == 2 || across == 18 || up == 0 || up == last;
            let is_panel = (2..=18).contains(&across) && (0..=last).contains(&up);
            match h {
                0..=1 => wood.line(),
                25 | 50 => gold.base(),
                51.. => wood.deep(),
                _ if is_panel && is_groove => wood.deep(),
                _ if is_panel => wood.base(),
                _ => wood.shade(),
            }
        }
        OfficeStyle::GamerStudio => match h {
            0..=1 => Material::Plum.line(),
            52..=53 => neon_of(RoomLook::Orchestrator).0.base(),
            15 | 47 => gold.shade(),
            _ if along % 20 == 19 => Material::Plum.deep(),
            _ if along % 20 == 0 => Material::Plum.base(),
            // Light enough for dark hair to be seen before it.
            _ => Material::Plum.shade(),
        },
    }
}

/// White, with one part in the color of the room.
fn startup_wall(color: Material, glass: Option<Range<i32>>, along: i32, h: i32) -> Ink {
    let sill = opening(OfficeStyle::Startup).start;
    let end_of_the_color = glass.map(|glass| glass.start - 4);
    match (h, end_of_the_color) {
        (0..=1, _) => Material::Concrete.deep(),
        (_, Some(end)) if along < end => color.base(),
        (_, Some(end)) if h == sill - 1 && along >= end + 4 => Material::Chalk.shade(),
        _ => Material::Chalk.base(),
    }
}

/// Panels with a rail, and a line in the color of the room.
fn corporate_wall(color: Material, glass: Option<Range<i32>>, along: i32, h: i32) -> Ink {
    let has_line = glass.is_none_or(|glass| {
        if along < glass.start {
            glass.start > 17
        } else {
            along - glass.end > 3
        }
    });
    match h {
        0..=1 => Material::Graphite.deep(),
        50..=51 => Material::Graphite.light(),
        52.. => Material::Graphite.base(),
        30 => Material::Fog.deep(),
        29 => Material::Fog.light(),
        _ if along == 0 => Material::Fog.deep(),
        22..=24 if has_line => color.base(),
        _ if along % 20 == 19 => Material::Fog.shade(),
        _ => Material::Fog.base(),
    }
}

/// Dark, with foam against the noise: small pyramids.
fn gamer_wall(room: RoomLook, glass: Option<Range<i32>>, along: i32, h: i32) -> Ink {
    let has_foam = along % 60 > 1
        && glass.is_none_or(|glass| {
            (along < glass.start - 3 && glass.start < 26) || along >= glass.end + 3
        });
    match h {
        0..=1 => Material::Foam.deep(),
        52..=53 => neon_of(room).0.base(),
        51 | 54.. => Material::Foam.shade(),
        20..=47 if has_foam => {
            let (across, up) = ((along - 2).rem_euclid(9), (h - 20).rem_euclid(9));
            let (across, up) = (across - 4, up - 4);
            match () {
                () if across == 4 || up == 4 => Material::Foam.line(),
                () if up > across.abs() => Material::Foam.light(),
                () if -up > across.abs() => Material::Foam.deep(),
                () if across < 0 => Material::Foam.base(),
                () => Material::Foam.shade(),
            }
        }
        _ => Material::Abyss.base(),
    }
}

/// The bars and the reflections. `along` counts from the start of the glass.
fn window_ink(style: OfficeStyle, along: i32, length: i32, h: i32) -> Option<Ink> {
    let opening = opening(style);
    let (sill, top) = (opening.start, opening.end);
    let glare =
        |every: i32| ((h - along * 2).rem_euclid(every) < 4).then(|| Material::Glass.shade());
    match style {
        OfficeStyle::Startup => {
            let pane = length / (length / 17).max(1);
            let is_a_bar = along == 0
                || along == length - 1
                || (along % pane == 0 && along < length - 4)
                || h == sill
                || h == top - 1
                || h == top - 10;
            if is_a_bar {
                Some(Material::Ebony.base())
            } else {
                glare(38)
            }
        }
        OfficeStyle::Corporate => {
            let pane = length / (length / 20).max(1);
            let in_the_pane = along % pane;
            if in_the_pane < 2 || along >= length - 2 || h == sill {
                return Some(if in_the_pane == 1 {
                    Material::Graphite.light()
                } else {
                    Material::Graphite.shade()
                });
            }
            // Blinds, each one as somebody left it.
            let blind = cycle(&[7, 7, 14, 7, 10], (along / pane) * 3 + length);
            match h - (top - blind) {
                0 => Some(Material::Fog.deep()),
                1.. if h % 3 == 0 => Some(Material::Fog.shade()),
                1.. => Some(Material::Fog.light()),
                _ => glare(44),
            }
        }
        OfficeStyle::GamerStudio => {
            let is_frame = along < 2 || along >= length - 2 || h < sill + 2 || h >= top - 2;
            match () {
                () if h == sill + 1 => Some(Material::Foam.light()),
                () if is_frame || along % 24 == 0 => Some(Material::Foam.base()),
                () => glare(40),
            }
        }
    }
}

/// A part of the floor, up to [`LONGEST_PART`] on each side. `phase` is the place of its first tile in the pattern.
pub(super) fn floor(
    style: OfficeStyle,
    ground: Ground,
    (width, depth): (u8, u8),
    phase: (u8, u8),
) -> Canvas {
    let (a, b) = (length_of(width), length_of(depth));
    let mut floor = canvas_for(a.clone(), b.clone(), 0..0);
    let (first_a, first_b) = (i32::from(phase.0) * 16 + 8, i32::from(phase.1) * 16 + 8);
    cuboid(a, b, 0..0).paint_top(&mut floor, |a, b| {
        Some(floor_ink(style, ground, a + first_a, b + first_b))
    });
    floor
}

/// The numbers count from the corner of a tile where the pattern starts.
fn floor_ink(style: OfficeStyle, ground: Ground, a: i32, b: i32) -> Ink {
    let is_even = (a.div_euclid(16) + b.div_euclid(16)).rem_euclid(2) == 0;
    let (in_a, in_b) = (a.rem_euclid(16), b.rem_euclid(16));
    let is_end = in_a == 15 || in_b == 15;
    let is_start = in_a == 0 || in_b == 0;
    match (style, ground) {
        (_, Ground::Orchestrator) => floor_of_the_orchestrator(style, a, b),
        // Large slabs, with some grains.
        (OfficeStyle::Startup, _) => match (a.rem_euclid(48), b.rem_euclid(48)) {
            (0, _) | (_, 0) => Material::Concrete.deep(),
            (1, _) | (_, 1) => Material::Concrete.light(),
            _ if grain(a.rem_euclid(96), b.rem_euclid(96)) => Material::Concrete.shade(),
            _ => Material::Concrete.base(),
        },
        (OfficeStyle::Corporate, Ground::Corridor) => match () {
            () if is_end => Material::Fog.shade(),
            () if is_start => Material::Fog.light(),
            () => Material::Fog.base(),
        },
        // Squares of carpet, each one turned.
        (OfficeStyle::Corporate, _) => {
            let line = if is_even { in_a } else { in_b };
            if line % 4 == 3 {
                Material::Slate.shade()
            } else {
                Material::Slate.base()
            }
        }
        (OfficeStyle::GamerStudio, Ground::Corridor) => match () {
            () if is_end => Material::Abyss.base(),
            () if is_start => Material::Dusk.deep(),
            () => Material::Abyss.light(),
        },
        (OfficeStyle::GamerStudio, Ground::Room) => match () {
            () if is_end => Material::Dusk.deep(),
            () if is_even => Material::Dusk.shade(),
            () => Material::Dusk.base(),
        },
        // Boards of dark wood.
        (OfficeStyle::GamerStudio, Ground::Common) => {
            let row = b.div_euclid(8);
            if in_b % 8 == 7 || (a + row * 8).rem_euclid(16) == 15 {
                Material::Dusk.deep()
            } else {
                Material::Dusk.shade()
            }
        }
    }
}

/// Pieces of wood in pairs, each pair across the next one, or polished stone.
fn floor_of_the_orchestrator(style: OfficeStyle, a: i32, b: i32) -> Ink {
    let is_even = (a.div_euclid(16) + b.div_euclid(16)).rem_euclid(2) == 0;
    let (in_a, in_b) = (a.rem_euclid(16), b.rem_euclid(16));
    let (across, along) = if is_even { (in_a, in_b) } else { (in_b, in_a) };
    let wood = match style {
        OfficeStyle::Startup => Material::Oak,
        OfficeStyle::Corporate => Material::Walnut,
        OfficeStyle::GamerStudio => {
            let stone = if is_even {
                Material::Ebony.shade()
            } else {
                Material::Ebony.deep()
            };
            return match () {
                () if in_a == 15 || in_b == 15 => Material::Mustard.deep(),
                () if (a - b).rem_euclid(16) == 3 => Material::Ebony.base(),
                () => stone,
            };
        }
    };
    match (across % 4, across / 4) {
        (3, _) => wood.deep(),
        _ if along == 15 => wood.deep(),
        (_, 0 | 2) => wood.base(),
        _ => wood.shade(),
    }
}

/// Without any order that can be seen.
fn grain(a: i32, b: i32) -> bool {
    (a.wrapping_mul(7349) ^ b.wrapping_mul(9151))
        .wrapping_mul(2749)
        .rem_euclid(997)
        < 4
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
    let (a, b) = (length_of(width), length_of(depth));
    let (last_a, last_b) = (a.end - 1, b.end - 1);
    let mut picture = canvas_for(a.clone(), b.clone(), 0..0);
    let ink_of = |a: i32, b: i32| {
        let is_even = ((a + 8) / 16 + (b + 8) / 16) % 2 == 0;
        let is_edge =
            |width: i32| a + 8 < width || b + 8 < width || a > last_a - width || b > last_b - width;
        let squares = |dark: Ink, light: Ink| Some(if is_even { dark } else { light });
        match (style, carpet) {
            // A thick rug with a border of gold.
            (_, Carpet::Room(RoomLook::Orchestrator)) => match () {
                () if is_edge(3) => None,
                () if is_edge(5) => Some(Material::Plum.deep()),
                () if is_edge(7) => Some(Material::Mustard.base()),
                () if (a + b).rem_euclid(12) == 0 && (a - b).rem_euclid(12) == 0 => {
                    Some(Material::Mustard.shade())
                }
                () => Some(Material::Plum.shade()),
            },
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
            (OfficeStyle::Startup, Carpet::OfEverybody(AreaKind::Library)) => match () {
                () if is_edge(8) => None,
                () if is_edge(10) => Some(Material::Butter.shade()),
                () => Some(Material::Butter.base()),
            },
            (OfficeStyle::Startup, Carpet::OfEverybody(AreaKind::Talk)) => {
                squares(Material::Blush.shade(), Material::Blush.base())
            }
            (OfficeStyle::Corporate, Carpet::OfEverybody(AreaKind::Library)) => match () {
                () if is_edge(8) => None,
                () if is_edge(10) => Some(Material::Slate.base()),
                () => Some(Material::Slate.shade()),
            },
            // A low lawn, for the plants.
            (_, Carpet::OfEverybody(AreaKind::Garden)) => match () {
                () if is_edge(6) => None,
                () if is_edge(8) => Some(border_of_the_lawn(style)),
                () => Some(lawn(a, b)),
            },
            (OfficeStyle::GamerStudio, Carpet::OfEverybody(AreaKind::Games)) => match () {
                () if is_edge(3) => None,
                () if is_edge(5) => Some(Material::Cyan.deep()),
                () if (a * 2 + b).rem_euclid(16) == 0 => Some(Material::Navy.deep()),
                () => Some(Material::Navy.line()),
            },
            (OfficeStyle::Corporate, Carpet::OfEverybody(AreaKind::Lounge)) => {
                let line = if is_even { a + 8 } else { b + 8 };
                Some(if line % 4 == 3 {
                    Material::Navy.base()
                } else {
                    Material::Navy.light()
                })
            }
            // A line of the color of its lights.
            (OfficeStyle::GamerStudio, Carpet::OfEverybody(AreaKind::Lounge)) => match () {
                () if is_edge(3) => None,
                () if is_edge(5) => Some(Material::Magenta.deep()),
                () if (a + b) % 8 == 0 || (a - b) % 8 == 0 => Some(Material::Plum.deep()),
                () => Some(Material::Plum.line()),
            },
            _ => None,
        }
    };
    cuboid(a, b, 0..0).paint_top(&mut picture, ink_of);
    let is_empty = picture
        .positions()
        .all(|(x, y)| picture.get(x, y).is_none());
    (!is_empty).then_some(picture)
}

fn border_of_the_lawn(style: OfficeStyle) -> Ink {
    match style {
        OfficeStyle::Startup => Material::Birch.shade(),
        OfficeStyle::Corporate => Material::Graphite.base(),
        OfficeStyle::GamerStudio => Material::Magenta.deep(),
    }
}

fn lawn(a: i32, b: i32) -> Ink {
    match (a * 7 + b * 13 + a * b).rem_euclid(9) {
        0 => Material::Foliage.light(),
        1 | 2 => Material::Foliage.shade(),
        _ => Material::Foliage.base(),
    }
}

/// The side of the building that is seen below the floor, down to the ground.
pub(super) fn foundation(style: OfficeStyle, side: Direction, tiles: u8) -> Canvas {
    let along = length_of(tiles);
    let below = -FOUNDATION_HEIGHT..0;
    let is_left = side == Direction::SouthWest;
    let shape = if is_left {
        cuboid(along, 7..8, below)
    } else {
        cuboid(7..8, along, below)
    };
    let mut edge = canvas_for(shape.a.clone(), shape.b.clone(), shape.h.clone());
    let material = match style {
        OfficeStyle::Startup => Material::Concrete,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Foam,
    };
    paint_face(side, &shape, &mut edge, |along, h| {
        Some(match h {
            -1 => material.light(),
            _ if h == -FOUNDATION_HEIGHT => material.line(),
            _ if (along + 8).rem_euclid(48) == 47 => material.deep(),
            -2 => material.base(),
            _ => material.shade(),
        })
    });
    edge
}

/// The front of something that is over an edge of the floor. The side to the lower right gets less light.
fn paint_face(
    side: Direction,
    shape: &IsoBox,
    canvas: &mut Canvas,
    ink_of: impl Fn(i32, i32) -> Option<Ink>,
) {
    if side == Direction::SouthWest {
        shape.paint_left(canvas, ink_of);
    } else {
        shape.paint_right(canvas, |along, h| ink_of(along, h).map(Ink::darker));
    }
}

/// Over the edge between the last row of tiles and the next one, and that much to both sides.
fn over_the_edge(side: Direction, along: Range<i32>, thickness: i32, h: Range<i32>) -> IsoBox {
    let across = 8 - thickness..8 + thickness;
    if side == Direction::SouthWest {
        cuboid(along, across, h)
    } else {
        cuboid(across, along, h)
    }
}

/// What is before a room or between two of them. The room is the one behind it, or at its left.
pub(super) fn partition(style: OfficeStyle, room: RoomLook, side: Direction, tiles: u8) -> Art {
    let along = length_of(tiles);
    let whole = over_the_edge(side, along.clone(), 2, 0..PARTITION_HEIGHT + 1);
    let mut wall = canvas_for(whole.a, whole.b, whole.h);
    let (start, end) = (along.start, along.end);
    let part = |thickness, h| over_the_edge(side, along.clone(), thickness, h);
    match style {
        OfficeStyle::Startup => {
            let glass = part(1, 0..PARTITION_HEIGHT);
            let color = colors_of(room).0;
            glass.paint_top(&mut wall, |_, _| Some(Material::Ebony.light()));
            paint_face(side, &glass, &mut wall, |along, h| {
                let from_start = along - start;
                let is_frame = from_start == 0
                    || along == end - 1
                    || h == PARTITION_HEIGHT - 1
                    || h == 0
                    || (from_start % 32 == 0 && end - along > 6);
                Some(match () {
                    () if is_frame => Material::Ebony.base(),
                    () if (10..12).contains(&h) && from_start % 4 < 2 => color.base(),
                    () if (h - from_start * 2).rem_euclid(56) < 6 => Material::Pane.light(),
                    () => Material::Pane.shade(),
                })
            });
            wall.into()
        }
        OfficeStyle::Corporate => {
            let low = part(2, 0..11);
            low.paint_top(&mut wall, |_, _| Some(Material::Graphite.light()));
            paint_face(side, &low, &mut wall, |along, h| {
                Some(match h {
                    0 => Material::Graphite.shade(),
                    10 => Material::Graphite.base(),
                    _ if room == RoomLook::Orchestrator => {
                        if (along - start) % 24 == 23 {
                            Material::Walnut.deep()
                        } else {
                            Material::Walnut.base()
                        }
                    }
                    _ if (along - start) % 24 == 23 => Material::Fog.shade(),
                    _ => Material::Fog.base(),
                })
            });
            let glass = part(1, 11..PARTITION_HEIGHT + 1);
            glass.paint_top(&mut wall, |_, _| Some(Material::Graphite.light()));
            paint_face(side, &glass, &mut wall, |along, h| {
                let from_start = along - start;
                let is_frame = h == PARTITION_HEIGHT
                    || from_start == 0
                    || along == end - 1
                    || from_start % 24 == 23;
                Some(match () {
                    () if is_frame => Material::Graphite.base(),
                    () if (h - from_start * 2).rem_euclid(48) < 6 => Material::Smoke.light(),
                    () => Material::Smoke.base(),
                })
            });
            wall.into()
        }
        OfficeStyle::GamerStudio => {
            let low = part(2, 0..13);
            paint_face(side, &low, &mut wall, |along, h| {
                Some(match h {
                    0 => Material::Foam.line(),
                    12 => Material::Foam.light(),
                    _ if (along - start) % 16 == 15 => Material::Foam.deep(),
                    _ => Material::Foam.base(),
                })
            });
            low.paint_top(&mut wall, |_, _| Some(Material::Foam.light()));
            let (tube, shine) = neon_of(room);
            let line = part(1, 13..14);
            paint_sides(&mut wall, &line, [tube.light(), tube.base(), tube.shade()]);
            let mut light = wall.another();
            line.paint_top(&mut light, |_, _| Some(tube.light()));
            paint_face(side, &line, &mut light, |_, _| Some(tube.base()));
            paint_face(side, &part(2, 7..12), &mut light, |_, h| {
                let tone = if h > 9 { Tone::Shade } else { Tone::Deep };
                Some(Ink {
                    material: shine,
                    tone,
                })
            });
            Art::with_glow(wall, light)
        }
    }
}

/// The open leaf of a door, inside of the room. It goes before who is on the tile.
pub(super) fn door_leaf(style: OfficeStyle, side: Direction, is_fine: bool) -> Canvas {
    // Hinged where the door starts, and open to the back.
    let (hinge, open) = (-7..-6, -4..7);
    let shape = if side == Direction::SouthWest {
        cuboid(hinge, open.clone(), 1..DOOR_HEIGHT)
    } else {
        cuboid(open.clone(), hinge, 1..DOOR_HEIGHT)
    };
    let mut leaf = canvas_for(shape.a.clone(), shape.b.clone(), shape.h.clone());
    let metal = metal_of_the_door(style, is_fine);
    paint_sides(
        &mut leaf,
        &shape,
        [metal.light(), metal.base(), metal.base()],
    );
    // Its wide side is the one across the wall.
    let ink_of = |along, h| {
        let place = (along - open.start, h);
        Some(leaf_ink(style, is_fine, place, open.end - open.start))
    };
    if side == Direction::SouthWest {
        shape.paint_right(&mut leaf, ink_of);
    } else {
        shape.paint_left(&mut leaf, ink_of);
    }
    leaf
}

fn metal_of_the_door(style: OfficeStyle, is_fine: bool) -> Material {
    match style {
        _ if is_fine => Material::Mustard,
        OfficeStyle::Startup => Material::Ebony,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Foam,
    }
}

/// `is_fine` is the one of the orchestrator: of wood, with a frame of gold.
fn leaf_ink(style: OfficeStyle, is_fine: bool, (along, h): (i32, i32), width: i32) -> Ink {
    let is_frame = along == 0 || along == width - 1 || h <= 2 || h == DOOR_HEIGHT - 1;
    match style {
        _ if along == width - 3 && (11..14).contains(&h) => Material::Steel.light(),
        _ if is_frame => metal_of_the_door(style, is_fine).base(),
        OfficeStyle::GamerStudio if is_fine => Material::Ebony.base(),
        _ if is_fine && (h == 12 || along == width / 2) => Material::Walnut.deep(),
        _ if is_fine => Material::Walnut.base(),
        OfficeStyle::Startup => Material::Pane.base(),
        OfficeStyle::Corporate => Material::Smoke.base(),
        OfficeStyle::GamerStudio => Material::Foam.shade(),
    }
}

/// The two posts of a door, and its closed leaf with a padlock. It goes where a partition would go.
pub(super) fn door_front(
    style: OfficeStyle,
    room: RoomLook,
    side: Direction,
    is_locked: bool,
) -> Art {
    let whole = over_the_edge(side, -9..9, 2, 0..DOOR_HEIGHT + 1);
    let mut front = canvas_for(whole.a, whole.b, whole.h);
    let is_fine = room == RoomLook::Orchestrator;
    let metal = metal_of_the_door(style, is_fine);
    let post = |along: Range<i32>, h| over_the_edge(side, along, 1, h);
    let posts = match style {
        OfficeStyle::Startup => [-8..-7, 7..8],
        _ => [-9..-7, 7..9],
    };
    let [first, last] = posts;
    post(first.clone(), 0..DOOR_HEIGHT + 1).paint(&mut front, metal);
    if is_locked {
        let leaf = post(-7..7, 1..DOOR_HEIGHT);
        leaf.paint_top(&mut front, |_, _| Some(metal.light()));
        paint_face(side, &leaf, &mut front, |along, h| {
            let ink = leaf_ink(style, is_fine, (along + 7, h), 14);
            // Nobody sees through a closed door.
            Some(if ink.is_solid() { ink } else { metal.light() })
        });
    }
    post(last.clone(), 0..DOOR_HEIGHT + 1).paint(&mut front, metal);
    if is_locked {
        let across = if side == Direction::SouthWest { -8 } else { 8 };
        front.put(&padlock(&front, (across, -4)), false);
    }
    if style != OfficeStyle::GamerStudio {
        return front.into();
    }
    let mut light = front.another();
    let tube = neon_of(room).0;
    for along in [first, last] {
        paint_sides(
            &mut light,
            &post(along, DOOR_HEIGHT - 11..DOOR_HEIGHT + 1),
            [tube.light(), tube.base(), tube.shade()],
        );
    }
    Art::with_glow(front, light)
}

/// Where people come in from the street: two tiles wide, on the side to the lower right. It goes on the first of them, and
/// nothing of it is out of the floor: the steps outside belong to the street.
pub(super) fn entrance(style: OfficeStyle) -> Art {
    let along = length_of(2);
    let (start, end) = (along.start, along.end);
    let mut entrance = canvas_for(4..9, along, 0..DOOR_HEIGHT + 1);
    let metal = metal_of_the_door(style, false);
    let part = |along: Range<i32>, h| cuboid(6..8, along, h);
    // Sliding doors, always open: the glass stays at the two sides.
    for glass in [start + 2..start + 8, end - 8..end - 2] {
        let leaf = part(glass.clone(), 1..DOOR_HEIGHT - 2);
        leaf.paint_top(&mut entrance, |_, _| Some(metal.light()));
        let pane = match style {
            OfficeStyle::Startup => Material::Pane,
            _ => Material::Smoke,
        };
        leaf.paint_right(&mut entrance, |b, h| {
            let is_frame = b == glass.start || b == glass.end - 1 || h <= 2;
            Some(match () {
                () if is_frame => metal.shade(),
                () if (h - b * 2).rem_euclid(22) < 5 => pane.light(),
                () => pane.shade(),
            })
        });
    }
    let posts = [start..start + 2, end - 2..end];
    for post in posts.clone() {
        add_box(&mut entrance, &part(post, 0..DOOR_HEIGHT), metal);
    }
    if style != OfficeStyle::GamerStudio {
        return entrance.into();
    }
    let mut light = entrance.another();
    for (post, tube) in posts.into_iter().zip([Material::Magenta, Material::Cyan]) {
        paint_sides(
            &mut light,
            &part(post, 4..DOOR_HEIGHT),
            [tube.light(), tube.base(), tube.shade()],
        );
    }
    Art::with_glow(entrance, light)
}

/// Inside, before the entrance.
pub(super) fn doormat(style: OfficeStyle) -> Canvas {
    let mut mat = canvas_for(-8..8, -8..24, 0..0);
    let (color, border) = match style {
        OfficeStyle::Startup => (Material::Lime, Material::Foliage),
        OfficeStyle::Corporate => (Material::Graphite, Material::Ebony),
        OfficeStyle::GamerStudio => (Material::Foam, Material::Cyan),
    };
    cuboid(-5..5, -3..19, 0..0).paint_top(&mut mat, |a, b| {
        let is_border = b == -3 || b == 18 || a == -5 || a == 4;
        Some(match () {
            () if is_border => border.shade(),
            () if (a + b) % 3 == 0 => color.shade(),
            () => color.base(),
        })
    });
    mat
}
