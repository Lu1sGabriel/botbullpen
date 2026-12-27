//! Solid things of any shape, step by step, in the same 2:1 view as the office.
//!
//! A ray goes from the eye through each pixel, and the first full step that it meets gives the ink. So a thing is
//! described once, by what is on each step, and it is right from every side.

use std::ops::Range;

use crate::office_life::Direction;
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::{Ink, Material};

/// The side of a step that is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Face {
    Top,
    /// The one that looks to the lower left.
    Left,
    Right,
}

/// The light comes from the upper left.
pub(super) fn lit(ink: Ink, face: Face) -> Ink {
    match face {
        // What gives light has no dark side.
        _ if gives_light(ink) => ink,
        // Glass that leans is made of small steps, and they must not be seen as stripes.
        Face::Top if ink.material == Material::Panes => ink.darker(),
        Face::Top => ink,
        Face::Left => ink.darker(),
        Face::Right => ink.darker().darker(),
    }
}

pub(super) fn gives_light(ink: Ink) -> bool {
    matches!(ink.material, Material::Glow | Material::TailLight)
}

/// The rest was painted too, because it covers some of the light.
pub(in crate::pixel_art) fn only_what_gives_light(all: &Canvas) -> Canvas {
    let mut light = all.another();
    for (x, y) in all.positions() {
        if let Some(ink) = all.get(x, y).filter(|ink| gives_light(*ink)) {
            light.set(x, y, ink);
        }
    }
    light
}

/// The first full step on the ray of that pixel, between two heights.
pub(super) fn first_hit(
    (x, y): (i32, i32),
    heights: Range<i32>,
    ink_of: impl Fn(i32, i32, i32, Face) -> Option<Ink>,
) -> Option<Ink> {
    heights.rev().find_map(|h| {
        let a = y + h + 1 + (x + 1).div_euclid(2);
        let b = y + h + 1 + (-x).div_euclid(2);
        ink_of(a, b, h, Face::Top).or_else(|| {
            if x.rem_euclid(2) == 0 {
                ink_of(a, b - 1, h, Face::Left).or_else(|| ink_of(a - 1, b - 1, h, Face::Right))
            } else {
                ink_of(a - 1, b, h, Face::Right).or_else(|| ink_of(a - 1, b - 1, h, Face::Left))
            }
        })
    })
}

/// Everything inside of that box. Nothing has a line around it yet.
pub(super) fn voxels(
    a: Range<i32>,
    b: Range<i32>,
    h: Range<i32>,
    ink_of: impl Fn(i32, i32, i32, Face) -> Option<Ink>,
) -> Canvas {
    /// For the line around it.
    const MARGIN: i32 = 3;
    let (left, right) = (a.start - b.end - MARGIN, a.end - b.start + MARGIN);
    let top = (a.start + b.start).div_euclid(2) - h.end - MARGIN;
    let bottom = (a.end + b.end).div_euclid(2) - h.start + MARGIN;
    let mut canvas = Canvas::new(right - left, bottom - top, (-left, -top));
    for (x, y) in canvas.positions() {
        let ink = first_hit((x, y), h.clone(), |at_a, at_b, at_h, face| {
            (a.contains(&at_a) && b.contains(&at_b))
                .then(|| ink_of(at_a, at_b, at_h, face))
                .flatten()
        });
        if let Some(ink) = ink {
            canvas.set(x, y, ink);
        }
    }
    canvas
}

/// Something that looks to one of the four sides. The model gets how far a step is to its front, how far to its right
/// hand, and how high. The size is `[long, wide, high]`, and the first two go to both sides.
pub(super) fn turned(
    to: Direction,
    [long, wide, high]: [i32; 3],
    model: impl Fn(i32, i32, i32) -> Option<Ink>,
) -> Canvas {
    let (along, across) = (-long..long, -wide..wide);
    let (a, b) = match to {
        Direction::SouthEast | Direction::NorthWest => (along, across),
        Direction::SouthWest | Direction::NorthEast => (across, along),
    };
    voxels(a, b, 0..high, |a, b, h, face| {
        let (front, right) = front_and_right(to, a, b);
        model(front, right, h).map(|ink| lit(ink, face))
    })
}

pub(super) fn front_and_right(to: Direction, a: i32, b: i32) -> (i32, i32) {
    match to {
        Direction::SouthEast => (a, b),
        Direction::SouthWest => (b, -1 - a),
        Direction::NorthWest => (-1 - a, -1 - b),
        Direction::NorthEast => (-1 - b, a),
    }
}

/// How far from the middle, the same for both sides: the steps -1 and 0 are the two in the middle.
pub(super) fn from_the_middle(step: i32) -> i32 {
    if step < 0 { -1 - step } else { step }
}

/// A number from 0 to 996 that looks random, and is always the same for the same place.
pub(super) fn scatter(a: i32, b: i32) -> i32 {
    ((a.wrapping_mul(7349) ^ b.wrapping_mul(9151)).wrapping_mul(2749) >> 3).rem_euclid(997)
}

pub(super) fn scatter_in_space(a: i32, b: i32, h: i32) -> i32 {
    scatter(
        scatter(a, b) + h.wrapping_mul(31),
        h.wrapping_mul(53).wrapping_add(a),
    )
}
