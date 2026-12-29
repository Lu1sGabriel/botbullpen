//! What has to be true of the building in the three styles: its parts meet without a gap, and a lamp does not change the color
//! of what is below it.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use jiff::civil::{Time, time};

use super::composition::office_pictures;
use super::floors::Ground;
use super::street::StreetComposer;
use super::{EndOfALowWall, Picture, PixelImage, PlacedPicture, Thing, blended};
use crate::office_life::{
    Moment, ObjectKind, OfficeFacts, OfficeLife, Scene, SeenPart, Situation, Sky, Street,
    StreetScene, building_outline,
};
use crate::office_style::OfficeStyle;

const NOON: Time = time(12, 0, 0, 0);
const NIGHT: Time = time(22, 0, 0, 0);
/// The numbers of these tests, and not the ones of the drawings: half of a tile, in pixels.
const HALF: i32 = 16;
const GROUNDS: [Ground; 4] = [
    Ground::Room,
    Ground::Orchestrator,
    Ground::Corridor,
    Ground::Common,
];

/// Somebody works in every room but the ones that are free.
fn scene_of(implementers: usize, reviewers: usize, time_of_day: Time) -> Scene {
    let facts = OfficeFacts {
        orchestrator: Situation::Working,
        implementers: vec![Situation::Working; implementers],
        reviewers: vec![Situation::Working; reviewers],
        is_running: true,
        outcome: None,
        rejected_by: Vec::new(),
        may_be_corrected: false,
        has_less_movement: false,
        has_balloons: true,
    };
    let moment = Moment {
        now: Instant::now(),
        time_of_day,
        is_minimized: false,
        is_stopped_for_now: false,
    };
    OfficeLife::default().update(facts, &moment)
}

/// The colors at each pixel that is not empty.
fn seen_pixels(image: &PixelImage, at: (i32, i32)) -> HashMap<(i32, i32), [u8; 4]> {
    image
        .pixels_at(at)
        .filter(|(_, pixel)| pixel[3] > 0)
        .collect()
}

fn painted(style: OfficeStyle, picture: Picture) -> HashMap<(i32, i32), [u8; 4]> {
    seen_pixels(&picture.paint(style).unwrap(), (0, 0))
}

/// Where a tile is on the screen, in pixels, from the first one.
fn place_of(x: i32, y: i32) -> (i32, i32) {
    ((x - y) * 2 * HALF, (x + y) * HALF)
}

/// The pattern goes on from one part of a floor to the next one, and there is no pixel without floor between them.
#[test]
fn a_part_of_a_floor_is_the_same_as_its_place_in_a_long_one() {
    for style in OfficeStyle::ALL {
        for ground in GROUNDS {
            let whole = painted(
                style,
                Picture::Floor {
                    ground,
                    size: (6, 6),
                    phase: (0, 0),
                },
            );
            let mut of_the_parts = HashMap::new();
            for (x, y, size) in [
                (0, 0, (1, 6)),
                (1, 0, (5, 2)),
                (1, 2, (3, 4)),
                (4, 2, (2, 4)),
            ] {
                let phase = (u8::try_from(x).unwrap(), u8::try_from(y).unwrap());
                let part = painted(
                    style,
                    Picture::Floor {
                        ground,
                        size,
                        phase,
                    },
                );
                let (right, down) = place_of(x, y);
                for ((across, row), color) in part {
                    let before = of_the_parts.insert((across + right, row + down), color);
                    assert_eq!(before, None, "{style:?} {ground:?}: two parts at one place");
                }
            }
            assert!(whole == of_the_parts, "{style:?} {ground:?}");
        }
    }
}

/// Where the walls, the floor and the base are seen, in each column of the screen.
struct Columns {
    walls: HashMap<i32, HashSet<i32>>,
    everything: HashMap<i32, HashSet<i32>>,
}

fn columns_of(scene: &Scene, style: OfficeStyle) -> Columns {
    let mut columns = Columns {
        walls: HashMap::new(),
        everything: HashMap::new(),
    };
    for placed in office_pictures(scene, style) {
        let is_wall = matches!(
            placed.picture,
            Picture::WallCorner | Picture::Thing(Thing::BackWall { .. })
        );
        let is_floor = matches!(
            placed.picture,
            Picture::Floor { .. } | Picture::Foundation { .. } | Picture::FootOfAWall { .. }
        );
        if !is_wall && !is_floor {
            continue;
        }
        let image = placed.picture.paint(style).unwrap();
        for (x, y) in seen_pixels(&image, placed.at).into_keys() {
            columns.everything.entry(x).or_default().insert(y);
            if is_wall {
                columns.walls.entry(x).or_default().insert(y);
            }
        }
    }
    columns
}

/// In each column of the screen, from the top of the walls to the ground. The walls are thicker than the floor below them,
/// and their two ends stand on the ground too.
#[test]
fn the_walls_and_the_floor_meet_without_a_gap() {
    /// How far the ground is below the floor.
    const GROUND: i32 = 10;
    for style in OfficeStyle::ALL {
        for (implementers, reviewers) in [(1, 1), (2, 3), (5, 4)] {
            let scene = scene_of(implementers, reviewers, NOON);
            let Columns { walls, everything } = columns_of(&scene, style);
            let (first, last) = (*walls.keys().min().unwrap(), *walls.keys().max().unwrap());
            // Two straight lines that go down from the corner of the building, one pixel for each two.
            let top_of = |x: i32| {
                walls
                    .get(&x)
                    .and_then(|column| column.iter().min().copied())
            };
            let highest = (first..=last).filter_map(top_of).min().unwrap();
            // And two that go down to the corner that is closer to who looks.
            let right = scene.built.right() * 2 * HALF - HALF;
            let front = scene.built.front() * 2 * HALF - HALF;
            for x in first..=last {
                let expected = highest + x.abs() / 2;
                let top = top_of(x);
                assert!(
                    top.is_some_and(|top| top.abs_diff(expected) <= 1),
                    "{style:?}: the top of the wall is at {top:?} at {x}, and not at {expected}"
                );
                let column = &everything[&x];
                // Clear glass is empty, and it is higher than this over the floor.
                let lowest = *column.iter().max().unwrap();
                let floor = (0..20).all(|up| column.contains(&(lowest - up)));
                assert!(floor, "{style:?}: a hole at {x}");
                let ground = (front + x / 2).min(right - x / 2) + GROUND;
                assert!(
                    lowest.abs_diff(ground) <= 2,
                    "{style:?}: the building ends at {lowest} at {x}, and the ground is at {ground}"
                );
            }
        }
    }
}

/// Where bare earth is, in the ground outside, as it is seen without the office.
fn earth_around(scene: &Scene) -> HashSet<(i32, i32)> {
    let street = StreetScene {
        before: None,
        now: Street {
            building: building_outline(scene),
            passers: Vec::new(),
            presence: 1.0,
        },
        slow_frame: 0,
        next_frame: None,
    };
    let around = SeenPart {
        left: -700,
        top: -100,
        right: 700,
        bottom: 700,
    };
    let pictures = StreetComposer::default().pictures(&street, &Sky::at(NOON), &[], around);
    let mut earth = HashSet::new();
    for placed in pictures.behind_the_office {
        if matches!(placed.picture, Picture::Street(picture) if picture.is_ground()) {
            let image = placed.picture.paint(OfficeStyle::default()).unwrap();
            // The stones around the building are almost grey.
            let of_the_piece = image
                .pixels_at(placed.at)
                .filter(|(_, [red, _, blue, _])| red.saturating_sub(*blue) > 40);
            earth.extend(of_the_piece.map(|(place, _)| place));
        }
    }
    earth
}

/// Below the building the ground is bare earth, which is only for the moment when a room is taken apart. The steps of the
/// ground may be larger than the ones of the base, and nothing of the earth comes out between them.
#[test]
fn no_earth_is_seen_at_the_lower_edge_of_the_building() {
    /// How far below the edge a larger step could go.
    const BELOW: i32 = 8;
    for (implementers, reviewers) in [(1, 1), (5, 4)] {
        let scene = scene_of(implementers, reviewers, NOON);
        let earth = earth_around(&scene);
        for style in OfficeStyle::ALL {
            let columns = columns_of(&scene, style).everything;
            let first = *columns.keys().min().unwrap();
            let last = *columns.keys().max().unwrap();
            let mut covered = 0;
            for x in first - 2..=last + 2 {
                let lowest = *columns[&x.clamp(first, last)].iter().max().unwrap();
                covered += (lowest - BELOW..=lowest)
                    .filter(|y| earth.contains(&(x, *y)))
                    .count();
                let seen = (lowest + 1..=lowest + BELOW).find(|y| earth.contains(&(x, *y)));
                assert_eq!(seen, None, "{style:?}: earth at {x}");
            }
            assert!(covered > 1000, "{style:?}: there is no earth below it");
        }
    }
}

/// The desk of a reviewer goes on up to the wall of the next one. Its front foot is behind it or away from it, but a part of it
/// never comes out at the end of the wall.
#[test]
fn the_end_of_a_low_wall_does_not_cut_the_foot_of_the_desk_behind_it() {
    for style in OfficeStyle::ALL {
        let scene = scene_of(1, 3, NOON);
        let pictures = office_pictures(&scene, style);
        let ends: Vec<&PlacedPicture> = pictures
            .iter()
            .filter(|placed| {
                matches!(
                    placed.picture,
                    Picture::Thing(Thing::Partition {
                        end: EndOfALowWall::Post,
                        ..
                    })
                )
            })
            .collect();
        assert!(ends.len() >= 2, "{style:?}");
        for wall in ends {
            // The desk starts two tiles farther than the wall.
            let place_of_the_desk = (wall.at.0 + 32, wall.at.1 - 16);
            let desk = pictures
                .iter()
                .find(|placed| {
                    let is_a_desk = matches!(
                        placed.picture,
                        Picture::Thing(Thing::Object {
                            kind: ObjectKind::Desk,
                            ..
                        })
                    );
                    is_a_desk && placed.at == place_of_the_desk
                })
                .expect("a desk is behind the wall");
            let of_the_wall = seen_pixels(&wall.picture.paint(style).unwrap(), wall.at);
            let of_the_desk = seen_pixels(&desk.picture.paint(style).unwrap(), desk.at);
            let lowest = of_the_desk.keys().map(|(_, y)| *y).max().unwrap();
            let foot = of_the_desk.keys().filter(|(_, y)| *y > lowest - 4);
            let is_hidden: HashSet<bool> =
                foot.map(|place| of_the_wall.contains_key(place)).collect();
            assert_eq!(
                is_hidden.len(),
                1,
                "{style:?}: the wall ends before the foot"
            );
        }
    }
}

/// How far the color is from the grey of the same light, to each side: nothing for a grey, and the same for a dark blue as
/// for a pale one.
fn tint_of(color: [f32; 3]) -> [f32; 3] {
    let grey = color.iter().sum::<f32>() / 3.0;
    color.map(|part| (part - grey) / grey.max(1.0))
}

fn strength_of(tint: [f32; 3]) -> f32 {
    tint.iter().map(|part| part * part).sum::<f32>().sqrt()
}

/// 1 for the same color, whatever its strength, and 0 or less for one that nobody would call by the same name.
fn likeness_of(one: [f32; 3], other: [f32; 3]) -> f32 {
    let product: f32 = one.iter().zip(other).map(|(one, other)| one * other).sum();
    product / (strength_of(one) * strength_of(other)).max(f32::EPSILON)
}

/// The floors and the carpets that have a color of their own to keep.
fn has_a_color_to_keep(picture: Picture) -> bool {
    matches!(
        picture,
        Picture::Floor {
            ground: Ground::Orchestrator,
            ..
        } | Picture::Carpet { .. }
    )
}

/// One light on the floor, by the place of its pixels.
struct LightThere {
    pixels: HashMap<(i32, i32), [u8; 4]>,
    light: [f32; 3],
    opacity: f32,
}

fn lights_on_the_floor(pictures: &[PlacedPicture], style: OfficeStyle) -> Vec<LightThere> {
    pictures
        .iter()
        .filter(|placed| matches!(placed.picture, Picture::LightOnTheFloor { .. }))
        .map(|placed| LightThere {
            pixels: seen_pixels(&placed.picture.paint(style).unwrap(), placed.at),
            light: placed.light,
            opacity: placed.opacity,
        })
        .collect()
}

/// What the window shows of each color of a picture: the color, the sum of what is seen in its place, and how many pixels.
fn seen_by_color(
    floor: &PlacedPicture,
    lights: &[LightThere],
    style: OfficeStyle,
) -> HashMap<[u8; 3], ([f32; 3], f32)> {
    let mut by_color: HashMap<[u8; 3], ([f32; 3], f32)> = HashMap::new();
    let Some(image) = floor.picture.paint(style) else {
        return by_color;
    };
    for (place, [red, green, blue, opacity]) in seen_pixels(&image, floor.at) {
        if opacity < u8::MAX {
            continue;
        }
        let painted = [red, green, blue];
        let mut seen = blended([0; 3], painted, floor.light, 1.0);
        for one in lights {
            if let Some([red, green, blue, opacity]) = one.pixels.get(&place) {
                let opacity = f32::from(*opacity) / 255.0 * one.opacity;
                seen = blended(seen, [*red, *green, *blue], one.light, opacity);
            }
        }
        let (sum, count) = by_color.entry(painted).or_default();
        for (sum, part) in sum.iter_mut().zip(seen) {
            *sum += f32::from(part);
        }
        *count += 1.0;
    }
    by_color
}

/// A blue carpet is blue by night too, and so is a green one green. The light of a lamp may only make a color a little
/// weaker or warmer.
#[test]
fn the_light_of_a_lamp_keeps_the_color_of_the_floor() {
    /// With less than this between its parts a color is almost a grey, and any light changes its name.
    const LEAST_COLOR: u8 = 24;
    /// Only what takes that part of a picture, and not one thread of a rug.
    const LEAST_SHARE: f32 = 0.05;
    for style in OfficeStyle::ALL {
        for hour in [NOON, NIGHT] {
            let pictures = office_pictures(&scene_of(2, 3, hour), style);
            let lights = lights_on_the_floor(&pictures, style);
            let mut looked_at = 0;
            for floor in pictures
                .iter()
                .filter(|placed| has_a_color_to_keep(placed.picture))
            {
                let by_color = seen_by_color(floor, &lights, style);
                let whole: f32 = by_color.values().map(|(_, count)| count).sum();
                for (painted, (sum, count)) in by_color {
                    let before = tint_of(painted.map(f32::from));
                    let after = tint_of(sum.map(|sum| sum / count));
                    let has_color = painted.iter().max().unwrap() - painted.iter().min().unwrap()
                        >= LEAST_COLOR;
                    if count < whole * LEAST_SHARE || !has_color {
                        continue;
                    }
                    looked_at += 1;
                    let (likeness, kept) = (
                        likeness_of(before, after),
                        strength_of(after) / strength_of(before),
                    );
                    assert!(
                        likeness > 0.85 && kept > 0.5,
                        "{style:?} at {hour}: {painted:?} of {:?} is seen as {:?}",
                        floor.picture,
                        sum.map(|sum| (sum / count).round())
                    );
                }
                let is_lit = matches!(floor.picture, Picture::Floor { .. });
                if hour == NIGHT && is_lit {
                    assert!(floor.light[0] > 0.85, "{style:?}: the lamp gives no light");
                }
            }
            assert!(looked_at > 2, "{style:?}: there is no floor");
        }
    }
}
