//! What somebody wears over the hair or over the clothes.

use super::looks::{Accessory, HairStyle};
use super::{Drawing, View};
use crate::pixel_art::brush::{Brush, ROUND, Spot, keep_over, put_with_edge, shade};
use crate::pixel_art::palette::{Material, Tone};

impl Drawing {
    pub(super) fn on_the_head(&mut self, view: View, head: Brush) {
        match self.look.accessory {
            Accessory::Headphones => self.headphones(view, head),
            Accessory::Cap if self.look.wears_a_hat() => self.cap(view, head),
            Accessory::SunHat if self.look.wears_a_hat() => self.sun_hat(head),
            Accessory::Cap
            | Accessory::SunHat
            | Accessory::None
            | Accessory::Earrings
            | Accessory::Badge
            | Accessory::Backpack => {}
        }
    }

    fn headphones(&mut self, view: View, head: Brush) {
        // As high as the hair that is under the band.
        let high = match self.look.hair_style {
            HairStyle::Curls => 2.6,
            // The high part of it is over the forehead.
            HairStyle::Quiff if view == View::Front => 1.6,
            HairStyle::Quiff => 0.8,
            HairStyle::Cropped => -1.4,
            HairStyle::Bald => -2.4,
            _ => 0.0,
        };
        let (arch, cup_at): ([Spot; 6], Spot) = match view {
            View::Front => (
                [
                    (-5.4, -28.0),
                    (-6.2, -34.0),
                    (-3.0, -38.0 - high),
                    (2.0, -38.4 - high),
                    (6.0, -35.0),
                    (7.0, -30.6),
                ],
                (-5.2, -27.4),
            ),
            View::Back => (
                [
                    (-2.0, -29.0),
                    (-3.4, -34.0),
                    (-0.6, -38.4 - high),
                    (3.8, -37.4 - high),
                    (6.6, -33.0),
                    (7.0, -29.0),
                ],
                (-1.8, -27.8),
            ),
        };
        let mut band = self.canvas.another();
        let metal = Material::Graphite;
        for (down, ink) in [(0.0, metal.light()), (0.6, metal.base())] {
            head.wire(&mut band, &arch.map(|(x, y)| (x, y + down)), ink);
        }
        put_with_edge(&mut self.canvas, &band, Tone::Line);
        let color = self.look.accent;
        let mut cup = self.canvas.another();
        head.ellipse(&mut cup, cup_at, (2.1, 2.7), color.base());
        shade(&mut cup, ROUND);
        head.ellipse(&mut cup, cup_at, (0.8, 1.2), color.light());
        put_with_edge(&mut self.canvas, &cup, Tone::Line);
    }

    fn cap(&mut self, view: View, head: Brush) {
        let color = self.look.accent;
        let (dome, seam, peak): (&[Spot], [Spot; 3], &[Spot]) = match view {
            View::Front => (
                &[
                    (-7.1, -31.0),
                    (-6.6, -35.0),
                    (-2.8, -38.2),
                    (2.2, -38.4),
                    (6.0, -36.0),
                    (7.4, -32.2),
                    (2.4, -32.8),
                    (-3.0, -31.8),
                ],
                [(-0.4, -38.2), (2.0, -35.6), (2.6, -32.8)],
                &[
                    (-0.6, -32.8),
                    (4.0, -33.4),
                    (7.6, -32.6),
                    (9.8, -30.8),
                    (8.4, -30.2),
                    (4.6, -31.4),
                    (1.0, -31.4),
                ],
            ),
            View::Back => (
                &[
                    (-7.0, -31.6),
                    (-6.4, -35.2),
                    (-2.6, -38.2),
                    (2.4, -38.2),
                    (6.4, -35.4),
                    (7.3, -31.2),
                    (2.0, -30.2),
                    (-3.4, -31.0),
                ],
                [(0.4, -38.0), (1.6, -34.0), (1.4, -30.6)],
                &[(-6.6, -32.6), (-9.8, -32.8), (-10.6, -31.4), (-7.0, -31.0)],
            ),
        };
        let mut cap = self.canvas.another();
        head.blob(&mut cap, dome, color.base());
        shade(&mut cap, ROUND);
        head.line(&mut cap, &seam, color.shade());
        put_with_edge(&mut self.canvas, &cap, Tone::Line);
        let mut front = self.canvas.another();
        head.blob(&mut front, peak, color.shade());
        put_with_edge(&mut self.canvas, &front, Tone::Line);
    }

    fn sun_hat(&mut self, head: Brush) {
        let (straw, ribbon) = (self.look.accent, self.look.under);
        let mut brim = self.canvas.another();
        head.ellipse(&mut brim, (0.2, -32.4), (9.6, 2.4), straw.base());
        shade(&mut brim, ROUND);
        put_with_edge(&mut self.canvas, &brim, Tone::Line);
        let dome = [
            (-6.2, -32.8),
            (-5.8, -36.0),
            (-3.0, -38.6),
            (3.0, -38.6),
            (6.0, -36.0),
            (6.6, -32.8),
            (0.2, -31.8),
        ];
        let mut hat = self.canvas.another();
        head.blob(&mut hat, &dome, straw.base());
        shade(&mut hat, ROUND);
        let whole = hat.clone();
        let mut band = hat.another();
        head.limb(
            &mut band,
            (-7.0, -33.8),
            (0.2, -33.0),
            (0.9, 0.9),
            ribbon.base(),
        );
        head.limb(
            &mut band,
            (0.2, -33.0),
            (7.4, -33.8),
            (0.9, 0.9),
            ribbon.base(),
        );
        shade(&mut band, ROUND);
        keep_over(&mut band, &whole);
        hat.put(&band, false);
        put_with_edge(&mut self.canvas, &hat, Tone::Deep);
    }

    pub(super) fn over_the_clothes(&mut self, view: View, body: Brush) {
        match (self.look.accessory, view) {
            (Accessory::Badge, View::Front) => self.badge(body),
            (Accessory::Backpack, View::Front) => self.straps_of_the_backpack(body),
            (Accessory::Backpack, View::Back) => self.backpack(body),
            _ => {}
        }
    }

    fn badge(&mut self, body: Brush) {
        let ribbon = self.look.accent.deep();
        let mut badge = self.canvas.another();
        body.wire(&mut badge, &[(-1.4, -21.8), (1.2, -16.4)], ribbon);
        body.wire(&mut badge, &[(3.0, -21.8), (1.6, -16.4)], ribbon);
        let card = [(-0.2, -16.6), (2.8, -16.6), (2.8, -13.0), (-0.2, -13.0)];
        body.polygon(&mut badge, &card, Material::Paper.base());
        let words = Material::Fog.deep();
        body.line(
            &mut badge,
            &[(0.4, -15.4), (1.2, -15.4)],
            Material::Ocean.base(),
        );
        body.line(&mut badge, &[(0.4, -13.9), (2.2, -13.9)], words);
        put_with_edge(&mut self.canvas, &badge, Tone::Line);
    }

    fn straps_of_the_backpack(&mut self, body: Brush) {
        let color = self.look.accent.base();
        let mut straps = self.canvas.another();
        for [from, through, to] in [
            [(-3.4, -23.2), (-3.6, -18.6), (-4.6, -15.0)],
            [(4.0, -23.2), (4.2, -18.6), (4.8, -15.4)],
        ] {
            body.limb(&mut straps, from, through, (0.8, 0.8), color);
            body.limb(&mut straps, through, to, (0.8, 0.8), color);
        }
        keep_over(&mut straps, &self.canvas);
        put_with_edge(&mut self.canvas, &straps, Tone::Line);
    }

    fn backpack(&mut self, body: Brush) {
        let color = self.look.accent;
        let bag = [
            (-3.0, -22.4),
            (0.6, -23.4),
            (4.4, -22.4),
            (5.4, -18.0),
            (5.0, -12.6),
            (0.8, -11.8),
            (-3.6, -12.6),
            (-4.0, -18.0),
        ];
        let mut backpack = self.canvas.another();
        body.blob(&mut backpack, &bag, color.base());
        shade(&mut backpack, ROUND);
        let zip = [(-3.0, -18.8), (0.7, -19.8), (4.6, -18.8)];
        body.line(&mut backpack, &zip, color.deep());
        let pocket = [(-2.4, -16.4), (3.8, -16.4), (3.6, -13.0), (-2.2, -13.0)];
        let mut front = self.canvas.another();
        body.polygon(&mut front, &pocket, color.base());
        shade(&mut front, ROUND);
        put_with_edge(&mut backpack, &front, Tone::Deep);
        put_with_edge(&mut self.canvas, &backpack, Tone::Line);
    }
}
