//! What is in the hands of somebody, and what floats around them.

use super::Drawing;
use super::stances::{Held, Stance};
use crate::pixel_art::brush::{Brush, ROUND, Spot, put_with_edge, shade};
use crate::pixel_art::palette::{Material, Tone};

const MUG: &[&str] = &[
    "..CCCCCCCC.....",
    ".CkkkkkkkkC....",
    "cCkkkkkkkkCc...",
    "ccCCCCCCCCcccc.",
    "cccccccccccc.cc",
    "cccccccccccc..c",
    "caaaaaaaaaac..c",
    "caaaaaaaaaac.cc",
    "cccccccccccccc.",
    "cccccccccccc...",
    ".cccccccccc....",
    "..cccccccc.....",
];

const DROP: &[&str] = &["..l.", "..l.", ".ll.", ".lll", "llld", "lldd", ".dd."];

/// Where each piece of confetti is, from the middle of the floor, in the two pictures. It falls from one to the other, and
/// never over the head.
const CONFETTI: [[Spot; 15]; 2] = [
    [
        (-4.0, -51.0),
        (4.5, -49.5),
        (-14.5, -49.0),
        (12.5, -49.0),
        (-9.5, -46.5),
        (-5.0, -46.5),
        (9.5, -45.5),
        (-17.5, -43.5),
        (17.5, -42.5),
        (-15.0, -41.0),
        (15.5, -39.5),
        (-17.5, -37.5),
        (17.5, -36.5),
        (-15.5, -34.5),
        (15.5, -33.5),
    ],
    [
        (-12.0, -49.5),
        (13.5, -48.5),
        (16.5, -46.5),
        (-16.0, -45.5),
        (17.5, -43.5),
        (-17.5, -42.5),
        (16.5, -41.0),
        (-15.5, -39.5),
        (15.5, -38.0),
        (-17.5, -36.5),
        (16.5, -34.5),
        (-14.5, -33.5),
        (14.5, -32.0),
        (-15.5, -30.5),
        (17.5, -30.0),
    ],
];

impl Drawing {
    pub(super) fn held(&mut self, body: Brush, stance: &Stance) {
        match stance.held {
            Some(Held::Sheet(at)) => self.sheet(body.moved(at)),
            Some(Held::Mug { at, steam }) => self.mug(body.moved(at), steam),
            None => {}
        }
    }

    fn sheet(&mut self, middle: Brush) {
        const HALF: Spot = (4.5, 5.5);
        let paper = Material::Paper;
        let mut sheet = self.canvas.another();
        // With a folded corner.
        let outline = [
            (-HALF.0, -HALF.1),
            (HALF.0 - 2.0, -HALF.1),
            (HALF.0, -HALF.1 + 2.0),
            (HALF.0, HALF.1),
            (-HALF.0, HALF.1),
        ];
        middle.polygon(&mut sheet, &outline, paper.base());
        let corner = [
            (HALF.0 - 2.0, -HALF.1),
            (HALF.0, -HALF.1 + 2.0),
            (HALF.0 - 2.0, -HALF.1 + 2.0),
        ];
        middle.polygon(&mut sheet, &corner, paper.shade());
        let title = [(-3.5, -4.0), (0.5, -4.0)];
        middle.line(&mut sheet, &title, Material::Ocean.shade());
        for (y, end) in [(-2.0, 3.0), (-0.5, 2.0), (1.0, 3.0), (2.5, 2.5), (4.0, 0.5)] {
            middle.line(&mut sheet, &[(-3.5, y), (end, y)], paper.deep());
        }
        put_with_edge(&mut self.canvas, &sheet, Tone::Line);
    }

    fn mug(&mut self, middle: Brush, steam: usize) {
        let cup = Material::Linen;
        let mut mug = self.canvas.another();
        let accent = self.look.accent;
        middle.letters(&mut mug, MUG, (-3.0, -3.0), |letter| {
            Some(match letter {
                'c' => cup.base(),
                'C' => cup.shade(),
                'k' => Material::Leather.shade(),
                'a' => accent.base(),
                _ => return None,
            })
        });
        shade(&mut mug, ROUND);
        put_with_edge(&mut self.canvas, &mug, Tone::Line);
        let waves: [[Spot; 4]; 2] = [
            [(-1.6, -4.4), (-0.8, -5.6), (-1.8, -7.0), (-1.0, -8.4)],
            [(1.2, -4.4), (0.4, -5.8), (1.4, -7.2), (0.6, -8.6)],
        ];
        let mut air = self.canvas.another();
        for wave in waves {
            let side = if steam == 0 { 1.0 } else { -1.0 };
            let middle_of_the_wave = wave.iter().map(|(x, _)| x).sum::<f32>() / 4.0;
            let wave = wave.map(|(x, y)| (middle_of_the_wave + side * (x - middle_of_the_wave), y));
            middle.wire(&mut air, &wave, Material::Paper.shade());
        }
        self.loose(&air);
    }

    /// A drop beside the head.
    pub(super) fn sweat(&mut self, head: Brush) {
        let mut drop = self.canvas.another();
        head.letters(&mut drop, DROP, (8.8, -37.0), |letter| match letter {
            'l' => Some(Material::Mist.light()),
            'd' => Some(Material::Mist.shade()),
            _ => None,
        });
        self.loose(&drop);
    }

    pub(super) fn confetti(&mut self, picture: usize) {
        let colors = [self.look.accent, Material::CodePink, Material::Mustard];
        let mut air = self.canvas.another();
        for (number, at) in CONFETTI[picture].into_iter().enumerate() {
            let piece = self.brush.moved(at);
            // They turn while they fall.
            let outline = if (number + picture).is_multiple_of(2) {
                [(-1.0, -0.5), (0.5, -0.5), (1.0, 0.5), (-0.5, 0.5)]
            } else {
                [(-0.5, -1.0), (0.5, -0.5), (0.5, 1.0), (-0.5, 0.5)]
            };
            piece.polygon(&mut air, &outline, colors[number % colors.len()].base());
        }
        self.loose(&air);
    }
}
