//! What goes over the body: the front and the back of each piece, over the shape of the torso, and the skirts.

use super::Drawing;
use super::looks::{Bottom, Measures, Top};
use crate::pixel_art::brush::{Brush, ROUND, Spot, keep_over, put_with_edge, shade};
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::{Ink, Material, Tone};

/// The torso that is being dressed.
struct Dressing<'a> {
    brush: Brush,
    torso: &'a mut Canvas,
    /// Without any clothes, for nothing to go out of it.
    whole: Canvas,
}

impl Dressing<'_> {
    fn empty(&self) -> Canvas {
        self.whole.another()
    }

    /// Puts one more piece over it.
    fn put(&mut self, mut piece: Canvas, edge: Tone) {
        keep_over(&mut piece, &self.whole);
        put_with_edge(self.torso, &piece, edge);
    }

    fn print(&mut self, mut piece: Canvas) {
        keep_over(&mut piece, &self.whole);
        self.torso.put(&piece, false);
    }

    fn polygon(&mut self, corners: &[Spot], (material, tone): (Material, Tone), edge: Tone) {
        let mut piece = self.empty();
        let ink = Ink { material, tone };
        self.brush.polygon(&mut piece, corners, ink);
        self.put(piece, edge);
    }

    fn line(&mut self, points: &[Spot], material: Material, tone: Tone) {
        let ink = Ink { material, tone };
        self.brush.line(self.torso, points, ink);
    }

    /// The knitted end of a piece of clothing.
    fn ribs(&mut self, color: Material, hips: f32) {
        let seam = [(-hips - 1.0, -13.0), (0.0, -12.2), (hips + 1.0, -13.0)];
        self.line(&seam, color, Tone::Deep);
        let (_, below) = self.brush.pixel((0.0, -12.2));
        for (x, y) in self.torso.positions_of_the_drawing() {
            let is_cloth = self
                .torso
                .get(x, y)
                .is_some_and(|ink| ink.material == color);
            if y > below && x % 2 == 0 && is_cloth {
                self.torso.set(x, y, color.shade());
            }
        }
    }

    fn round_collar(&mut self, color: Material, skin: Material) {
        let mut collar = self.empty();
        let outside = [
            (-2.4, -23.6),
            (3.6, -23.6),
            (2.8, -21.4),
            (0.7, -20.6),
            (-1.6, -21.4),
        ];
        let inside = [
            (-1.7, -23.8),
            (2.9, -23.8),
            (2.2, -21.9),
            (0.7, -21.4),
            (-1.0, -21.9),
        ];
        self.brush.blob(&mut collar, &outside, color.shade());
        self.brush.blob(&mut collar, &inside, skin.shade());
        self.print(collar);
    }

    /// Where the cloth is pulled, from the arm to the waist.
    fn folds(&mut self, color: Material, waist: f32) {
        let near = [(-waist + 0.6, -17.6), (-waist + 2.0, -16.6)];
        let far = [(waist - 1.0, -18.6), (waist - 2.0, -17.2)];
        self.line(&near, color, Tone::Shade);
        self.line(&far, color, Tone::Shade);
    }
}

impl Drawing {
    #[expect(clippy::too_many_lines, reason = "one drawing for each piece")]
    pub(super) fn front_of_the_clothes(&self, brush: Brush, torso: &mut Canvas) {
        let (color, under, accent) = (self.look.top, self.look.under, self.look.accent);
        let skin = self.look.skin;
        let Measures {
            shoulders,
            waist,
            hips,
            ..
        } = self.look.body.measures();
        let whole = torso.clone();
        let mut on = Dressing {
            brush,
            torso,
            whole,
        };
        match self.look.clothes {
            Top::Hoodie => {
                let mut hood = on.empty();
                let outside = [
                    (-4.2, -22.4),
                    (0.6, -23.8),
                    (4.8, -22.6),
                    (3.6, -20.0),
                    (0.8, -18.8),
                    (-2.6, -20.0),
                ];
                let inside = [
                    (-1.8, -22.8),
                    (2.8, -22.8),
                    (2.2, -21.0),
                    (0.7, -20.4),
                    (-1.0, -21.2),
                ];
                brush.blob(&mut hood, &outside, color.base());
                shade(&mut hood, ROUND);
                brush.blob(&mut hood, &inside, under.shade());
                on.put(hood, Tone::Deep);
                for x in [-0.6, 2.0] {
                    on.line(&[(x, -19.6), (x - 0.1, -16.4)], Material::Paper, Tone::Base);
                    on.line(&[(x - 0.1, -16.2), (x - 0.1, -15.8)], accent, Tone::Base);
                }
                // The pocket.
                let (left, right) = (-waist * 0.6, waist * 0.72);
                on.line(
                    &[(left + 0.8, -15.2), (right - 0.6, -15.2)],
                    color,
                    Tone::Shade,
                );
                on.line(
                    &[(left + 0.8, -15.2), (left - 0.4, -13.0)],
                    color,
                    Tone::Deep,
                );
                on.line(
                    &[(right - 0.6, -15.2), (right + 0.5, -13.0)],
                    color,
                    Tone::Deep,
                );
                on.ribs(color, hips);
            }
            Top::Blazer => {
                on.polygon(
                    &[(-1.8, -23.6), (3.6, -23.6), (1.6, -15.0)],
                    (under, Tone::Base),
                    Tone::Deep,
                );
                on.polygon(
                    &[
                        (0.2, -22.2),
                        (1.9, -22.2),
                        (1.6, -20.8),
                        (2.2, -17.2),
                        (1.5, -15.6),
                        (0.6, -17.0),
                        (0.7, -20.8),
                    ],
                    (accent, Tone::Base),
                    Tone::Deep,
                );
                for lapel in [
                    [
                        (-2.4, -23.0),
                        (-3.6, -20.4),
                        (-2.2, -19.8),
                        (-2.8, -19.0),
                        (1.4, -14.6),
                        (-1.2, -20.4),
                    ],
                    [
                        (3.8, -23.0),
                        (4.6, -20.6),
                        (3.4, -19.8),
                        (4.0, -19.0),
                        (1.6, -14.6),
                        (2.8, -20.4),
                    ],
                ] {
                    on.polygon(&lapel, (color, Tone::Light), Tone::Deep);
                }
                on.line(&[(1.4, -14.8), (1.1, -11.0)], color, Tone::Line);
                on.line(&[(0.5, -13.6), (0.6, -13.6)], accent, Tone::Base);
                // A handkerchief, and the pocket below.
                on.line(
                    &[(-3.8, -18.0), (-2.8, -18.2)],
                    Material::Paper,
                    Tone::Light,
                );
                on.line(&[(-3.8, -14.0), (-1.8, -13.6)], color, Tone::Deep);
            }
            Top::Cardigan => {
                let mut shirt = on.empty();
                let front = [
                    (-2.2, -23.8),
                    (3.8, -23.8),
                    (3.0, -17.0),
                    (3.4, -10.6),
                    (-0.8, -10.6),
                    (-0.6, -17.0),
                ];
                brush.polygon(&mut shirt, &front, under.base());
                for y in [-21.6, -20.1, -18.6, -17.1, -15.6, -14.1, -12.6] {
                    brush.line(&mut shirt, &[(-3.0, y), (4.6, y + 0.1)], accent.base());
                }
                on.put(shirt, Tone::Deep);
                for y in [-16.6, -14.4, -12.4] {
                    on.line(&[(-1.4, y), (-1.3, y)], accent, Tone::Light);
                }
                on.line(&[(-4.0, -14.8), (-2.4, -14.4)], color, Tone::Deep);
                on.ribs(color, hips);
            }
            Top::Tee | Top::PrintedTee => {
                on.round_collar(color, skin);
                if self.look.clothes == Top::PrintedTee {
                    // A sun, and a wave far enough below it for the two not to become one thing.
                    let mut print = on.empty();
                    brush.ellipse(&mut print, (0.9, -18.4), (1.5, 1.5), accent.base());
                    for y in [-14.9, -14.4] {
                        let wave = [
                            (-1.8, y),
                            (-0.6, y - 0.9),
                            (0.9, y),
                            (2.4, y - 0.9),
                            (3.6, y),
                        ];
                        brush.wire(&mut print, &wave, Material::Paper.base());
                    }
                    on.print(print);
                }
            }
            Top::StripedShirt => {
                on.stripes(accent, shoulders);
                on.round_collar(color, skin);
            }
            Top::Shirt => {
                for collar in [
                    [(-1.8, -23.6), (-3.4, -21.4), (-0.8, -20.0), (0.7, -21.6)],
                    [(3.0, -23.6), (4.4, -21.6), (2.2, -20.0), (0.9, -21.6)],
                ] {
                    on.polygon(&collar, (color, Tone::Light), Tone::Deep);
                }
                on.line(&[(0.8, -20.6), (0.8, -11.0)], color, Tone::Deep);
                for y in [-19.0, -16.8, -14.6, -12.6] {
                    on.line(&[(1.4, y), (1.45, y)], Material::Paper, Tone::Light);
                }
                on.line(&[(-3.6, -18.6), (-1.4, -18.4)], color, Tone::Deep);
                let pocket = [(-3.6, -18.4), (-3.4, -16.4), (-1.5, -16.2), (-1.4, -18.2)];
                on.line(&pocket, color, Tone::Shade);
            }
            Top::Sweater => {
                on.round_collar(color, skin);
                on.knitted_band(accent, shoulders);
                on.ribs(color, hips);
            }
            Top::Dungarees => {
                on.round_collar(under, skin);
                let mut bib = on.empty();
                let front = [
                    (-2.8, -19.0),
                    (3.6, -19.0),
                    (4.0, -15.4),
                    (8.0, -14.4),
                    (8.0, -10.0),
                    (-8.0, -10.0),
                    (-8.0, -14.4),
                    (-3.4, -15.4),
                ];
                brush.polygon(&mut bib, &front, color.base());
                shade(&mut bib, ROUND);
                for (from, to) in [((-3.6, -23.0), (-2.2, -18.6)), ((4.2, -23.0), (3.0, -18.6))] {
                    brush.limb(&mut bib, from, to, (0.75, 0.75), color.base());
                }
                on.put(bib, Tone::Deep);
                for x in [-2.1, 2.9] {
                    on.line(&[(x, -18.4), (x + 0.1, -18.2)], accent, Tone::Light);
                }
                let pocket = [
                    (-1.2, -17.0),
                    (2.0, -17.0),
                    (1.9, -14.6),
                    (0.4, -14.0),
                    (-1.1, -14.6),
                    (-1.2, -17.0),
                ];
                on.line(&pocket, color, Tone::Deep);
            }
            Top::Coat => {
                let shirt = [
                    (-1.6, -23.6),
                    (3.4, -23.6),
                    (2.0, -17.6),
                    (2.4, -10.6),
                    (0.4, -10.6),
                    (0.6, -17.6),
                ];
                on.polygon(&shirt, (under, Tone::Base), Tone::Deep);
                for lapel in [
                    [(-2.4, -23.0), (-3.8, -20.0), (0.4, -16.4), (-1.0, -20.4)],
                    [(3.8, -23.0), (4.8, -20.2), (2.0, -16.4), (2.8, -20.4)],
                ] {
                    on.polygon(&lapel, (color, Tone::Light), Tone::Deep);
                }
                on.belt(accent);
            }
            Top::Dress => {
                on.round_collar(color, skin);
                on.belt(accent);
            }
        }
        if !matches!(self.look.clothes, Top::Dungarees | Top::StripedShirt) {
            on.folds(color, waist);
        }
    }

    pub(super) fn back_of_the_clothes(&self, brush: Brush, torso: &mut Canvas) {
        let (color, under, accent) = (self.look.top, self.look.under, self.look.accent);
        let Measures {
            shoulders, hips, ..
        } = self.look.body.measures();
        let whole = torso.clone();
        let mut on = Dressing {
            brush,
            torso,
            whole,
        };
        let collar = [(-2.6, -22.2), (0.8, -21.6), (4.2, -22.4)];
        let below_the_collar = [(-2.8, -21.6), (0.8, -20.9), (4.4, -21.8)];
        let middle = [(0.9, -17.0), (0.8, -11.0)];
        match self.look.clothes {
            Top::Hoodie => {
                let mut hood = on.empty();
                let outside = [
                    (-3.8, -22.6),
                    (0.6, -23.8),
                    (5.2, -22.8),
                    (5.0, -19.6),
                    (1.4, -16.6),
                    (-2.4, -19.4),
                ];
                brush.blob(&mut hood, &outside, color.base());
                shade(&mut hood, ROUND);
                let fold = [(-2.2, -20.6), (1.2, -18.8), (4.0, -20.6)];
                brush.line(&mut hood, &fold, color.shade());
                on.put(hood, Tone::Deep);
                on.ribs(color, hips);
            }
            Top::Blazer | Top::Cardigan => {
                on.line(&collar, under, Tone::Base);
                on.line(&below_the_collar, color, Tone::Deep);
                on.line(&middle, color, Tone::Shade);
                if self.look.clothes == Top::Cardigan {
                    on.ribs(color, hips);
                }
            }
            Top::Shirt => {
                on.line(&collar, color, Tone::Light);
                on.line(&below_the_collar, color, Tone::Deep);
                on.line(
                    &[(-4.6, -19.4), (0.8, -18.8), (5.4, -19.6)],
                    color,
                    Tone::Shade,
                );
            }
            Top::Tee | Top::PrintedTee => on.line(&collar, color, Tone::Deep),
            Top::StripedShirt => {
                on.stripes(accent, shoulders);
                on.line(&collar, color, Tone::Deep);
            }
            Top::Sweater => {
                on.line(&collar, color, Tone::Deep);
                on.knitted_band(accent, shoulders);
                on.ribs(color, hips);
            }
            Top::Dungarees => {
                let mut straps = on.empty();
                for (from, to) in [((-3.4, -23.0), (2.6, -15.6)), ((5.0, -23.0), (-0.6, -15.6))] {
                    brush.limb(&mut straps, from, to, (0.8, 0.8), color.base());
                }
                let waist = [(-9.0, -15.6), (9.0, -15.6), (9.0, -9.0), (-9.0, -9.0)];
                brush.polygon(&mut straps, &waist, color.base());
                on.put(straps, Tone::Deep);
            }
            Top::Coat => {
                on.line(&below_the_collar, color, Tone::Deep);
                on.line(&collar, color, Tone::Light);
                on.belt(accent);
            }
            Top::Dress => {
                on.line(&collar, color, Tone::Deep);
                on.belt(accent);
            }
        }
        if !matches!(self.look.clothes, Top::Dungarees | Top::StripedShirt) {
            on.line(&[(-3.4, -14.6), (-1.6, -15.6)], color, Tone::Shade);
            on.line(&[(-3.8, -16.6), (-2.6, -17.0)], color, Tone::Shade);
        }
    }

    /// The same clothes on the bent back of who sleeps on the desk. The shoulders are at its left end.
    pub(super) fn clothes_of_a_bent_back(&self, back: &mut Canvas) {
        let brush = self.brush;
        let (color, accent) = (self.look.top, self.look.accent);
        let whole = back.clone();
        let mut on = Dressing {
            brush,
            torso: back,
            whole,
        };
        let hem = [(8.0, -16.8), (6.8, -13.6), (6.8, -9.6)];
        match self.look.clothes {
            Top::Hoodie => {
                let mut hood = on.empty();
                let outside = [
                    (-5.8, -20.0),
                    (-1.6, -21.6),
                    (0.6, -19.4),
                    (-1.0, -16.4),
                    (-5.6, -15.8),
                ];
                brush.blob(&mut hood, &outside, color.base());
                shade(&mut hood, ROUND);
                on.put(hood, Tone::Deep);
                on.line(&hem, color, Tone::Deep);
            }
            Top::Sweater | Top::StripedShirt => {
                for x in [-1.0, 1.6, 4.2] {
                    let stripe = [(x + 1.0, -21.6), (x, -17.0), (x + 0.4, -9.8)];
                    on.line(&stripe, accent, Tone::Base);
                }
            }
            _ => {
                on.line(
                    &[(-3.0, -19.0), (1.6, -19.6), (6.4, -17.4)],
                    color,
                    Tone::Shade,
                );
                on.line(&hem, color, Tone::Deep);
            }
        }
    }

    /// Over both legs of who stands. A coat is as long as a skirt, and open: a skirt is seen below it.
    pub(super) fn cloth_over_the_legs(&mut self, body: Brush) {
        if self.look.bottom == Bottom::Skirt {
            let mut skirt = self.skirt(body, self.look.pants);
            if self.look.clothes == Top::Dress {
                let hips = self.look.body.measures().hips;
                let hem = [(-hips - 2.0, -5.6), (hips * 0.3, -5.0), (hips + 2.2, -6.4)];
                body.line(&mut skirt, &hem, self.look.accent.base());
            }
            put_with_edge(&mut self.canvas, &skirt, Tone::Line);
        }
        if self.look.clothes == Top::Coat {
            let mut tail = self.skirt(body, self.look.top);
            let mut opening = self.canvas.another();
            let front = [(1.0, -13.8), (2.0, -13.8), (3.2, -3.0), (0.2, -3.0)];
            body.polygon(&mut opening, &front, self.look.top.base());
            tail.cut_out(&opening);
            put_with_edge(&mut self.canvas, &tail, Tone::Line);
        }
    }

    /// In a layer of its own.
    fn skirt(&self, body: Brush, cloth: Material) -> Canvas {
        let hips = self.look.body.measures().hips;
        let mut skirt = self.canvas.another();
        let outline = [
            (-hips + 0.2, -13.6),
            (hips + 0.2, -13.6),
            (hips + 1.0, -9.0),
            (hips + 1.8, -5.6),
            (hips * 0.3, -4.2),
            (-hips - 1.6, -4.8),
            (-hips - 0.8, -9.0),
        ];
        body.blob(&mut skirt, &outline, cloth.base());
        shade(&mut skirt, ROUND);
        for (from, to) in [(-0.5, -0.75), (0.02, 0.0), (0.45, 0.7)] {
            let fold = [(hips * from, -10.5), (hips * to, -4.4)];
            body.line(&mut skirt, &fold, cloth.shade());
        }
        skirt
    }
}

impl Dressing<'_> {
    fn stripes(&mut self, ink: Material, half: f32) {
        for y in [-20.4, -18.4, -16.4, -14.4, -12.4] {
            let stripe = [(-half - 2.0, y), (0.6, y + 0.6), (half + 2.0, y)];
            self.line(&stripe, ink, Tone::Base);
        }
    }

    fn belt(&mut self, ink: Material) {
        for (y, tone) in [(-14.4, Tone::Base), (-13.9, Tone::Shade)] {
            self.line(&[(-9.0, y), (0.6, y + 0.6), (9.0, y)], ink, tone);
        }
    }

    /// Small diamonds between two lines.
    fn knitted_band(&mut self, ink: Material, half: f32) {
        let half = half + 1.0;
        for y in [-18.9, -15.5] {
            self.line(&[(-half, y), (0.0, y + 0.5), (half, y)], ink, Tone::Base);
        }
        let mut x = -half;
        while x < half {
            let y = -16.8 - x.abs() * 0.08;
            let diamond = [
                (x, y),
                (x + 0.5, y - 0.5),
                (x + 1.0, y),
                (x + 0.5, y + 0.5),
                (x, y),
            ];
            self.line(&diamond, Material::Paper, Tone::Shade);
            x += 2.2;
        }
    }
}
