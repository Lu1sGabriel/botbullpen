//! Who passes in the street. They have the body, the face and the steps of the people of the office, and other clothes:
//! what an agent wears tells a role, and nobody outside has one. Their colors are softer and no line around them is
//! dark, so that they stay behind the people who work.

use super::grids::{Rows, View};
use super::looks::{Casual, Clothes, HairStyle, PersonLook};
use super::stances::{Arms, Legs, Mood, Stance};
use super::{Drawing, Point, line};
use crate::office_life::{Direction, Pose};
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::{Material, Tone};
use crate::pixel_art::street::{HANDLEBAR, PEDALS, SEAT_OF_THE_BICYCLE, bicycle};

const TEE_FRONT: Rows = &[
    "...ssss...",
    "....ss....",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "TTTTTTTTTT",
];
const TEE_BACK: Rows = &[
    "....ss....",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "TTTTTTTTTT",
];
const STRIPES_FRONT: Rows = &[
    "...ssss...",
    "....ss....",
    "..........",
    "aaaaaaaaaa",
    "..........",
    "aaaaaaaaaa",
    "..........",
    "aaaaaaaaaa",
    "..........",
    "aaaaaaaaaa",
];
const STRIPES_BACK: Rows = &[
    "....ss....",
    "..........",
    "..........",
    "aaaaaaaaaa",
    "..........",
    "aaaaaaaaaa",
    "..........",
    "aaaaaaaaaa",
    "..........",
    "aaaaaaaaaa",
];
/// The accent is the color of the shorts, and the pants are the bare legs.
const SHORTS_FRONT: Rows = &[
    "...ssss...",
    "....ss....",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "TTTTTTTTTT",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaAaaaa",
    "aaaaaAaaaa",
    "aaaaaAaaaa",
];
const SHORTS_BACK: Rows = &[
    "....ss....",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "TTTTTTTTTT",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaAaaaaa",
    "aaaaAaaaaa",
    "aaaaAaaaaa",
];
const DRESS_FRONT: Rows = &[
    "...ssss...",
    "....ss....",
    "..........",
    "..........",
    "..........",
    "..........",
    "aaaaaaaaaa",
    "..........",
    "..........",
    ".......T..",
    "tttttttTtt",
    "ttTttttTtt",
    "ttTttttTtt",
    "ttTttttTtt",
    "ttTttttTtt",
    "tttttttttt",
    "aaaaaaaaaa",
];
const DRESS_BACK: Rows = &[
    "....ss....",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "aaaaaaaaaa",
    "....aa....",
    "..........",
    "..T.......",
    "ttTttttttt",
    "ttTttttTtt",
    "ttTttttTtt",
    "ttTttttTtt",
    "ttTttttTtt",
    "tttttttttt",
    "aaaaaaaaaa",
];
/// A long coat, open over what is under it.
const COAT_FRONT: Rows = &[
    "...uuuu...",
    "..TTuuTT..",
    "....TuuT..",
    ".....TT...",
    ".....T....",
    "..TT.T....",
    ".....T....",
    ".....T....",
    "aaaaaaaaaa",
    ".....T....",
    "tttttTtttt",
    "tttttTtttt",
    "tttttTtttt",
    "tttttTtttt",
    "tttttTtttt",
    "tttt.Ttttt",
];
const COAT_BACK: Rows = &[
    "..TTTTTT..",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "aaaaaaaaaa",
    "..........",
    "tttttttttt",
    "ttttTttttt",
    "ttttTttttt",
    "ttttTttttt",
    "ttttTttttt",
    "ttttTttttt",
];
/// A shirt with a collar and buttons.
const SHIRT_FRONT: Rows = &[
    "..uussuu..",
    "...uuuu...",
    ".....T....",
    ".....T....",
    "..TT.T....",
    ".....T....",
    ".....T....",
    ".....T....",
    ".....T....",
    "TTTTTTTTTT",
];
const SHIRT_BACK: Rows = &[
    "..uuuuuu..",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "..........",
    "TTTTTTTTTT",
];
/// Two straps in front, and the whole bag behind.
const BACKPACK_FRONT: Rows = &[
    "...ssss...",
    ".a..ss..a.",
    ".a......a.",
    ".a......a.",
    ".a......a.",
    ".a......a.",
    ".A......A.",
    "..........",
    "..........",
    "TTTTTTTTTT",
];
const BACKPACK_BACK: Rows = &[
    "..a....a..",
    ".aaaaaaaa.",
    ".aaaaaaaa.",
    ".aAAAAAAa.",
    ".aaaaaaaa.",
    ".aaaaaaaa.",
    ".AAAAAAAA.",
    ".aaaaaaaa.",
    ".aaaaaaaa.",
    ".AAAAAAAA.",
];

const SUN_HAT: HairStyle = HairStyle::Hat {
    front: (
        &[
            "......aaaaaa......",
            "....aaaaaaaaaa....",
            "...aaaaaaaaaaaa...",
            "...uuuuuuuuuuuu...",
            ".aaaaaaaaaaaaaaaa.",
            "aaaaaaaaaaaaaaaaaa",
            ".AAAAAAAAAAAAAAAA.",
            "..hhhh..........h.",
            "..hhhh............",
            "..hhhh............",
            "..hhhh............",
            "..hhhh............",
            "...hhh............",
        ],
        -9,
        -38,
    ),
    back: (
        &[
            "......aaaaaa......",
            "....aaaaaaaaaa....",
            "...aaaaaaaaaaaa...",
            "...uuuuuuuuuuuu...",
            ".aaaaaaaaaaaaaaaa.",
            "aaaaaaaaaaaaaaaaaa",
            ".AAAAAAAAAAAAAAAA.",
            ".....hhhhhhhhhhh..",
            "......hhhhhhhhhh..",
            ".......hhhhhhhhh..",
            ".......hhhhhhhhh..",
            ".......hhhhhhhhh..",
            "........hhhhhhh...",
            ".........hhhhh....",
        ],
        -9,
        -38,
    ),
};
/// Its peak goes to the front.
const CAP: HairStyle = HairStyle::Hat {
    front: (
        &[
            "......aaaaaa......",
            "....aaaaaaaaaa....",
            "...aaaaaaaaaaaa...",
            "..aaaaaaaaaaaaaa..",
            "..aaaaaaaaaaaaaa..",
            "..aaaaaAAAAAAAAAA.",
            "..hhhh.AAAAAAAAAA.",
            "..hhh.............",
            "..hhh.............",
            "..hH..............",
        ],
        -9,
        -37,
    ),
    back: (
        &[
            "......aaaaaa......",
            "....aaaaaaaaaa....",
            "...aaaaaaaaaaaa...",
            "..aaaaaaaaaaaaaa..",
            "..aaaaaaaaaaaaaa..",
            "..aaaaaaaaaaaaaa..",
            "...aaaaaaaAAaaaa..",
            ".....hhhhhhhhhhh..",
            ".......hhhhhhhh...",
            "........HhhhhH....",
        ],
        -9,
        -37,
    ),
};

const fn casual(front: Rows, back: Rows, has_short_sleeves: bool) -> Clothes {
    Clothes::Casual(Casual {
        front,
        back,
        has_short_sleeves,
    })
}

const TEE: Clothes = casual(TEE_FRONT, TEE_BACK, true);
const STRIPES: Clothes = casual(STRIPES_FRONT, STRIPES_BACK, false);
const SHORTS: Clothes = casual(SHORTS_FRONT, SHORTS_BACK, true);
const DRESS: Clothes = casual(DRESS_FRONT, DRESS_BACK, true);
const COAT: Clothes = casual(COAT_FRONT, COAT_BACK, false);
const SHIRT: Clothes = casual(SHIRT_FRONT, SHIRT_BACK, true);
const BACKPACK: Clothes = casual(BACKPACK_FRONT, BACKPACK_BACK, true);

/// The skin, the hair and its style, the clothes, and the colors of the top, of what is under it, of the accent, of the
/// legs and of the shoes.
const fn look(
    (skin, hair, hair_style): (Material, Material, HairStyle),
    clothes: Clothes,
    [top, under, accent, pants, shoes]: [Material; 5],
) -> PersonLook {
    PersonLook {
        skin,
        hair,
        hair_style,
        has_beard: false,
        has_glasses: false,
        clothes,
        top,
        under,
        accent,
        pants,
        shoes,
    }
}

const fn with_glasses(look: PersonLook) -> PersonLook {
    PersonLook {
        has_glasses: true,
        ..look
    }
}

const fn with_a_beard(look: PersonLook) -> PersonLook {
    PersonLook {
        has_beard: true,
        ..look
    }
}

const NEIGHBOURS: [PersonLook; 10] = [
    look(
        (Material::Bronze, Material::Charcoal, HairStyle::Curls),
        BACKPACK,
        [
            Material::PaleBlue,
            Material::Linen,
            Material::Brick,
            Material::Denim,
            Material::Linen,
        ],
    ),
    look(
        (Material::Honey, Material::Chestnut, SUN_HAT),
        DRESS,
        [
            Material::Rose,
            Material::Brick,
            Material::Cream,
            Material::Honey,
            Material::Leather,
        ],
    ),
    with_glasses(look(
        (Material::Porcelain, Material::Silver, HairStyle::Cropped),
        SHIRT,
        [
            Material::Sage,
            Material::Linen,
            Material::Cream,
            Material::Pavement,
            Material::Leather,
        ],
    )),
    look(
        (Material::Umber, Material::Charcoal, HairStyle::Ponytail),
        SHORTS,
        [
            Material::Cream,
            Material::Linen,
            Material::Pine,
            Material::Umber,
            Material::Linen,
        ],
    ),
    look(
        (Material::Amber, Material::Charcoal, HairStyle::Bob),
        COAT,
        [
            Material::Oak,
            Material::Linen,
            Material::Walnut,
            Material::Graphite,
            Material::Leather,
        ],
    ),
    with_a_beard(look(
        (Material::Honey, Material::Chestnut, CAP),
        TEE,
        [
            Material::Chalk,
            Material::Linen,
            Material::CarBlue,
            Material::Denim,
            Material::Chalk,
        ],
    )),
    look(
        (Material::Porcelain, Material::Copper, HairStyle::Long),
        DRESS,
        [
            Material::PaleBlue,
            Material::Linen,
            Material::Chalk,
            Material::Porcelain,
            Material::Brick,
        ],
    ),
    look(
        (Material::Umber, Material::Charcoal, HairStyle::Cropped),
        STRIPES,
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
        COAT,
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
        SHORTS,
        [
            Material::RoadYellow,
            Material::Linen,
            Material::Denim,
            Material::Amber,
            Material::Chalk,
        ],
    ),
];
pub(in crate::pixel_art) const LOOKS_OF_NEIGHBOURS: usize = NEIGHBOURS.len();

/// Somebody on foot. Four frames.
pub(in crate::pixel_art) fn neighbour(number: usize, facing: Direction, frame: u8) -> Canvas {
    let (mut drawing, view) = drawing_of(number, facing);
    drawing.person(view, &Stance::of(Pose::Walking, view, frame));
    softened(drawing.canvas)
}

fn drawing_of(number: usize, facing: Direction) -> (Drawing, View) {
    let view = match facing {
        Direction::NorthWest | Direction::NorthEast => View::Back,
        Direction::SouthEast | Direction::SouthWest => View::Front,
    };
    let empty = Canvas::new(80, 88, (40, 66));
    let drawing = Drawing {
        below: empty.another(),
        canvas: empty,
        look: NEIGHBOURS[number % NEIGHBOURS.len()],
        is_mirrored: matches!(facing, Direction::SouthWest | Direction::NorthEast),
    };
    (drawing, view)
}

/// The line around somebody is what makes them stand out. Only the eyes keep it.
fn softened(mut canvas: Canvas) -> Canvas {
    for (x, y) in canvas.positions() {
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
    toward: i32,
}

impl Ride {
    /// `is_near` is the side of the body that is closer.
    fn point(&self, (along, h): Point, is_near: bool) -> Point {
        let side = if is_near { -3 } else { 2 };
        let x = self.toward * along;
        (x + side, x.div_euclid(2) - h + i32::from(is_near))
    }
}

/// Somebody on a bicycle. Four frames, for a turn of the pedals.
pub(in crate::pixel_art) fn cyclist(number: usize, facing: Direction, frame: u8) -> Canvas {
    let (mut drawing, view) = drawing_of(number, facing);
    let ride = Ride {
        toward: if view == View::Front { 1 } else { -1 },
    };
    // The body of somebody who stands has the hip 11 pixels over the ground.
    let (seat_along, seat_height) = SEAT_OF_THE_BICYCLE;
    let seat = ride.toward * seat_along;
    let body = (seat, seat.div_euclid(2) - seat_height + 9);

    drawing.pedalling_leg(&ride, view, frame, false);
    drawing.canvas.outline();
    let mut all = drawing.canvas.another();
    all.put(&softened(drawing.canvas.clone()), false);
    all.put(&bicycle(facing, frame), false);

    drawing.canvas = drawing.canvas.another();
    let handle = |is_near| {
        let (x, y) = ride.point((HANDLEBAR.0, HANDLEBAR.1 + 1), is_near);
        (x - body.0 - 1, y - body.1)
    };
    let bent = |shoulder: Point, hand: Point| {
        let elbow = (
            i32::midpoint(shoulder.0, hand.0) - ride.toward,
            i32::midpoint(shoulder.1, hand.1) + 2,
        );
        [shoulder, elbow, hand]
    };
    let stance = Stance {
        body,
        head: (ride.toward * 2, 1),
        near_arm: bent((-7, -20), handle(true)),
        far_arm: bent((5, -21), handle(false)),
        arms: Arms::Usual,
        legs: Legs::OnThePedals,
        held: None,
        mood: Mood::Calm,
        confetti: None,
    };
    drawing.person(view, &stance);
    all.put(&softened(drawing.canvas.clone()), false);

    // The leg that is closer passes in front of the body.
    drawing.canvas = drawing.canvas.another();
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

impl Drawing {
    fn pedalling_leg(&mut self, ride: &Ride, view: View, frame: u8, is_near: bool) {
        /// Where a pedal is, from the middle of its turn. The other one is always at the opposite side.
        const TURN: [Point; 4] = [(4, 0), (0, -4), (-4, 0), (0, 4)];
        let turn = usize::from(frame) + if is_near { 0 } else { 2 };
        let (along, up) = TURN[turn % 4];
        let pedal = (PEDALS.0 + along, PEDALS.1 + up);
        let hip = (SEAT_OF_THE_BICYCLE.0 + 1, SEAT_OF_THE_BICYCLE.1 + 2);
        let knee = (
            i32::midpoint(hip.0, pedal.0) + 6,
            i32::midpoint(hip.1, pedal.1) + 4,
        );
        let [hip, knee, foot] = [hip, knee, pedal].map(|point| ride.point(point, is_near));
        let mut leg = self.canvas.another();
        let cloth = self.look.pants.base();
        for (from, to) in [(hip, knee), (knee, foot)] {
            line(&mut leg, from, to, cloth);
            line(&mut leg, (from.0 + 1, from.1), (to.0 + 1, to.1), cloth);
        }
        let (rows, dx) = view.shoe();
        self.grid(&mut leg, rows, (foot.0 + dx, foot.1));
        self.add(&leg);
    }
}
