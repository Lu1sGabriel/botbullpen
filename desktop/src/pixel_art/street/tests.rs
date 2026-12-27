//! What the street must always respect, whatever the size of the office.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use botbullpen::orchestration::Role;
use jiff::civil::{Time, time};

use super::arrangement::{TREES_OF_A_KIND, on_the_sidewalk};
use super::houses::LIT_STEPS;
use super::painter::FULL_LIGHT;
use super::plants::Tree;
use super::*;
use crate::office_life::{
    LANE, Moment, OfficeFacts, OfficeLife, Pose, Scene, Situation, StreetArea, StreetLife,
    StreetMoment, Way, building_outline,
};
use crate::office_state::OutcomeKind;
use crate::office_style::OfficeStyle;
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::composition::office_pictures;
use crate::pixel_art::height_of_head;
use crate::pixel_art::palette::{Ink, Tone};
use crate::pixel_art::picture::{PartOfThePerson, Picture};

const NOON: Time = time(12, 0, 0, 0);
const DUSK: Time = time(18, 0, 0, 0);
const NIGHT: Time = time(22, 0, 0, 0);
const ALL_DIRECTIONS: [Direction; 4] = [
    Direction::NorthEast,
    Direction::SouthEast,
    Direction::SouthWest,
    Direction::NorthWest,
];
/// Of a window of 3840x2160 with the smallest pixels, and the office of ten people anywhere in it.
const WIDEST: SeenPart = SeenPart {
    left: -1000,
    top: -600,
    right: 1000,
    bottom: 1000,
};

/// Every one that a team has, from the smallest to ten people, as the office really builds it. The smallest is the first.
/// Two teams may have the same.
fn buildings() -> impl Iterator<Item = BuildingOutline> {
    let mut known = HashSet::new();
    let all = (1..=8).flat_map(|implementers| {
        (1..=9 - implementers).map(move |reviewers| {
            let facts = OfficeFacts {
                orchestrator: Situation::Waiting,
                implementers: vec![Situation::Waiting; implementers],
                reviewers: vec![Situation::Waiting; reviewers],
                is_running: false,
                outcome: None,
                rejected_by: Vec::new(),
                may_be_corrected: false,
                has_less_movement: true,
                has_balloons: true,
            };
            let moment = Moment {
                now: Instant::now(),
                time_of_day: NOON,
                is_minimized: false,
                is_stopped_for_now: false,
            };
            building_outline(&OfficeLife::default().update(facts, &moment))
        })
    });
    all.filter(move |building| known.insert(*building))
}

/// What the street follows while the team gets one more implementer and one more reviewer.
fn buildings_of_a_growing_team() -> Vec<BuildingOutline> {
    let start = Instant::now();
    let mut life = OfficeLife::default();
    let mut outlines = Vec::new();
    for tenth in 0..200_u64 {
        let count = if tenth == 0 { 4 } else { 5 };
        let facts = OfficeFacts {
            orchestrator: Situation::Waiting,
            implementers: vec![Situation::Waiting; count],
            reviewers: vec![Situation::Waiting; count],
            is_running: false,
            outcome: None,
            rejected_by: Vec::new(),
            may_be_corrected: false,
            has_less_movement: false,
            has_balloons: true,
        };
        let moment = Moment {
            now: start + Duration::from_millis(tenth * 100),
            time_of_day: NOON,
            is_minimized: false,
            is_stopped_for_now: false,
        };
        outlines.push(building_outline(&life.update(facts, &moment)));
    }
    outlines.dedup();
    outlines
}

fn painted(picture: StreetPicture) -> Option<PixelImage> {
    Picture::Street(picture).paint(OfficeStyle::default())
}

fn quiet(building: BuildingOutline) -> StreetScene {
    StreetScene {
        before: None,
        now: Street {
            building,
            passers: Vec::new(),
            presence: 1.0,
        },
        slow_frame: 0,
        next_frame: None,
    }
}

fn with(building: BuildingOutline, kind: PasserKind, way: &Way, steps: i32) -> StreetScene {
    let mut scene = quiet(building);
    scene.now.passers = vec![Passer {
        kind,
        heading: way.heading,
        at: way.at(steps),
        frame: 1,
    }];
    scene
}

fn pictures(scene: &StreetScene, hour: Time, view: SeenPart) -> StreetPictures {
    StreetComposer::default().pictures(scene, &Sky::at(hour), &[], view)
}

fn pictures_at_night(scene: &StreetScene) -> StreetPictures {
    pictures(scene, NIGHT, WIDEST)
}

fn all(pictures: StreetPictures) -> Vec<PlacedPicture> {
    let StreetPictures {
        mut behind_the_office,
        before_the_office,
    } = pictures;
    behind_the_office.extend(before_the_office);
    behind_the_office
}

fn of_the_street(placed: &PlacedPicture) -> StreetPicture {
    match placed.picture {
        Picture::Street(picture) => picture,
        other => panic!("{other:?} is not of the street"),
    }
}

/// Of 50 implementers and 50 reviewers.
const LARGEST: BuildingOutline = BuildingOutline {
    right: 4168,
    front: 3320,
    entrance: (56, 88),
};

/// Not only around ten people.
#[test]
fn the_street_goes_on_beside_the_whole_of_a_very_large_office() {
    let around = |at: (i32, i32)| {
        let (x, y) = on_the_sidewalk(at);
        SeenPart {
            left: x - 200,
            top: y - 150,
            right: x + 200,
            bottom: y + 150,
        }
    };
    let plan = StreetPlan::around(LARGEST);
    let mut composer = StreetComposer::default();
    let mut has = |at, is_it: fn(&Kind) -> bool| {
        let pictures = composer.pictures(&quiet(LARGEST), &Sky::at(NOON), &[], around(at));
        all(pictures)
            .iter()
            .any(|placed| is_it(&of_the_street(placed).0))
    };
    let (beyond_a, beyond_b) = (plan.road_along_a + 90, plan.road_along_b + 90);
    for along in (300..4000).step_by(400) {
        assert!(
            has((along, -140), |kind| matches!(kind, Kind::Tree { .. })),
            "nothing behind the implementers at {along}"
        );
        assert!(
            has((along, beyond_a), |kind| matches!(
                kind,
                Kind::StreetLamp(_)
            )),
            "no lamp before the reviewers at {along}"
        );
        if along < LARGEST.front {
            assert!(has((-140, along), |kind| matches!(kind, Kind::Tree { .. })));
            assert!(has((beyond_b, along), |kind| matches!(
                kind,
                Kind::StreetLamp(_)
            )));
        }
    }
}

/// One of each size.
const PASSERS_BY_SIZE: [PasserKind; 5] = [
    PasserKind::Bus,
    PasserKind::Car(0),
    PasserKind::Cyclist(0),
    PasserKind::Walker(0),
    PasserKind::WalkerWithADog(0),
];

/// Everything that moves, with some of the looks.
fn passers() -> impl Iterator<Item = PasserKind> {
    [PasserKind::Bus, PasserKind::WalkerWithADog(1)]
        .into_iter()
        .chain((0..CARS.len()).map(PasserKind::Car))
        .chain((0..2).map(PasserKind::Cyclist))
        .chain((0..2).map(PasserKind::Walker))
}

fn ways_of(kind: PasserKind, plan: &StreetPlan) -> Vec<Way> {
    match kind {
        PasserKind::Walker(_) | PasserKind::WalkerWithADog(_) => plan.walkways.to_vec(),
        _ => plan.lanes.to_vec(),
    }
}

/// Where the pixels of that color are, in the middle.
fn middle_of(canvas: &Canvas, is_it: impl Fn(Ink) -> bool) -> Option<(f64, f64)> {
    let places: Vec<(i32, i32)> = canvas
        .positions()
        .filter(|(x, y)| canvas.get(*x, *y).is_some_and(&is_it))
        .collect();
    let count = f64::from(u32::try_from(places.len()).unwrap());
    let sum = |part: fn(&(i32, i32)) -> i32| f64::from(places.iter().map(part).sum::<i32>());
    (count > 0.0).then(|| (sum(|place| place.0) / count, sum(|place| place.1) / count))
}

/// On the screen, for who goes there.
fn across(to: Direction) -> f64 {
    match to {
        Direction::NorthEast | Direction::SouthEast => 1.0,
        Direction::SouthWest | Direction::NorthWest => -1.0,
    }
}

#[test]
fn everything_that_moves_looks_where_it_goes() {
    for to in ALL_DIRECTIONS {
        let is_seen_from_the_front = matches!(to, Direction::SouthEast | Direction::SouthWest);
        let vehicles = CARS
            .map(|car| vehicles::lights_of_a_car(car, to))
            .into_iter()
            .chain([vehicles::lights_of_the_bus(to)])
            .chain((0..2).map(|number| light_of_a_cyclist(number, to, 0)));
        for (index, lights) in vehicles.enumerate() {
            // The white lights are at the front, and the red ones at the back. From here only one of the two is seen.
            let seen = if is_seen_from_the_front {
                middle_of(&lights, |ink| ink == Material::Glow.light())
            } else {
                middle_of(&lights, |ink| ink.material == Material::TailLight)
            };
            let (x, _) = seen.unwrap_or_else(|| panic!("{index}, {to:?}: no light is seen"));
            let toward = if is_seen_from_the_front {
                across(to)
            } else {
                -across(to)
            };
            assert!(x * toward > 0.0, "{index}, {to:?}: its light is at {x}");
        }
        let cones = lights::headlights(to, 24, 7);
        let (x, y) = middle_of(&cones, |_| true).unwrap();
        assert!(x * across(to) > 20.0);
        assert_eq!(y > 0.0, is_seen_from_the_front);
    }
}

#[test]
fn who_walks_away_shows_the_back() {
    let is_eye = |ink: Ink| ink.material == Material::Raven && ink.tone == Tone::Line;
    for number in 0..LOOKS_OF_NEIGHBOURS {
        for frame in 0..4 {
            for to in ALL_DIRECTIONS {
                let is_seen_from_the_front =
                    matches!(to, Direction::SouthEast | Direction::SouthWest);
                for person in [neighbour(number, to, frame), cyclist(number, to, frame)] {
                    let eyes = middle_of(&person, is_eye);
                    assert_eq!(eyes.is_some(), is_seen_from_the_front, "{number}, {to:?}");
                }
                let person = neighbour(number, to, frame);
                if let Some((x, _)) = middle_of(&person, is_eye) {
                    assert!(
                        x * across(to) > 0.0,
                        "{number}, {to:?}: the eyes are at {x}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_steps_and_the_wheels_move() {
    for to in ALL_DIRECTIONS {
        for painted in [
            |to, frame| neighbour(0, to, frame).into_image(),
            |to, frame| cyclist(0, to, frame).into_image(),
            |to, frame| animals::dog_on_a_lead(Material::Copper, to, frame).into_image(),
        ] {
            let mut different = Vec::new();
            for frame in 0..4 {
                let image = painted(to, frame);
                if !different.contains(&image) {
                    different.push(image);
                }
            }
            // The feet are together two times: between a step with one leg and a step with the other.
            assert!(different.len() >= 3, "{to:?}: only {}", different.len());
        }
    }
}

#[test]
fn every_vehicle_has_space_on_both_sides_in_its_lane() {
    for (_, half_of_its_width) in [SIZE_OF_A_CAR, SIZE_OF_THE_BUS, SIZE_OF_A_BICYCLE] {
        assert!(LANE - 2 * half_of_its_width >= 8);
    }
    // What is painted is never wider than that.
    let views = [Direction::SouthEast, Direction::SouthWest];
    for to in views {
        for (canvas, (long, wide)) in [
            (vehicles::bus(to), SIZE_OF_THE_BUS),
            (vehicles::car(CARS[1], to), SIZE_OF_A_CAR),
        ] {
            let places: Vec<i32> = canvas
                .positions()
                .filter(|(x, y)| canvas.get(*x, *y).is_some())
                .map(|(x, _)| x)
                .collect();
            let (left, right) = (places.iter().min().unwrap(), places.iter().max().unwrap());
            assert!(
                right - left <= 2 * (long + wide) + 2,
                "{to:?}: {left} to {right}"
            );
        }
    }
}

#[test]
fn nobody_goes_through_something() {
    for building in buildings() {
        let plan = StreetPlan::around(building);
        let things = things_in(&plan, building, WIDEST);
        for kind in PASSERS_BY_SIZE {
            for way in ways_of(kind, &plan) {
                for steps in (-900..900).step_by(4) {
                    let passer = Passer {
                        kind,
                        heading: way.heading,
                        at: way.at(steps),
                        frame: 0,
                    };
                    for who in things_of_a_passer(&passer) {
                        for thing in &things {
                            assert!(
                                !who.ground.touches(&thing.ground),
                                "{:?} at {:?} goes through {:?} at {:?}",
                                who.kind,
                                who.at,
                                thing.kind,
                                thing.at
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn no_two_things_are_in_the_same_place_and_none_is_on_a_road() {
    for building in buildings() {
        let plan = StreetPlan::around(building);
        let things = things_in(&plan, building, WIDEST);
        for (index, thing) in things.iter().enumerate() {
            let StreetArea { a, b } = thing.ground;
            for corner in [
                (a.0, b.0),
                (a.1 - 1, b.0),
                (a.0, b.1 - 1),
                (a.1 - 1, b.1 - 1),
            ] {
                let (_, from_b, from_a) = plan.block_of(corner.0, corner.1);
                assert!(from_b.min(from_a) >= 0, "{thing:?} is on a road");
            }
            assert!(!thing.ground.touches(&plan.office()), "{thing:?}");
            for other in &things[..index] {
                assert!(
                    !thing.ground.touches(&other.ground),
                    "{thing:?} and {other:?}"
                );
            }
        }
    }
}

/// The sun and the moon are always over this.
#[test]
fn nothing_is_higher_than_the_street_may_get() {
    let mut anchors = HashMap::new();
    for building in buildings() {
        for placed in all(pictures(&quiet(building), NIGHT, WIDEST)) {
            let picture = of_the_street(&placed);
            if picture.is_ground() {
                continue;
            }
            let is_light = picture.is_flat() && !matches!(picture.0, Kind::TreeLine { .. });
            let highest = if is_light { HORIZON } else { HIGHEST_PLACE };
            let anchor = *anchors
                .entry(picture)
                .or_insert_with(|| painted(picture).unwrap().anchor);
            let top = placed.at.1 - anchor.1;
            assert!(top >= highest - 1, "{placed:?} starts at {top}");
        }
    }
}

/// Where a tree may be depends on this number.
#[test]
fn a_tree_is_never_higher_than_it_says() {
    let mut highest: HashMap<Tree, i32> = HashMap::new();
    for kind in [
        Tree::Round,
        Tree::Tall,
        Tree::Pine,
        Tree::Yellow,
        Tree::Pink,
        Tree::Small,
    ] {
        for number in 0..TREES_OF_A_KIND {
            let height = painted(StreetPicture(Kind::Tree { kind, number }))
                .unwrap()
                .anchor
                .1;
            let known = highest.entry(kind).or_default();
            *known = height.max(*known);
        }
    }
    let wrong: Vec<_> = highest
        .into_iter()
        .filter(|(kind, height)| *height > kind.height())
        .collect();
    assert!(wrong.is_empty(), "drawn higher: {wrong:?}");
}

/// Two walls of the same height at the same place on the screen hide each other, so a house is lower than the office.
#[test]
fn no_house_is_as_high_as_the_office() {
    const { assert!(houses::HIGHEST_ROOF < 56 + FOUNDATION_HEIGHT) };
}

#[test]
fn what_is_behind_is_drawn_first() {
    for building in buildings() {
        let plan = StreetPlan::around(building);
        let mut composer = StreetComposer::default();
        let known = composer.known(building, WIDEST);
        let check = |things: &[Thing]| {
            for (index, thing) in things.iter().enumerate() {
                for before in &things[..index] {
                    assert!(
                        !thing.ground.is_behind(&before.ground),
                        "{thing:?} is behind {before:?}"
                    );
                }
            }
        };
        check(&known.things);
        for kind in PASSERS_BY_SIZE {
            for way in ways_of(kind, &plan) {
                for steps in (-600..600).step_by(50) {
                    let scene = with(building, kind, &way, steps);
                    let things: Vec<Thing> = with_who_passes(known, &scene.now, WIDEST, 0)
                        .into_iter()
                        .filter_map(|standing| match standing {
                            Standing::Thing(thing) | Standing::Passer(thing) => Some(thing),
                            Standing::Person(_) => None,
                        })
                        .collect();
                    check(&things);
                }
            }
        }
    }
}

/// Also the lights of a car: they may not hang in the sky.
#[test]
fn who_goes_away_gets_lost_in_the_mist() {
    let building = buildings().next().unwrap();
    let plan = StreetPlan::around(building);
    for kind in PASSERS_BY_SIZE {
        for way in ways_of(kind, &plan) {
            let mut before = None;
            for steps in (-900..900).step_by(2) {
                let scene = with(building, kind, &way, steps);
                let place = on_the_sidewalk(way.at(steps));
                if !is_near(place, WIDEST) {
                    continue;
                }
                let count = |scene: &StreetScene| all(pictures_at_night(scene)).len();
                let is_somebody = place.1 > HORIZON;
                if before.replace(is_somebody) != Some(is_somebody) {
                    assert_eq!(count(&scene) > count(&quiet(building)), is_somebody);
                    let least = all(pictures_at_night(&scene))
                        .iter()
                        .map(|placed| placed.opacity)
                        .fold(1.0, f32::min);
                    assert!(!is_somebody || place.1 > HORIZON + 4 || least < 0.15);
                }
            }
        }
    }
}

/// Each light and each opacity is a material of the graphics card.
#[test]
fn who_moves_changes_the_light_only_a_few_times() {
    const MOST: usize = 18;
    let building = buildings().next().unwrap();
    let plan = StreetPlan::around(building);
    // One for the whole test: finding what stands around the building again takes long.
    let mut composer = StreetComposer::default();
    let sky = Sky::at(NIGHT);
    let kind = PasserKind::Walker(1);
    for way in ways_of(kind, &plan) {
        let mut looks: HashMap<Picture, HashSet<[u32; 4]>> = HashMap::new();
        for steps in -900..900 {
            let scene = with(building, kind, &way, steps);
            for placed in all(composer.pictures(&scene, &sky, &[], WIDEST)) {
                let [red, green, blue] = placed.light;
                let look = [red, green, blue, placed.opacity].map(f32::to_bits);
                looks.entry(placed.picture).or_default().insert(look);
            }
        }
        let most = looks.values().map(HashSet::len).max().unwrap();
        assert!(most <= MOST, "{way:?}: {most}");
    }
}

#[test]
fn the_office_is_between_what_is_behind_it_and_what_is_before_it() {
    for building in buildings() {
        let plan = StreetPlan::around(building);
        for way in &plan.lanes {
            let scene = with(building, PasserKind::Bus, way, 0);
            let pictures = pictures(&scene, NOON, WIDEST);
            let is_bus = |placed: &PlacedPicture| matches!(of_the_street(placed).0, Kind::Bus(_));
            // Both roads are before it.
            assert!(pictures.before_the_office.iter().any(is_bus));
            assert!(!pictures.behind_the_office.iter().any(is_bus));
        }
    }
}

/// The highest pixel that is seen of each column, from the anchor.
fn roof_of(image: &PixelImage) -> Vec<(i32, i32)> {
    let width = usize::try_from(image.width).unwrap();
    let from_the_anchor = |place: usize, anchor| i32::try_from(place).unwrap() - anchor;
    (0..width)
        .filter_map(|column| {
            let (all, _) = image.rgba.as_chunks::<4>();
            let mut pixels = all.iter().skip(column).step_by(width);
            let row = pixels.position(|pixel| pixel[3] > 0)?;
            let across = from_the_anchor(column, image.anchor.0);
            Some((across, from_the_anchor(row, image.anchor.1)))
        })
        .collect()
}

/// The street before the office is drawn over the balloons of the people, and an exclamation mark cannot be behind a
/// hedge or a bus. Whoever stands at the edge of the floor has the lowest one.
#[test]
fn nothing_of_the_street_covers_a_balloon() {
    let head = height_of_head(Pose::Sleeping);
    let mut roofs = HashMap::new();
    let smallest = buildings().next().unwrap();
    let plan = StreetPlan::around(smallest);
    let with_passers = PASSERS_BY_SIZE.into_iter().flat_map(|kind| {
        ways_of(kind, &plan).into_iter().flat_map(move |way| {
            let steps = (-320..=320).step_by(40);
            steps.map(move |steps| with(smallest, kind, &way, steps))
        })
    });
    let mut compared = 0;
    for scene in buildings().map(quiet).chain(with_passers) {
        let BuildingOutline { right, front, .. } = scene.now.building;
        let along_the_front = (-8..right).step_by(4).map(|a| (a, front));
        let along_the_side = (-8..front).step_by(4).map(|b| (right, b));
        let people: Vec<(i32, i32)> = along_the_front
            .chain(along_the_side)
            .map(|(a, b)| (a - b, i32::midpoint(a, b)))
            .collect();
        for placed in pictures(&scene, NOON, WIDEST).before_the_office {
            let picture = of_the_street(&placed);
            let roof = roofs
                .entry(picture)
                .or_insert_with(|| painted(picture).map_or_default(|image| roof_of(&image)));
            for (x, y) in &people {
                let beside = |across: i32| (x - 7..x + 13).contains(&(placed.at.0 + across));
                let highest = roof.iter().filter(|(across, _)| beside(*across));
                let highest = highest.map(|(_, up)| placed.at.1 + up).min();
                let is_free = highest.is_none_or(|top| top >= y - head);
                assert!(is_free, "{picture:?} covers {x}, {y}");
                compared += usize::from(highest.is_some());
            }
        }
    }
    assert!(compared > 0);
}

/// From 1024x640 to 3840x2160 and to a very wide window, at the start and at the end of the scrolling.
#[test]
fn the_ground_has_no_hole_and_only_the_pieces_that_are_seen() {
    let building = buildings().next().unwrap();
    for (width, height) in [(512, 240), (960, 500), (1920, 1080), (2560, 540)] {
        for (left, top) in [(-256, -120), (-width, -40), (-7, -height), (900, 300)] {
            let view = SeenPart {
                left,
                top,
                right: left + width,
                bottom: top + height,
            };
            let mut covered = 0;
            let mut count = 0;
            for placed in &pictures(&quiet(building), NOON, view).behind_the_office {
                let Kind::Ground { column, row, .. } = of_the_street(placed).0 else {
                    continue;
                };
                let (x, y) = (column * PIECE, HORIZON + row * PIECE);
                let long = (x + PIECE).min(view.right) - x.max(view.left);
                let high = (y + PIECE).min(view.bottom) - y.max(view.top);
                assert!(long > 0 && high > 0, "a piece that is not seen");
                covered += long * high;
                count += 1;
            }
            let ground = (view.bottom - view.top.max(HORIZON)).max(0);
            assert_eq!(covered, width * ground, "{view:?}");
            assert!(count <= (width / PIECE + 2) * (height / PIECE + 2));
        }
    }
}

#[test]
fn the_ground_is_opaque_and_two_pieces_agree() {
    let building = buildings().next().unwrap();
    let piece = piece_of_the_ground(building, 0, 0);
    assert!(
        piece
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == u8::MAX)
    );
    // The shadow of a thing that stands on another piece is also here.
    let plan = StreetPlan::around(building);
    let whole = SeenPart {
        left: 0,
        top: HORIZON,
        right: PIECE,
        bottom: HORIZON + PIECE,
    };
    let everything = shadows_in(whole, building, &things_in(&plan, building, WIDEST));
    let of_the_piece = shadows_in(whole, building, &things_in(&plan, building, whole));
    assert!(
        everything == of_the_piece,
        "a shadow is cut at the edge of a piece"
    );
}

#[test]
fn the_lights_are_on_only_when_it_is_dark() {
    let building = buildings().next().unwrap();
    let plan = StreetPlan::around(building);
    let scene = with(building, PasserKind::Car(0), &plan.lanes[0], 0);
    let gives_light = |placed: &PlacedPicture| {
        matches!(
            of_the_street(placed).0,
            Kind::PoolOfAStreetLamp
                | Kind::LightOfTheOffice(_)
                | Kind::Headlights { .. }
                | Kind::LightOfAStreetLamp(_)
                | Kind::LightsOfAHouse(..)
                | Kind::LightsOfACar(..)
        )
    };
    let lights = |hour| {
        let pictures = all(pictures(&scene, hour, WIDEST));
        assert!(
            pictures
                .iter()
                .filter(|placed| gives_light(placed))
                .all(|placed| placed.light == FULL_LIGHT)
        );
        pictures.iter().filter(|placed| gives_light(placed)).count()
    };
    assert_eq!(lights(NOON), 0);
    assert!(lights(NIGHT) > 20);
}

/// One by one, so that somebody who looks at it sees that people come home.
#[test]
fn the_windows_of_the_neighbours_are_lit_little_by_little() {
    let step_at = |minute: i32| {
        let hour = i8::try_from(minute / 60).unwrap();
        let sky = Sky::at(time(hour, i8::try_from(minute % 60).unwrap(), 0, 0));
        LightOfTheHour::of(&sky).step_of_the_windows
    };
    let evening: Vec<u8> = (17 * 60..21 * 60).map(step_at).collect();
    assert!(evening.is_sorted());
    assert!(evening.windows(2).all(|pair| pair[1] - pair[0] <= 1));
    assert_eq!(
        (evening.first(), evening.last()),
        (Some(&0), Some(&LIT_STEPS))
    );

    let house = House {
        number: 1,
        faces: Direction::SouthWest,
        size: (104, 62),
    };
    let count = |step| {
        let lights = house.paint_lights(step);
        lights
            .positions()
            .filter(|(x, y)| lights.get(*x, *y).is_some())
            .count()
    };
    let counts: Vec<usize> = (0..=LIT_STEPS).map(count).collect();
    assert!(
        counts.is_sorted() && counts[0] < counts[usize::from(LIT_STEPS)],
        "{counts:?}"
    );
}

/// It is what makes the memory of the street small: nothing is kept for later, but the frames of who is there.
#[test]
fn only_the_frames_of_who_moves_are_the_same_picture() {
    let walker = |number, frame| {
        StreetPicture(Kind::Neighbour {
            number,
            to: Direction::SouthEast,
            frame,
        })
    };
    assert_eq!(walker(1, 3).in_any_frame(), walker(1, 0).in_any_frame());
    assert_ne!(walker(1, 0).in_any_frame(), walker(2, 0).in_any_frame());
    let building = buildings().next().unwrap();
    for placed in all(pictures(&quiet(building), NIGHT, WIDEST)) {
        let picture = of_the_street(&placed);
        assert_eq!(picture.in_any_frame(), picture);
    }
}

#[test]
fn the_street_of_before_stays_below_the_new_one_while_it_changes() {
    let mut buildings = buildings();
    let (small, large) = (buildings.next().unwrap(), buildings.next().unwrap());
    let mut scene = quiet(large);
    scene.now.presence = 0.5;
    scene.before = Some(Street {
        building: small,
        passers: Vec::new(),
        presence: 0.5,
    });
    let pictures = pictures(&scene, NOON, WIDEST);
    let mut last_of_the_old = None;
    let mut first_of_the_new = None;
    for (index, placed) in pictures.behind_the_office.iter().enumerate() {
        if let Kind::Ground { building, .. } = of_the_street(placed).0 {
            if building == small {
                assert!((placed.opacity - 1.0).abs() < f32::EPSILON);
                last_of_the_old = Some(index);
            } else {
                assert!((placed.opacity - 0.5).abs() < f32::EPSILON);
                first_of_the_new.get_or_insert(index);
            }
        }
    }
    assert!(last_of_the_old.unwrap() < first_of_the_new.unwrap());
}

/// What is remembered of a street never shows another part of it.
#[test]
fn a_street_that_scrolls_or_changes_is_like_one_that_is_seen_for_the_first_time() {
    let sky = Sky::at(NOON);
    let mut composer = StreetComposer::default();
    for building in buildings() {
        for corner in [(-300, -100), (100, 200), (-300, -100)] {
            let view = SeenPart {
                left: corner.0,
                top: corner.1,
                right: corner.0 + 400,
                bottom: corner.1 + 250,
            };
            let scene = quiet(building);
            let known = composer.pictures(&scene, &sky, &[], view);
            assert_eq!(all(known), all(pictures(&scene, NOON, view)));
        }
    }
}

/// From the hand, without a gap, over the dog and up to the collar. The head may hide a part of the collar.
#[test]
fn the_lead_goes_in_one_piece_from_the_hand_to_the_collar() {
    let of_the_lead = |canvas: &Canvas| -> HashSet<(i32, i32)> {
        let is_it = |ink: Ink| ink.material == animals::COLOR_OF_THE_LEAD;
        canvas
            .positions()
            .filter(|(x, y)| canvas.get(*x, *y).is_some_and(is_it))
            .collect()
    };
    for coat in animals::COATS {
        for to in ALL_DIRECTIONS {
            for frame in 0..4 {
                let collar = of_the_lead(&animals::dog(coat, to, frame));
                let lead = of_the_lead(&animals::dog_on_a_lead(coat, to, frame));
                let hand = *lead.iter().max_by_key(|(x, _)| x.abs()).unwrap();
                assert!(!collar.contains(&hand));
                let mut reached = HashSet::from([hand]);
                let mut next = vec![hand];
                while let Some((x, y)) = next.pop() {
                    for place in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (x + a, y + b))) {
                        if lead.contains(&place) && reached.insert(place) {
                            next.push(place);
                        }
                    }
                }
                assert!(
                    !reached.is_disjoint(&collar),
                    "{coat:?} to {to:?}, frame {frame}"
                );
            }
        }
    }
}

/// Or a hedge would stand on the new floor for half a second.
#[test]
fn nothing_of_the_street_of_before_is_on_the_floor_of_a_new_room() {
    let all_buildings: Vec<BuildingOutline> = buildings().collect();
    for pair in all_buildings.windows(2) {
        for (old, new) in [(pair[0], pair[1]), (pair[1], pair[0])] {
            let office = StreetPlan::around(new).office();
            let mut free = Vec::new();
            for building in [old, new] {
                let plan = StreetPlan::around(building);
                let things = things_in(&plan, building, WIDEST);
                let is_free = |thing: &&Thing| !thing.ground.touches(&office);
                free.extend(
                    things
                        .iter()
                        .filter(is_free)
                        .map(|thing| (thing.kind, thing.place())),
                );
            }
            let mut scene = quiet(new);
            scene.now.presence = 0.5;
            scene.before = Some(Street {
                presence: 0.5,
                ..quiet(old).now
            });
            for placed in all(pictures(&scene, NOON, WIDEST)) {
                let kind = of_the_street(&placed).0;
                if matches!(kind, Kind::Hedge { .. } | Kind::Pot | Kind::Steps { .. }) {
                    assert!(
                        free.contains(&(kind, placed.at)),
                        "{kind:?} is on the floor of {new:?}"
                    );
                }
            }
        }
    }
}

/// The ground is painted again each time that this changes, so it is only once for a new room.
#[test]
fn the_street_follows_a_new_room_once() {
    let outlines = buildings_of_a_growing_team();
    assert_eq!(outlines.len(), 2, "{outlines:?}");
}

/// Everything from when the first one gets up to work until everybody but the orchestrator is gone.
fn who_comes_and_leaves(implementers: usize, reviewers: usize) -> Vec<Scene> {
    let start = Instant::now();
    let mut life = OfficeLife::default();
    let facts = |situation, outcome: Option<OutcomeKind>| OfficeFacts {
        orchestrator: Situation::Finished,
        implementers: vec![situation; implementers],
        reviewers: vec![situation; reviewers],
        is_running: outcome.is_none(),
        outcome,
        rejected_by: Vec::new(),
        may_be_corrected: false,
        has_less_movement: false,
        has_balloons: true,
    };
    (0..900_u64)
        .map(|frame| {
            let facts = match frame {
                0 => facts(Situation::Waiting, None),
                1..300 => facts(Situation::Working, None),
                _ => facts(Situation::Finished, Some(OutcomeKind::Approved)),
            };
            let moment = Moment {
                now: start + Duration::from_millis(frame * 60),
                time_of_day: NIGHT,
                is_minimized: false,
                is_stopped_for_now: false,
            };
            life.update(facts, &moment)
        })
        .collect()
}

fn around((x, y): (i32, i32)) -> SeenPart {
    SeenPart {
        left: x - 150,
        top: y - 150,
        right: x + 150,
        bottom: y + 150,
    }
}

/// In the pictures of the office or in the ones of the street, and through the door without a jump.
#[test]
fn who_comes_and_leaves_is_always_drawn_once_and_never_jumps() {
    const LONGEST_STEP: i32 = 9;
    let mut composer = StreetComposer::default();
    let mut before: HashMap<Role, (i32, i32)> = HashMap::new();
    let mut outside = 0;
    for scene in who_comes_and_leaves(1, 1) {
        let building = building_outline(&scene);
        let street = composer.pictures(&quiet(building), &scene.sky, &scene.characters, WIDEST);
        let mut now = HashMap::new();
        for placed in street
            .behind_the_office
            .iter()
            .chain(&office_pictures(&scene, OfficeStyle::default()))
            .chain(&street.before_the_office)
        {
            if let Picture::Person {
                role,
                part: PartOfThePerson::Body,
                ..
            } = placed.picture
            {
                assert_eq!(now.insert(role, placed.at), None, "{role} is there twice");
            }
        }
        assert_eq!(now.len(), scene.characters.len());
        for who in &scene.characters {
            let (role, place) = (who.role, place_of_somebody(who.at, building));
            assert_eq!(now[&role], place, "a click on {role} would miss");
            outside += usize::from(building.is_outside(who.at));
            if let Some(old) = before.get(&role)
                && who.pose.is_walking()
            {
                let far = (place.0 - old.0).abs() + (place.1 - old.1).abs();
                assert!(
                    far <= LONGEST_STEP,
                    "{who:?} jumps from {old:?} to {place:?}"
                );
            }
        }
        before = now;
    }
    assert!(outside > 100, "{outside}");
}

/// Nobody appears before the eyes of the user, nor vanishes.
#[test]
fn who_comes_and_leaves_is_hidden_behind_a_house_at_the_two_ends() {
    let mut composer = StreetComposer::default();
    let scenes = who_comes_and_leaves(1, 1);
    let mut ends = 0;
    for pair in scenes.windows(2) {
        for (scene, other) in [(&pair[0], &pair[1]), (&pair[1], &pair[0])] {
            let is_there =
                |who: &&Character| other.characters.iter().all(|one| one.role != who.role);
            for who in scene.characters.iter().filter(is_there) {
                let building = building_outline(scene);
                let street = quiet(building);
                let pictures = composer.pictures(&street, &scene.sky, &[*who], WIDEST);
                let pictures = pictures.behind_the_office;
                let is_a_person =
                    |placed: &PlacedPicture| matches!(placed.picture, Picture::Person { .. });
                let own = pictures.iter().position(is_a_person).unwrap();
                let mut seen = places_of(&pictures[own]);
                for over in pictures[own + 1..]
                    .iter()
                    .filter(|over| matches!(of_the_street(over).0, Kind::House(_)))
                {
                    let hidden = places_of(over);
                    seen.retain(|place| !hidden.contains(place));
                }
                assert!(seen.is_empty(), "{who:?} is seen at {seen:?}");
                ends += 1;
            }
        }
    }
    assert_eq!(ends, 4);
}

/// The pixels on the screen that are of that picture alone.
fn places_of(placed: &PlacedPicture) -> HashSet<(i32, i32)> {
    let image = placed.picture.paint(OfficeStyle::default()).unwrap();
    let (left, top) = (placed.at.0 - image.anchor.0, placed.at.1 - image.anchor.1);
    let width = image.width.cast_signed();
    (0..)
        .zip(image.rgba.as_chunks::<4>().0)
        .filter(|(_, pixel)| pixel[3] == u8::MAX)
        .map(|(index, _)| (left + index % width, top + index / width))
        .collect()
}

/// Only the steps are below them.
#[test]
fn who_comes_and_leaves_goes_through_nothing_and_nobody_else_walks_there() {
    for (implementers, reviewers) in [(1, 1), (4, 2), (25, 25)] {
        let mut outside = 0;
        for scene in who_comes_and_leaves(implementers, reviewers)
            .iter()
            .step_by(4)
        {
            let building = building_outline(scene);
            let plan = StreetPlan::around(building);
            let people = scene.characters.iter();
            for who in people.filter(|who| building.is_outside(who.at)).take(3) {
                let person = PersonOutside::of(who, building);
                outside += 1;
                for thing in things_in(&plan, building, around(person.place)) {
                    assert!(
                        !person.ground.touches(&thing.ground),
                        "{who:?} goes through {thing:?}"
                    );
                }
                for way in plan.walkways {
                    let across = StreetArea::around(way.at(0), 7, 7);
                    let is_beside = match way.heading {
                        Direction::SouthEast | Direction::NorthWest => {
                            across.b.0 >= person.ground.b.1
                        }
                        Direction::SouthWest | Direction::NorthEast => {
                            across.a.0 + 1 >= person.ground.a.1
                        }
                    };
                    assert!(is_beside, "{who:?} is on {way:?}");
                }
            }
        }
        assert!(outside > 20, "{implementers}+{reviewers}: {outside}");
    }
}

/// Somebody who comes to work walks from the sidewalk to the door in a straight line.
#[test]
fn nothing_stands_between_the_door_and_the_street() {
    for building in buildings() {
        let plan = StreetPlan::around(building);
        let way = StreetArea {
            a: (building.right, plan.road_along_b),
            b: building.entrance,
        };
        assert!(way.b.1 - way.b.0 >= 32, "less than two tiles");
        for thing in things_in(&plan, building, WIDEST) {
            if matches!(thing.kind, Kind::Steps { .. }) {
                assert_eq!(thing.at, (building.right, building.entrance.0));
                continue;
            }
            assert!(
                !thing.ground.touches(&way),
                "{thing:?} is before the door of {building:?}"
            );
        }
    }
}

/// Nobody is in the free room at the end of each side, so no light comes out of it. After it, the corridor and the floor
/// of everybody are lit.
#[test]
fn no_light_comes_out_of_the_free_rooms() {
    for building in buildings() {
        let pictures = pictures_at_night(&quiet(building));
        let lit = |to| {
            let side = Kind::LightOfTheOffice(LightOfTheOffice::Side(to));
            let of_the_side = pictures.behind_the_office.iter();
            of_the_side
                .filter(|placed| of_the_street(placed).0 == side)
                .map(|placed| placed.at)
                .collect::<Vec<_>>()
        };
        let door = building.entrance.0;
        let along_the_front = (door..building.right).step_by(16);
        let along_the_front: Vec<_> = along_the_front
            .map(|a| on_the_sidewalk((a, building.front)))
            .collect();
        assert_eq!(lit(Direction::SouthWest), along_the_front);
        let beside_the_door = (door..building.front).step_by(16);
        let beside_the_door: Vec<_> = beside_the_door
            .map(|b| on_the_sidewalk((building.right, b)))
            .collect();
        assert_eq!(lit(Direction::SouthEast), beside_the_door);

        let light_of = |is_it: fn(&Kind) -> bool| {
            let mut placed = pictures.before_the_office.iter();
            placed
                .find(|placed| is_it(&of_the_street(placed).0))
                .unwrap()
                .light
        };
        let first_hedge = light_of(|kind| {
            matches!(
                kind,
                Kind::Hedge {
                    is_along_a: true,
                    ..
                }
            )
        });
        let steps = light_of(|kind| matches!(kind, Kind::Steps { .. }));
        assert!(steps[0] > first_hedge[0], "{steps:?}, {first_hedge:?}");
    }
}

#[test]
fn the_light_on_the_ground_has_the_color_of_the_style_of_the_office() {
    let light = Picture::Street(StreetPicture(Kind::LightOfTheOffice(
        LightOfTheOffice::Side(Direction::SouthEast),
    )));
    let looks: HashSet<_> = OfficeStyle::ALL
        .into_iter()
        .map(|style| light.paint(style).unwrap().rgba)
        .collect();
    assert_eq!(looks.len(), OfficeStyle::ALL.len());
}

/// Every look that is drawn is there for somebody to see it.
#[test]
fn every_car_every_dog_and_every_neighbour_passes() {
    const HALF_AN_HOUR: u64 = 30 * 60;
    // The same look on another way is not another one.
    let to = Direction::SouthEast;
    let building = buildings().next().unwrap();
    let start = Instant::now();
    let mut life = StreetLife::default();
    let mut seen = HashSet::new();
    for second in 0..HALF_AN_HOUR {
        let moment = StreetMoment {
            now: start + Duration::from_secs(second),
            is_still: false,
            view: None,
        };
        for passer in &life.update(building, &moment).now.passers {
            seen.extend(things_of_a_passer(passer).into_iter().map(|thing| {
                let mut kind = StreetPicture(thing.kind).in_any_frame().0;
                if let Kind::Car(_, way)
                | Kind::Cyclist { to: way, .. }
                | Kind::Neighbour { to: way, .. }
                | Kind::Dog { to: way, .. } = &mut kind
                {
                    *way = to;
                }
                kind
            }));
        }
    }
    let cars = CARS.map(|car| Kind::Car(car, to));
    let dogs = animals::COATS.map(|coat| Kind::Dog { coat, to, frame: 0 });
    let neighbours = (0..LOOKS_OF_NEIGHBOURS).flat_map(|number| {
        let frame = 0;
        [
            Kind::Neighbour { number, to, frame },
            Kind::Cyclist { number, to, frame },
        ]
    });
    for kind in cars.into_iter().chain(dogs).chain(neighbours) {
        assert!(seen.contains(&kind), "{kind:?} never passes");
    }
}

#[test]
fn every_picture_can_be_painted_and_shows_something() {
    let view = SeenPart {
        left: -400,
        top: -100,
        right: 400,
        bottom: 400,
    };
    let mut seen = HashSet::new();
    for building in buildings() {
        let plan = StreetPlan::around(building);
        for hour in [NOON, DUSK, NIGHT] {
            let mut scene = quiet(building);
            scene.now.passers = passers()
                .enumerate()
                .map(|(index, kind)| {
                    let ways = ways_of(kind, &plan);
                    let way = ways[index % ways.len()];
                    Passer {
                        kind,
                        heading: way.heading,
                        at: way.at(0),
                        frame: 1,
                    }
                })
                .collect();
            seen.extend(all(pictures(&scene, hour, view)).iter().map(of_the_street));
        }
    }
    // The ground is slow to paint, and has a test of its own.
    seen.retain(|picture| !picture.is_ground());
    for picture in seen {
        let Some(image) = painted(picture) else {
            // A house where nobody is home yet has no light.
            assert!(matches!(picture.0, Kind::LightsOfAHouse(..)), "{picture:?}");
            continue;
        };
        let pixels = image.width as usize * image.height as usize;
        assert_eq!(image.rgba.len(), pixels * 4);
        let is_seen = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] > 0);
        assert!(is_seen, "{picture:?}");
        let first_row = &image.rgba[..image.width as usize * 4];
        let has_an_empty_edge = first_row
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == 0);
        assert!(
            !has_an_empty_edge,
            "{picture:?} takes more memory than it needs"
        );
    }
}

/// A shadow goes to the right of its thing, and what is flat on the ground is never over what stands there.
#[test]
fn the_flat_pictures_come_first() {
    let building = buildings().next().unwrap();
    let pictures = pictures(&quiet(building), NIGHT, WIDEST);
    let flat: Vec<bool> = pictures
        .behind_the_office
        .iter()
        .map(|placed| of_the_street(placed).is_flat())
        .collect();
    assert!(flat.is_sorted_by_key(|is_flat| !is_flat));
    assert!(
        !pictures
            .before_the_office
            .iter()
            .any(|placed| of_the_street(placed).is_flat())
    );
    let plan = StreetPlan::around(building);
    let things = things_in(&plan, building, WIDEST);
    assert!(things.iter().any(|thing| thing.shadow != Shadow::None));
}
