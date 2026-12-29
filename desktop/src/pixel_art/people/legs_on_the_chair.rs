//! The legs as the user sees them: with the desk behind, and the seat, the back and the arm of the chair over them. A leg
//! that is whole in the drawing of the person may still look cut on the screen.

use std::cell::Cell;
use std::collections::HashSet;

use botbullpen::orchestration::Role;

use super::body::{SIDE, SeatedLeg, on_the_chair};
use super::look_choices::{is_seen_on_the_seat, shoe_is_seen_before};
use super::looks::Bottom;
use super::tests::everybody;
use super::*;
use crate::office_life::{ObjectKind, Screen};
use crate::office_style::OfficeStyle;
use crate::pixel_art::PAIR;
use crate::pixel_art::desks::DESK_HEIGHT;
use crate::pixel_art::furniture::object;
use crate::pixel_art::seats::{Seat, armchair, meeting_chair, office_chair};

type Pixel = (i32, i32);

/// The desk is one tile before the chair.
const DESK: Pixel = (-16 * PAIR, -8 * PAIR);
/// How many rows of the leg are seen between the knee and the shoe.
const LEAST_SHIN: usize = 5;
/// With the line around it.
const HEIGHT_OF_A_SHOE: i32 = 7;

/// What is seen at each place, and whether it is of the person.
struct OnTheChair {
    name: String,
    is_person: HashSet<Pixel>,
    picture: Canvas,
    look: PersonLook,
    /// The near one and the far one.
    legs: [SeatedLeg; 2],
    /// From behind, who has a break rests an arm on the thigh.
    has_an_arm_on_the_thigh: bool,
}

impl OnTheChair {
    fn of(
        (style, desk): (OfficeStyle, &Canvas),
        (name, look): (&str, PersonLook),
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
        let Seat { below, above } = match name {
            _ if is_on_a_break => meeting_chair(style, facing, 0),
            _ if name.starts_with("Orchestrator") => armchair(style, facing, look.chair),
            _ => office_chair(style, facing, look.chair),
        };
        let person = draw(look, pose, facing, frame);
        let mut is_person = HashSet::new();
        let layers = [
            (&person.below, true),
            (&of_the_new_size(&below), false),
            (&person.canvas, true),
            (&of_the_new_size(&above), false),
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
        let view = view_of(facing);
        let legs = if pose == Pose::Sleeping && view == View::Back {
            SEATED_FROM_BEHIND
        } else {
            Stance::of(pose, view, frame).legs
        };
        let Legs::Seated { feet: [near, far] } = legs else {
            panic!("{pose:?} has no legs on a chair");
        };
        // The other two directions are the mirror, and the places of the legs are the ones before it.
        if person.brush.is_mirrored {
            picture = picture.mirrored();
            is_person = is_person.into_iter().map(|(x, y)| (-x - 1, y)).collect();
        }
        Self {
            name: format!("{style:?} {name} {pose:?} {facing:?} {frame}"),
            is_person,
            picture,
            look: look.worn(),
            legs: [
                SeatedLeg::of(view, SIDE, near),
                SeatedLeg::of(view, -SIDE, far),
            ],
            has_an_arm_on_the_thigh: pose == Pose::Sitting && view == View::Back,
        }
    }

    /// Without the line around the person.
    fn is_of(&self, at: Pixel, materials: &[Material]) -> bool {
        self.is_person.contains(&at)
            && self
                .picture
                .get(at.0, at.1)
                .is_some_and(|ink| materials.contains(&ink.material) && ink.tone != Tone::Line)
    }

    /// What covers a leg: the trousers, or the skin and a sock.
    fn of_the_leg(&self) -> Vec<Material> {
        match self.look.bottom {
            Bottom::Trousers => vec![self.look.pants],
            Bottom::Shorts | Bottom::Skirt => {
                vec![self.look.pants, self.look.skin, Material::Paper]
            }
        }
    }

    fn of_the_shoe(&self) -> [Material; 2] {
        [self.look.shoes, Material::Linen]
    }

    /// Every place where a shoe is seen. Above the feet the same color may be of the shirt or of the hair.
    fn shoes(&self) -> Vec<Pixel> {
        let grounds = self.legs.map(|leg| pixel(leg.foot).1);
        let top = grounds[0].min(grounds[1]) - 6;
        self.is_person
            .iter()
            .copied()
            .filter(|at| at.1 >= top && self.is_of(*at, &[self.look.shoes]))
            .collect()
    }

    /// Everything of the legs that is joined to that place. The line of the shoe is a part of it.
    fn joined_to(&self, start: Pixel) -> HashSet<Pixel> {
        let mut materials = self.of_the_leg();
        materials.extend(self.of_the_shoe());
        let is_leg = |at: Pixel| {
            let ink = self.picture.get(at.0, at.1);
            self.is_person.contains(&at) && ink.is_some_and(|ink| materials.contains(&ink.material))
        };
        let mut joined = HashSet::from([start]);
        let mut open = vec![start];
        while let Some((x, y)) = open.pop() {
            for next in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if is_leg(next) && joined.insert(next) {
                    open.push(next);
                }
            }
        }
        joined
    }
}

fn pixel(spot: (f32, f32)) -> Pixel {
    Brush::new(false).pixel(spot)
}

/// The furniture is still of the size of before, with a pixel for each pair.
fn of_the_new_size(old: &Canvas) -> Canvas {
    let mut new = Canvas::new(256, 256, (128, 180));
    for (x, y) in old.positions() {
        if let Some(ink) = old.get(x, y) {
            new.fill(x * PAIR, y * PAIR, PAIR, PAIR, ink);
        }
    }
    new
}

fn put_at(picture: &mut Canvas, layer: &Canvas, (dx, dy): Pixel) -> Vec<Pixel> {
    let mut painted = Vec::new();
    for (x, y) in layer.positions_of_the_drawing() {
        if let Some(ink) = layer.get(x, y) {
            let at = (x + dx, y + dy);
            picture.set(at.0, at.1, ink);
            painted.push(at);
        }
    }
    painted
}

fn desk_of(style: OfficeStyle) -> Canvas {
    let mut picture = Canvas::new(256, 256, (128, 180));
    let screen = Screen::Lines { frame: 0 };
    for kind in [ObjectKind::Desk, ObjectKind::Computer(screen)] {
        let image = of_the_new_size(&object(style, &TeamLooks::default(), kind, 0).unwrap().image);
        put_at(&mut picture, &image, DESK);
    }
    picture
}

/// Some of the looks that the user can put together. Only the ones whose legs have colors of their own: the checks know a
/// leg by its color.
fn who_chose_a_look() -> impl Iterator<Item = (String, PersonLook)> {
    let looks = |role: Role| {
        (0..)
            .map(move |seed| {
                let name = format!("{role:?} of {seed}");
                (name, PersonLook::by_chance(role, seed))
            })
            .filter(|(_, look)| {
                let worn = look.worn();
                let above = [worn.top, worn.under, worn.accent, worn.hair];
                worn.pants != worn.shoes
                    && !above.contains(&worn.pants)
                    && !above.contains(&worn.shoes)
            })
            .take(6)
    };
    looks(Role::Orchestrator).chain(looks(Role::Implementer(1)))
}

fn for_everybody_on_a_chair(check: impl Fn(&OnTheChair)) {
    for style in OfficeStyle::ALL {
        let desk = desk_of(style);
        for (name, look) in everybody().chain(who_chose_a_look()) {
            for pose in Pose::ALL.into_iter().filter(|pose| pose.is_seated()) {
                for facing in pose.directions() {
                    for frame in 0..pose.frames() {
                        check(&OnTheChair::of(
                            (style, &desk),
                            (&name, look),
                            pose,
                            *facing,
                            frame,
                        ));
                    }
                }
            }
        }
    }
}

/// From the shoe up: some rows of the leg, as wide as it is, and then the thigh, that goes on to over the seat.
#[test]
fn the_closer_leg_is_seen_whole_from_the_seat_to_the_shoe() {
    for_everybody_on_a_chair(|seated| {
        let name = &seated.name;
        let [near, _] = seated.legs;
        let (x, ground) = pixel(near.foot);
        let shoe = (ground - HEIGHT_OF_A_SHOE..=ground)
            .flat_map(|y| (x - 4..x + 4).map(move |x| (x, y)))
            .find(|at| seated.is_of(*at, &[seated.look.shoes]))
            .unwrap_or_else(|| panic!("{name}: no shoe is seen"));
        let of_the_leg = seated.of_the_leg();
        // Up to the knee. The arm of the chair may cover the lower part.
        let rows = (pixel(near.knee).1..ground - HEIGHT_OF_A_SHOE).filter(|y| {
            let across = (x - 8..x + 10).filter(|x| seated.is_of((*x, *y), &of_the_leg));
            across.count() >= 3
        });
        let rows = rows.count();
        assert!(
            rows >= LEAST_SHIN,
            "{name}: only {rows} rows of the shin are seen"
        );
        let leg = seated.joined_to(shoe);
        let (hip, knee) = (near.hip, near.knee);
        let parts = if seated.has_an_arm_on_the_thigh {
            [0.9; 4]
        } else {
            [0.3, 0.45, 0.6, 0.75]
        };
        let is_on_the_seat = parts
            .map(|part| {
                let along = |from: f32, to: f32| from + (to - from) * part;
                pixel((along(hip.0, knee.0), along(hip.1, knee.1)))
            })
            .iter()
            .any(|at| leg.contains(at));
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
        let of_the_leg = seated.of_the_leg();
        let mut joined = HashSet::new();
        for shoe in shoes {
            if joined.contains(&shoe) {
                continue;
            }
            let leg = seated.joined_to(shoe);
            let rows: HashSet<i32> = leg
                .iter()
                .filter(|at| seated.is_of(**at, &of_the_leg))
                .map(|at| at.1)
                .collect();
            assert!(
                rows.len() >= 8,
                "{}: a loose shoe at {shoe:?}, with {} rows",
                seated.name,
                rows.len()
            );
            joined.extend(leg);
        }
    });
}

/// Who types or sleeps at a desk has the legs below it: nothing of them is over its top.
#[test]
fn no_leg_is_over_the_top_of_the_desk() {
    // The edge of the desk that is closer to the chair, before the middle of it.
    const EDGE: f32 = 9.0;
    let top = f32::from(i16::try_from(DESK_HEIGHT).unwrap());
    for_everybody_on_a_chair(|seated| {
        let is_at_the_desk =
            seated.name.contains("Typing NorthWest") || seated.name.contains("Sleeping NorthWest");
        if !is_at_the_desk {
            return;
        }
        let edge_at = |side: f32| pixel(on_the_chair(View::Back, side, (EDGE, top)));
        for side in (-7..=23_i16).map(f32::from) {
            let (x, y) = edge_at(side);
            // Up to here is only the top of the desk, and farther up may be the arm.
            for at in (y - 6..y).map(|y| (x, y)) {
                assert!(
                    !seated.is_of(at, &[seated.look.pants, seated.look.shoes])
                        || seated.look.pants == seated.look.top,
                    "{}: a leg over the desk at {at:?}",
                    seated.name
                );
            }
        }
    });
}

/// The line goes around everything that is drawn, so a hole between the two legs becomes a dark spot in the trousers.
#[test]
fn no_dark_spot_is_in_the_trousers() {
    for_everybody_on_a_chair(|seated| {
        let pants = [seated.look.pants];
        for (x, y) in seated.is_person.iter().copied() {
            let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
            let ink = seated.picture.get(x, y);
            let is_spot = ink == Some(seated.look.pants.line())
                && around.iter().all(|at| seated.is_of(*at, &pants));
            assert!(!is_spot, "{}: a spot at {:?}", seated.name, (x, y));
        }
    });
}

/// The line around a person is dark. It separates a shoe from what is light, but not from what is as dark as the shoe: there
/// the leg would seem to end at the trousers.
#[test]
fn no_shoe_melts_into_a_dark_chair_or_desk() {
    let compared = Cell::new(0);
    for_everybody_on_a_chair(|seated| {
        for (x, y) in seated.shoes() {
            // The line is one pixel wide, so this reaches what is right behind it.
            let around = (y - 2..=y + 2).flat_map(|y| (x - 2..=x + 2).map(move |x| (x, y)));
            let behind = around
                .filter(|at| !seated.is_person.contains(at))
                .filter_map(|(x, y)| seated.picture.get(x, y))
                .filter(|ink| ink.tone != Tone::Line);
            for ink in behind {
                compared.set(compared.get() + 1);
                let shoes = seated.look.shoes;
                assert!(
                    shoe_is_seen_before(shoes, ink),
                    "{}: {shoes:?} before {ink:?}",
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
    for style in OfficeStyle::ALL {
        for role in super::tests::every_role() {
            let chair = match role {
                Role::Orchestrator => armchair(style, Direction::NorthWest, None),
                _ => office_chair(style, Direction::NorthWest, None),
            };
            // The top of the seat, and the side that is closer to who looks at the screen. The chair is of the size of
            // before, with a pixel for each pair.
            for (side, h) in [(0.0, 9.0), (7.0, 7.0)] {
                let (x, y) = pixel(on_the_chair(View::Back, side, (3.0, h)));
                let at = (x.div_euclid(PAIR), y.div_euclid(PAIR));
                let seat = chair.below.get(at.0, at.1).unwrap();
                let pants = PersonLook::of(role).pants;
                assert!(
                    is_seen_on_the_seat(pants, seat),
                    "{style:?} {role:?}: {pants:?} on {seat:?}"
                );
            }
        }
    }
}
