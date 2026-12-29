//! The body and the skin: legs, arms and head. An arm and a leg are round pieces between two joints, in the color of what
//! covers them.

use super::looks::{BodyShape, Bottom, HairStyle, Top};
use super::stances::{Hand, LegOnFoot, Mood, Stance};
use super::{Drawing, View};
use crate::pixel_art::brush::{
    Brush, ROUND, SOFT, Spot, in_the_shadow, keep_over, put_with_edge, shade,
};
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::{Material, Tone};

/// How far from the middle of the chair the middle of each leg is.
pub(super) const SIDE: f32 = 2.0;
/// Where a thigh begins and ends, before the middle of the chair and over the floor. It lies on the seat, and bends right
/// after the edge of it.
const HIP: Spot = (-3.0, 11.2);
const KNEE: Spot = (8.6, 10.0);
/// The same for who has the back to who looks at the screen. There the seat is before the shin, so the knee is farther from
/// it: otherwise nothing is seen between the seat and the shoe, and the leg looks cut. It is low enough to be below the desk.
const KNEE_FROM_BEHIND: Spot = (11.5, 9.0);

/// Where the fingers point to while somebody types: along the desk, down to the keys.
const ON_THE_KEYS: Spot = (-0.96, -0.28);

/// The joints of one leg of who sits, on the screen.
#[derive(Debug, Clone, Copy)]
pub(super) struct SeatedLeg {
    pub(super) hip: Spot,
    pub(super) knee: Spot,
    /// The middle of the foot, on the floor.
    pub(super) foot: Spot,
}

impl SeatedLeg {
    /// The foot is that far before the middle of the chair, and `side` is from the middle to the lower left.
    pub(super) fn of(view: View, side: f32, foot: f32) -> Self {
        let knee = match view {
            View::Front => KNEE,
            View::Back => KNEE_FROM_BEHIND,
        };
        Self {
            hip: on_the_chair(view, side, HIP),
            knee: on_the_chair(view, side, knee),
            foot: on_the_chair(view, side, (foot, 0.0)),
        }
    }
}

/// Where a point over the floor is on the picture: that far before the middle of the chair, that high, and that far to the
/// lower left.
pub(super) fn on_the_chair(view: View, side: f32, (forward, h): Spot) -> Spot {
    match view {
        View::Front => (forward - side, f32::midpoint(forward, side) - h),
        View::Back => (-forward - side, (side - forward) / 2.0 - h),
    }
}

impl Drawing {
    pub(super) fn legs_on_foot(&mut self, view: View, body: Brush, [near, far]: [LegOnFoot; 2]) {
        let hip = self.look.body.measures().hips * 0.5;
        // The far leg is in the shadow of the closer one.
        self.leg_on_foot(view, body, (hip + 0.4, -13.0), far, true);
        self.leg_on_foot(view, body, (-hip + 0.1, -13.0), near, false);
        self.cloth_over_the_legs(body);
    }

    fn leg_on_foot(&mut self, view: View, body: Brush, hip: Spot, leg: LegOnFoot, is_far: bool) {
        let feet = self.brush;
        let foot = leg.foot;
        let hip = body.seen_from(feet, hip);
        let knee = (
            f32::midpoint(hip.0, foot.0) + leg.bend,
            f32::midpoint(hip.1, foot.1),
        );
        let ankle = (foot.0, foot.1 - 1.2);
        let thick = self.look.body.measures().leg;
        let cloth = self.look.pants;
        let mut drawn = self.canvas.another();
        self.shin(&mut drawn, knee, ankle);
        match self.look.bottom {
            Bottom::Trousers => {
                feet.limb(&mut drawn, hip, knee, (thick + 0.2, thick), cloth.base());
            }
            Bottom::Shorts => {
                let radius = (thick + 0.2, thick + 0.25);
                feet.limb(
                    &mut drawn,
                    hip,
                    (knee.0, knee.1 - 0.2),
                    radius,
                    cloth.base(),
                );
            }
            // It is drawn over both legs.
            Bottom::Skirt => {}
        }
        shade(&mut drawn, ROUND);
        if self.look.bottom == Bottom::Trousers {
            // Folds at the knee and over the shoe.
            for (from, to) in [
                ((knee.0 - 1.6, knee.1 + 0.3), (knee.0 + 0.3, knee.1 + 0.9)),
                ((knee.0 - 0.4, knee.1 - 0.8), (knee.0 + 1.4, knee.1 - 0.4)),
                ((foot.0 - 2.0, foot.1 - 2.6), (foot.0 + 0.2, foot.1 - 2.0)),
                ((foot.0 - 0.4, foot.1 - 3.4), (foot.0 + 1.6, foot.1 - 3.0)),
            ] {
                feet.line(&mut drawn, &[from, to], cloth.shade());
            }
        }
        if is_far {
            in_the_shadow(&mut drawn);
        }
        put_with_edge(&mut self.canvas, &drawn, Tone::Deep);
        let shoe = self.shoe(view, foot, is_far);
        put_with_edge(&mut self.canvas, &shoe, Tone::Line);
    }

    /// From the knee to the ankle: cloth, or the skin and a sock.
    pub(super) fn shin(&self, layer: &mut Canvas, knee: Spot, ankle: Spot) {
        let feet = self.brush;
        let thick = self.look.body.measures().leg;
        if self.look.bottom == Bottom::Trousers {
            let cloth = self.look.pants.base();
            feet.limb(layer, knee, ankle, (thick, thick - 0.2), cloth);
            return;
        }
        let skin = self.look.skin.base();
        feet.limb(layer, knee, ankle, (thick - 0.4, thick - 0.65), skin);
        let sock = (ankle.0, ankle.1 - 1.6);
        let radius = (thick - 0.45, thick - 0.45);
        feet.limb(layer, sock, ankle, radius, Material::Paper.base());
    }

    pub(super) fn shoe(&self, view: View, (x, y): Spot, is_far: bool) -> Canvas {
        let feet = self.brush;
        let color = self.look.shoes;
        let mut shoe = self.canvas.another();
        let turned = |points: &[Spot]| -> Vec<Spot> {
            let place = |(dx, dy): &Spot| match view {
                View::Front => (x + dx, y + dy),
                View::Back => (x - dx, y + dy - 0.8),
            };
            points.iter().map(place).collect()
        };
        let upper = turned(&[
            (-2.2, 0.9),
            (-2.2, -1.0),
            (-1.2, -1.9),
            (0.9, -1.8),
            (2.2, -0.6),
            (4.0, 0.0),
            (4.5, 1.2),
        ]);
        feet.blob(&mut shoe, &upper, color.base());
        shade(&mut shoe, ROUND);
        let sole = turned(&[(-2.3, 0.5), (4.6, 0.5), (4.2, 1.6), (-2.0, 1.6)]);
        let is_light = matches!(color, Material::Linen | Material::Chalk);
        let (edge, lace) = if is_light {
            (color.shade(), color.deep())
        } else {
            (Material::Linen.base(), Material::Linen.light())
        };
        feet.polygon(&mut shoe, &sole, edge);
        for (dx, dy) in [(0.9, -1.0), (1.9, -0.4)] {
            let across = turned(&[(dx - 0.2, dy + 0.3), (dx + 0.5, dy - 0.2)]);
            feet.line(&mut shoe, &across, lace);
        }
        if is_far {
            in_the_shadow(&mut shoe);
        }
        shoe
    }

    /// The thighs lie on the seat, the knees bend at its edge and the feet are on the floor. The farther leg is in the shadow
    /// of the other, and that is all that separates them: a dark line there, or at the hip, looks like a cut.
    pub(super) fn seated_legs(&mut self, view: View, [near, far]: [f32; 2]) {
        for (side, foot, is_far) in [(-SIDE, far, true), (SIDE, near, false)] {
            let leg = SeatedLeg::of(view, side, foot);
            let ankle = (leg.foot.0, leg.foot.1 - 1.2);
            let mut shin = self.canvas.another();
            self.shin(&mut shin, leg.knee, ankle);
            let mut thigh = self.canvas.another();
            self.thigh(&mut thigh, leg.hip, leg.knee);
            let shoe = self.shoe(view, leg.foot, is_far);
            match view {
                // One piece, for the light to leave no mark at the knee.
                View::Front => {
                    shin.put(&thigh, false);
                    shade(&mut shin, ROUND);
                    self.folds_of_who_sits(&mut shin, leg);
                    if is_far {
                        in_the_shadow(&mut shin);
                    }
                    put_with_edge(&mut self.canvas, &shin, Tone::Deep);
                    put_with_edge(&mut self.canvas, &shoe, Tone::Line);
                }
                View::Back => {
                    for part in [&mut shin, &mut thigh] {
                        shade(part, ROUND);
                        self.folds_of_who_sits(part, leg);
                        if is_far {
                            in_the_shadow(part);
                        }
                    }
                    put_with_edge(&mut self.below, &shin, Tone::Deep);
                    put_with_edge(&mut self.below, &shoe, Tone::Line);
                    put_with_edge(&mut self.canvas, &thigh, Tone::Deep);
                }
            }
        }
    }

    pub(super) fn thigh(&self, layer: &mut Canvas, hip: Spot, knee: Spot) {
        let feet = self.brush;
        let thick = self.look.body.measures().leg;
        let wide = if self.look.bottom == Bottom::Skirt {
            0.5
        } else {
            0.1
        };
        let radius = (thick + 0.2 + wide, thick + wide);
        feet.limb(layer, hip, knee, radius, self.look.pants.base());
    }

    fn folds_of_who_sits(&self, layer: &mut Canvas, SeatedLeg { hip, knee, foot }: SeatedLeg) {
        let feet = self.brush;
        let fold = self.look.pants.shade();
        let to_the_hip = (hip.0 - knee.0).signum();
        // Around the thigh, close to the knee.
        for (along, down) in [(1.8, 0.6), (5.0, 1.8)] {
            let x = knee.0 + along * to_the_hip;
            let y = knee.1 + (hip.1 - knee.1) * along / (hip.0 - knee.0).abs().max(1.0);
            feet.line(
                layer,
                &[(x, y - 1.0), (x + 0.6 * to_the_hip, y + down)],
                fold,
            );
        }
        if self.look.bottom == Bottom::Trousers {
            feet.line(
                layer,
                &[(foot.0 - 1.4, foot.1 - 2.6), (foot.0 + 1.4, foot.1 - 2.0)],
                fold,
            );
        }
    }

    /// The joints of both arms, for the width of this body. A hand that holds something stays where that is.
    pub(super) fn arms_of(&self, stance: &Stance) -> [[Spot; 3]; 2] {
        /// Of the body for which the poses were made.
        const USUAL_HALF: f32 = 5.2;
        let size = self.look.body.measures();
        let at_the_shoulder = size.shoulders - USUAL_HALF;
        let at_the_elbow = size.shoulders.max(size.waist) - USUAL_HALF;
        let at_the_hand = if stance.are_the_hands_free() {
            at_the_elbow
        } else {
            0.0
        };
        let moved = |arm: [Spot; 3], side: f32| {
            let [shoulder, elbow, hand] = arm;
            [
                (shoulder.0 + side * at_the_shoulder, shoulder.1),
                (elbow.0 + side * at_the_elbow, elbow.1),
                (hand.0 + side * at_the_hand, hand.1),
            ]
        };
        [moved(stance.near_arm, -1.0), moved(stance.far_arm, 1.0)]
    }

    /// From the shoulder over the elbow to the wrist.
    pub(super) fn arm(
        &mut self,
        body: Brush,
        [shoulder, elbow, wrist]: [Spot; 3],
        hand: Hand,
        is_far: bool,
    ) {
        let thick = self.look.body.measures().arm;
        let (cloth, skin) = (self.look.sleeve(), self.look.skin);
        let sleeve = Sleeve::of(self.look.clothes);
        let mut arm = self.canvas.another();
        let (forearm, thinner) = match sleeve {
            Sleeve::Long => (cloth, 0.0),
            Sleeve::Rolled | Sleeve::Short => (skin, 0.35),
        };
        let radius = (thick - thinner, thick - 0.3 - thinner);
        body.limb(&mut arm, elbow, wrist, radius, forearm.base());
        if sleeve == Sleeve::Short {
            let part = |from: f32, to: f32| from + (to - from) * 0.62;
            let end = (part(shoulder.0, elbow.0), part(shoulder.1, elbow.1));
            let radius = (thick - 0.2, thick - 0.3);
            body.limb(&mut arm, shoulder, elbow, radius, skin.base());
            let radius = (thick + 0.15, thick + 0.35);
            body.limb(&mut arm, shoulder, end, radius, cloth.base());
        } else {
            body.limb(
                &mut arm,
                shoulder,
                elbow,
                (thick + 0.1, thick),
                cloth.base(),
            );
        }
        shade(&mut arm, ROUND);

        // The hand goes on in the direction of the arm.
        let (dx, dy) = (wrist.0 - elbow.0, wrist.1 - elbow.1);
        let length = dx.hypot(dy).max(0.1);
        let (dx, dy) = (dx / length, dy / length);
        let hand = match hand {
            Hand::Closed => self.closed_hand(body, wrist, (dx, dy)),
            Hand::Open => self.open_hand(body, wrist, (dx, dy)),
            Hand::OnTheKeys => self.closed_hand(body, wrist, ON_THE_KEYS),
        };
        put_with_edge(&mut arm, &hand, Tone::Shade);
        let end_of_the_sleeve = match sleeve {
            Sleeve::Long => Some((wrist.0 - dx * 1.5, wrist.1 - dy * 1.5)),
            Sleeve::Rolled => Some(elbow),
            Sleeve::Short => None,
        };
        if let Some((x, y)) = end_of_the_sleeve {
            let across = (-dy * (thick + 0.6), dx * (thick + 0.6));
            let ends = [(x - across.0, y - across.1), (x + across.0, y + across.1)];
            let ink = if self.look.clothes == Top::Sweater {
                self.look.accent.base()
            } else {
                cloth.deep()
            };
            body.line(&mut arm, &ends, ink);
        }
        if sleeve == Sleeve::Long {
            // A fold on the inner side of the elbow.
            let (x, y) = elbow;
            body.line(
                &mut arm,
                &[(x - 0.6, y - 0.4), (x + 1.0, y - 0.2)],
                cloth.shade(),
            );
        }
        if is_far {
            in_the_shadow(&mut arm);
        }
        put_with_edge(&mut self.canvas, &arm, Tone::Line);
    }

    fn open_hand(&self, body: Brush, wrist: Spot, direction: Spot) -> Canvas {
        let skin = self.look.skin;
        let (mut hand, palm) = self.palm(body, wrist, direction);
        // For everybody to see it: one pixel for each finger, and one between them, where the line around goes.
        for (side, long) in [(-1.5, 2.8), (-0.5, 3.6), (0.5, 3.6), (1.5, 2.8)] {
            let x = palm.0 + side;
            body.wire(&mut hand, &[(x, palm.1), (x, palm.1 - long)], skin.base());
        }
        let thumb = (palm.0 + 2.2, palm.1 - 0.4);
        body.limb(&mut hand, palm, thumb, (0.6, 0.45), skin.base());
        shade(&mut hand, SOFT);
        hand
    }

    fn closed_hand(&self, body: Brush, wrist: Spot, (dx, dy): Spot) -> Canvas {
        let skin = self.look.skin;
        let (mut hand, palm) = self.palm(body, wrist, (dx, dy));
        let thumb = (
            palm.0 - dy * 1.2 + dx * 0.2,
            palm.1 + dx.abs() * 0.8 + dy * 0.2,
        );
        body.limb(&mut hand, wrist, thumb, (0.6, 0.55), skin.base());
        shade(&mut hand, SOFT);
        // Two lines are enough to tell the fingers.
        for side in [-0.45, 0.45] {
            let (x, y) = (palm.0 - dy * side, palm.1 + dx * side);
            body.line(
                &mut hand,
                &[(x, y), (x + dx * 1.3, y + dy * 1.3)],
                skin.shade(),
            );
        }
        hand
    }

    /// In a layer of its own, and where its middle is.
    fn palm(&self, body: Brush, wrist: Spot, (dx, dy): Spot) -> (Canvas, Spot) {
        let mut hand = self.canvas.another();
        let palm = (wrist.0 + dx * 1.7, wrist.1 + dy * 1.7);
        body.limb(&mut hand, wrist, palm, (1.25, 1.45), self.look.skin.base());
        (hand, palm)
    }

    pub(super) fn torso(&mut self, view: View, body: Brush, is_seated: bool) {
        // The neck is behind the collar. Without it a head that goes up would leave a gap.
        let mut neck = self.canvas.another();
        let skin = self.look.skin.shade();
        body.limb(&mut neck, (0.6, -25.0), (0.5, -21.6), (2.0, 2.2), skin);
        put_with_edge(&mut self.canvas, &neck, Tone::Line);

        // Who sits at a desk leans to it.
        let lean = match view {
            View::Back if is_seated => 0.4,
            _ => 0.0,
        };
        let size = self.look.body.measures();
        let (top, waist, hem) = (-22.6, -16.4, -11.8);
        let belly = if self.look.body == BodyShape::Round {
            0.5
        } else {
            0.0
        };
        let outline = [
            (-1.8 + lean, top - 0.5),
            (2.0 + lean, top - 0.5),
            (size.shoulders - 0.8 + lean, top + 0.3),
            (size.shoulders + lean, top + 2.4),
            (size.waist + belly + lean * 0.5, waist),
            (size.hips, hem),
            (size.hips, hem),
            (0.0, hem + 0.9),
            (-size.hips, hem),
            (-size.hips, hem),
            (-size.waist + lean * 0.5, waist),
            (-size.shoulders + lean, top + 2.4),
            (-size.shoulders + 0.8 + lean, top + 0.3),
        ];
        let mut torso = self.canvas.another();
        body.blob(&mut torso, &outline, self.look.sleeve().base());
        shade(&mut torso, ROUND);
        match view {
            View::Front => self.front_of_the_clothes(body, &mut torso),
            View::Back => self.back_of_the_clothes(body, &mut torso),
        }
        // Between the shirt and the trousers a dark line would cut the body in two.
        put_with_edge(&mut self.canvas, &torso, Tone::Deep);
        self.over_the_clothes(view, body);
    }

    /// The back of who sleeps on the desk, from the shoulders at the left to the chair at the right.
    pub(super) fn bent_back(&mut self, frame: u8) {
        let breath = if frame % 2 == 1 { -1.0 } else { 0.0 };
        let body = self.brush;
        let outline = [
            (-6.6, -15.4),
            (-7.0, -18.0),
            (-4.4, -21.0 + breath),
            (0.6, -23.0 + breath),
            (5.4, -23.0 + breath),
            (9.0, -19.4 + breath),
            (9.2, -13.0),
            (8.4, -9.8),
            (8.4, -9.8),
            (2.6, -9.8),
            (0.0, -12.6),
            (-3.0, -14.4),
        ];
        let mut back = self.canvas.another();
        body.blob(&mut back, &outline, self.look.sleeve().base());
        shade(&mut back, ROUND);
        self.clothes_of_a_bent_back(&mut back);
        put_with_edge(&mut self.canvas, &back, Tone::Deep);
    }

    pub(super) fn head(&mut self, view: View, head: Brush, mood: Mood) {
        let skin = self.look.skin;
        let outline: &[Spot] = match view {
            View::Front => &[
                (-6.0, -28.0),
                (-6.0, -32.0),
                (-3.4, -34.8),
                (0.6, -35.4),
                (4.4, -34.2),
                (6.3, -31.0),
                (6.2, -27.2),
                (4.9, -24.4),
                (2.2, -22.9),
                (-1.4, -23.0),
                (-4.4, -24.6),
            ],
            View::Back => &[
                (-6.0, -29.0),
                (-5.6, -32.6),
                (-3.0, -35.0),
                (1.0, -35.4),
                (4.6, -33.8),
                (6.2, -30.6),
                (5.8, -26.6),
                (3.6, -23.6),
                (-0.6, -23.0),
                (-3.8, -23.6),
                (-5.6, -25.4),
                (-6.5, -27.2),
            ],
        };
        let mut drawn = self.canvas.another();
        head.blob(&mut drawn, outline, skin.base());
        shade(&mut drawn, SOFT);
        put_with_edge(&mut self.canvas, &drawn, Tone::Line);
        match view {
            // The scarf is around the face, so it goes below it.
            View::Front if self.look.hair_style == HairStyle::Scarf => {
                super::hair::hair(&mut self.canvas, head, &self.look, view);
                self.opening_of_the_scarf(head);
                self.face(head, mood);
            }
            View::Front => {
                self.face(head, mood);
                super::hair::hair(&mut self.canvas, head, &self.look, view);
            }
            View::Back => {
                self.edge_of_the_face(head);
                super::hair::hair(&mut self.canvas, head, &self.look, view);
            }
        }
        if self.look.hair_style.shows_the_ear() {
            self.ear(view, head);
        }
        if self.look.hair_style == HairStyle::Bald {
            let light = match view {
                View::Front => [(-3.6, -32.4), (-1.6, -33.8)],
                View::Back => [(0.0, -33.4), (2.6, -32.6)],
            };
            head.line(&mut self.canvas, &light, skin.light());
        }
        self.on_the_head(view, head);
    }

    fn opening_of_the_scarf(&mut self, head: Brush) {
        let opening = [
            (-3.6, -26.6),
            (-3.8, -30.0),
            (-1.6, -32.8),
            (2.0, -33.3),
            (5.2, -31.8),
            (6.2, -28.6),
            (5.4, -25.0),
            (2.6, -23.0),
            (-1.2, -23.6),
        ];
        let mut face = self.canvas.another();
        head.blob(&mut face, &opening, self.look.skin.base());
        shade(&mut face, SOFT);
        keep_over(&mut face, &self.canvas);
        put_with_edge(&mut self.canvas, &face, Tone::Deep);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sleeve {
    Long,
    /// Up to the elbow.
    Rolled,
    Short,
}

impl Sleeve {
    fn of(clothes: Top) -> Self {
        match clothes {
            Top::Tee | Top::PrintedTee | Top::Dress => Self::Short,
            Top::Shirt => Self::Rolled,
            Top::Blazer
            | Top::Hoodie
            | Top::Cardigan
            | Top::StripedShirt
            | Top::Sweater
            | Top::Dungarees
            | Top::Coat => Self::Long,
        }
    }
}
