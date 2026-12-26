//! What floats over the head of somebody who needs attention, or who sleeps.

use super::canvas::{Canvas, PixelImage};
use super::palette::Material;
use crate::office_life::Balloon;

const SHAPE: [&str; 17] = [
    "...wwwwwwwww...",
    ".wwwwwwwwwwwww.",
    ".wwwwwwwwwwwww.",
    "wwwwwwwwwwwwwww",
    "wwwwwwwwwwwwwww",
    "wwwwwwwwwwwwwww",
    "wwwwwwwwwwwwwww",
    "wwwwwwwwwwwwwww",
    "wwwwwwwwwwwwwww",
    "wwwwwwwwwwwwwww",
    ".wwwwwwwwwwwww.",
    ".wwwwwwwwwwwww.",
    "...wwwwwwwww...",
    "....wwww.......",
    "....www........",
    "....ww.........",
    "....w..........",
];
const EXCLAMATION: &[&str] = &[
    "....###....",
    "....###....",
    "....###....",
    "....###....",
    ".....#.....",
    "...........",
    "....###....",
    "....###....",
];
const CROSS: &[&str] = &[
    ".##.....##.",
    ".###...###.",
    "..###.###..",
    "...#####...",
    "....###....",
    "...#####...",
    "..###.###..",
    ".###...###.",
    ".##.....##.",
];
/// From the small one to the large one, like a sleep that gets deeper.
const SLEEP: &[&str] = &[
    "......#####",
    ".........#.",
    "...###..#..",
    ".....#.#...",
    "....#.#####",
    "...###.....",
    "##.........",
    ".#.........",
    "##.........",
];

/// The anchor is the point of the balloon, right over the head.
#[must_use]
pub fn balloon(kind: Balloon) -> PixelImage {
    let (sign, material) = match kind {
        Balloon::Exclamation => (EXCLAMATION, Material::Coral),
        Balloon::Cross => (CROSS, Material::Berry),
        Balloon::Sleep => (SLEEP, Material::Ocean),
    };
    let mut balloon = Canvas::new(20, 22, (7, 19));
    balloon.grid(&SHAPE, (-5, -17), |letter| {
        (letter == 'w').then(|| Material::Paper.base())
    });
    balloon.light_from_upper_left();
    balloon.grid(sign, (-3, -15), |letter| {
        (letter == '#').then(|| material.shade())
    });
    balloon.outline();
    balloon.into_image()
}
