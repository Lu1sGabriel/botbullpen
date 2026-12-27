//! What floats over the head of somebody: a sign for who needs attention or sleeps, and the small talk of the others.
//! None of them has a letter besides the `z` of who sleeps: what is drawn here is not something that an agent said.

use super::canvas::{Canvas, PixelImage};
use super::palette::{Ink, Material};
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

/// The balloon while it appears or leaves.
const SMALL_SHAPE: [&str; 9] = [
    "..wwwww..",
    ".wwwwwww.",
    ".wwwwwww.",
    ".wwwwwww.",
    "..wwwww..",
    "...www...",
    "...ww....",
    "...w.....",
    ".........",
];
const DOTS: &[&str] = &[
    "...........",
    "...........",
    "...........",
    "##..##..##.",
    "##..##..##.",
];
const THUMBS_UP: &[&str] = &[
    ".....oo....",
    "....osso...",
    "....osso...",
    "...osso....",
    "booosssooo.",
    "bbosssssso.",
    "bbossdssoo.",
    "bbosssssso.",
    "bbossdssoo.",
    "booooooooo.",
];
const SHEET: &[&str] = &[
    "..oooooo...",
    "..oppppoo..",
    "..oppppooo.",
    "..obbbpppo.",
    "..oppppppo.",
    "..obbbbbpo.",
    "..oppppppo.",
    "..obbbbppo.",
    "..oppppppo.",
    "..oooooooo.",
];
const COFFEE: &[&str] = &[
    "...v...v...",
    "....v...v..",
    "...v...v...",
    "...........",
    ".oooooooo..",
    ".occcccco..",
    ".orrrrrrooo",
    ".orrrrrro.o",
    ".orrrrrrooo",
    "..oooooo...",
];
const MUSIC_NOTE: &[&str] = &[
    "....######.",
    "....######.",
    "....#....#.",
    "....#....#.",
    "....#....#.",
    "....#....#.",
    "..###..###.",
    ".####.####.",
    ".####.####.",
    "..##...##..",
];
/// The eyes are closed because it laughs.
const LAUGH: &[&str] = &[
    "...ooooo...",
    "..oyyyyyo..",
    ".oyyyyyyyo.",
    ".oyoyyyoyo.",
    ".ooyoyoyoo.",
    ".oyyyyyyyo.",
    ".oyoooooyo.",
    ".oyyomoyyo.",
    "..oyyoyyo..",
    "...ooooo...",
];
const IDEA: &[&str] = &[
    "....ooo....",
    "...oyyyo...",
    "..oylyyyo..",
    "..olyyyyo..",
    "..oyyyyyo..",
    "...oyyyo...",
    "...oyyyo...",
    "....ggg....",
    "....ddd....",
    ".....g.....",
];

/// The anchor is the point of the balloon, right over the head.
#[must_use]
pub fn balloon(kind: Balloon) -> PixelImage {
    let one_color = |material: Material| move |_: char| material.shade();
    match kind {
        Balloon::Exclamation => with_sign(EXCLAMATION, one_color(Material::Coral)),
        Balloon::Cross => with_sign(CROSS, one_color(Material::Berry)),
        Balloon::Sleep => with_sign(SLEEP, one_color(Material::Ocean)),
        Balloon::Dots => with_sign(DOTS, one_color(Material::Charcoal)),
        Balloon::MusicNote => with_sign(MUSIC_NOTE, one_color(Material::Plum)),
        Balloon::ThumbsUp => with_sign(THUMBS_UP, |letter| match letter {
            's' => Material::Honey.light(),
            'd' => Material::Honey.shade(),
            'b' => Material::Ocean.shade(),
            _ => Material::Honey.line(),
        }),
        Balloon::Sheet => with_sign(SHEET, |letter| match letter {
            'p' => Material::Mist.light(),
            'b' => Material::Ocean.shade(),
            _ => Material::Mist.line(),
        }),
        Balloon::Coffee => with_sign(COFFEE, |letter| match letter {
            'v' => Material::Paper.deep(),
            'c' => Material::Leather.shade(),
            'r' => Material::Coral.base(),
            _ => Material::Coral.line(),
        }),
        Balloon::Laugh => with_sign(LAUGH, |letter| match letter {
            'y' => Material::Mustard.light(),
            'm' => Material::Coral.shade(),
            _ => Material::Mustard.line(),
        }),
        Balloon::Idea => with_sign(IDEA, |letter| match letter {
            'y' => Material::Glow.base(),
            'l' => Material::Glow.light(),
            'g' => Material::Steel.shade(),
            'd' => Material::Steel.deep(),
            _ => Material::Glow.line(),
        }),
        Balloon::Opening => {
            let mut small = Canvas::new(13, 13, (5, 10));
            draw_shape(&mut small, &SMALL_SHAPE, (-3, -8));
            small.outline();
            small.into_image()
        }
    }
}

fn with_sign(sign: &[&str], ink_of: impl Fn(char) -> Ink) -> PixelImage {
    let mut balloon = Canvas::new(20, 22, (7, 19));
    draw_shape(&mut balloon, &SHAPE, (-5, -17));
    balloon.grid(sign, (-3, -15), |letter| {
        (letter != '.').then(|| ink_of(letter))
    });
    balloon.outline();
    balloon.into_image()
}

fn draw_shape(canvas: &mut Canvas, shape: &[&str], corner: (i32, i32)) {
    canvas.grid(shape, corner, |letter| {
        (letter == 'w').then(|| Material::Paper.base())
    });
    canvas.light_from_upper_left();
}
