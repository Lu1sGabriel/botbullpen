use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use botbullpen::orchestration::Role;
use jiff::civil::{Time, time};

use super::furniture_and_people::is_a_chair;
use super::*;
use crate::office_life::{
    BuildingOutline, Character, Direction, Moment, OfficeFacts, OfficeLife, Pose, Situation, Sky,
    building_outline,
};
use crate::office_state::OutcomeKind;
use crate::pixel_art::drawing_order::TILE;
use crate::pixel_art::palette::Ink;
use crate::pixel_art::people::TeamLooks;
use crate::pixel_art::{
    FOUNDATION_HEIGHT, Material, PAIR, PartOfTheChair, PartOfThePerson, PersonLook, PixelImage,
};

const NOON: Time = time(12, 0, 0, 0);
const NIGHT: Time = time(22, 0, 0, 0);
const REVIEWER: Role = Role::Reviewer(1);
const STYLE: OfficeStyle = OfficeStyle::Startup;

fn team(implementers: usize, reviewers: usize) -> OfficeFacts {
    OfficeFacts {
        orchestrator: Situation::Waiting,
        implementers: vec![Situation::Waiting; implementers],
        reviewers: vec![Situation::Waiting; reviewers],
        is_running: true,
        outcome: None,
        rejected_by: Vec::new(),
        may_be_corrected: false,
        has_less_movement: false,
        has_balloons: true,
    }
}

/// The least one, some in the middle, and the ones that are the longest to each side.
fn teams() -> [OfficeFacts; 6] {
    [(1, 1), (2, 3), (5, 4), (4, 5), (1, 8), (8, 1)]
        .map(|(implementers, reviewers)| team(implementers, reviewers))
}

fn scene(facts: &OfficeFacts, time_of_day: Time) -> Scene {
    let moment = Moment {
        now: Instant::now(),
        time_of_day,
        is_minimized: false,
        is_stopped_for_now: false,
    };
    OfficeLife::default().update(facts.clone(), &moment)
}

fn pictures(facts: &OfficeFacts, time_of_day: Time) -> Vec<PlacedPicture> {
    office_pictures(&scene(facts, time_of_day), STYLE)
}

/// Where the first one is in the list.
fn position(pictures: &[PlacedPicture], is_it: impl Fn(&PlacedPicture) -> bool) -> usize {
    pictures
        .iter()
        .position(is_it)
        .expect("the picture is in the list")
}

fn is_at(tile: Tile) -> impl Fn(&PlacedPicture) -> bool {
    let at = place_on_the_screen(tile.into());
    move |placed| placed.at == at
}

fn object_of(picture: Picture) -> Option<ObjectKind> {
    match picture {
        Picture::Thing(Thing::Object { kind, .. }) => Some(kind),
        _ => None,
    }
}

/// The images of one style, each one painted once.
struct Painted {
    style: OfficeStyle,
    images: HashMap<Picture, Option<PixelImage>>,
}

impl Painted {
    fn new(style: OfficeStyle) -> Self {
        Self {
            style,
            images: HashMap::new(),
        }
    }

    fn get(&mut self, picture: Picture) -> Option<&PixelImage> {
        let style = self.style;
        self.images
            .entry(picture)
            .or_insert_with(|| picture.paint(style))
            .as_ref()
    }

    /// Whether that place of the office, in pairs, is covered by the picture. What lets the light through does not count.
    fn is_covered_by(&mut self, placed: &PlacedPicture, (x, y): (i32, i32)) -> bool {
        self.get(placed.picture)
            .is_some_and(|image| is_solid(image, (x - placed.at.0, y - placed.at.1)))
    }
}

/// From its anchor.
fn is_solid(image: &PixelImage, (x, y): (i32, i32)) -> bool {
    let pixels = PAIR / image.enlarged.cast_signed();
    let (column, row) = (x * pixels + image.anchor.0, y * pixels + image.anchor.1);
    let (width, height) = (image.width.cast_signed(), image.height.cast_signed());
    if !(0..width).contains(&column) || !(0..height).contains(&row) {
        return false;
    }
    let index = usize::try_from((row * width + column) * 4 + 3).unwrap();
    image.rgba[index] > 200
}

#[test]
fn who_sits_is_between_the_two_parts_of_the_chair_and_before_the_desk() {
    let mut facts = team(1, 1);
    facts.reviewers = vec![Situation::Working];
    let pictures = pictures(&facts, NOON);
    let part_of_person = |wanted| {
        position(
            &pictures,
            |placed| matches!(placed.picture, Picture::Person { role, part, .. } if role == REVIEWER && part == wanted),
        )
    };
    let part_of_chair = |wanted| {
        let is_here = is_at(Tile { x: 1, y: 5 });
        position(&pictures, |placed| {
            matches!(placed.picture, Picture::Chair { part, .. } if part == wanted)
                && is_here(placed)
        })
    };
    let desk = is_at(Tile { x: 0, y: 5 });
    let order = [
        position(&pictures, |placed| {
            object_of(placed.picture) == Some(ObjectKind::Desk) && desk(placed)
        }),
        part_of_person(PartOfThePerson::BelowTheSeat),
        part_of_chair(PartOfTheChair::Below),
        part_of_person(PartOfThePerson::Body),
        part_of_chair(PartOfTheChair::Above),
    ];
    assert!(order.is_sorted(), "{order:?}");
}

#[test]
fn what_is_on_the_desk_is_over_it() {
    for time in [NOON, NIGHT] {
        let pictures = pictures(&team(2, 2), time);
        for y in [5, 9] {
            let is_here = is_at(Tile { x: 0, y });
            let on = |is_it: fn(ObjectKind) -> bool| {
                position(&pictures, |placed| {
                    object_of(placed.picture).is_some_and(is_it) && is_here(placed)
                })
            };
            let desk = on(|kind| kind == ObjectKind::Desk);
            let computer = on(|kind| matches!(kind, ObjectKind::Computer(_)));
            assert!(desk < computer, "{desk} {computer}");
        }
    }
}

#[test]
fn the_low_wall_covers_the_room_behind_it_and_not_the_one_before_it() {
    let scene = scene(&team(1, 1), NOON);
    let pictures = office_pictures(&scene, STYLE);
    // Between the orchestrator and the reviewer.
    let wall = is_at(Tile { x: 0, y: 3 });
    let wall = position(&pictures, |placed| {
        matches!(placed.picture, Picture::Thing(Thing::Partition { .. })) && wall(placed)
    });
    let desk = |y| {
        let is_here = is_at(Tile { x: 0, y });
        position(&pictures, |placed| {
            let kind = object_of(placed.picture);
            matches!(kind, Some(ObjectKind::Desk | ObjectKind::Credenza)) && is_here(placed)
        })
    };
    assert!(desk(1) < wall && wall < desk(5));
}

#[test]
fn walls_and_floors_come_first_and_the_balloons_last() {
    let mut facts = team(3, 3);
    facts.implementers[1] = Situation::NeedsYou;
    facts.reviewers[2] = Situation::Failed;
    let stage_of = |picture| match picture {
        Picture::Thing(
            Thing::BackWall { .. }
            | Thing::Object {
                kind: ObjectKind::TaskBoard | ObjectKind::WallPiece(_) | ObjectKind::PieceOfHonour,
                ..
            },
        )
        | Picture::LightOf(
            Thing::BackWall { .. }
            | Thing::Object {
                kind: ObjectKind::TaskBoard | ObjectKind::WallPiece(_) | ObjectKind::PieceOfHonour,
                ..
            },
        )
        | Picture::WallCorner => 0,
        Picture::Floor { .. } => 1,
        Picture::Carpet { .. } | Picture::Doormat => 2,
        Picture::Foundation { .. } | Picture::FootOfAWall { .. } => 3,
        Picture::HighlightedFloor { .. } => 4,
        Picture::SunOnTheFloor { .. } => 5,
        Picture::Shadow { .. } => 6,
        Picture::LightOnTheFloor { .. } => 7,
        Picture::Balloon(_) => 9,
        _ => 8,
    };
    for style in OfficeStyle::ALL {
        let mut seen = HashSet::new();
        for time in [NOON, NIGHT] {
            let pictures = office_pictures(&scene(&facts, time), style);
            let stages: Vec<i32> = pictures
                .iter()
                .map(|placed| stage_of(placed.picture))
                .collect();
            assert!(stages.is_sorted(), "{stages:?}");
            seen.extend(stages);
        }
        assert_eq!(seen.len(), 10, "{style:?}: something is never drawn");
    }
}

#[test]
fn only_the_part_of_who_needs_the_user_is_highlighted() {
    let highlighted = |facts: &OfficeFacts| -> Vec<(i32, i32)> {
        pictures(facts, NOON)
            .iter()
            .filter(|placed| matches!(placed.picture, Picture::HighlightedFloor { .. }))
            .map(|placed| placed.at)
            .collect()
    };
    assert_eq!(highlighted(&team(2, 2)), []);

    let mut facts = team(2, 2);
    facts.reviewers[1] = Situation::NeedsYou;
    let tiles: Vec<(i32, i32)> = (8..12)
        .flat_map(|y| (0..4).map(move |x| place_on_the_screen(Tile { x, y }.into())))
        .collect();
    assert_eq!(highlighted(&facts), tiles);
}

#[test]
fn at_night_only_what_gives_light_keeps_its_colors() {
    let mut facts = team(1, 1);
    facts.orchestrator = Situation::Working;
    facts.implementers = vec![Situation::Failed];
    for style in OfficeStyle::ALL {
        for (time, is_dark) in [(NOON, false), (NIGHT, true)] {
            let pictures = office_pictures(&scene(&facts, time), style);
            let has =
                |is_it: fn(Picture) -> bool| pictures.iter().any(|placed| is_it(placed.picture));
            assert_eq!(
                has(|picture| picture == Picture::ScreenLightOnDesk),
                is_dark
            );
            assert_eq!(
                has(|picture| matches!(picture, Picture::ScreenLightOnPerson { .. })),
                is_dark
            );
            assert_eq!(
                has(|picture| matches!(picture, Picture::SunOnTheFloor { .. })),
                !is_dark
            );
            // The tubes of a studio of games are always on.
            assert_eq!(
                has(|picture| matches!(picture, Picture::LightOnTheFloor { .. })),
                is_dark || style == OfficeStyle::GamerStudio
            );
            for placed in pictures {
                let keeps_its_colors = matches!(
                    placed.picture,
                    Picture::LightOf(_)
                        | Picture::HighlightedFloor { .. }
                        | Picture::LightOnTheFloor { .. }
                        | Picture::Shadow { .. }
                        | Picture::ScreenLightOnDesk
                        | Picture::ScreenLightOnPerson { .. }
                        | Picture::Balloon(_)
                );
                // The free rooms have no light on.
                let by_day = [FULL_LIGHT, FULL_LIGHT.map(|part| part * IN_AN_EMPTY_ROOM)];
                let is_a_lamp = matches!(placed.picture, Picture::LightOf(_));
                if is_a_lamp && placed.light != FULL_LIGHT {
                    assert!(!is_dark || placed.light[0] < IN_AN_EMPTY_ROOM, "{placed:?}");
                } else if keeps_its_colors {
                    assert_eq!(placed.light, FULL_LIGHT);
                } else if is_dark {
                    assert_ne!(placed.light, FULL_LIGHT);
                } else {
                    assert!(by_day.contains(&placed.light), "{placed:?}");
                }
            }
        }
    }
}

/// The lamp of the ceiling, the neon of the wall and the standing tube too.
#[test]
fn everything_that_gives_light_is_off_in_a_free_room() {
    let mut facts = team(1, 1);
    facts.orchestrator = Situation::Working;
    facts.implementers = vec![Situation::Working];
    facts.reviewers = vec![Situation::Working];
    for style in OfficeStyle::ALL {
        let mut painted = Painted::new(style);
        for time in [NOON, NIGHT] {
            let scene = scene(&facts, time);
            let pictures = office_pictures(&scene, style);
            let mut lamps_of = |is_free: bool| -> Vec<[f32; 3]> {
                let places: HashSet<(i32, i32)> = scene
                    .stations
                    .iter()
                    .filter(|station| (station.occupancy == Occupancy::Free) == is_free)
                    .map(|station| station.area)
                    .flat_map(|area| (area.x..area.right()).map(move |x| (x, area)))
                    .flat_map(|(x, area)| (area.y..area.front()).map(move |y| Tile { x, y }))
                    .map(|tile| place_on_the_screen(tile.into()))
                    .collect();
                pictures
                    .iter()
                    .filter(|placed| {
                        matches!(placed.picture, Picture::LightOf(_)) && places.contains(&placed.at)
                    })
                    .filter(|placed| painted.get(placed.picture).is_some())
                    .map(|placed| placed.light)
                    .collect()
            };
            let (free, in_use) = (lamps_of(true), lamps_of(false));
            // The rooms of a startup may have no lamp.
            if style != OfficeStyle::Startup {
                assert!(!free.is_empty() && !in_use.is_empty(), "{style:?} {time:?}");
            }
            assert!(in_use.iter().all(|light| *light == FULL_LIGHT));
            for light in free {
                assert!(
                    light[0] <= IN_AN_EMPTY_ROOM,
                    "{style:?} {time:?}: {light:?}"
                );
            }
        }
    }
}

/// By day too: that is how the user tells a room that is ready from one where somebody works.
#[test]
fn a_room_with_nobody_has_less_light() {
    let light_of_the_chair = |facts: &OfficeFacts, time| {
        let pictures = pictures(facts, time);
        let is_the_chair = is_at(Tile { x: 7, y: 1 });
        let chair = position(&pictures, |placed| {
            let is_a_chair = matches!(placed.picture, Picture::Chair { .. })
                || matches!(object_of(placed.picture), Some(ObjectKind::Chair { .. }));
            is_a_chair && is_the_chair(placed)
        });
        pictures[chair].light
    };
    let nobody = team(1, 1);
    let mut somebody = team(1, 1);
    somebody.implementers = vec![Situation::Reading];
    for time in [NOON, NIGHT] {
        let full = light_of_the_chair(&somebody, time);
        let less = light_of_the_chair(&nobody, time);
        assert_eq!(less, full.map(|part| part * IN_AN_EMPTY_ROOM));
        assert!(less[0] < full[0] && less[0] > full[0] / 2.0);
    }
}

#[test]
fn who_waits_for_the_week_has_a_padlock_on_the_door_or_on_the_desk() {
    let count = |facts: &OfficeFacts, is_it: fn(Picture) -> bool| {
        pictures(facts, NOON)
            .iter()
            .filter(|placed| is_it(placed.picture))
            .count()
    };
    let doors = |picture| {
        matches!(
            picture,
            Picture::Thing(Thing::DoorFront {
                is_locked: true,
                ..
            })
        )
    };
    let desks = |picture| picture == Picture::PadlockOfTheDesk;
    let mut facts = team(2, 2);
    facts.implementers[1] = Situation::OutOfWeeklyUsage;
    assert_eq!((count(&facts, doors), count(&facts, desks)), (1, 0));
    // The other reviewer still works, so the door stays open.
    facts.reviewers[0] = Situation::OutOfWeeklyUsage;
    assert_eq!((count(&facts, doors), count(&facts, desks)), (1, 1));
    facts.reviewers[1] = Situation::OutOfWeeklyUsage;
    assert_eq!((count(&facts, doors), count(&facts, desks)), (2, 2));
    // Only an open door has a leaf inside of the room.
    let leaves = |picture| matches!(picture, Picture::DoorLeaf { .. });
    // The ones of the orchestrator, of the first implementer and of the free room.
    assert_eq!(count(&facts, leaves), 3);
}

/// The scenes from when somebody is added to the least team until the room is ready, and until it is gone again.
fn scenes_of_a_new_room() -> Vec<Scene> {
    let mut life = OfficeLife::default();
    let start = Instant::now();
    let mut facts = team(2, 3);
    facts.is_running = false;
    let mut scenes = Vec::new();
    for step in 0..160 {
        match step {
            1 => facts.implementers.push(Situation::Waiting),
            40 => facts.reviewers.push(Situation::Waiting),
            80 => drop(facts.implementers.pop()),
            120 => drop(facts.reviewers.pop()),
            _ => {}
        }
        let moment = Moment {
            now: start + Duration::from_millis(step * 200),
            time_of_day: NOON,
            is_minimized: false,
            is_stopped_for_now: false,
        };
        scenes.push(life.update(facts.clone(), &moment));
    }
    scenes
}

#[test]
fn there_are_boxes_while_a_room_is_built_and_the_street_knows_its_size() {
    let scenes = scenes_of_a_new_room();
    let has_boxes = |scene: &Scene| {
        office_pictures(scene, STYLE)
            .iter()
            .any(|placed| placed.picture == Picture::BuildingSite)
    };
    assert!(!has_boxes(&scenes[0]) && !has_boxes(&scenes[39]));
    assert!(scenes[1..39].iter().any(has_boxes));
    // The whole building from the first frame, and never less than what has a floor.
    for scene in &scenes[1..80] {
        assert_eq!(building_outline(scene).right, 26 * TILE - TILE / 2);
    }
    assert_eq!(scenes[0].built.width, 21);
    // The floor is the first piece of a room.
    assert_eq!(scenes[1].built.width, 26);
    for scene in &scenes {
        let Scene { bounds, built, .. } = scene;
        assert!(bounds.right() >= built.right() && bounds.front() >= built.front());
    }
}

/// With the free room of each side. The report of this front has the same numbers.
#[test]
fn the_street_gets_the_outline_and_the_entrance_of_every_team() {
    for (facts, width, depth) in [
        (team(1, 1), 16, 12),
        (team(1, 3), 16, 20),
        (team(2, 1), 21, 12),
        (team(5, 4), 36, 24),
    ] {
        let scene = scene(&facts, NOON);
        assert_eq!((scene.built.x, scene.built.y), (0, 0));
        assert_eq!(scene.built, scene.bounds);
        let expected = BuildingOutline {
            right: width * TILE - TILE / 2,
            front: depth * TILE - TILE / 2,
            entrance: (56, 88),
        };
        assert_eq!(building_outline(&scene), expected);
    }
}

/// The street is drawn right beside it.
#[test]
fn nothing_of_the_building_is_before_its_closer_edges() {
    for style in OfficeStyle::ALL {
        let mut painted = Painted::new(style);
        for facts in teams() {
            let scene = scene(&facts, NIGHT);
            let outline = scene.bounds;
            for placed in office_pictures(&scene, style) {
                let Some(image) = painted.get(placed.picture) else {
                    continue;
                };
                for ((x, y), pixel) in image.pixels_at(placed.at) {
                    let (x, y) = (x.div_euclid(PAIR), y.div_euclid(PAIR));
                    // The lower corner of the floor, and the two edges that go up from it.
                    let corner = (outline.width - outline.depth) * TILE_WIDTH / 2;
                    let lowest = (outline.width + outline.depth - 1) * TILE_HEIGHT / 2;
                    let edge = lowest - (x - corner).abs() / 2 + FOUNDATION_HEIGHT;
                    assert!(
                        pixel[3] == 0 || y <= edge + 1,
                        "{style:?}: {:?} at {x}, {y}",
                        placed.picture
                    );
                }
            }
        }
    }
}

/// Also while a room is built: an empty tile would show the street through the building.
#[test]
fn the_floor_has_no_holes() {
    for style in OfficeStyle::ALL {
        let mut painted = Painted::new(style);
        let scenes = scenes_of_a_new_room();
        let some = scenes.iter().step_by(7).chain(&scenes[1..4]);
        let of_teams = teams().map(|facts| scene(&facts, NOON));
        for scene in some.chain(&of_teams) {
            let floors: Vec<_> = office_pictures(scene, style)
                .into_iter()
                .filter(|placed| matches!(placed.picture, Picture::Floor { .. }))
                .collect();
            for tile in tiles_of(scene.built) {
                let (x, y) = place_on_the_screen(tile.into());
                // The middle of the tile and close to its corners.
                for (dx, dy) in [(0, 0), (0, -7), (0, 6), (-14, 0), (13, 0), (-7, 3), (6, -4)] {
                    let at = (x + dx, y + dy);
                    let is_there = floors.iter().any(|one| painted.is_covered_by(one, at));
                    assert!(is_there, "{style:?}: a hole at {tile:?}, {dx}, {dy}");
                }
            }
        }
    }
}

/// Where somebody stands, sits or walks: the corridor, the rooms up to their doors and the hall. Nobody goes to the
/// last tiles before the wall of the next room, where its computer is.
fn places_of_people(scene: &Scene) -> Vec<Tile> {
    let has_furniture = |tile: Tile| {
        scene.objects.iter().any(|object| {
            !object.kind.is_on_a_wall() && object.kind.tiles_from(object.tile).contains(tile)
        })
    };
    let is_beside_a_computer = |tile: Tile| {
        let next = Tile {
            x: tile.x + 1,
            y: tile.y,
        };
        scene.objects.iter().any(|object| {
            matches!(object.kind, ObjectKind::Computer(_))
                && object.kind.tiles_from(object.tile).contains(next)
        })
    };
    scene
        .corridor
        .into_iter()
        .chain(scene.stations.iter().map(|station| station.area))
        .flat_map(tiles_of)
        .filter(|tile| !has_furniture(*tile) && !is_beside_a_computer(*tile))
        .collect()
}

/// The user looks for who is there, so furniture may cover the legs, and of the head only a sixth: a leaf beside the
/// hair.
fn assert_the_head_is_seen(painted: &mut Painted, scene: &Scene, who: &Character) {
    const HEIGHT_OF_A_HEAD: i32 = 20;
    let style = painted.style;
    let pictures = office_pictures(scene, style);
    // At a table there is a second part of the body, after it.
    let is_the_body = |placed: &PlacedPicture| {
        matches!(
            placed.picture,
            Picture::Person { role, part, .. }
                if role == who.role && part != PartOfThePerson::BelowTheSeat
        )
    };
    let index = pictures
        .iter()
        .rposition(is_the_body)
        .expect("the body is in the list");
    let (x, y) = pictures[index].at;
    let top = y - height_of_head(who.pose);
    let head: Vec<_> = (top..top + HEIGHT_OF_A_HEAD)
        .flat_map(|y| (x - 8..x + 8).map(move |x| (x, y)))
        .filter(|at| painted.is_covered_by(&pictures[index], *at))
        .collect();
    let near: Vec<_> = pictures[index + 1..]
        .iter()
        .filter(|placed| (placed.at.0 - x).abs() < 160 && (placed.at.1 - y).abs() < 160)
        .filter(|placed| !matches!(placed.picture, Picture::Balloon(_)))
        .collect();
    let covers: Vec<_> = head
        .iter()
        .filter_map(|at| {
            let cover = near
                .iter()
                .find(|placed| painted.is_covered_by(placed, *at))?;
            Some(cover.picture)
        })
        .collect();
    assert!(
        covers.len() * 6 <= head.len(),
        "{style:?}: {} of {} pixels of {who:?} are behind {:?}",
        covers.len(),
        head.len(),
        covers.first()
    );
}

#[test]
fn no_furniture_hides_the_head_of_somebody() {
    for style in OfficeStyle::ALL {
        let mut painted = Painted::new(style);
        for facts in teams() {
            let mut scene = scene(&facts, NOON);
            let mut who = scene.characters[0];
            who.pose = Pose::Standing;
            who.facing = Direction::SouthEast;
            who.balloon = None;
            for tile in places_of_people(&scene) {
                who.at = tile.into();
                scene.characters = vec![who];
                assert_the_head_is_seen(&mut painted, &scene, &who);
            }
        }
    }
}

/// Everybody who has a break in some hours of a long run.
#[test]
fn who_has_a_break_is_seen_at_every_place_for_it() {
    let mut facts = team(5, 5);
    facts.orchestrator = Situation::Finished;
    facts.implementers = vec![Situation::Finished; 5];
    facts.reviewers = vec![Situation::Finished; 5];
    let mut life = OfficeLife::default();
    let start = Instant::now();
    let mut places = std::collections::HashSet::new();
    let mut painted = OfficeStyle::ALL.map(Painted::new);
    for step in 0..3_000 {
        let moment = Moment {
            now: start + Duration::from_secs(step * 7),
            time_of_day: NOON,
            is_minimized: false,
            is_stopped_for_now: false,
        };
        let scene = life.update(facts.clone(), &moment);
        for who in &scene.characters {
            let is_on_a_break = !who.pose.is_walking() && scene.common_area.contains(who.at.tile());
            if is_on_a_break && places.insert((who.at.tile(), who.pose, who.facing)) {
                for painted in &mut painted {
                    assert_the_head_is_seen(painted, &scene, who);
                }
            }
        }
    }
    assert!(places.len() > 25, "{}", places.len());
}

/// Somebody on every seat of the common area that has a table before it, from both sides of the table. The legs of who
/// has the back to the screen are the closest thing to it, and still they are below the wood.
#[test]
fn a_table_is_over_the_legs_of_everybody_who_sits_at_it() {
    for style in OfficeStyle::ALL {
        let mut painted = Painted::new(style);
        let mut scene = scene(&team(3, 3), NOON);
        let who = scene.characters[0];
        let at_a_table: Vec<(Character, Object)> = scene
            .objects
            .iter()
            .filter_map(|chair| {
                let ObjectKind::MeetingChair { facing, .. } = chair.kind else {
                    return None;
                };
                let ahead = chair.tile.next_to(facing);
                let is_the_table = |object: &&Object| {
                    let is_a_table = matches!(
                        object.kind,
                        ObjectKind::MeetingTable | ObjectKind::RoundTable
                    );
                    is_a_table && object.kind.tiles_from(object.tile).contains(ahead)
                };
                let table = scene.objects.iter().find(is_the_table)?;
                let who = Character {
                    at: chair.tile.into(),
                    facing,
                    pose: Pose::Sitting,
                    balloon: None,
                    ..who
                };
                Some((who, *table))
            })
            .collect();
        let from_behind =
            |who: &Character| matches!(who.facing, Direction::NorthWest | Direction::NorthEast);
        assert!(at_a_table.iter().any(|(who, _)| from_behind(who)));
        for (who, table) in at_a_table {
            scene.characters = vec![who];
            let pictures = office_pictures(&scene, style);
            let the_table = position(&pictures, |placed| {
                object_of(placed.picture) == Some(table.kind) && is_at(table.tile)(placed)
            });
            let legs = pictures.iter().rposition(|placed| match placed.picture {
                Picture::Person { part, .. } => {
                    matches!(part, PartOfThePerson::BelowTheSeat | PartOfThePerson::Body)
                }
                _ => false,
            });
            assert!(legs.unwrap() < the_table, "{style:?} {who:?}: legs over it");
            assert_the_head_is_seen(&mut painted, &scene, &who);
            if !from_behind(&who) {
                continue;
            }
            // And what comes back over it has no trousers and no shoes.
            let over = pictures
                .iter()
                .position(|placed| {
                    matches!(
                        placed.picture,
                        Picture::Person {
                            part: PartOfThePerson::OverATable,
                            ..
                        }
                    )
                })
                .expect("the body is over the table");
            assert!(over > the_table);
            let (x, y) = pictures[over].at;
            let below_the_hands =
                (y - 6..y + 12).flat_map(|y| (x - 30..x + 30).map(move |x| (x, y)));
            for at in below_the_hands {
                assert!(
                    !painted.is_covered_by(&pictures[over], at),
                    "{style:?} {at:?}"
                );
            }
        }
    }
}

/// What the top of a table is made of, for its legs to be told from it.
fn top_of(table: ObjectKind, style: OfficeStyle) -> Material {
    match (table, style) {
        (ObjectKind::RoundTable, OfficeStyle::Startup) => Material::Chalk,
        (ObjectKind::RoundTable, OfficeStyle::Corporate) => Material::Fog,
        (ObjectKind::RoundTable, OfficeStyle::GamerStudio) => Material::Pearl,
        (_, OfficeStyle::Startup) => Material::Birch,
        (_, OfficeStyle::Corporate) => Material::Espresso,
        (_, OfficeStyle::GamerStudio) => Material::Foam,
    }
}

/// The lowest place of the top in each column, with the line around it, in pixels of the art.
fn end_of_the_top(kind: ObjectKind, style: OfficeStyle, at: (i32, i32)) -> HashMap<i32, i32> {
    if kind == ObjectKind::ExecutiveDesk {
        // Its front has the same gold, so this is the line that its two edges make: 16 and 44 pixels from the middle, the
        // thickness of the top below its 28, and the line.
        let (x, y) = (at.0 * PAIR, at.1 * PAIR);
        let edge = |across: i32| (30 - across).min(across + 87).div_euclid(2) - 24;
        return (-60..30)
            .map(|across| (x + across, y + edge(across) + 1))
            .collect();
    }
    let wood = top_of(kind, style);
    let table = Picture::Thing(Thing::Object { kind, look: 0 });
    let table = table.paint(style).unwrap();
    let of_the_wood = [wood.light(), wood.base(), wood.shade(), wood.deep()].map(Ink::rgba);
    let mut ends = HashMap::new();
    for ((x, y), color) in table.pixels_at(at) {
        if of_the_wood.contains(&color) {
            let end = ends.entry(x).or_insert(y);
            *end = y.max(*end);
        }
    }
    // The line around it, and below the round one its edge, which is of another material.
    let below = if kind == ObjectKind::RoundTable { 3 } else { 1 };
    for end in ends.values_mut() {
        *end += below;
    }
    ends
}

/// Who could sit with a table before them and the back to the screen, with the chair and the table.
fn seats_before_a_table(scene: &Scene) -> Vec<(Character, ObjectKind, Object)> {
    let seat = |chair: &Object| {
        let ObjectKind::MeetingChair {
            facing: facing @ (Direction::NorthWest | Direction::NorthEast),
            ..
        } = chair.kind
        else {
            return None;
        };
        let ahead = chair.tile.next_to(facing);
        let table = scene.objects.iter().find(|object| {
            let is_a_table = matches!(
                object.kind,
                ObjectKind::MeetingTable | ObjectKind::RoundTable | ObjectKind::ExecutiveDesk
            );
            is_a_table && object.kind.tiles_from(object.tile).contains(ahead)
        })?;
        let who = Character {
            at: chair.tile.into(),
            facing,
            pose: Pose::Sitting,
            balloon: None,
            ..scene.characters[0]
        };
        Some((who, chair.kind, *table))
    };
    scene.objects.iter().filter_map(seat).collect()
}

/// The legs of a table are farther than the thighs and the chair of who sits before it, and its top is closer than the
/// knees. At every seat with a table before it, in every style, with looks by chance.
#[test]
fn no_leg_of_a_table_is_over_who_sits_before_it() {
    let mut tables = HashSet::new();
    for style in OfficeStyle::ALL {
        let mut scene = scene(&team(3, 3), NOON);
        for (who, chair, table) in seats_before_a_table(&scene) {
            tables.insert(table.kind);
            scene.characters = vec![who];
            let pictures = office_pictures(&scene, style);
            for seed in 0..6 {
                let mut looks = TeamLooks::default();
                looks.choose(who.role, PersonLook::by_chance(who.role, seed));
                let case = format!("{style:?} {:?} {:?} {seed}", table.kind, who.at);
                assert_the_legs_are_behind(&pictures, (style, &looks), (who, chair, table), &case);
            }
        }
    }
    assert_eq!(tables.len(), 3, "{tables:?}");
}

fn assert_the_legs_are_behind(
    pictures: &[PlacedPicture],
    (style, looks): (OfficeStyle, &TeamLooks),
    (who, chair, table): (Character, ObjectKind, Object),
    case: &str,
) {
    let solid = |picture: Picture, at: (i32, i32)| -> HashSet<(i32, i32)> {
        let image = picture.paint_for(style, looks);
        let pixels = image.iter().flat_map(|image| image.pixels_at(at));
        let pixels = pixels.filter(|(_, color)| color[3] > 200);
        pixels.map(|(place, _)| place).collect()
    };
    let here = place_on_the_screen(who.at);
    let person = |part| Picture::Person {
        role: who.role,
        pose: who.pose,
        facing: who.facing,
        frame: who.frame,
        part,
    };
    let of_the_chair = |part| Picture::Chair { kind: chair, part };
    let both = |one: Picture, other: Picture| &solid(one, here) | &solid(other, here);
    let lap_and_seat = both(
        person(PartOfThePerson::Body),
        of_the_chair(PartOfTheChair::Below),
    );
    let over_the_top = both(
        person(PartOfThePerson::OverATable),
        of_the_chair(PartOfTheChair::Above),
    );
    let the_table = position(pictures, |placed| {
        object_of(placed.picture) == Some(table.kind) && is_at(table.tile)(placed)
    });
    let after: HashSet<_> = pictures[the_table + 1..]
        .iter()
        .filter(|placed| {
            let is_of_who_sits = matches!(
                placed.picture,
                Picture::Chair { .. } | Picture::Person { .. }
            );
            is_of_who_sits && placed.at == here
        })
        .flat_map(|placed| solid(placed.picture, here))
        .collect();
    let place = pictures[the_table].at;
    let ends = end_of_the_top(table.kind, style, place);
    for spot in solid(pictures[the_table].picture, place) {
        let end = |x: i32| ends.get(&x).copied().unwrap_or(i32::MIN);
        let is_beside_the_top = [-PAIR, PAIR]
            .iter()
            .any(|beside| spot.1 <= end(spot.0 + beside));
        if spot.1 <= end(spot.0) {
            let is_right = !after.contains(&spot) || over_the_top.contains(&spot);
            assert!(is_right, "{case}: over the top at {spot:?}");
        } else if !is_beside_the_top {
            let is_right = after.contains(&spot) || !lap_and_seat.contains(&spot);
            assert!(is_right, "{case}: a leg at {spot:?}");
        }
    }
}

/// Between two rows of chairs the feet need the tile before them.
#[test]
fn nobody_puts_the_feet_through_another_chair() {
    let scene = scene(&team(7, 7), NOON);
    let is_a_seat = |tile: Tile| {
        scene
            .objects
            .iter()
            .any(|object| is_a_chair(object.kind) && object.tile == tile)
    };
    for chair in &scene.objects {
        if let ObjectKind::MeetingChair { facing, .. } = chair.kind {
            assert!(!is_a_seat(chair.tile.next_to(facing)), "{chair:?}");
        }
    }
}

/// The low desk before the orchestrator may cover only what is below the hips.
#[test]
fn the_desk_for_visitors_leaves_the_orchestrator_in_sight() {
    for style in OfficeStyle::ALL {
        let mut painted = Painted::new(style);
        for situation in [
            Situation::Working,
            Situation::Reading,
            Situation::Finished,
            Situation::Failed,
            Situation::Stopped,
            Situation::OutOfUsage,
        ] {
            let mut facts = team(1, 1);
            facts.orchestrator = situation;
            let pictures = office_pictures(&scene(&facts, NOON), style);
            let body = position(&pictures, |placed| {
                matches!(
                    placed.picture,
                    Picture::Person {
                        role: Role::Orchestrator,
                        part: PartOfThePerson::Body,
                        ..
                    }
                )
            });
            let after: Vec<_> = pictures[body + 1..]
                .iter()
                .filter(|placed| {
                    !matches!(placed.picture, Picture::Chair { .. } | Picture::Balloon(_))
                })
                .collect();
            let (x, y) = pictures[body].at;
            for at in (y - 50..y - 12).flat_map(|y| (x - 24..x + 24).map(move |x| (x, y))) {
                if painted.is_covered_by(&pictures[body], at) {
                    let cover = after.iter().find(|one| painted.is_covered_by(one, at));
                    assert!(cover.is_none(), "{style:?} {situation:?} {at:?}: {cover:?}");
                }
            }
        }
    }
}

/// The same image for each one of them, so that a large office does not need more memory than a small one.
#[test]
fn a_larger_office_repeats_its_images() {
    let kinds = |implementers, reviewers| {
        let pictures = pictures(&team(implementers, reviewers), NOON);
        let floors = pictures.iter().map(|placed| placed.picture);
        let floors = floors.filter(|picture| {
            matches!(
                picture,
                Picture::Floor { .. }
                    | Picture::Foundation { .. }
                    | Picture::Carpet { .. }
                    | Picture::Shadow { .. }
            )
        });
        let floors: Vec<Picture> = floors.collect();
        let different: HashSet<Picture> = floors.iter().copied().collect();
        (floors.len(), different.len())
    };
    let (large, images) = kinds(12, 12);
    let (larger, images_of_larger) = kinds(24, 24);
    assert!(larger > large + 100);
    // A few parts end at another tile.
    assert!(
        images_of_larger <= images + 12,
        "{images} and {images_of_larger}"
    );
}

#[test]
fn every_picture_of_every_state_is_in_every_style() {
    use Situation::{
        Failed, Finished, NeedsYou, OutOfUsage, OutOfWeeklyUsage, Reading, Stopped, Waiting,
        Working,
    };
    let mut facts = team(5, 4);
    facts.orchestrator = Reading;
    facts.implementers = vec![Working, NeedsYou, Failed, Stopped, Finished];
    facts.reviewers = vec![OutOfUsage, OutOfWeeklyUsage, Waiting, Finished];
    facts.is_running = false;
    facts.outcome = Some(OutcomeKind::Approved);
    for style in OfficeStyle::ALL {
        let mut painted = Painted::new(style);
        for time in [NOON, NIGHT] {
            for placed in office_pictures(&scene(&facts, time), style) {
                let may_be_empty = match placed.picture {
                    // Most things give no light, and not every style has every carpet. Nothing of a chair is there
                    // from that side, or nobody has the legs there, or the table covers all of it.
                    Picture::LightOf(_)
                    | Picture::Carpet { .. }
                    | Picture::Chair {
                        part: PartOfTheChair::Above | PartOfTheChair::BelowBefore(_),
                        ..
                    }
                    | Picture::Person {
                        part:
                            PartOfThePerson::BelowTheSeat
                            | PartOfThePerson::BelowTheSeatBefore(_)
                            | PartOfThePerson::BodyBefore(_),
                        ..
                    } => true,
                    Picture::Thing(Thing::Object {
                        kind: ObjectKind::Lamp { .. },
                        ..
                    }) => style == OfficeStyle::GamerStudio,
                    _ => false,
                };
                // A tube of light has nothing else.
                let is_seen = match placed.picture {
                    Picture::Thing(thing) => {
                        painted.get(placed.picture).is_some()
                            || painted.get(Picture::LightOf(thing)).is_some()
                    }
                    picture => painted.get(picture).is_some(),
                };
                assert!(may_be_empty || is_seen, "{style:?}: {placed:?}");
            }
        }
    }
}

#[test]
fn the_drawing_is_made_again_only_when_something_of_it_changes() {
    let mut drawing = OfficeDrawing::default();
    let mut facts = team(2, 2);
    let first = scene(&facts, NOON);
    drawing.follow(&first, STYLE, SeenPart::EVERYTHING);
    let place_of = |drawing: &OfficeDrawing| drawing.pictures.as_ptr();
    let before = place_of(&drawing);
    // The sun moved a little.
    let later = scene(&facts, time(12, 20, 0, 0));
    assert_ne!(later.sky, first.sky);
    assert_eq!(
        drawing.follow(&later, STYLE, SeenPart::EVERYTHING),
        office_pictures(&later, STYLE)
    );
    assert_eq!(place_of(&drawing), before, "it was made again for nothing");

    for style in OfficeStyle::ALL {
        assert_eq!(
            drawing.follow(&later, style, SeenPart::EVERYTHING),
            office_pictures(&later, style)
        );
    }
    facts.implementers[0] = Situation::Working;
    for hour in [NOON, time(18, 0, 0, 0), NIGHT] {
        let scene = scene(&facts, hour);
        assert_eq!(
            drawing.follow(&scene, STYLE, SeenPart::EVERYTHING),
            office_pictures(&scene, STYLE)
        );
    }
}

#[test]
fn the_sky_fills_its_space_without_stretching_anything() {
    for (hour, light) in [(NOON, Picture::Sun), (NIGHT, Picture::Moon)] {
        for (width, height) in [(1, 1), (512, 250), (1921, 1080)] {
            let pictures = sky_pictures(&Sky::at(hour), (width, height));
            let is_there = |picture| pictures.iter().any(|placed| placed.picture == picture);
            assert!(is_there(light));
            let row = |is_it: fn(Picture) -> bool| {
                let mut end = 0;
                for placed in pictures.iter().filter(|placed| is_it(placed.picture)) {
                    let image = placed.picture.paint(STYLE).unwrap();
                    assert_eq!(placed.at.0 - image.anchor.0, end, "a hole or an overlap");
                    end += image.width.cast_signed();
                }
                assert!(end >= width.cast_signed());
            };
            row(|picture| matches!(picture, Picture::Sky { .. }));
            row(|picture| matches!(picture, Picture::Skyline(_)));
            // The sun and the moon go behind the city.
            let light = position(&pictures, |placed| placed.picture == light);
            let city = position(&pictures, |placed| {
                matches!(placed.picture, Picture::Skyline(_))
            });
            assert!(light < city);
        }
    }
}

#[test]
fn there_are_stars_only_at_night() {
    let stars = |hour| {
        sky_pictures(&Sky::at(hour), (400, 300))
            .iter()
            .filter(|placed| placed.picture == Picture::Stars)
            .count()
    };
    assert_eq!(stars(NOON), 0);
    // Three to the side and two below each other cover it.
    assert_eq!(stars(NIGHT), 6);
}

/// Where the picture is, in pairs, with what the screen shows of it.
fn frame_of(painted: &mut Painted, placed: &PlacedPicture) -> Option<SeenPart> {
    let image = painted.get(placed.picture)?;
    let (left, top) = image.corner_at(placed.at);
    let (width, height) = image.size();
    let end = |start: i32, length: u32| (start + length.cast_signed() + 1).div_euclid(PAIR);
    Some(SeenPart {
        left: left.div_euclid(PAIR),
        top: top.div_euclid(PAIR),
        right: end(left, width),
        bottom: end(top, height),
    })
}

/// A part of a large office has the same pictures as there would be with the whole one, in the same order.
#[test]
fn only_what_nobody_sees_is_left_out() {
    for style in OfficeStyle::ALL {
        let mut painted = Painted::new(style);
        for (facts, time) in [(team(10, 10), NIGHT), (team(2, 9), NOON)] {
            let mut facts = facts;
            facts.implementers.fill(Situation::Working);
            facts.reviewers[1] = Situation::NeedsYou;
            let scene = scene(&facts, time);
            let whole = office_pictures(&scene, style);
            for corner in [(-500, 100), (-160, -100), (200, 60), (0, 400), (700, 300)] {
                let part = SeenPart {
                    left: corner.0,
                    top: corner.1,
                    right: corner.0 + 320,
                    bottom: corner.1 + 200,
                };
                let mut seen_in = |pictures: Vec<PlacedPicture>| -> Vec<PlacedPicture> {
                    pictures
                        .into_iter()
                        .filter(|placed| {
                            frame_of(&mut painted, placed).is_some_and(|frame| {
                                frame.left < part.right
                                    && frame.right > part.left
                                    && frame.top < part.bottom
                                    && frame.bottom > part.top
                            })
                        })
                        .collect()
                };
                let expected = seen_in(whole.clone());
                let listed = pictures_in(part, &scene, style);
                assert!(listed.len() < whole.len());
                assert_eq!(seen_in(listed), expected, "{style:?} {corner:?}");
            }
        }
    }
}

/// With a hundred people the window has the work of what is on the screen, not of the whole office.
#[test]
fn a_very_large_team_costs_what_is_seen() {
    let part = SeenPart {
        left: -256,
        top: -80,
        right: 256,
        bottom: 240,
    };
    let count =
        |team_size| pictures_in(part, &scene(&team(team_size, team_size), NOON), STYLE).len();
    let (large, very_large) = (count(10), count(50));
    assert!(very_large < large * 5 / 4, "{very_large} and {large}");
}

/// The list is made again when the user scrolls to another part, and not at each pixel.
#[test]
fn a_little_scroll_keeps_the_list() {
    let part = |x: i32| {
        let seen = SeenPart {
            left: x,
            top: 0,
            right: x + 400,
            bottom: 300,
        };
        seen.in_steps_of(STEP_OF_THE_LIST)
    };
    assert_eq!(part(10), part(30));
    assert_ne!(part(10), part(110));
    let SeenPart { left, right, .. } = part(-10);
    assert!(left <= -10 && right >= 390);
}
