//! What has to be true of every thing that stands on the floor, whatever its style is.

use super::drawing_order::{Footprint, TILE};
use super::{PAIR, Picture, PixelImage, Thing};
use crate::office_life::{Direction, ObjectKind, Screen, Tile};
use crate::office_style::OfficeStyle;

/// What stands on the floor, and how many tiles it takes to each side.
fn what_stands() -> Vec<(ObjectKind, (i32, i32))> {
    let mut things = vec![
        (ObjectKind::Plant, (1, 1)),
        (ObjectKind::Planter, (1, 3)),
        (ObjectKind::StandingLight { is_on: true }, (1, 1)),
        (ObjectKind::WaterCooler, (1, 1)),
        (ObjectKind::Kitchenette, (3, 1)),
        (ObjectKind::MeetingTable, (3, 1)),
        (ObjectKind::StandingBoard, (2, 1)),
        (ObjectKind::LowTable, (1, 1)),
        (ObjectKind::RoundTable, (1, 1)),
        (ObjectKind::ExecutiveDesk, (1, 2)),
        (ObjectKind::Credenza, (1, 2)),
        (ObjectKind::Keepsake, (1, 1)),
    ];
    for facing in [Direction::SouthEast, Direction::SouthWest] {
        things.push((ObjectKind::Storage { facing }, (1, 1)));
        things.push((ObjectKind::Curio { facing }, (1, 1)));
    }
    things
}

fn picture_of(style: OfficeStyle, kind: ObjectKind) -> PixelImage {
    Picture::Thing(Thing::Object { kind, look: 0 })
        .paint(style)
        .unwrap()
}

/// Every place of a picture that covers what is behind it, from the middle of its tile and in pixels of the new size.
fn solid_places(image: &PixelImage) -> Vec<(i32, i32)> {
    image
        .pixels_at((0, 0))
        .filter(|(_, pixel)| pixel[3] == u8::MAX)
        .map(|(place, _)| place)
        .collect()
}

/// How far it may go over its tiles to each side, in the units of the boxes.
fn allowance(style: OfficeStyle, kind: ObjectKind) -> i32 {
    match kind {
        // Over the legs of who sits at it.
        ObjectKind::MeetingTable => 6,
        // Along the wall, where nothing else is.
        ObjectKind::Curio { .. } if style == OfficeStyle::Startup => 14,
        // Flat on the floor, as a carpet.
        ObjectKind::Keepsake if style == OfficeStyle::Corporate => 6,
        ObjectKind::Keepsake if style == OfficeStyle::Startup => 4,
        // Only the line around it.
        _ => 1,
    }
}

/// Nobody walks through it, and it is not over what stands on the next tile. A place of the screen may be higher than the
/// floor, and then it is even farther: so only the sides to who looks at it are asked.
#[test]
fn what_stands_on_the_floor_is_inside_its_tiles() {
    let mut outside = Vec::new();
    for style in OfficeStyle::ALL {
        for (kind, tiles) in what_stands() {
            let over = allowance(style, kind);
            let start = (-TILE / 2 - over) * PAIR;
            let end = |count: i32| (count * TILE - TILE / 2 + over) * PAIR;
            let is_outside = |(x, y): &(i32, i32)| {
                let (a, b) = (y + x / 2, y - x / 2);
                a > end(tiles.0)
                    || b > end(tiles.1)
                    || *x > end(tiles.0) - start
                    || *x < start - end(tiles.1)
            };
            let places = solid_places(&picture_of(style, kind));
            if let Some(place) = places.into_iter().find(is_outside) {
                outside.push(format!("{style:?} {kind:?}: {place:?}"));
            }
        }
    }
    assert!(outside.is_empty(), "{outside:#?}");
}

/// How far its feet are, at most, from the closer edges of the floor that it takes: from the right one and from the left one,
/// in pixels. Round things and the ones with thin legs do not reach them.
fn distance_from_the_edges(style: OfficeStyle, kind: ObjectKind) -> (i32, i32) {
    let is_startup = style == OfficeStyle::Startup;
    match kind {
        ObjectKind::StandingBoard => (11, 0),
        ObjectKind::Curio {
            facing: Direction::SouthEast,
        } if is_startup => (3, 10),
        ObjectKind::Curio { .. } if is_startup => (10, 2),
        ObjectKind::Credenza => (9, 3),
        ObjectKind::MeetingTable if is_startup => (7, 1),
        ObjectKind::MeetingTable | ObjectKind::StandingLight { .. } => (5, 5),
        ObjectKind::Plant | ObjectKind::LowTable | ObjectKind::RoundTable => (8, 7),
        ObjectKind::Keepsake if is_startup => (4, 0),
        _ => (2, 2),
    }
}

/// Read as a place on the floor, a pixel that is higher is farther. So the feet at the two sides are asked one by one: the
/// ones at the left tell how far it goes to the lower left, and the ones at the right how far to the lower right. If one of
/// them were in the air, that side would end before the floor that the thing takes.
#[test]
fn what_stands_on_the_floor_touches_it() {
    let mut in_the_air = Vec::new();
    for style in OfficeStyle::ALL {
        for (kind, _) in what_stands() {
            let floor = Footprint::of(style, kind, Tile { x: 0, y: 0 });
            let places = solid_places(&picture_of(style, kind));
            let right = places.iter().map(|(x, y)| y + x / 2).max().unwrap();
            let left = places.iter().map(|(x, y)| y - x / 2).max().unwrap();
            let missing = (floor.a.1 * PAIR - right, floor.b.1 * PAIR - left);
            let most = distance_from_the_edges(style, kind);
            if missing.0 > most.0 || missing.1 > most.1 {
                in_the_air.push(format!("{style:?} {kind:?}: {missing:?}, and not {most:?}"));
            }
        }
    }
    assert!(in_the_air.is_empty(), "{in_the_air:#?}");
}

/// The lowest pixels of each foot of the things that have more than one, from the middle of their tile. One foot in the air
/// would not change how far the others go.
fn feet_of(style: OfficeStyle, kind: ObjectKind) -> &'static [(i32, i32)] {
    let is_startup = style == OfficeStyle::Startup;
    match kind {
        ObjectKind::StandingBoard => &[(-23, 0), (29, 26)],
        ObjectKind::MeetingTable if is_startup => &[(-19, 7), (51, 42), (81, 27)],
        ObjectKind::MeetingTable => &[(-1, 12), (59, 42)],
        ObjectKind::StandingLight { .. } if is_startup => &[(-14, 6), (2, -4), (12, 7)],
        ObjectKind::Keepsake if is_startup => &[(-11, 13), (21, -3)],
        _ => &[],
    }
}

#[test]
fn no_foot_is_in_the_air_while_another_one_is_on_the_floor() {
    for style in OfficeStyle::ALL {
        for (kind, _) in what_stands() {
            let places = solid_places(&picture_of(style, kind));
            for (x, floor) in feet_of(style, kind) {
                let of_the_foot = places.iter().filter(|(across, _)| across == x);
                let lowest = of_the_foot.map(|(_, y)| y).max();
                assert_eq!(lowest, Some(floor), "{style:?} {kind:?}: the foot at {x}");
            }
        }
    }
}

/// The computer of the orchestrator is on the desk, and not in the air over it.
#[test]
fn the_laptop_stands_on_the_desk() {
    for style in OfficeStyle::ALL {
        let desk = solid_places(&picture_of(style, ObjectKind::ExecutiveDesk));
        let laptop = solid_places(&picture_of(style, ObjectKind::Laptop(Screen::Off)));
        let lowest = laptop.iter().map(|(_, y)| *y).max().unwrap();
        for place in laptop.iter().filter(|(_, y)| *y == lowest) {
            assert!(desk.contains(place), "{style:?}: {place:?}");
        }
    }
}
