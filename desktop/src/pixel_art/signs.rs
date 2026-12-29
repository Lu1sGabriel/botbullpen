//! What is there because of a state of the team, in every style: somebody needs the user, somebody has to wait for the
//! week to end, a room is being built.
//!
//! They have 64x32 pixels in each tile, as the floor.

use super::canvas::{Canvas, PixelImage};
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use super::shapes::{add_outlined, canvas_for, cuboid, darken_below, paint_turned};

/// Over the floor of somebody who needs the user, so that this part is found at a glance. `borders` tells whether it ends
/// at each side of the tile, from the upper left one in the direction of a clock.
#[must_use]
pub fn highlighted_floor(borders: [bool; 4]) -> PixelImage {
    /// Wide enough to be seen behind the low walls.
    const BORDER: i32 = 6;
    let mut floor = canvas_for(-16..16, -16..16, 0..0);
    cuboid(-16..16, -16..16, 0..0).paint_top(&mut floor, |a, b| {
        let from_side = [a + 16, b + 16, 15 - a, 15 - b];
        let from_border = borders
            .iter()
            .zip(from_side)
            .filter_map(|(is_border, from_side)| is_border.then_some(from_side))
            .min()
            .unwrap_or(BORDER);
        Some(match from_border {
            0 => Material::Glow.deep(),
            BORDER.. if (a + b) % 4 == 0 => Material::Halo.shade(),
            BORDER.. => Material::Halo.light(),
            _ if from_border == BORDER - 1 => Material::Glow.base(),
            _ => Material::Glow.shade(),
        })
    });
    floor.into_image()
}

/// The one of a reviewer who has to wait for the week to end, while the others of the same room go on. It goes on the
/// tile of the desk, and hangs on the drawers: over the desk it would hide the screen or the lamp.
#[must_use]
pub fn padlock_of_the_desk() -> PixelImage {
    let canvas = Canvas::new(64, 80, (72, 48));
    padlock(&canvas, (-40, 12)).into_image()
}

/// Of the padlock: over it there is only the shackle.
const TOP_OF_THE_BODY: i32 = 11;

/// Its lower middle is there. The keyhole tells what it is at the smallest size.
pub(super) fn padlock(like: &Canvas, (x, y): (i32, i32)) -> Canvas {
    const SIZE: (i32, i32) = (24, 28);
    let mut padlock = like.another();
    for row in 0..SIZE.1 {
        for column in 0..SIZE.0 {
            let ink = if row < TOP_OF_THE_BODY {
                shackle(column, row)
            } else {
                body_of_the_padlock(column, row - TOP_OF_THE_BODY)
            };
            if let Some(ink) = ink {
                padlock.set(x - SIZE.0 / 2 + column, y - SIZE.1 + row, ink);
            }
        }
    }
    padlock.outline();
    padlock
}

/// A bent bar of steel, four pixels thick.
fn shackle(column: i32, row: i32) -> Option<Ink> {
    let steel = Material::Steel;
    // Doubled, for the middle to be between two pixels. Below the bend it goes straight down.
    let (across, up) = (2 * column - 23, (2 * (8 - row) - 1).max(0));
    match across * across + up * up {
        ..64 | 270.. => None,
        // The light is on its outer edge at the left, and on its inner one at the right.
        200.. if across < 0 => Some(steel.light()),
        ..110 if across > 0 => Some(steel.light()),
        _ if across > 0 => Some(steel.shade()),
        _ => Some(steel.base()),
    }
}

fn body_of_the_padlock(column: i32, row: i32) -> Option<Ink> {
    const LAST: (i32, i32) = (23, 16);
    let brass = Material::Mustard;
    let (from_left, from_right) = (column, LAST.0 - column);
    let (from_top, from_floor) = (row, LAST.1 - row);
    let from_corner = from_left.min(from_right) + from_top.min(from_floor);
    // Doubled, from the middle of the keyhole.
    let (across, down) = (2 * column - 23, 2 * row - 13);
    let is_keyhole =
        across * across + down * down < 40 || (across.abs() <= 3 && (0..13).contains(&down));
    match () {
        () if from_corner < 2 => None,
        () if is_keyhole => Some(brass.line()),
        () if from_left == 0 || from_top == 0 => Some(brass.light()),
        () if from_right <= 1 || from_floor <= 1 => Some(brass.shade()),
        // The metal shines.
        () if (5..7).contains(&(column + row)) => Some(brass.light()),
        () => Some(brass.base()),
    }
}

/// Boxes and a cone, for the middle of a room that is being built: its furniture appears around them.
#[must_use]
pub fn building_site() -> PixelImage {
    let mut site = canvas_for(-16..16, -16..16, 0..44);
    let lower = cuboid(-14..10, -14..10, 0..22);
    let upper = cuboid(-12..6, -12..6, 22..38);
    cardboard_box(&mut site, &lower);
    darken_below(&mut site, &cuboid(-12..9, -12..8, 22..22));
    cardboard_box(&mut site, &upper);
    cone(&mut site, (22, 5));
    site.into_image()
}

/// Closed with tape, with a label on one side and two arrows on the other.
fn cardboard_box(site: &mut Canvas, shape: &IsoBox) {
    let (paper, tape) = (Material::Oak, Material::Paper);
    let middle = i32::midpoint(shape.b.start, shape.b.end);
    let is_tape = |b: i32| (middle - 2..middle + 2).contains(&b);
    let (top, first_a) = (shape.h.end, shape.a.start);
    add_outlined(site, |layer| {
        shape.paint_top(layer, |a, b| {
            Some(match () {
                () if b == middle => tape.shade(),
                () if is_tape(b) => tape.light(),
                () if a == shape.a.end - 1 || b == shape.b.end - 1 => paper.light(),
                () => paper.base(),
            })
        });
        shape.paint_right(layer, |b, h| {
            // Two arrows that tell which side goes up.
            let is_an_arrow = [middle - 7, middle + 6].into_iter().any(|place| {
                let (across, up) = ((b - place).abs(), h - shape.h.start - 3);
                (across == 0 && (0..5).contains(&up)) || (across == 1 && up == 3)
            });
            Some(match () {
                () if is_tape(b) && h > top - 9 => tape.shade(),
                () if is_an_arrow => paper.line(),
                () => paper.deep(),
            })
        });
        shape.paint_left(layer, |a, h| {
            Some(match (a - first_a - 3, top - 5 - h) {
                (1..=5, 2) | (1..=4, 4) => tape.deep(),
                (0..=7, 0..=5) => tape.base(),
                _ if h == shape.h.start => paper.deep(),
                _ => paper.shade(),
            })
        });
    });
}

/// With two white bands. The middle of its foot is there on the screen.
fn cone(site: &mut Canvas, place: (i32, i32)) {
    let color = Material::Coral;
    add_outlined(site, |layer| {
        paint_turned(
            layer,
            place,
            0..2,
            |_| 9,
            |_, tone| color.with(tone).darker(),
            |_, _| color.shade(),
        );
    });
    add_outlined(site, |layer| {
        paint_turned(
            layer,
            place,
            2..21,
            |h| 7 - h * 5 / 20,
            |h, tone| match h {
                6..=9 | 13..=15 => Material::Paper.with(tone),
                _ => color.with(tone),
            },
            |_, _| color.light(),
        );
    });
}
