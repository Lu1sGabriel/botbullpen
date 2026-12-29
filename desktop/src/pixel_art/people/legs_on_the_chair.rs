//! The legs as the user sees them: with the desk behind, and the seat, the back and the arm of the chair over them. A leg
//! that is whole in the drawing of the person may still look cut on the screen.

use std::cell::Cell;
use std::collections::HashSet;

use super::tests::everybody;
use super::*;
use crate::office_life::{ObjectKind, Screen};
use crate::office_style::OfficeStyle;
use crate::pixel_art::PAIR;
use crate::pixel_art::furniture::object;
use crate::pixel_art::seats::{Seat, armchair, meeting_chair, office_chair};
use crate::pixel_art::shapes::canvas;

/// The furniture has two pixels where the people still have one, and this is only one of the two.
fn of_the_size_of_the_people(furniture: &Canvas) -> Canvas {
    let mut halved = canvas();
    for (x, y) in halved.positions() {
        if let Some(ink) = furniture.get(x * PAIR, y * PAIR) {
            halved.set(x, y, ink);
        }
    }
    halved
}

/// The desk is one tile before the chair.
const DESK: Point = (-16, -8);
/// How many rows of trousers are between the seat and the shoe, and how wide they are.
const LEAST_SHIN: i32 = 3;

/// What is seen at each place, and whether it is of the person.
struct OnTheChair {
    name: String,
    is_person: HashSet<Point>,
    picture: Canvas,
    look: PersonLook,
    view: View,
    feet: [i32; 2],
}

impl OnTheChair {
    fn of(
        (style, desk): (OfficeStyle, &Canvas),
        role: Role,
        pose: Pose,
        facing: Direction,
        frame: u8,
    ) -> Self {
        // In the other directions somebody only sits in the part of everybody, where no desk is.
        let is_on_a_break = pose == Pose::Sitting && facing != Direction::SouthEast;
        let mut picture = if is_on_a_break {
            desk.another()
        } else {
            desk.clone()
        };
        let Seat { below, above } = match role {
            _ if is_on_a_break => meeting_chair(style, facing, 0),
            Role::Orchestrator => armchair(style, facing),
            _ => office_chair(style, facing),
        };
        let person = draw(role, pose, facing, frame);
        let mut is_person = HashSet::new();
        let layers = [
            (&person.below, true),
            (&of_the_size_of_the_people(&below), false),
            (&person.canvas, true),
            (&of_the_size_of_the_people(&above), false),
        ];
        for (layer, is_of_the_person) in layers {
            for at in put_at(&mut picture, layer, (0, 0)) {
                if is_of_the_person {
                    is_person.insert(at);
                } else {
                    is_person.remove(&at);
                }
            }
        }
        let view = match facing {
            Direction::NorthWest | Direction::NorthEast => View::Back,
            Direction::SouthEast | Direction::SouthWest => View::Front,
        };
        let legs = if pose == Pose::Sleeping && view == View::Back {
            Legs::Seated {
                feet: FEET_OF_A_SLEEPER,
            }
        } else {
            Stance::of(pose, view, frame).legs
        };
        let Legs::Seated { feet } = legs else {
            panic!("{pose:?} has no legs on a chair");
        };
        // The other two directions are the mirror, and the places of the legs are the ones before it.
        if matches!(facing, Direction::SouthWest | Direction::NorthEast) {
            picture = mirrored(&picture);
            is_person = is_person.into_iter().map(|(x, y)| (-x - 1, y)).collect();
        }
        Self {
            name: format!("{style:?} {role:?} {pose:?} {facing:?} {frame}"),
            is_person,
            picture,
            look: person.look,
            view,
            feet,
        }
    }

    /// Without the line around the person.
    fn is_of(&self, at: Point, material: Material) -> bool {
        self.is_person.contains(&at)
            && self
                .picture
                .get(at.0, at.1)
                .is_some_and(|ink| ink.material == material && ink.tone != Tone::Line)
    }

    /// Every place where a shoe is seen. Above the feet the same color may be of the shirt or of the hair.
    fn shoes(&self) -> Vec<Point> {
        let [near, far] = self.feet;
        let ground = [(SIDE, near), (-SIDE, far)]
            .map(|(side, foot)| on_the_chair(self.view, side, foot, 0).1);
        let top = ground[0].min(ground[1]) - 3;
        self.is_person
            .iter()
            .copied()
            .filter(|at| at.1 >= top && self.is_of(*at, self.look.shoes))
            .collect()
    }

    /// Everything of trousers and shoes that is joined to that place.
    fn joined_to(&self, start: Point) -> HashSet<Point> {
        let mut joined = HashSet::from([start]);
        let mut open = vec![start];
        while let Some((x, y)) = open.pop() {
            for next in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                let is_leg = self.is_of(next, self.look.pants) || self.is_of(next, self.look.shoes);
                if is_leg && joined.insert(next) {
                    open.push(next);
                }
            }
        }
        joined
    }
}

fn mirrored(picture: &Canvas) -> Canvas {
    let mut mirrored = picture.another();
    for (x, y) in picture.positions() {
        if let Some(ink) = picture.get(x, y) {
            mirrored.set(-x - 1, y, ink);
        }
    }
    mirrored
}

fn put_at(picture: &mut Canvas, layer: &Canvas, (dx, dy): Point) -> Vec<Point> {
    let mut painted = Vec::new();
    for (x, y) in layer.positions() {
        if let Some(ink) = layer.get(x, y) {
            let at = (x + dx, y + dy);
            picture.set(at.0, at.1, ink);
            painted.push(at);
        }
    }
    painted
}

fn desk_of(style: OfficeStyle) -> Canvas {
    let mut picture = Canvas::new(128, 128, (64, 90));
    let screen = Screen::Lines { frame: 0 };
    for kind in [ObjectKind::Desk, ObjectKind::Computer(screen)] {
        let furniture = object(style, kind, 0).unwrap().image;
        put_at(&mut picture, &of_the_size_of_the_people(&furniture), DESK);
    }
    picture
}

fn for_everybody_on_a_chair(check: impl Fn(&OnTheChair)) {
    for style in OfficeStyle::ALL {
        let desk = desk_of(style);
        for role in everybody() {
            for pose in Pose::ALL.into_iter().filter(|pose| pose.is_seated()) {
                for facing in pose.directions() {
                    for frame in 0..pose.frames() {
                        check(&OnTheChair::of((style, &desk), role, pose, *facing, frame));
                    }
                }
            }
        }
    }
}

/// From the shoe up: some rows of trousers, as wide as a leg, and then the thigh, that goes on to over the seat.
#[test]
fn the_closer_leg_is_seen_whole_from_the_seat_to_the_shoe() {
    for_everybody_on_a_chair(|seated| {
        let name = &seated.name;
        let (x, ground) = on_the_chair(seated.view, SIDE, seated.feet[0], 0);
        let is_shoe = |y: i32| (x - 2..x + 2).any(|x| seated.is_of((x, y), seated.look.shoes));
        let top_of_the_shoe = (ground - 4..=ground).find(|y| is_shoe(*y));
        let top_of_the_shoe = top_of_the_shoe.unwrap_or_else(|| panic!("{name}: no shoe is seen"));
        for y in top_of_the_shoe - LEAST_SHIN..top_of_the_shoe {
            let trousers = (x - 4..x + 5).filter(|x| seated.is_of((*x, y), seated.look.pants));
            assert!(trousers.count() >= 3, "{name}: the shin is cut at {y}");
        }
        let leg = seated.joined_to((x, top_of_the_shoe));
        let is_on_the_seat = (-1..HALF_SEAT)
            .map(|forward| on_the_chair(seated.view, SIDE, forward, THIGH))
            .any(|(x, y)| (y - 1..y + 3).any(|y| leg.contains(&(x, y))));
        assert!(
            is_on_the_seat,
            "{name}: the leg does not come from the seat"
        );
    });
}

/// The other leg may be behind the seat, but never only its shoe.
#[test]
fn no_shoe_is_seen_without_its_leg() {
    for_everybody_on_a_chair(|seated| {
        let shoes = seated.shoes();
        assert!(!shoes.is_empty(), "{}: no shoe is seen", seated.name);
        for shoe in shoes {
            let leg = seated.joined_to(shoe);
            let rows: HashSet<i32> = leg
                .iter()
                .filter(|at| seated.is_of(**at, seated.look.pants))
                .map(|at| at.1)
                .collect();
            assert!(rows.len() >= 6, "{}: a loose shoe at {shoe:?}", seated.name);
        }
    });
}

/// The line goes around everything that is drawn, so a hole between the two legs becomes a dark spot in the trousers.
#[test]
fn no_dark_spot_is_in_the_trousers() {
    for_everybody_on_a_chair(|seated| {
        for (x, y) in seated.is_person.iter().copied() {
            let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
            let is_spot = !seated.is_of((x, y), seated.look.pants)
                && around.iter().all(|at| seated.is_of(*at, seated.look.pants));
            assert!(!is_spot, "{}: a spot at {:?}", seated.name, (x, y));
        }
    });
}

/// The line around a person is dark. It separates a shoe from what is light, but not from what is as dark as the shoe: there
/// the leg would seem to end at the trousers.
#[test]
fn no_shoe_melts_into_a_dark_chair_or_desk() {
    // Up to the base of `Walnut`, which is close to the shoes of `Leather`.
    const DARK: i32 = 125;
    // On the screen 39 (`Leather` before `Walnut`) is one dark spot, and 43 (before the side of an orange chair) is a shoe.
    const LEAST_DISTANCE: i32 = 41;
    let compared = Cell::new(0);
    for_everybody_on_a_chair(|seated| {
        let shoe = seated.look.shoes.base();
        for (x, y) in seated.shoes() {
            // The line is one pixel wide, so this reaches what is right behind it.
            let around = (y - 2..=y + 2).flat_map(|y| (x - 2..=x + 2).map(move |x| (x, y)));
            let behind = around
                .filter(|at| !seated.is_person.contains(at))
                .filter_map(|(x, y)| seated.picture.get(x, y))
                .filter(|ink| ink.tone != Tone::Line && light_of(*ink) < DARK);
            for ink in behind {
                compared.set(compared.get() + 1);
                let distance = distance(shoe, ink);
                assert!(
                    distance >= LEAST_DISTANCE,
                    "{}: only {distance} from {shoe:?} to {ink:?}",
                    seated.name
                );
            }
        }
    });
    assert!(compared.get() > 0, "nothing dark is behind any shoe");
}

/// Trousers of the color of the seat are a leg that nobody sees.
#[test]
fn no_trousers_have_the_color_of_the_chair() {
    // What is before the seat is the closer leg, and it is of the base tone.
    const LEAST_DISTANCE: i32 = 50;
    for style in OfficeStyle::ALL {
        for role in everybody() {
            let chair = match role {
                Role::Orchestrator => armchair(style, Direction::NorthWest),
                _ => office_chair(style, Direction::NorthWest),
            };
            // The top of the seat, and the side that is closer to who looks at the screen.
            let near_edge = HALF_SEAT;
            for (side, h) in [(0, SEAT_HEIGHT), (near_edge, SEAT_HEIGHT - 2)] {
                let (x, y) = on_the_chair(View::Back, side, 3, h);
                let seat = chair.below.get(x * PAIR, y * PAIR).unwrap();
                let pants = PersonLook::of(role).pants;
                let distance = distance(pants.base(), seat);
                assert!(
                    distance >= LEAST_DISTANCE,
                    "{style:?} {role:?}: only {distance} from {pants:?} to {seat:?}"
                );
            }
        }
    }
}

fn distance(one: Ink, other: Ink) -> i32 {
    let (one, other) = (one.rgba(), other.rgba());
    (0..3)
        .map(|index| (i32::from(one[index]) - i32::from(other[index])).pow(2))
        .sum::<i32>()
        .isqrt()
}

/// From 0 to 255, as the eye sees it: green counts the most.
fn light_of(ink: Ink) -> i32 {
    let [red, green, blue, _] = ink.rgba().map(i32::from);
    (red * 3 + green * 6 + blue) / 10
}
