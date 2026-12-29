//! The face: eyes and mouth for each mood, beards, glasses and the ear. What is over the face never has a line around it,
//! which would cover the eyes.

use super::looks::{Accessory, Beard, Glasses};
use super::stances::Mood;
use super::{Drawing, View};
use crate::pixel_art::brush::{Brush, ROUND, Spot, keep_over, put_with_edge, shade};
use crate::pixel_art::palette::{Material, Tone};

type Rows = &'static [&'static str];

/// The upper left corner of the grids of [`Mood::face`].
const CORNER_OF_THE_FACE: Spot = (-1.6, -31.0);
const CORNER_OF_THE_GLASSES: Spot = (-4.1, -30.6);

impl Mood {
    /// Pixel by pixel, from the row of the eyebrows down to the mouth: `h` the eyebrows, `e` the lashes and the pupils, `i`
    /// the iris, `w` white, `b` the cheeks and the eyelids, `n` and `l` the nose, `m` the mouth, `r` the lower lip and `t`
    /// the teeth.
    fn face(self) -> Rows {
        match self {
            Self::Calm => &[
                ".hhhh....hhhh..",
                "h.............h",
                ".eeee....eeee..",
                ".wwee....wwee..",
                ".wwie....wwie..",
                ".wwee....wwee..",
                "........l......",
                "........nn.....",
                "bbb..........bb",
                "bbb..........bb",
                "......m...m....",
                ".......mmm.....",
                "........r......",
            ],
            Self::Happy => &[
                ".hhhh....hhhh..",
                "h.............h",
                ".eeee....eeee..",
                ".wwee....wwee..",
                ".wwie....wwie..",
                ".bbbb....bbbb..",
                "........l......",
                "bbb.....nn...bb",
                "bbbb.........bb",
                "bbb..mmmmmmm.bb",
                ".....mtttttm...",
                "......mrrrm....",
                ".......mmm.....",
            ],
            Self::Worried => &[
                "...hh....hh....",
                ".hh........hh..",
                ".eeee....eeee..",
                ".wwww....wwww..",
                ".wwee....wwee..",
                ".wwee....wwee..",
                "........l......",
                "........nn.....",
                "...............",
                "...............",
                ".......mmm.....",
                "......m...m....",
                "...............",
            ],
            Self::Focused => &[
                ".hhhh....hhhh..",
                "...............",
                "...............",
                ".bbbb....bbbb..",
                ".eeee....eeee..",
                ".wwie....wwie..",
                "........l......",
                "........nn.....",
                "bbb..........bb",
                "bbb..........bb",
                "...............",
                ".......mmm.....",
                "........r......",
            ],
            Self::Asleep => &[
                "...............",
                ".hhhh....hhhh..",
                "...............",
                "...............",
                ".e..e....e..e..",
                "..ee......ee...",
                "........l......",
                "........nn.....",
                "bbb..........bb",
                "bbb..........bb",
                "...............",
                ".......mm......",
                ".......mm......",
            ],
        }
    }
}

impl Drawing {
    pub(super) fn face(&mut self, head: Brush, mood: Mood) {
        let look = self.look;
        let skin = look.skin;
        self.beard(head);
        let ink_of = |letter: char| {
            Some(match letter {
                'e' => Material::Raven.line(),
                'i' => Material::Chestnut.base(),
                'w' => Material::Paper.light(),
                'h' => look.hair.deep(),
                'n' | 'b' => skin.shade(),
                'l' => skin.light(),
                'm' => skin.line(),
                'r' => skin.deep(),
                't' => Material::Paper.base(),
                _ => return None,
            })
        };
        let mut face = self.canvas.another();
        head.letters(&mut face, mood.face(), CORNER_OF_THE_FACE, ink_of);
        if look.beard == Beard::Full {
            // Its hair covers the cheeks.
            let (_, below_the_eyes) = head.pixel((0.0, CORNER_OF_THE_FACE.1 + 3.0));
            for (x, y) in face.positions_of_the_drawing() {
                if y > below_the_eyes && face.get(x, y) == Some(skin.shade()) {
                    face.clear(x, y);
                }
            }
        }
        self.canvas.put(&face, false);
        if look.beard == Beard::Moustache {
            let mut hairs = self.canvas.another();
            let outline = [
                (-0.4, -25.2),
                (1.0, -26.5),
                (2.6, -26.8),
                (4.2, -26.5),
                (5.4, -25.2),
                (3.6, -25.3),
                (2.6, -25.6),
                (1.6, -25.3),
            ];
            head.blob(&mut hairs, &outline, look.hair.base());
            keep_over(&mut hairs, &self.canvas);
            self.canvas.put(&hairs, false);
        }
        // Who sleeps took them off.
        if mood != Mood::Asleep {
            self.glasses(head);
        }
    }

    fn beard(&mut self, head: Brush) {
        let skin = self.look.skin;
        let ink = match self.look.beard {
            Beard::Full => self.look.hair.base(),
            Beard::Stubble => skin.shade(),
            Beard::None | Beard::Moustache => return,
        };
        let outline = [
            (-5.4, -28.6),
            (-4.2, -28.2),
            (-2.6, -26.4),
            (0.6, -26.0),
            (2.6, -26.7),
            (4.6, -26.0),
            (6.2, -27.2),
            (6.2, -27.2),
            (5.4, -24.0),
            (2.6, -21.8),
            (-1.6, -21.9),
            (-4.6, -24.0),
        ];
        let mut beard = self.canvas.another();
        head.blob(&mut beard, &outline, ink);
        if self.look.beard == Beard::Full {
            shade(&mut beard, ROUND);
        }
        keep_over(&mut beard, &self.canvas);
        // Around the mouth the skin is seen.
        let mut lips = self.canvas.another();
        head.ellipse(&mut lips, (2.5, -25.0), (1.8, 0.8), skin.base());
        beard.put(&lips, false);
        self.canvas.put(&beard, false);
    }

    fn glasses(&mut self, head: Brush) {
        let rows: Rows = match self.look.glasses {
            Glasses::None => return,
            Glasses::Round => &[
                "......gggg.....gggg.",
                ".....g....g...g....g",
                "gggggg....ggggg....g",
                ".....g....g...g....g",
                ".....g....g...g....g",
                ".....g....g...g....g",
                "......gggg.....gggg.",
            ],
            Glasses::Square => &[
                ".....ggggggg.ggggggg",
                "gggggg.....ggg.....g",
                ".....g.....g.g.....g",
                ".....g.....g.g.....g",
                ".....g.....g.g.....g",
                ".....ggggggg.ggggggg",
            ],
        };
        let frame = self.look.frame_of_the_glasses();
        let mut glasses = self.canvas.another();
        head.letters(&mut glasses, rows, CORNER_OF_THE_GLASSES, |_| Some(frame));
        keep_over(&mut glasses, &self.canvas);
        self.canvas.put(&glasses, false);
    }

    /// What is seen of the face of who looks away: the cheek, the beard and the arm of the glasses.
    pub(super) fn edge_of_the_face(&mut self, head: Brush) {
        let look = self.look;
        let cheek = [(-5.4, -25.9), (-4.6, -25.7)];
        head.line(&mut self.canvas, &cheek, look.skin.shade());
        let ink = match look.beard {
            Beard::Full => look.hair.base(),
            Beard::Stubble => look.skin.shade(),
            Beard::Moustache | Beard::None => look.skin.base(),
        };
        let mut beard = self.canvas.another();
        let outline = [
            (-1.6, -27.0),
            (-3.4, -26.0),
            (-5.8, -25.6),
            (-4.6, -23.4),
            (-1.0, -22.6),
            (1.6, -23.2),
        ];
        if matches!(look.beard, Beard::Full | Beard::Stubble) {
            head.blob(&mut beard, &outline, ink);
        }
        keep_over(&mut beard, &self.canvas);
        self.canvas.put(&beard, false);
        if look.glasses != Glasses::None {
            let arm = [(-5.8, -28.8), (-2.4, -28.4)];
            head.line(&mut self.canvas, &arm, look.frame_of_the_glasses());
        }
    }

    pub(super) fn ear(&mut self, view: View, head: Brush) {
        let skin = self.look.skin;
        let (x, y) = match view {
            View::Front => (-5.0, -27.4),
            View::Back => (-1.6, -27.8),
        };
        let mut ear = self.canvas.another();
        head.ellipse(&mut ear, (x, y), (1.3, 1.8), skin.base());
        head.line(&mut ear, &[(x + 0.2, y - 0.5), (x, y + 0.6)], skin.deep());
        put_with_edge(&mut self.canvas, &ear, Tone::Shade);
        if self.look.accessory == Accessory::Earrings {
            let gold = Material::Mustard;
            let (x, y) = head.pixel((x - 0.2, y + 1.9));
            for (y, ink) in (y..).zip([gold.light(), gold.base(), gold.shade()]) {
                self.canvas.set(x, y, ink);
            }
        }
    }
}
