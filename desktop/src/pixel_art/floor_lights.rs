//! What is over the floor and has no thickness: the sun that comes in through the windows, the light of the lamps when
//! it is dark, and the shadow of each thing.

use std::ops::Range;

use super::canvas::Canvas;
use super::palette::Material;
use super::shapes::{canvas_for, cuboid, length_of, pool_of_light};
use super::shell::{RoomLook, glass, neon_of};
use crate::office_life::Direction;
use crate::office_style::OfficeStyle;

/// The windows, drawn by the sun on the floor of a room of that length. It goes on the first tile of the wall.
pub(super) fn sun_on_the_floor(style: OfficeStyle, wall: Direction, tiles: u8) -> Canvas {
    let (reach, ink) = match style {
        OfficeStyle::Startup => (34, Material::SunPatch.shade()),
        OfficeStyle::Corporate => (30, Material::SunPatch.deep()),
        OfficeStyle::GamerStudio => (22, Material::SunPatch.line()),
    };
    let along = length_of(tiles);
    let glass = glass(style, wall, along.end - along.start);
    let (start, end) = (along.start + glass.start, along.start + glass.end);
    // Not over the partition at the end of the room.
    let last = (end + reach / 3).min(along.end - 2);
    let is_seen = |along: i32, across: i32| {
        let along = along - across / 3;
        let pane = if style == OfficeStyle::Corporate {
            20
        } else {
            17
        };
        (start..end).contains(&along) && (along - start) % pane > 1 && across != reach - 9
    };
    let (a, b) = if wall == Direction::NorthEast {
        (start..last, -4..reach)
    } else {
        (-4..reach, start..last)
    };
    let mut floor = canvas_for(a.clone(), b.clone(), 0..0);
    cuboid(a, b, 0..0).paint_top(&mut floor, |a, b| {
        let is_seen = if wall == Direction::NorthEast {
            is_seen(a, b)
        } else {
            is_seen(b, a)
        };
        is_seen.then_some(ink)
    });
    floor
}

/// Which light a part of the floor gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloorLight {
    /// Of a room at the back, or of the desk of a reviewer.
    Room(RoomLook),
    /// Of one half of the parts of the common area, and of the other half.
    Table,
    Rest,
}

/// On a part of the floor of that size. `center` is from its first tile, in the units of the boxes. The studio of games is
/// lit by day too, and then it is `weaker`. `None` in a style without that one.
pub(super) fn light_on_the_floor(
    style: OfficeStyle,
    light: FloorLight,
    (width, depth): (u8, u8),
    center: (i32, i32),
    is_weaker: bool,
) -> Canvas {
    let material = match (style, light) {
        (OfficeStyle::GamerStudio, FloorLight::Room(room)) => neon_of(room).1,
        (OfficeStyle::GamerStudio, FloorLight::Table) => Material::CyanLight,
        (OfficeStyle::GamerStudio, FloorLight::Rest) => Material::MagentaLight,
        (OfficeStyle::Corporate, _) => Material::CoolLight,
        (OfficeStyle::Startup, _) => Material::Halo,
    };
    let reach = match light {
        FloorLight::Room(_) => 58,
        FloorLight::Table | FloorLight::Rest => 68,
    };
    let (a, b) = (length_of(width), length_of(depth));
    let mut floor = canvas_for(a.clone(), b.clone(), 0..0);
    cuboid(a, b, 0..0).paint_top(&mut floor, |a, b| {
        let from_center = (a - center.0, b - center.1);
        pool_of_light(from_center, reach, material, usize::from(is_weaker))
    });
    floor
}

/// The part of the floor that something darkens.
pub(super) fn shadow(a: Range<i32>, b: Range<i32>) -> Canvas {
    let mut floor = canvas_for(a.clone(), b.clone(), 0..0);
    cuboid(a, b, 0..0).paint_top(&mut floor, |_, _| Some(Material::Shadow.shade()));
    floor
}
