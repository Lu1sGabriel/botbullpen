//! What has to be right in everybody: the roles, and who has the other options.

use std::collections::HashSet;
use std::ops::Range;

use botbullpen::orchestration::Role;

use super::body::{SIDE, SeatedLeg, on_the_chair};
use super::looks::{Accessory, Beard, HairStyle};
use super::*;
use crate::pixel_art::brush::Spot;
use crate::pixel_art::seats::{HALF_SEAT, SEAT_HEIGHT};
use crate::pixel_art::{LookPart, PAIR};

type Pixel = (i32, i32);

const MOODS: [Mood; 5] = [
    Mood::Calm,
    Mood::Happy,
    Mood::Worried,
    Mood::Focused,
    Mood::Asleep,
];
const VIEWS: [(View, Direction); 2] = [
    (View::Front, Direction::SouthEast),
    (View::Back, Direction::NorthWest),
];

const EVERY_SIDE: [Direction; 4] = [
    Direction::SouthEast,
    Direction::SouthWest,
    Direction::NorthEast,
    Direction::NorthWest,
];

/// Every role that looks different.
pub(super) fn every_role() -> impl Iterator<Item = Role> {
    std::iter::once(Role::Orchestrator)
        .chain((1..=7).flat_map(|number| [Role::Implementer(number), Role::Reviewer(number)]))
}

/// The roles, and who has the options that no role has.
pub(super) fn everybody() -> impl Iterator<Item = (String, PersonLook)> {
    let varied = VARIED.iter().enumerate();
    let varied = varied.map(|(number, look)| (format!("varied {number}"), *look));
    every_role()
        .map(|role| (format!("{role:?}"), PersonLook::of(role)))
        .chain(varied)
}

fn every_image_of(pose: Pose) -> impl Iterator<Item = (Direction, u8)> {
    let directions = pose.directions().iter();
    directions.flat_map(move |facing| (0..pose.frames()).map(move |frame| (*facing, frame)))
}

fn at(spot: Spot) -> Pixel {
    Brush::new(false).pixel(spot)
}

fn drawn(canvas: &Canvas) -> HashSet<Pixel> {
    let is_drawn = |(x, y): &Pixel| {
        canvas
            .get(*x, *y)
            .is_some_and(|ink| ink.material != Material::Shadow)
    };
    canvas.positions().filter(is_drawn).collect()
}

/// How many open hands are seen: four fingers of one pixel, with one pixel of line between them.
fn open_hands(canvas: &Canvas, skin: Material) -> usize {
    let is_open_at = |(x, y): &Pixel| {
        (0..7).all(|step| {
            let ink = canvas.get(x + step, *y);
            let is_a_finger = step % 2 == 0;
            ink.is_some_and(|ink| ink.material == skin && (ink.tone != Tone::Line) == is_a_finger)
        })
    };
    let mut columns: Vec<i32> = canvas
        .positions()
        .filter(is_open_at)
        .map(|(x, _)| x)
        .collect();
    columns.sort_unstable();
    // The rows of one hand are close to each other.
    columns.dedup_by(|next, last| *next - *last < 10);
    columns.len()
}

/// Everything that touches it, also at a corner, taken out of the other ones.
fn taken_with(start: Pixel, places: &mut HashSet<Pixel>) -> HashSet<Pixel> {
    places.remove(&start);
    let mut together = HashSet::from([start]);
    let mut open = vec![start];
    while let Some((x, y)) = open.pop() {
        for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
            let next = (x + dx, y + dy);
            if places.remove(&next) {
                together.insert(next);
                open.push(next);
            }
        }
    }
    together
}

/// No gap between the head, the neck, the body, the hands and the feet. Only what floats is apart, and it is small.
#[test]
fn everybody_is_in_one_piece() {
    for (name, look) in everybody() {
        for pose in Pose::ALL {
            for (facing, frame) in every_image_of(pose) {
                let drawing = draw(look, pose, facing, frame);
                let mut places = drawn(&drawing.canvas);
                places.extend(drawn(&drawing.below));
                let mut pieces = Vec::new();
                while let Some(start) = places.iter().next().copied() {
                    pieces.push(taken_with(start, &mut places).len());
                }
                pieces.sort_unstable();
                let whole = pieces.pop().unwrap();
                let name = format!("{name} {pose:?} {facing:?} {frame}");
                assert!(whole > 1500, "{name}: {whole}");
                let has_something_in_the_air = matches!(
                    pose,
                    Pose::Celebrating | Pose::DrinkingCoffee | Pose::HoldingHead
                );
                assert!(
                    pieces.is_empty() || has_something_in_the_air,
                    "{name}: {pieces:?} apart"
                );
                assert!(pieces.iter().all(|piece| *piece < 40), "{name}: {pieces:?}");
            }
        }
    }
}

/// From one frame to the next, and from one pose to the other: only a jump changes the height of somebody who stands.
#[test]
fn who_stands_has_the_same_height_and_the_feet_on_the_floor_in_every_pose() {
    let ends_of = |look, pose, facing, frame| {
        let drawing = draw(look, pose, facing, frame);
        let head = drawing.brush.pixel((0.0, 0.0)).0;
        let is_head = |(x, _): &Pixel| (x - head).abs() < 8;
        let is_of = |(x, y): &Pixel, material| {
            let ink = drawing.canvas.get(*x, *y);
            ink.is_some_and(|ink| ink.material == material)
        };
        let places = drawn(&drawing.canvas);
        // The confetti is far over the head, with some space between the two.
        let mut body = places.clone();
        let start = places.iter().find(|place| is_of(place, look.shoes));
        let body = taken_with(*start.unwrap(), &mut body);
        let top = body.iter().filter(|place| is_head(place)).map(|(_, y)| *y);
        let shoes = body.iter().filter(|place| is_of(place, look.shoes));
        (top.min().unwrap(), shoes.map(|(_, y)| *y).max().unwrap())
    };
    for (name, look) in everybody() {
        let (_, floor) = ends_of(look, Pose::Standing, Direction::SouthEast, 0);
        for pose in Pose::ALL.into_iter().filter(|pose| !pose.is_seated()) {
            for (facing, frame) in every_image_of(pose) {
                if pose == Pose::Celebrating {
                    continue;
                }
                let (head, feet) = ends_of(look, pose, facing, frame);
                // Hair is not as high from behind.
                let (_, same_side) = VIEWS[usize::from(view_of(facing) == View::Back)];
                let (top, _) = ends_of(look, Pose::Standing, same_side, 0);
                let name = format!("{name} {pose:?} {facing:?} {frame}: {head} {feet}");
                assert!((head - top).abs() <= 2, "{name}");
                // On the screen the floor goes up toward the back, and a step goes that far.
                assert!((feet - floor).abs() <= 8, "{name}");
            }
        }
    }
}

/// The body and the legs of who sits, without the arms, which may be over them. What the seat covers is there too.
struct Seated {
    name: String,
    shape: Canvas,
    view: View,
    legs: [SeatedLeg; 2],
    look: PersonLook,
}

impl Seated {
    fn of(name: &str, look: PersonLook, pose: Pose, facing: Direction, frame: u8) -> Self {
        let view = view_of(facing);
        // The other two directions are the mirror.
        let mut drawing = Drawing::of(look, VIEWS[usize::from(view == View::Back)].1);
        let is_bent = pose == Pose::Sleeping && view == View::Back;
        let stance = Stance::of(pose, view, frame);
        let legs = if is_bent {
            SEATED_FROM_BEHIND
        } else {
            stance.legs
        };
        let Legs::Seated { feet } = legs else {
            panic!("{pose:?} has no legs on a chair");
        };
        // In the order of a whole person, for the edge of the shirt to be there too.
        drawing.seated_legs(view, feet);
        if is_bent {
            drawing.bent_back(frame);
        } else {
            drawing.torso(view, drawing.brush.moved(stance.body), true);
        }
        drawing.outline();
        let mut shape = drawing.below;
        shape.put(&drawing.canvas, false);
        Self {
            name: format!("{name} {pose:?} {facing:?} {frame}"),
            shape,
            view,
            legs: [
                SeatedLeg::of(view, SIDE, feet[0]),
                SeatedLeg::of(view, -SIDE, feet[1]),
            ],
            look,
        }
    }

    fn get(&self, spot: Spot) -> Option<Ink> {
        let (x, y) = at(spot);
        self.shape.get(x, y)
    }
}

fn everybody_who_sits() -> impl Iterator<Item = Seated> {
    everybody().flat_map(|(name, look)| {
        let poses = Pose::ALL.into_iter().filter(|pose| pose.is_seated());
        poses.flat_map(move |pose| {
            let name = name.clone();
            every_image_of(pose)
                .map(move |(facing, frame)| Seated::of(&name, look, pose, facing, frame))
        })
    })
}

/// The hip, the thigh, the shin and the shoe are one shape, for each of the two legs: no hole is on the way from the seat
/// to the floor, and the only line is the one of the shoe.
#[test]
fn both_legs_of_who_sits_are_whole() {
    const STEPS: u8 = 40;
    for seated in everybody_who_sits() {
        let name = &seated.name;
        for leg in seated.legs {
            for (from, to) in [(leg.hip, leg.knee), (leg.knee, leg.foot)] {
                for step in 0..=STEPS {
                    let part = f32::from(step) / f32::from(STEPS);
                    let spot = (
                        from.0 + (to.0 - from.0) * part,
                        from.1 + (to.1 - from.1) * part,
                    );
                    let ink = seated.get(spot);
                    assert!(ink.is_some(), "{name}: cut at {spot:?}");
                    let is_line = ink.is_some_and(|ink| {
                        ink.tone == Tone::Line && ink.material == seated.look.pants
                    });
                    let is_at_the_shoe = leg.foot.1 - spot.1 < 4.5;
                    assert!(!is_line || is_at_the_shoe, "{name}: a line at {spot:?}");
                }
            }
        }
    }
}

/// Between the shirt and the thighs there is no line and no hole: it would cut the body in two.
#[test]
fn the_trousers_start_right_below_the_shirt() {
    for seated in everybody_who_sits().filter(|seated| seated.view == View::Front) {
        let is_trousers = |ink: Ink| ink.material == seated.look.pants;
        let is_line = |ink: Option<Ink>| ink.is_none_or(|ink| ink.tone == Tone::Line);
        for leg in seated.legs {
            let (left, hip) = at(leg.hip);
            let is_cut = |x: &i32| {
                let first = (hip - 12..hip + 12)
                    .find(|y| seated.shape.get(*x, *y).is_some_and(is_trousers))
                    .unwrap();
                // Beside the shirt of who leans back the thigh has the line around the person.
                let is_below_the_shirt =
                    (hip - 24..first).any(|y| seated.shape.get(*x, y).is_some());
                is_below_the_shirt
                    && (is_line(seated.shape.get(*x, first - 1))
                        || is_line(seated.shape.get(*x, first)))
            };
            // The side of the body has its own line, and a jacket has one from the top to the bottom.
            let cuts = (left + 2..left + 10).filter(is_cut).count();
            assert!(cuts <= 3, "{}: {cuts} of 8", seated.name);
        }
    }
}

#[test]
fn who_sits_has_the_hips_on_the_seat_and_the_feet_on_the_floor() {
    let pairs = |units: i32| f32::from(i16::try_from(units).unwrap());
    for seated in everybody_who_sits() {
        let name = &seated.name;
        for (side, leg) in [SIDE, -SIDE].into_iter().zip(seated.legs) {
            // Right over the top of the seat, before the body.
            let over_the_seat = (pairs(HALF_SEAT) - 1.0, pairs(SEAT_HEIGHT) + 0.5);
            let ink = seated.get(on_the_chair(seated.view, side, over_the_seat));
            // The shirt of a wide body reaches it.
            let is_inside = ink.is_some_and(|ink| ink.tone != Tone::Line);
            assert!(is_inside, "{name}: nobody is on the seat: {ink:?}");
            let (x, y) = leg.foot;
            let is_shoe = |ink: Ink| ink.material != seated.look.pants;
            // The other leg may be before the heel.
            let toe = match seated.view {
                View::Front => x + 3.0,
                View::Back => x - 3.0,
            };
            assert!(
                seated.get((toe, y)).is_some_and(is_shoe),
                "{name}: the foot is in the air"
            );
            // The closer foot may be right below the other one.
            let is_closer = side > 0.0;
            assert!(
                !is_closer || seated.get((x, y + 3.5)).is_none(),
                "{name}: the foot is in the floor"
            );
        }
    }
}

fn head_of(look: PersonLook, (view, facing): (View, Direction), mood: Mood) -> Canvas {
    let mut drawing = Drawing::of(look, facing);
    drawing.head(view, drawing.brush, mood);
    drawing.canvas
}

/// Not even its line, or the person seems to wear a mask.
#[test]
fn no_beard_covers_an_eye() {
    let is_eye = |ink: Ink| {
        ink == Material::Raven.line()
            || ink == Material::Paper.light()
            || ink == Material::Chestnut.base()
    };
    let bearded: Vec<_> = everybody()
        .filter(|(_, look)| look.beard != Beard::None)
        .collect();
    assert!(bearded.len() >= 6);
    for (name, look) in bearded {
        let shaved = PersonLook {
            beard: Beard::None,
            ..look
        };
        for mood in MOODS {
            let [with_beard, without] = [look, shaved].map(|look| head_of(look, VIEWS[0], mood));
            for (x, y) in without.positions() {
                // Below the eyes the same colors may be of the mouth or of the hair.
                if y < -52 && without.get(x, y).is_some_and(is_eye) {
                    assert_eq!(
                        with_beard.get(x, y),
                        without.get(x, y),
                        "{name} {mood:?} at {x}, {y}"
                    );
                }
            }
        }
    }
}

/// Or the light is all that is seen of a dark hand.
#[test]
fn the_light_of_the_screen_is_weak_on_the_skin() {
    for role in [Role::Orchestrator, Role::Implementer(2), Role::Reviewer(3)] {
        let look = PersonLook::of(role);
        let canvas = draw(look, Pose::Typing, Direction::NorthWest, 0).canvas;
        let inks = canvas.positions().map(|(x, y)| canvas.get(x, y));
        let light = screen_light_on_person(PersonLook::of(role), Direction::NorthWest, 0);
        for (ink, light) in inks.zip(light.rgba.as_chunks::<4>().0) {
            if ink.is_some_and(|ink| ink.material == look.skin) {
                assert!(light[3] <= 40, "{role:?}: {}", light[3]);
            }
        }
    }
}

const EVERY_HAIR: [HairStyle; 12] = [
    HairStyle::Bald,
    HairStyle::Cropped,
    HairStyle::Tousled,
    HairStyle::Quiff,
    HairStyle::Curls,
    HairStyle::Bob,
    HairStyle::Long,
    HairStyle::Ponytail,
    HairStyle::Bun,
    HairStyle::Braids,
    HairStyle::Dreads,
    HairStyle::Scarf,
];

/// The hair is of a color that nothing else has.
fn somebody_with(hair_style: HairStyle, accessory: Accessory) -> PersonLook {
    PersonLook {
        hair_style,
        hair: Material::Copper,
        accent: Material::Mint,
        accessory,
        ..PersonLook::of(Role::Implementer(2))
    }
}

/// The band goes over the top of the head, with nothing between the two.
#[test]
fn the_headphones_touch_the_hair_and_the_bald_head() {
    let bald = somebody_with(HairStyle::Bald, Accessory::Headphones);
    for look in bald.with_each(LookPart::HairStyle) {
        for facing in [Direction::SouthEast, Direction::NorthWest] {
            let canvas = draw(look, Pose::Standing, facing, 0).canvas;
            for x in 0..4 {
                let mut column = (-60 * PAIR..-28 * PAIR).map(|y| canvas.get(x, y));
                let from_the_top = column.by_ref().skip_while(Option::is_none);
                let holes = from_the_top.filter(Option::is_none).count();
                assert_eq!(holes, 0, "{:?} {facing:?} at {x}", look.hair_style);
            }
        }
    }
}

fn is_hair(ink: Option<Ink>) -> bool {
    ink.is_some_and(|ink| ink.material == Material::Copper)
}

/// Without a hole in the hat, and without the hair of the top of the head over it. Below the brim the hair goes on.
#[test]
fn no_hair_goes_through_a_hat() {
    const BRIM: i32 = -64;
    for hair in EVERY_HAIR {
        for hat in [Accessory::Cap, Accessory::SunHat] {
            if !somebody_with(hair, hat).wears_a_hat() {
                assert!(matches!(hair, HairStyle::Bun | HairStyle::Scarf));
                continue;
            }
            for view in VIEWS {
                let head = head_of(somebody_with(hair, hat), view, Mood::Calm);
                let places = head.positions();
                let hairs: Vec<_> = places.filter(|(x, y)| is_hair(head.get(*x, *y))).collect();
                let highest = hairs.iter().map(|(_, y)| *y).min();
                assert!(
                    highest.is_none_or(|highest| highest >= BRIM),
                    "{hair:?} {hat:?} {view:?}: hair at {highest:?}"
                );
                if hair == HairStyle::Curls {
                    assert!(hairs.len() > 60, "{hat:?} {view:?}: {}", hairs.len());
                }
            }
        }
    }
}

/// The angle of an arm changes with the width of the body, and the hand does not: nobody covers the mug with the fingers up.
#[test]
fn only_who_waves_or_worries_has_open_hands_in_every_body() {
    let somebody = PersonLook {
        hair_style: HairStyle::Bald,
        beard: Beard::None,
        ..PersonLook::of(Role::Implementer(2))
    };
    for look in somebody.with_each(LookPart::Body) {
        for pose in Pose::ALL {
            let expected = match pose {
                Pose::RaisingHand | Pose::SayingGoodbye => 1,
                Pose::Celebrating | Pose::HoldingHead => 2,
                _ => 0,
            };
            for (facing, frame) in every_image_of(pose) {
                let stance = Stance::of(pose, view_of(facing), frame);
                assert!(stance.held.is_none() || expected == 0, "{pose:?}");
                let canvas = draw(look, pose, facing, frame).canvas;
                let seen = open_hands(&canvas, look.skin);
                assert_eq!(
                    seen, expected,
                    "{:?} {pose:?} {facing:?} {frame}",
                    look.body
                );
            }
        }
    }
}

/// They fall one by one, and something else is seen between them. That is what tells them from long hair, from any side.
#[test]
fn the_braids_and_the_dreads_fall_one_by_one() {
    let most_falls = |hair: HairStyle, facing: Direction, rows: Range<i32>| {
        let look = somebody_with(hair, Accessory::None);
        let canvas = draw(look, Pose::Standing, facing, 0).canvas;
        let falls_in = |y: i32| {
            let row: Vec<bool> = (-24..24).map(|x| is_hair(canvas.get(x, y))).collect();
            row.windows(2).filter(|pair| pair[1] && !pair[0]).count()
        };
        rows.map(falls_in).max().unwrap()
    };
    let below_the_shoulders = -42..-24;
    let beside_the_neck = -52..-42;
    for (facing, rows, of_long_hair) in [
        (Direction::NorthWest, below_the_shoulders, 1),
        (Direction::SouthEast, beside_the_neck, 2),
    ] {
        for hair in [HairStyle::Braids, HairStyle::Dreads] {
            let falls = most_falls(hair, facing, rows.clone());
            assert!(falls >= 3, "{hair:?} {facing:?}: {falls}");
        }
        assert_eq!(most_falls(HairStyle::Long, facing, rows), of_long_hair);
    }
}

/// Asleep on the desk, long hair ends where the trousers begin, and the first reviewer has both brown.
#[test]
fn a_line_separates_the_hair_of_who_sleeps_from_the_trousers() {
    let look = PersonLook::of(Role::Reviewer(1));
    let canvas = draw(look, Pose::Sleeping, Direction::NorthWest, 0).canvas;
    let mut compared = 0;
    for x in -40..40 {
        let above = canvas.get(x, EDGE_OF_THE_DESK - 1);
        if above.is_some_and(|ink| ink.material == look.hair) {
            compared += 1;
            let edge = canvas.get(x, EDGE_OF_THE_DESK).unwrap();
            assert_eq!(edge.tone, Tone::Line, "at {x}");
        }
    }
    assert!(compared > 4, "{compared}");
}

/// They would all be the same person with another color.
#[test]
fn no_two_hairs_look_the_same_from_any_side() {
    for view in VIEWS {
        let heads = EVERY_HAIR.map(|hair| {
            let look = somebody_with(hair, Accessory::None);
            (hair, head_of(look, view, Mood::Calm))
        });
        for (index, (hair, head)) in heads.iter().enumerate() {
            for (other_hair, other) in &heads[..index] {
                let places = head.positions();
                let different = places.filter(|(x, y)| head.get(*x, *y) != other.get(*x, *y));
                let count = different.count();
                assert!(
                    count > 100,
                    "{view:?}: {hair:?} and {other_hair:?}: {count}"
                );
            }
        }
    }
}

/// Nobody of the varied ones looks like a role, and each option is on somebody.
#[test]
fn the_varied_people_show_every_option_and_no_role() {
    let hairs: HashSet<_> = VARIED
        .iter()
        .map(|look| format!("{:?}", look.hair_style))
        .collect();
    assert_eq!(hairs.len(), EVERY_HAIR.len());
    for look in VARIED {
        assert!(every_role().all(|role| PersonLook::of(role) != look));
        let has_a_hat = matches!(look.accessory, Accessory::Cap | Accessory::SunHat);
        assert_eq!(look.wears_a_hat(), has_a_hat);
    }
}

fn standing(look: PersonLook, facing: Direction) -> Canvas {
    draw(look, Pose::Standing, facing, 0).canvas
}

/// The skirt is of a color that nothing else has.
#[test]
fn a_skirt_is_seen_below_every_top() {
    let with_a_skirt = PersonLook {
        bottom: Bottom::Skirt,
        pants: Material::Berry,
        ..PersonLook::of(Role::Implementer(1))
    };
    for body in with_a_skirt.with_each(LookPart::Body) {
        for look in body.with_each(LookPart::Top) {
            for facing in EVERY_SIDE {
                let canvas = standing(look, facing);
                let is_skirt = |(x, y): &Pixel| {
                    let ink = canvas.get(*x, *y);
                    ink.is_some_and(|ink| {
                        ink.material == look.worn().pants && ink.tone != Tone::Line
                    })
                };
                let count = canvas.positions().filter(is_skirt).count();
                assert!(count >= 20, "{look:?} {facing:?}: only {count}");
            }
        }
    }
}

/// From the waist to the feet: another top never takes away what a shirt leaves there, and the cloth has no hole.
#[test]
fn no_top_leaves_a_hole_over_the_legs() {
    const WAIST: i32 = -13 * PAIR;
    const WHERE_THE_LEGS_PART: i32 = -11 * PAIR;
    let somebody = PersonLook {
        pants: Material::Berry,
        ..PersonLook::of(Role::Implementer(1))
    };
    let looks = somebody
        .with_each(LookPart::Body)
        .into_iter()
        .flat_map(|look| look.with_each(LookPart::Bottom))
        .flat_map(|look| look.with_each(LookPart::Top));
    for look in looks {
        let worn = look.worn();
        let in_a_shirt = PersonLook {
            clothes: Top::Tee,
            ..worn
        };
        for facing in EVERY_SIDE {
            let [canvas, reference] = [look, in_a_shirt].map(|look| standing(look, facing));
            for (x, y) in drawn(&reference).into_iter().filter(|(_, y)| *y >= WAIST) {
                let ink = canvas.get(x, y);
                assert!(ink.is_some(), "{look:?} {facing:?}: a hole at {x}, {y}");
            }
            let is_cloth = |x: &i32, y: i32| {
                let ink = canvas.get(*x, y);
                ink.is_some_and(|ink| [worn.pants, worn.top].contains(&ink.material))
            };
            let rows = match worn.bottom {
                Bottom::Skirt => WAIST..0,
                Bottom::Trousers | Bottom::Shorts => WAIST..WHERE_THE_LEGS_PART,
            };
            for y in rows {
                let first = (-60..60).find(|x| is_cloth(x, y));
                let last = (-60..60).rev().find(|x| is_cloth(x, y));
                if let (Some(first), Some(last)) = (first, last) {
                    let hole = (first..last).find(|x| canvas.get(*x, y).is_none());
                    assert_eq!(hole, None, "{look:?} {facing:?} in row {y}");
                }
            }
        }
    }
}

/// A choice that changes nothing looks broken. What depends on another part is hidden or off when it would not be seen.
#[test]
fn every_option_that_is_offered_is_seen_on_the_person() {
    let role = Role::Implementer(1);
    let usual = PersonLook {
        beard: Beard::None,
        ..PersonLook::of(role)
    };
    let bearded = PersonLook {
        beard: Beard::Moustache,
        ..usual
    };
    let with_a_scarf = PersonLook {
        hair_style: HairStyle::Scarf,
        ..usual
    };
    let tops = usual.with_each(LookPart::Top);
    let with_a_hat = tops.iter().map(|look| PersonLook {
        accessory: Accessory::SunHat,
        ..*look
    });
    let looks = tops
        .iter()
        .copied()
        .chain(with_a_hat)
        .chain(with_a_scarf.with_each(LookPart::Top))
        .chain(usual.with_each(LookPart::Beard))
        .chain(usual.with_each(LookPart::HairStyle))
        .chain(bearded.with_each(LookPart::HairStyle))
        .chain(usual.with_each(LookPart::Accessory))
        .filter(|look| look.clash(role).is_none());
    let pictures_of = |look: PersonLook| {
        [
            (Pose::Standing, Direction::SouthEast),
            (Pose::Standing, Direction::NorthWest),
            (Pose::DrinkingCoffee, Direction::SouthEast),
            (Pose::Reading, Direction::NorthWest),
        ]
        .map(|(pose, facing)| person(look, pose, facing, 0).body.rgba)
    };
    let mut wrong = Vec::new();
    for look in looks {
        let pictures = pictures_of(look);
        // The chair is not in the picture of the person.
        for part in LookPart::IN_ORDER.into_iter().skip(1) {
            let options = look.with_each(part).into_iter();
            let others = options.filter(|other| *other != look && other.clash(role).is_none());
            // If one color is seen there, every color is.
            let count = if look.color_of(part).is_some() {
                1
            } else {
                usize::MAX
            };
            for other in others.take(count) {
                let is_seen = pictures_of(other) != pictures;
                if is_seen != look.shows(part) {
                    wrong.push(format!("{part:?} of {look:?} seen: {is_seen}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
