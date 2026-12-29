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

/// Its lowest place is on the closer half of the floor that it takes: higher, and it would be in the air.
#[test]
fn what_stands_on_the_floor_touches_it() {
    let mut in_the_air = Vec::new();
    for style in OfficeStyle::ALL {
        for (kind, _) in what_stands() {
            let floor = Footprint::of(style, kind, Tile { x: 0, y: 0 });
            let middle = (floor.a.0 + floor.a.1 + floor.b.0 + floor.b.1) / 4 * PAIR;
            let closest = i32::midpoint(floor.a.1, floor.b.1) * PAIR;
            let over = allowance(style, kind) * PAIR;
            let places = solid_places(&picture_of(style, kind));
            let lowest = places.iter().map(|(_, y)| *y).max().unwrap();
            if !(middle + 2 * PAIR..=closest + PAIR + over).contains(&lowest) {
                in_the_air.push(format!(
                    "{style:?} {kind:?}: {lowest}, not {middle}..{closest}"
                ));
            }
        }
    }
    assert!(in_the_air.is_empty(), "{in_the_air:#?}");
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
