use std::collections::HashSet;

use botbullpen::orchestration::Role;
use jiff::civil::{Time, time};

use super::*;
use crate::office_life::{
    Balloon, Direction, ObjectKind, Pose, RoomKind, Screen, Sky, SkyPhase, SkyPoint, Tile,
};

const ROOMS: [RoomKind; 6] = [
    RoomKind::Orchestrator,
    RoomKind::Implementer(1),
    RoomKind::Implementer(2),
    RoomKind::Implementer(3),
    RoomKind::Implementer(4),
    RoomKind::Review,
];
const ALL_DIRECTIONS: [Direction; 4] = [
    Direction::NorthEast,
    Direction::SouthEast,
    Direction::SouthWest,
    Direction::NorthWest,
];

/// One orchestrator, and that many of the others.
fn team(implementers: usize, reviewers: usize) -> Vec<Role> {
    std::iter::once(Role::Orchestrator)
        .chain((1..=implementers).map(Role::Implementer))
        .chain((1..=reviewers).map(Role::Reviewer))
        .collect()
}

fn every_object() -> Vec<ObjectKind> {
    let mut objects = vec![
        ObjectKind::Desk,
        ObjectKind::Lamp { is_on: false },
        ObjectKind::Lamp { is_on: true },
        ObjectKind::Plant,
        ObjectKind::Bookshelf,
        ObjectKind::Board,
        ObjectKind::CoffeeMachine,
    ];
    objects.extend(ALL_DIRECTIONS.map(|facing| ObjectKind::Chair { facing }));
    let lines = (0..Screen::LINES_FRAMES).map(|frame| Screen::Lines { frame });
    let smoke = (0..Screen::SMOKE_FRAMES).map(|frame| Screen::Smoking { frame });
    objects.extend(
        [Screen::Off, Screen::On]
            .into_iter()
            .chain(lines)
            .chain(smoke)
            .map(ObjectKind::Computer),
    );
    objects
}

fn colors_at(hour: Time) -> SkyColors {
    SkyColors::of(&Sky::at(hour))
}

fn pixels(image: &PixelImage) -> impl Iterator<Item = [u8; 4]> {
    image.rgba.as_chunks().0.iter().copied()
}

fn is_seen(pixel: [u8; 4]) -> bool {
    pixel[3] > 0
}

fn count_of_seen(image: &PixelImage) -> usize {
    pixels(image).filter(|pixel| is_seen(*pixel)).count()
}

/// Something is drawn, and the canvas was large enough for all of it.
fn assert_is_whole(image: &PixelImage, name: &str) {
    assert_eq!(
        image.rgba.len(),
        (image.width * image.height * 4) as usize,
        "{name}: the bytes and the size do not agree"
    );
    assert!(count_of_seen(image) > 20, "{name}: nothing is seen");
    let width = image.width as usize;
    let last_row = image.height as usize - 1;
    for (index, pixel) in pixels(image).enumerate() {
        let (column, row) = (index % width, index / width);
        let is_border = column == 0 || column == width - 1 || row == 0 || row == last_row;
        assert!(
            !(is_border && is_seen(pixel)),
            "{name}: cut at {column}, {row}"
        );
    }
}

fn different_pixels(one: &PixelImage, other: &PixelImage) -> usize {
    pixels(one)
        .zip(pixels(other))
        .filter(|(one, other)| one != other)
        .count()
}

/// In a debug build this also checks the width of every grid and the ink of every letter: see `Canvas::grid`.
#[test]
fn every_pose_of_everybody_has_a_whole_image_of_the_same_size() {
    for role in team(7, 7) {
        for pose in Pose::ALL {
            for facing in pose.directions() {
                for frame in 0..pose.frames() {
                    let name = format!("{role:?} {pose:?} {facing:?} {frame}");
                    let image = person(role, pose, *facing, frame);
                    assert_is_whole(&image, &name);
                    assert_eq!(
                        (image.width, image.height, image.anchor),
                        (48, 64, (24, 53)),
                        "{name}"
                    );
                }
            }
        }
    }
}

#[test]
fn each_pose_moves_from_one_frame_to_the_next() {
    for pose in Pose::ALL {
        for facing in pose.directions() {
            let image = |frame| person(Role::Implementer(1), pose, *facing, frame);
            for frame in 0..pose.frames() {
                let next = (frame + 1) % pose.frames();
                assert!(
                    different_pixels(&image(frame), &image(next)) > 0,
                    "{pose:?} {facing:?} {frame}"
                );
            }
        }
    }
}

/// It is what the user looks at most, so it must be seen at the smallest size.
#[test]
fn who_types_moves_the_hands_enough_to_be_seen() {
    for role in team(5, 4) {
        let image = |frame| person(role, Pose::Typing, Direction::NorthWest, frame);
        assert!(different_pixels(&image(0), &image(1)) >= 40, "{role:?}");
    }
}

#[test]
fn nobody_of_a_large_team_looks_like_somebody_else() {
    let team = team(7, 7);
    for (pose, facing) in [
        (Pose::Standing, Direction::SouthEast),
        (Pose::Typing, Direction::NorthWest),
    ] {
        for (index, one) in team.iter().enumerate() {
            for other in &team[index + 1..] {
                let difference = different_pixels(
                    &person(*one, pose, facing, 0),
                    &person(*other, pose, facing, 0),
                );
                assert!(difference > 100, "{one:?} and {other:?}, {pose:?}");
            }
        }
    }
}

#[test]
fn a_role_with_a_very_high_number_still_has_a_look() {
    for role in [Role::Implementer(usize::MAX), Role::Reviewer(usize::MAX)] {
        let image = person(role, Pose::Standing, Direction::SouthEast, 0);
        assert_is_whole(&image, "the last one");
    }
}

#[test]
fn a_balloon_is_always_over_the_head() {
    for role in team(7, 7) {
        for pose in Pose::ALL {
            let image = person(role, pose, pose.directions()[0], 0);
            let width = image.width as usize;
            let is_part_of_the_head = |index: usize| {
                let x = i32::try_from(index % width).unwrap() - image.anchor.0;
                (-3..3).contains(&x)
            };
            let top = pixels(&image)
                .enumerate()
                .find(|(index, pixel)| pixel[3] == u8::MAX && is_part_of_the_head(*index))
                .map(|(index, _)| image.anchor.1 - i32::try_from(index / width).unwrap())
                .unwrap();
            // Hair may touch the point of it, but not the sign inside.
            assert!(top - height_of_head(pose) <= 6, "{role:?} {pose:?}: {top}");
        }
    }
}

#[test]
fn every_object_has_a_whole_image_and_its_light_fits_over_it() {
    for kind in every_object() {
        let picture = object(kind);
        assert_is_whole(&picture.image, &format!("{kind:?}"));
        if let Some(glow) = picture.glow {
            assert!(count_of_seen(&glow) > 0, "{kind:?}");
            assert_eq!(
                (glow.width, glow.height, glow.anchor),
                (
                    picture.image.width,
                    picture.image.height,
                    picture.image.anchor
                ),
                "{kind:?}"
            );
        }
    }
}

#[test]
fn only_what_gives_light_has_a_light() {
    let has_light = |kind| object(kind).glow.is_some();
    assert!(has_light(ObjectKind::Lamp { is_on: true }));
    assert!(has_light(ObjectKind::Computer(Screen::On)));
    assert!(!has_light(ObjectKind::Lamp { is_on: false }));
    assert!(!has_light(ObjectKind::Computer(Screen::Off)));
    assert!(!has_light(ObjectKind::Desk));
}

#[test]
fn the_rooms_doors_and_signs_are_whole() {
    for side in [Direction::SouthWest, Direction::SouthEast] {
        for is_locked in [false, true] {
            let picture = door(side, is_locked);
            assert_is_whole(&picture.front, "door");
            assert_eq!(picture.behind.is_some(), !is_locked);
            if let Some(leaf) = picture.behind {
                assert_is_whole(&leaf, "leaf");
            }
        }
    }
    for room in ROOMS {
        assert_is_whole(&rug(room), &format!("rug of {room:?}"));
    }
    for kind in [Balloon::Exclamation, Balloon::Cross, Balloon::Sleep] {
        assert_is_whole(&balloon(kind), &format!("{kind:?}"));
    }
    assert_is_whole(&padlock_of_the_desk(), "padlock");
    assert_is_whole(&building_site(), "building site");
}

/// From the center of the tile to the highest pixel.
fn height_of(image: &PixelImage) -> i32 {
    let first = pixels(image).position(is_seen).unwrap();
    image.anchor.1 - i32::try_from(first / image.width as usize).unwrap()
}

/// Higher ones would hide the desks behind them.
#[test]
fn the_walls_in_front_are_low() {
    for room in ROOMS {
        for side in [Direction::SouthWest, Direction::SouthEast] {
            assert!(height_of(&low_wall(room, side)) <= 24, "{room:?}");
        }
        assert!(height_of(&low_wall_corner(room)) <= 24, "{room:?}");
    }
}

#[test]
fn each_kind_of_room_is_known_by_its_wall_and_its_rug() {
    let walls: HashSet<_> = ROOMS
        .into_iter()
        .map(|room| back_wall(room, Direction::NorthEast, BackWallPart::Plain).rgba)
        .collect();
    let rugs: HashSet<_> = ROOMS.into_iter().map(|room| rug(room).rgba).collect();
    assert_eq!(walls.len(), ROOMS.len());
    assert_eq!(rugs.len(), ROOMS.len());
}

#[test]
fn a_window_lets_the_city_be_seen() {
    let window = BackWallPart::Window {
        is_first: true,
        is_last: true,
    };
    for side in [Direction::NorthWest, Direction::NorthEast] {
        let count_of_solid = |part| {
            pixels(&back_wall(RoomKind::Review, side, part))
                .filter(|pixel| pixel[3] == u8::MAX)
                .count()
        };
        assert!(count_of_solid(window) + 100 < count_of_solid(BackWallPart::Plain));
    }
}

#[test]
fn the_floor_needs_only_a_few_images() {
    let (along_x, along_y) = TILES_OF_THE_BOARDS;
    for x in 0..along_x {
        for y in 0..along_y {
            let tile = floor_tile(Ground::Room, Tile { x, y });
            let far = Tile {
                x: x + along_x * 3,
                y: y + along_y,
            };
            assert_eq!(tile, floor_tile(Ground::Room, far), "{x}, {y}");
        }
    }
    for x in 0..4 {
        let slab = |x| floor_tile(Ground::Corridor, Tile { x, y: 3 });
        assert_eq!(slab(x), slab(x + 2));
    }
}

#[test]
fn the_floor_has_no_holes_between_two_tiles() {
    let tile = |x, y| floor_tile(Ground::Room, Tile { x, y });
    let is_floor = |image: &PixelImage, (x, y): (i32, i32)| {
        let (column, row) = (x + image.anchor.0, y + image.anchor.1);
        let is_inside = (0..image.width.cast_signed()).contains(&column)
            && (0..image.height.cast_signed()).contains(&row);
        let index = row * image.width.cast_signed() + column;
        is_inside
            && pixels(image)
                .nth(usize::try_from(index).unwrap())
                .is_some_and(is_seen)
    };
    // Around the corner that four tiles share, at the lower end of the first one.
    let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| (tile(x, y), (x, y)));
    for down in 2..14 {
        for across in -6..6 {
            let is_covered = corners.iter().any(|(image, (x, y))| {
                let (left, top) = ((x - y) * TILE_WIDTH / 2, (x + y) * TILE_HEIGHT / 2);
                is_floor(image, (across - left, down - top))
            });
            assert!(is_covered, "{across}, {down}");
        }
    }
}

/// The program makes the layers of the sky again only when its colors change.
#[test]
fn the_colors_of_the_sky_change_little_by_little_and_only_at_twilight() {
    let mut colors: Vec<SkyColors> = Vec::new();
    for minute in 0..24 * 60 {
        let hour = time(
            i8::try_from(minute / 60).unwrap(),
            i8::try_from(minute % 60).unwrap(),
            0,
            0,
        );
        let now = colors_at(hour);
        if colors.last() != Some(&now) {
            assert!(
                colors.is_empty() || Sky::at(hour).phase != SkyPhase::Night || colors.len() > 20,
                "changed at night: {hour}"
            );
            colors.push(now);
        }
    }
    assert!(colors.len() <= 128, "{} changes in a day", colors.len());
    // Somebody who looks at the sky must not see it jump.
    for pair in colors.windows(2) {
        let [before, after] = [pair[0], pair[1]].map(|colors| sky_gradient(120, colors));
        let jump = before.rgba.iter().zip(&after.rgba);
        let jump = jump.map(|(one, other)| one.abs_diff(*other)).max().unwrap();
        assert!(jump <= 18, "{pair:?}: {jump}");
    }
    assert_ne!(colors_at(time(12, 0, 0, 0)), colors_at(time(0, 0, 0, 0)));
}

/// The blue of the day and the orange of the sunset are opposites, and halfway from one to the other there is grey.
#[test]
fn the_upper_sky_is_never_grey_while_the_sun_is_seen() {
    // From the sunrise to the sunset.
    for minute in 6 * 60..=18 * 60 {
        let hour = time(
            i8::try_from(minute / 60).unwrap(),
            i8::try_from(minute % 60).unwrap(),
            0,
            0,
        );
        let sky = sky_gradient(120, colors_at(hour));
        let upper_half = &sky.rgba[..sky.rgba.len() / 2];
        for pixel in upper_half.as_chunks::<4>().0 {
            let (least, most) = (pixel[..3].iter().min(), pixel[..3].iter().max());
            let color = most.unwrap() - least.unwrap();
            assert!(color >= 50, "{hour}: {pixel:?}");
        }
    }
}

#[test]
fn the_night_is_warm_inside_and_has_stars_outside() {
    let night = colors_at(time(1, 0, 0, 0));
    let [red, green, blue] = night.light_in_the_office();
    assert!(red > green && red > blue);
    assert!(night.opacity_of_stars() > 0.9);
    let day = colors_at(time(12, 0, 0, 0));
    assert!(day.light_in_the_office().iter().all(|part| *part > 0.99));
    assert!(day.opacity_of_stars() < 0.01);
}

#[test]
fn the_sky_covers_everything_and_its_layers_repeat() {
    let colors = colors_at(time(17, 50, 0, 0));
    let gradient = sky_gradient(400, colors);
    assert_eq!(gradient.height, 400);
    assert_eq!(count_of_seen(&gradient), gradient.width as usize * 400);
    for side in [Direction::NorthWest, Direction::NorthEast] {
        for number in 0..TILES_OF_THE_CITY {
            let city = |number| city_behind_window(side, number, colors);
            assert_eq!(city(number), city(number + TILES_OF_THE_CITY));
        }
    }
    assert!(count_of_seen(&skyline(colors)) > 0);
    for number in 0..3 {
        assert!(count_of_seen(&cloud(number, colors)) > 0);
    }
}

#[test]
fn no_size_of_window_breaks_the_sky() {
    let sky = Sky::at(time(9, 0, 0, 0));
    assert_eq!(count_of_seen(&sky_gradient(0, SkyColors::of(&sky))), 0);
    assert_eq!(place_of_light(sky.light_at, 0, 0).0, 0);
    for (width, height) in [(1, 1), (320, 200), (3840, 2160)] {
        let (x, y) = place_of_light(sky.light_at, width, height);
        assert!((0..=width.cast_signed()).contains(&x));
        // It may be a little below the lower edge.
        assert!((0..height.cast_signed() + 20).contains(&y));
    }
}

#[test]
fn the_lights_of_the_night_are_seen_only_near_the_lamp() {
    assert!(count_of_seen(&lamp_light_on_floor()) > 0);
    assert!(count_of_seen(&screen_light_on_desk()) > 0);
    for from_lamp in -2..=1 {
        let light = lamp_light_on_wall(BackWallPart::Plain, from_lamp);
        assert!(count_of_seen(&light) > 0, "{from_lamp}");
    }
    assert_eq!(
        count_of_seen(&lamp_light_on_wall(BackWallPart::Plain, 6)),
        0
    );
}

#[test]
fn the_light_of_the_screen_stays_on_who_types() {
    for frame in 0..Pose::Typing.frames() {
        let role = Role::Reviewer(1);
        let person = person(role, Pose::Typing, Direction::NorthWest, frame);
        let light = screen_light_on_person(role, frame);
        assert_eq!(light.anchor, person.anchor);
        assert!(count_of_seen(&light) > 0);
        let pixels = pixels(&light).zip(pixels(&person));
        for (light, person) in pixels {
            assert!(!is_seen(light) || is_seen(person));
        }
    }
}

/// How far down each column goes without a hole, counted from the lower edge.
fn lowest_top_of_the_city() -> i32 {
    let city = skyline(colors_at(time(18, 0, 0, 0)));
    let width = city.width as usize;
    let rows: Vec<Vec<bool>> = pixels(&city)
        .map(is_seen)
        .collect::<Vec<_>>()
        .chunks(width)
        .map(<[bool]>::to_vec)
        .collect();
    let top_of = |column: usize| rows.iter().rev().take_while(|row| row[column]).count();
    i32::try_from((0..width).map(top_of).min().unwrap()).unwrap()
}

#[test]
fn the_sun_and_the_moon_set_behind_the_city() {
    let top_of_the_city = lowest_top_of_the_city();
    for height in [200, 300, 540, 720, 1080, 2160] {
        for across in [0.0, 1.0] {
            let at = SkyPoint {
                across,
                height: 0.0,
            };
            let (_, y) = place_of_light(at, 960, height);
            for light in [sun(), moon()] {
                let top_of_the_light = y - light.anchor.1;
                assert!(
                    top_of_the_light >= height.cast_signed() - top_of_the_city,
                    "a sky of {height}: the light starts at {top_of_the_light}"
                );
            }
        }
    }
}

#[test]
fn the_sun_is_seen_over_the_city_until_the_dusk_starts() {
    let city = skyline(colors_at(time(17, 30, 0, 0)));
    for height in [300, 540, 1080] {
        let (_, y) = place_of_light(Sky::at(time(17, 0, 0, 0)).light_at, 960, height);
        assert!(y < height.cast_signed() - city.height.cast_signed());
    }
}

#[test]
fn the_stars_come_and_go_little_by_little() {
    let opacity_at = |minute: i32| {
        let hour = i8::try_from(minute / 60).unwrap();
        let minute = i8::try_from(minute % 60).unwrap();
        colors_at(time(hour, minute, 0, 0)).opacity_of_stars()
    };
    for minute in 1..24 * 60 {
        let jump = (opacity_at(minute) - opacity_at(minute - 1)).abs();
        assert!(jump < 0.1, "{jump} at the minute {minute}");
    }
}

#[test]
fn the_lower_side_of_a_cloud_is_flat() {
    for number in 0..3 {
        let cloud = cloud(number, colors_at(time(12, 0, 0, 0)));
        let width = cloud.width as usize;
        let mut lowest = vec![None; width];
        for (index, _) in pixels(&cloud)
            .enumerate()
            .filter(|(_, pixel)| is_seen(*pixel))
        {
            lowest[index % width] = Some(index / width);
        }
        let ends: HashSet<_> = lowest.into_iter().flatten().collect();
        assert_eq!(ends.len(), 1, "cloud {number}: {ends:?}");
    }
}
