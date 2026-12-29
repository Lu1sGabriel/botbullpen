//! What is over the floor and has no thickness: the sun that comes in through the windows, the light of the lamps when
//! it is dark, and the shadow of each thing.
//!
//! They have 64x32 pixels in each tile. What each function gets is in pairs of pixels, as every place of the office.

use std::ops::Range;

use super::PAIR;
use super::canvas::Canvas;
use super::palette::Material;
use super::shapes::{canvas_for, cuboid, in_pixels, length_of, paint_soft_shadow, pool_of_light};
use super::shell::{RoomLook, glass, neon_of};
use crate::office_life::Direction;
use crate::office_style::OfficeStyle;

/// The windows, drawn by the sun on the floor of a room of that length. It goes on the first tile of the wall.
pub(super) fn sun_on_the_floor(style: OfficeStyle, wall: Direction, tiles: u8) -> Canvas {
    let (reach, ink) = match style {
        OfficeStyle::Startup => (68, Material::SunPatch.shade()),
        OfficeStyle::Corporate => (60, Material::SunPatch.deep()),
        OfficeStyle::GamerStudio => (44, Material::SunPatch.line()),
    };
    let pane = if style == OfficeStyle::Corporate {
        40
    } else {
        34
    };
    let along = length_of(tiles);
    let glass = in_pixels(&glass(style, wall, along.end - along.start));
    let along = in_pixels(&along);
    let (start, end) = (along.start + glass.start, along.start + glass.end);
    // Not over the partition at the end of the room.
    let last = (end + reach / 3).min(along.end - 4);
    let ink_at = |along: i32, across: i32| {
        let along = along - across / 3;
        if !(start..end).contains(&along) {
            return None;
        }
        // The shadow of the frame between two panes is weaker at its edges, and so is the end of the light.
        let from_frame = (along - start) % pane - 4;
        let from_bar = (across - (reach - 17)).abs() - 1;
        match from_frame.min(from_bar).min(reach - 1 - across) {
            ..0 => None,
            0 => Some(ink.darker()),
            _ => Some(ink),
        }
    };
    let (a, b) = if wall == Direction::NorthEast {
        (start..last, -8..reach)
    } else {
        (-8..reach, start..last)
    };
    let mut floor = canvas_for(a.clone(), b.clone(), 0..0);
    cuboid(a, b, 0..0).paint_top(&mut floor, |a, b| {
        if wall == Direction::NorthEast {
            ink_at(a, b)
        } else {
            ink_at(b, a)
        }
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
        FloorLight::Room(_) => 116,
        FloorLight::Table | FloorLight::Rest => 136,
    };
    let [a, b] = [width, depth].map(|tiles| in_pixels(&length_of(tiles)));
    let mut floor = canvas_for(a.clone(), b.clone(), 0..0);
    cuboid(a, b, 0..0).paint_top(&mut floor, |a, b| {
        let from_center = (a - center.0 * PAIR, b - center.1 * PAIR);
        pool_of_light(from_center, reach, material, usize::from(is_weaker))
    });
    floor
}

/// The part of the floor that something darkens.
pub(super) fn shadow(a: &Range<i32>, b: &Range<i32>) -> Canvas {
    let shape = cuboid(in_pixels(a), in_pixels(b), 0..0);
    let mut floor = canvas_for(shape.a.clone(), shape.b.clone(), 0..0);
    paint_soft_shadow(&mut floor, &shape);
    floor
}
