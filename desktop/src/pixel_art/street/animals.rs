//! A dog on its lead, and a cat that sits.

use std::ops::Range;

use super::voxels::{from_the_middle, turned};
use crate::office_life::Direction;
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::Material;

/// Half of the length and half of the width, on the ground.
pub(super) const SIZE_OF_THE_DOG: (i32, i32) = (9, 3);
pub(super) const COATS: [Material; 3] = [Material::Copper, Material::Cream, Material::Chestnut];
/// Where the neck is, before the middle of the dog.
const NECK: Range<i32> = 3..6;
const COLLAR: Range<i32> = 7..12;
/// Of the collar and of the lead: no coat and no ground has it.
pub(super) const COLOR_OF_THE_LEAD: Material = Material::Lagoon;
/// How far the dog goes before who walks with it.
pub(super) const LENGTH_OF_THE_LEAD: i32 = 30;

/// With the lead, that goes from its collar to the hand of who walks behind it. Four frames.
pub(super) fn dog_on_a_lead(coat: Material, to: Direction, frame: u8) -> Canvas {
    const POINTS: i32 = 40;
    /// Four times the pixels in its middle.
    const HANG: i32 = 8;
    let mut canvas = Canvas::new(100, 90, (50, 60));
    canvas.put(&dog(coat, to, frame), false);
    let place = |front: i32, right: i32, h: i32| {
        let (a, b) = match to {
            Direction::SouthEast => (front, right),
            Direction::SouthWest => (-right, front),
            Direction::NorthWest => (-front, -right),
            Direction::NorthEast => (right, -front),
        };
        (a - b, (a + b).div_euclid(2) - h)
    };
    // The side of the neck that is seen.
    let side = match to {
        Direction::SouthEast | Direction::NorthEast => 2,
        Direction::SouthWest | Direction::NorthWest => -2,
    };
    let from = place(NECK.start, side, COLLAR.end - 1);
    // The hand that is closer to the dog on the screen, so that the lead does not cross who holds it.
    let feet = place(-LENGTH_OF_THE_LEAD, 0, 0);
    let end = (feet.0 + 9 * (from.0 - feet.0).signum(), feet.1 - 16);
    for point in 0..=POINTS {
        // It hangs a little, and not down to the back of the dog.
        let hang = HANG * (POINTS - point);
        let x = from.0 + ((end.0 - from.0) * point).div_euclid(POINTS);
        // In one division: two of them, each with its own rest, leave gaps in the line.
        let down = ((end.1 - from.1) * POINTS + hang) * point;
        let y = from.1 + down.div_euclid(POINTS * POINTS);
        canvas.set(x, y, COLOR_OF_THE_LEAD.shade());
    }
    canvas
}

pub(super) fn dog(coat: Material, to: Direction, frame: u8) -> Canvas {
    let swing = [2, 0, -2, 0][usize::from(frame % 4)];
    let mut canvas = turned(to, [14, 4, 19], |front, right, h| {
        let side = from_the_middle(right);
        let is_body = (5..11).contains(&h) && (-7..6).contains(&front) && side + h / 10 <= 2;
        let is_head = (9..15).contains(&h) && (5..10).contains(&front) && side <= 2;
        let is_snout = (9..12).contains(&h) && (10..12).contains(&front) && side <= 1;
        let is_ear = (11..16).contains(&h) && (5..7).contains(&front) && side == 2;
        let is_tail = side == 0 && (9..16).contains(&h) && front == -7 - (h - 9) / 2;
        if is_snout && h == 11 && front == 11 {
            return Some(Material::Rubber.base());
        }
        if is_head && front == 9 && h == 12 && side == 1 {
            return Some(Material::Rubber.base());
        }
        if (is_body || is_head) && NECK.contains(&front) && COLLAR.contains(&h) {
            return Some(COLOR_OF_THE_LEAD.base());
        }
        if is_ear {
            return Some(coat.shade());
        }
        if is_body || is_head || is_snout || is_tail {
            return Some(coat.light());
        }
        let is_leg = h < 5
            && (1..=2).contains(&side)
            && [(-6, 1), (4, -1)].into_iter().any(|(middle, turn)| {
                let swing = if right > 0 { swing } else { -swing };
                let foot = middle + turn * swing * (5 - h) / 4;
                (foot..foot + 2).contains(&front)
            });
        is_leg.then(|| coat.base())
    });
    canvas.outline();
    canvas
}

const CAT: [&str; 15] = [
    "..o...o.......",
    ".opo.opo......",
    ".oooooooo.....",
    "ooooooooO.....",
    "ooeoooeoO.....",
    "oowwpwwoO.....",
    ".owwwwwO......",
    "..owwwooOO....",
    "..owwwoooOO...",
    "..owwwooooOO..",
    "..wwwwooooOO..",
    "..wwwwoooOOOO.",
    "..wwwwoooOOOO.",
    "..w.wwoOOOOOd.",
    ".ww.wwwOOOOdd.",
];
/// From the lower left corner of the tail, beside the cat: on the ground, and up.
const TAIL: [&[&str]; 2] = [&["ooO.", ".OOd"], &["..oo", "...O", "..OO", ".OOd"]];

/// It sits and looks at the street, and only its tail moves. Two frames.
pub(super) fn cat(frame: u8) -> Canvas {
    let mut canvas = Canvas::new(24, 24, (8, 18));
    let mut draw = |rows: &[&str], left: i32| {
        for (row, y) in rows.iter().rev().zip(0..) {
            for (letter, x) in row.chars().zip(left..) {
                let ink = match letter {
                    'o' => Material::Copper.light(),
                    'O' => Material::Copper.base(),
                    'd' => Material::Copper.shade(),
                    'w' => Material::Plaster.light(),
                    'p' => Material::Rose.base(),
                    'e' => Material::Rubber.shade(),
                    _ => continue,
                };
                canvas.set(x, 1 - y, ink);
            }
        }
    };
    draw(TAIL[usize::from(frame % 2)], 5);
    draw(&CAT, -6);
    canvas.outline();
    canvas
}
