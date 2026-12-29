//! What floats over the head of somebody: a sign for who needs attention or sleeps, and the small talk of the others.
//! None of them has a letter besides the `z` of who sleeps: what is drawn here is not something that an agent said.

use super::brush::{Brush, ROUND, SOFT, Spot, put_with_edge, shade};
use super::canvas::{Canvas, PixelImage};
use super::palette::{Material, Tone};
use crate::office_life::Balloon;

/// Round, with a tail to the head of who thinks it.
const SHAPE: [Spot; 16] = [
    (2.5, -17.2),
    (7.0, -16.7),
    (9.4, -14.6),
    (10.0, -11.0),
    (9.4, -7.4),
    (7.0, -5.3),
    (3.2, -4.8),
    (3.2, -4.8),
    (-0.8, -1.6),
    (-0.8, -1.6),
    (-1.2, -5.0),
    (-1.2, -5.0),
    (-3.8, -7.0),
    (-5.0, -11.0),
    (-4.4, -14.6),
    (-2.0, -16.7),
];
/// The balloon while it appears or leaves.
const SMALL_SHAPE: [Spot; 10] = [
    (1.4, -8.6),
    (4.4, -7.8),
    (5.4, -5.8),
    (4.0, -3.8),
    (1.8, -3.2),
    (-0.6, -0.4),
    (-0.6, -0.4),
    (-0.6, -4.2),
    (-0.6, -4.2),
    (-2.4, -6.4),
];
/// The middle of the sign.
const MIDDLE: Spot = (2.5, -11.0);

/// Three letters, from the small one to the large one, like a sleep that gets deeper.
const SLEEP: &[&str] = &[
    "...........########",
    "...........########",
    "................##.",
    "...............##..",
    "..............##...",
    "......#####..##....",
    "......#####.##.....",
    "........##.########",
    ".......##..########",
    "......##...........",
    "####..#####........",
    "..##..#####........",
    ".##................",
    "##.................",
    "####...............",
];

/// The anchor is the point of the balloon, right over the head.
#[must_use]
pub fn balloon(kind: Balloon) -> PixelImage {
    if kind == Balloon::Opening {
        return paper(Canvas::new(26, 26, (10, 20)), &SMALL_SHAPE).into_image();
    }
    let mut balloon = paper(Canvas::new(40, 44, (14, 38)), &SHAPE);
    let sign = sign_of(kind, balloon.another());
    balloon.put(&sign, false);
    balloon.into_image()
}

fn paper(mut empty: Canvas, shape: &[Spot]) -> Canvas {
    Brush::new(false).blob(&mut empty, shape, Material::Paper.base());
    shade(&mut empty, SOFT);
    empty.outline();
    empty
}

fn sign_of(kind: Balloon, mut sign: Canvas) -> Canvas {
    let brush = Brush::new(false).moved(MIDDLE);
    match kind {
        Balloon::Exclamation => {
            let ink = Material::Coral.shade();
            brush.limb(&mut sign, (0.0, -3.9), (0.0, 0.7), (1.6, 0.85), ink);
            brush.ellipse(&mut sign, (0.0, 3.8), (1.4, 1.4), ink);
        }
        Balloon::Cross => {
            let ink = Material::Berry.shade();
            for side in [-1.0, 1.0] {
                brush.limb(
                    &mut sign,
                    (-3.4 * side, -3.4),
                    (3.4 * side, 3.4),
                    (1.2, 1.2),
                    ink,
                );
            }
        }
        Balloon::Sleep => brush.letters(&mut sign, SLEEP, (-4.9, -4.0), |_| {
            Some(Material::Ocean.shade())
        }),
        Balloon::Dots => {
            for x in [-4.5, 0.0, 4.5] {
                brush.ellipse(&mut sign, (x, 0.0), (1.4, 1.4), Material::Charcoal.shade());
            }
        }
        Balloon::MusicNote => {
            let ink = Material::Plum.shade();
            let beam = [(-1.9, -4.0), (4.0, -5.2), (4.0, -3.2), (-1.9, -2.0)];
            brush.polygon(&mut sign, &beam, ink);
            for x in [-1.4, 3.5] {
                let foot = 3.1 - x * 0.2;
                brush.limb(&mut sign, (x, foot - 5.8), (x, foot), (0.5, 0.5), ink);
                brush.ellipse(&mut sign, (x - 1.2, foot), (1.8, 1.35), ink);
            }
        }
        Balloon::ThumbsUp => thumb(brush, &mut sign),
        Balloon::Sheet => sheet(brush, &mut sign),
        Balloon::Coffee => coffee(brush, &mut sign),
        Balloon::Laugh => laugh(brush, &mut sign),
        Balloon::Idea => lamp(brush, &mut sign),
        // It is still empty.
        Balloon::Opening => {}
    }
    sign
}

/// The sleeve at the left, and four fingers closed one over the other.
fn thumb(brush: Brush, sign: &mut Canvas) {
    let skin = Material::Honey;
    let mut hand = sign.another();
    let palm = [(-2.4, -0.4), (0.4, -0.6), (0.4, 4.2), (-2.4, 3.9)];
    brush.polygon(&mut hand, &palm, skin.light());
    brush.limb(
        &mut hand,
        (-0.8, 0.2),
        (0.9, -3.7),
        (1.35, 0.95),
        skin.light(),
    );
    put_with_edge(sign, &hand, Tone::Line);
    for y in [0.0, 1.45, 2.9, 4.2] {
        let mut finger = sign.another();
        let end = 3.4 - y * 0.2;
        brush.limb(&mut finger, (1.0, y), (end, y), (0.75, 0.75), skin.base());
        put_with_edge(sign, &finger, Tone::Shade);
    }
    let mut sleeve = sign.another();
    let cuff = [(-5.0, -1.2), (-2.7, -0.9), (-2.7, 4.6), (-5.0, 4.8)];
    brush.polygon(&mut sleeve, &cuff, Material::Ocean.shade());
    brush.line(
        &mut sleeve,
        &[(-3.4, -0.9), (-3.4, 4.5)],
        Material::Ocean.base(),
    );
    put_with_edge(sign, &sleeve, Tone::Line);
    sign.outline();
}

fn sheet(brush: Brush, sign: &mut Canvas) {
    let paper = Material::Mist;
    let outline = [
        (-3.4, -4.4),
        (1.4, -4.4),
        (3.4, -2.4),
        (3.4, 4.2),
        (-3.4, 4.2),
    ];
    brush.polygon(sign, &outline, paper.light());
    let corner = [(1.4, -4.4), (3.4, -2.4), (1.4, -2.4)];
    brush.polygon(sign, &corner, paper.shade());
    for (y, end) in [(-2.4, 0.2), (-0.7, 2.2), (1.0, 1.4), (2.7, 2.2)] {
        brush.line(sign, &[(-2.3, y), (end, y)], Material::Ocean.shade());
    }
    sign.outline();
}

fn coffee(brush: Brush, sign: &mut Canvas) {
    let cup = Material::Coral;
    let handle = [(2.4, 0.3), (4.5, 0.2), (4.6, 2.6), (2.0, 3.2)];
    for down in [0.0, 0.5] {
        let handle = handle.map(|(x, y)| (x - down, y + down));
        brush.wire(sign, &handle, cup.base());
    }
    let mut body = sign.another();
    let side = [
        (-4.0, -0.8),
        (-4.0, -0.8),
        (2.6, -0.8),
        (2.6, -0.8),
        (2.2, 3.4),
        (0.8, 4.8),
        (-2.2, 4.8),
        (-3.6, 3.4),
    ];
    brush.blob(&mut body, &side, cup.base());
    shade(&mut body, ROUND);
    brush.ellipse(
        &mut body,
        (-0.7, -0.8),
        (3.3, 0.9),
        Material::Leather.shade(),
    );
    sign.put(&body, false);
    sign.outline();
    let mut air = sign.another();
    for x in [-2.0, 0.6] {
        let wave = [(x, -2.3), (x + 0.8, -3.2), (x - 0.2, -4.2), (x + 0.6, -5.1)];
        brush.wire(&mut air, &wave, Material::Paper.deep());
    }
    sign.put(&air, false);
}

/// The eyes are closed because it laughs.
fn laugh(brush: Brush, sign: &mut Canvas) {
    let face = Material::Mustard;
    brush.ellipse(sign, (0.0, 0.0), (4.7, 4.7), face.light());
    let line = face.line();
    for x in [-1.9, 1.9] {
        brush.line(sign, &[(x - 1.1, -0.7), (x, -1.9), (x + 1.1, -0.7)], line);
    }
    let mouth = [
        (-2.7, 0.8),
        (-2.7, 0.8),
        (2.7, 0.8),
        (2.7, 0.8),
        (1.7, 2.9),
        (0.0, 3.6),
        (-1.7, 2.9),
    ];
    brush.blob(sign, &mouth, line);
    brush.ellipse(sign, (0.0, 2.7), (1.3, 0.7), Material::Coral.shade());
    sign.outline();
}

fn lamp(brush: Brush, sign: &mut Canvas) {
    let light = Material::Glow;
    let bulb = [
        (0.0, -5.2),
        (2.6, -4.2),
        (3.4, -1.7),
        (2.3, 0.5),
        (1.5, 2.0),
        (1.5, 2.0),
        (-1.5, 2.0),
        (-1.5, 2.0),
        (-2.3, 0.5),
        (-3.4, -1.7),
        (-2.6, -4.2),
    ];
    brush.blob(sign, &bulb, light.base());
    brush.line(
        sign,
        &[(-2.2, -1.9), (-1.6, -3.4), (-0.6, -4.0)],
        light.light(),
    );
    let wire = [
        (-0.9, 1.6),
        (-0.9, -0.6),
        (0.0, 0.2),
        (0.9, -0.6),
        (0.9, 1.6),
    ];
    brush.line(sign, &wire, Material::Mustard.shade());
    let metal = Material::Steel;
    for (y, half, ink) in [
        (2.75, 1.5, metal.shade()),
        (3.75, 1.5, metal.deep()),
        (4.75, 0.9, metal.shade()),
    ] {
        let ring = [
            (-half, y - 0.5),
            (half, y - 0.5),
            (half, y + 0.5),
            (-half, y + 0.5),
        ];
        brush.polygon(sign, &ring, ink);
    }
    sign.outline();
}
