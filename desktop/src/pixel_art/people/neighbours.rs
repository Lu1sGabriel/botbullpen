//! Who passes in the street. They have the body, the face and the steps of the people of the office, and other clothes:
//! what an agent wears tells a role, and nobody outside has one. Their colors are softer and no line around them is
//! dark, so that they stay behind the people who work.

use super::looks::{Accessory, Beard, BodyShape, Bottom, Glasses, HairStyle, PersonLook, Top};
use super::stances::{Arms, Hand, Legs, Mood, Stance};
use super::{Drawing, View, view_of};
use crate::office_life::{Direction, Pose};
use crate::pixel_art::PAIR;
use crate::pixel_art::brush::{ROUND, Spot, in_the_shadow, put_with_edge, shade};
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::{Material, Tone};
use crate::pixel_art::street::{
    HANDLEBAR, PEDALS, SEAT_OF_THE_BICYCLE, bicycle, bicycle_with_its_shadow,
};

/// The skin, the hair and its style, the clothes, and the colors of the top, of what is under it, of the accent, of the
/// legs and of the shoes.
const fn look(
    (skin, hair, hair_style): (Material, Material, HairStyle),
    (body, clothes, bottom, accessory): (BodyShape, Top, Bottom, Accessory),
    [top, under, accent, pants, shoes]: [Material; 5],
) -> PersonLook {
    PersonLook {
        body,
        skin,
        hair_style,
        hair,
        beard: Beard::None,
        glasses: Glasses::None,
        clothes,
        top,
        under,
        accent,
        bottom,
        pants,
        shoes,
        accessory,
        chair: None,
    }
}

const NEIGHBOURS: [PersonLook; 10] = [
    look(
        (Material::Bronze, Material::Charcoal, HairStyle::Curls),
        (
            BodyShape::Medium,
            Top::Tee,
            Bottom::Trousers,
            Accessory::Backpack,
        ),
        [
            Material::PaleBlue,
            Material::Linen,
            Material::Brick,
            Material::Denim,
            Material::Linen,
        ],
    ),
    look(
        (Material::Honey, Material::Chestnut, HairStyle::Long),
        (
            BodyShape::Curvy,
            Top::Dress,
            Bottom::Skirt,
            Accessory::SunHat,
        ),
        [
            Material::Rose,
            Material::Brick,
            Material::Cream,
            Material::Rose,
            Material::Leather,
        ],
    ),
    PersonLook {
        glasses: Glasses::Round,
        ..look(
            (Material::Porcelain, Material::Silver, HairStyle::Cropped),
            (
                BodyShape::Round,
                Top::Shirt,
                Bottom::Trousers,
                Accessory::None,
            ),
            [
                Material::Sage,
                Material::Linen,
                Material::Cream,
                Material::Pavement,
                Material::Leather,
            ],
        )
    },
    look(
        (Material::Umber, Material::Charcoal, HairStyle::Ponytail),
        (BodyShape::Slim, Top::Tee, Bottom::Shorts, Accessory::None),
        [
            Material::Cream,
            Material::Linen,
            Material::Pine,
            Material::Pine,
            Material::Linen,
        ],
    ),
    look(
        (Material::Amber, Material::Charcoal, HairStyle::Bob),
        (
            BodyShape::Medium,
            Top::Coat,
            Bottom::Trousers,
            Accessory::None,
        ),
        [
            Material::Oak,
            Material::Linen,
            Material::Walnut,
            Material::Graphite,
            Material::Leather,
        ],
    ),
    PersonLook {
        beard: Beard::Full,
        ..look(
            (Material::Honey, Material::Chestnut, HairStyle::Tousled),
            (BodyShape::Broad, Top::Tee, Bottom::Trousers, Accessory::Cap),
            [
                Material::Chalk,
                Material::Linen,
                Material::CarBlue,
                Material::Denim,
                Material::Chalk,
            ],
        )
    },
    look(
        (Material::Porcelain, Material::Copper, HairStyle::Long),
        (BodyShape::Slim, Top::Dress, Bottom::Skirt, Accessory::None),
        [
            Material::PaleBlue,
            Material::Linen,
            Material::Chalk,
            Material::PaleBlue,
            Material::Brick,
        ],
    ),
    look(
        (Material::Umber, Material::Charcoal, HairStyle::Cropped),
        (
            BodyShape::Broad,
            Top::StripedShirt,
            Bottom::Trousers,
            Accessory::None,
        ),
        [
            Material::Chalk,
            Material::Linen,
            Material::CarBlue,
            Material::Graphite,
            Material::Leather,
        ],
    ),
    look(
        (Material::Bronze, Material::Silver, HairStyle::Bun),
        (
            BodyShape::Curvy,
            Top::Coat,
            Bottom::Trousers,
            Accessory::None,
        ),
        [
            Material::Blossom,
            Material::Linen,
            Material::Brick,
            Material::Pavement,
            Material::Walnut,
        ],
    ),
    look(
        (Material::Amber, Material::Chestnut, HairStyle::Tousled),
        (BodyShape::Medium, Top::Tee, Bottom::Shorts, Accessory::None),
        [
            Material::RoadYellow,
            Material::Linen,
            Material::Denim,
            Material::Denim,
            Material::Chalk,
        ],
    ),
];
pub(in crate::pixel_art) const LOOKS_OF_NEIGHBOURS: usize = NEIGHBOURS.len();

/// Somebody on foot. Four frames.
pub(in crate::pixel_art) fn neighbour(number: usize, facing: Direction, frame: u8) -> Canvas {
    let mut drawing = drawing_of(number, facing);
    let view = view_of(facing);
    drawing.person(view, &Stance::of(Pose::Walking, view, frame));
    softened(drawing.canvas)
}

fn drawing_of(number: usize, facing: Direction) -> Drawing {
    let empty = Canvas::new(160, 176, (80, 132));
    Drawing::on(empty, NEIGHBOURS[number % NEIGHBOURS.len()], facing)
}

/// The line around somebody is what makes them stand out. Only the eyes keep it.
fn softened(mut canvas: Canvas) -> Canvas {
    for (x, y) in canvas.positions_of_the_drawing() {
        let ink = canvas.get(x, y);
        if let Some(ink) =
            ink.filter(|ink| ink.tone == Tone::Line && ink.material != Material::Raven)
        {
            canvas.set(x, y, ink.material.deep());
        }
    }
    canvas
}

/// Where a point of the bicycle is on the screen, for who looks to the lower right, or to the upper left.
struct Ride {
    /// 1 when the front is closer to who looks at the screen, and -1 when it is farther.
    toward: f32,
}

impl Ride {
    /// `is_near` is the side of the body that is closer.
    fn point(&self, (along, h): Spot, is_near: bool) -> Spot {
        let (side, down) = if is_near { (-2.0, 1.5) } else { (3.0, 0.5) };
        let x = self.toward * along;
        (x + side, x / 2.0 - h + down)
    }
}

/// Somebody on a bicycle. Four frames, for a turn of the pedals.
pub(in crate::pixel_art) fn cyclist(number: usize, facing: Direction, frame: u8) -> Canvas {
    let mut drawing = drawing_of(number, facing);
    let view = view_of(facing);
    let ride = Ride {
        toward: if view == View::Front { 1.0 } else { -1.0 },
    };
    // The body of somebody who stands has the hip 11 pairs over the ground.
    let (seat_along, seat_height) = in_pairs(SEAT_OF_THE_BICYCLE);
    let seat = ride.toward * seat_along;
    let body = (seat, seat / 2.0 - seat_height + 9.0);

    drawing.pedalling_leg(&ride, view, frame, false);
    drawing.canvas.outline();
    let empty = drawing.canvas.another();
    let mut all = of_the_new_size(&bicycle_with_its_shadow(facing, frame), &empty);
    all.put(&softened(drawing.canvas), false);
    all.put(&of_the_new_size(&bicycle(facing, frame), &empty), false);

    drawing.canvas = empty.another();
    let handle = |is_near| {
        let (along, h) = in_pairs(HANDLEBAR);
        let (x, y) = ride.point((along - 1.0, h + 1.5), is_near);
        (x - body.0, y - body.1)
    };
    let bent = |shoulder: Spot, hand: Spot| {
        let elbow = (
            f32::midpoint(shoulder.0, hand.0) - ride.toward,
            f32::midpoint(shoulder.1, hand.1) + 2.0,
        );
        [shoulder, elbow, hand]
    };
    let stance = Stance {
        body,
        head: (ride.toward * 2.0, 1.0),
        near_arm: bent((-5.1, -20.4), handle(true)),
        far_arm: bent((4.9, -20.6), handle(false)),
        arms: Arms::Usual,
        hands: [Hand::Closed; 2],
        legs: Legs::Hidden,
        held: None,
        mood: Mood::Calm,
        confetti: None,
    };
    drawing.person(view, &stance);
    all.put(&softened(drawing.canvas), false);

    // The leg that is closer passes in front of the body.
    drawing.canvas = empty;
    drawing.pedalling_leg(&ride, view, frame, true);
    drawing.canvas.outline();
    all.put(&softened(drawing.canvas), false);
    all
}

/// The lamps of the bicycle, where nobody covers them.
pub(in crate::pixel_art) fn light_of_a_cyclist(
    number: usize,
    facing: Direction,
    frame: u8,
) -> Canvas {
    crate::pixel_art::street::only_what_gives_light(&cyclist(number, facing, frame))
}

/// The bicycle is still of the size of before, with a pixel for each pair.
fn of_the_new_size(old: &Canvas, like: &Canvas) -> Canvas {
    let mut new = like.another();
    for (x, y) in old.positions_of_the_drawing() {
        if let Some(ink) = old.get(x, y) {
            new.fill(x * PAIR, y * PAIR, PAIR, PAIR, ink);
        }
    }
    new
}

#[expect(clippy::cast_precision_loss, reason = "a place in a small drawing")]
fn in_pairs((x, y): (i32, i32)) -> Spot {
    (x as f32, y as f32)
}

impl Drawing {
    fn pedalling_leg(&mut self, ride: &Ride, view: View, frame: u8, is_near: bool) {
        /// Where a pedal is, from the middle of its turn. The other one is always at the opposite side.
        const TURN: [Spot; 4] = [(4.0, 0.0), (0.0, -4.0), (-4.0, 0.0), (0.0, 4.0)];
        let turn = usize::from(frame) + if is_near { 0 } else { 2 };
        let (along, up) = TURN[turn % 4];
        let (pedals, seat) = (in_pairs(PEDALS), in_pairs(SEAT_OF_THE_BICYCLE));
        let pedal = (pedals.0 + along, pedals.1 + up);
        let hip = (seat.0 + 1.0, seat.1 + 2.0);
        let knee = (
            f32::midpoint(hip.0, pedal.0) + 6.0,
            f32::midpoint(hip.1, pedal.1) + 4.0,
        );
        let [hip, knee, foot] = [hip, knee, pedal].map(|point| ride.point(point, is_near));
        let mut leg = self.canvas.another();
        self.shin(&mut leg, knee, (foot.0, foot.1 - 1.2));
        self.thigh(&mut leg, hip, knee);
        shade(&mut leg, ROUND);
        if !is_near {
            in_the_shadow(&mut leg);
        }
        put_with_edge(&mut self.canvas, &leg, Tone::Deep);
        let shoe = self.shoe(view, foot, !is_near);
        put_with_edge(&mut self.canvas, &shoe, Tone::Line);
    }
}
