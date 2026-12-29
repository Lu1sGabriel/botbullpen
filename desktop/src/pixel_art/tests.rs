use std::collections::HashSet;

use botbullpen::orchestration::Role;
use jiff::civil::{Time, time};

use super::sky_view::HIGHEST_OF_THE_STREET;
use super::*;
use crate::office_life::{
    Balloon, Direction, ObjectKind, Pose, RoomKind, Screen, Sky, SkyPhase, SkyPoint,
};
use crate::office_style::OfficeStyle;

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

fn looks_of_the_rooms() -> impl Iterator<Item = RoomLook> {
    ROOMS.into_iter().map(RoomLook::from)
}

/// One orchestrator, and that many of the others.
fn team(implementers: usize, reviewers: usize) -> Vec<Role> {
    std::iter::once(Role::Orchestrator)
        .chain((1..=implementers).map(Role::Implementer))
        .chain((1..=reviewers).map(Role::Reviewer))
        .collect()
}

/// A new one has to be here too, and in every style.
fn every_object() -> Vec<ObjectKind> {
    let on_the_back_walls = [Direction::NorthWest, Direction::NorthEast];
    let to_the_front = [Direction::SouthEast, Direction::SouthWest];
    let mut objects = vec![
        ObjectKind::Desk,
        ObjectKind::TaskBoard,
        ObjectKind::Plant,
        ObjectKind::StandingLight { is_on: false },
        ObjectKind::StandingLight { is_on: true },
        ObjectKind::WaterCooler,
        ObjectKind::Kitchenette,
        ObjectKind::MeetingTable,
        ObjectKind::StandingBoard,
        ObjectKind::LowTable,
        ObjectKind::Planter,
        ObjectKind::GameTable,
        ObjectKind::RoundTable,
        ObjectKind::Tree,
        ObjectKind::ExecutiveDesk,
        ObjectKind::PieceOfHonour,
        ObjectKind::Keepsake,
        ObjectKind::Credenza,
    ];
    for wall in on_the_back_walls {
        objects.extend([false, true].map(|is_on| ObjectKind::Lamp { is_on, wall }));
    }
    objects.extend((0..4).map(ObjectKind::WallPiece));
    objects.extend((0..2).map(ObjectKind::SoftSeat));
    for facing in ALL_DIRECTIONS {
        objects.push(ObjectKind::Chair {
            facing,
            role: Role::Implementer(1),
        });
        objects.push(ObjectKind::Armchair { facing });
        objects.extend((0..4).map(|number| ObjectKind::MeetingChair { facing, number }));
    }
    for facing in to_the_front {
        objects.extend([
            ObjectKind::Storage { facing },
            ObjectKind::Sofa { facing },
            ObjectKind::PhoneBooth { facing },
            ObjectKind::Curio { facing },
        ]);
    }
    let lines = (0..Screen::LINES_FRAMES).map(|frame| Screen::Lines { frame });
    let smoke = (0..Screen::SMOKE_FRAMES).map(|frame| Screen::Smoking { frame });
    objects.extend(
        [Screen::Off, Screen::On]
            .into_iter()
            .chain(lines)
            .chain(smoke)
            .flat_map(|screen| [ObjectKind::Computer(screen), ObjectKind::Laptop(screen)]),
    );
    objects
}

/// The color of the chair, on a desk with nobody and with who chose it. The one of the others does not change.
#[test]
fn somebody_who_chose_a_look_is_drawn_with_it_and_with_the_own_chair() {
    let facing = Direction::SouthEast;
    for style in OfficeStyle::ALL {
        for role in [Role::Orchestrator, Role::Implementer(1), Role::Reviewer(2)] {
            let chair = match role {
                Role::Orchestrator => ObjectKind::Armchair { facing },
                _ => ObjectKind::Chair { facing, role },
            };
            let of_somebody_else = ObjectKind::Chair {
                facing,
                role: Role::Implementer(9),
            };
            let person = |part| Picture::Person {
                role,
                pose: Pose::Sitting,
                facing,
                frame: 0,
                part,
            };
            let look = PersonLook {
                chair: Some(Material::Mint),
                hair_style: HairStyle::Bald,
                ..PersonLook::of(role)
            };
            let mut looks = TeamLooks::default();
            looks.choose(role, look);
            let has_changed = |picture: Picture| {
                let rgba = |image: Option<PixelImage>| image.map(|image| image.rgba);
                rgba(picture.paint(style)) != rgba(picture.paint_for(style, &looks))
            };
            assert!(
                has_changed(Picture::Thing(thing(chair))),
                "{style:?} {role:?}"
            );
            let part = PartOfTheChair::Below;
            assert!(has_changed(Picture::Chair { kind: chair, part }));
            assert!(has_changed(person(PartOfThePerson::Body)));
            assert!(has_changed(person(PartOfThePerson::OverATable)));
            assert!(!has_changed(Picture::Thing(thing(of_somebody_else))));
        }
    }
}

fn thing(kind: ObjectKind) -> Thing {
    Thing::Object { kind, look: 0 }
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

fn body(role: Role, pose: Pose, facing: Direction, frame: u8) -> PixelImage {
    person(PersonLook::of(role), pose, facing, frame).body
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
                    let PersonPicture {
                        below_the_seat,
                        body,
                    } = person(PersonLook::of(role), pose, *facing, frame);
                    assert_is_whole(&body, &name);
                    for image in [&body, &below_the_seat] {
                        assert_eq!(
                            (image.width, image.height, image.anchor),
                            (128, 136, (64, 110)),
                            "{name}"
                        );
                    }
                    let has_the_back_to_the_screen = pose.is_seated()
                        && matches!(facing, Direction::NorthWest | Direction::NorthEast);
                    let is_seat_over_the_legs = count_of_seen(&below_the_seat) > 0;
                    assert_eq!(is_seat_over_the_legs, has_the_back_to_the_screen, "{name}");
                }
            }
        }
    }
}

#[test]
fn each_pose_moves_from_one_frame_to_the_next() {
    for pose in Pose::ALL {
        for facing in pose.directions() {
            let image = |frame| body(Role::Implementer(1), pose, *facing, frame);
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
        let image = |frame| body(role, Pose::Typing, Direction::NorthWest, frame);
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
                let difference =
                    different_pixels(&body(*one, pose, facing, 0), &body(*other, pose, facing, 0));
                assert!(difference > 100, "{one:?} and {other:?}, {pose:?}");
            }
        }
    }
}

#[test]
fn a_role_with_a_very_high_number_still_has_a_look() {
    for role in [Role::Implementer(usize::MAX), Role::Reviewer(usize::MAX)] {
        let image = body(role, Pose::Standing, Direction::SouthEast, 0);
        assert_is_whole(&image, "the last one");
    }
}

#[test]
fn a_balloon_is_always_over_the_head() {
    for role in team(7, 7) {
        for pose in Pose::ALL {
            let image = body(role, pose, pose.directions()[0], 0);
            let width = image.width as usize;
            let is_part_of_the_head = |index: usize| {
                let x = i32::try_from(index % width).unwrap() - image.anchor.0;
                (-6..6).contains(&x)
            };
            let top = pixels(&image)
                .enumerate()
                .find(|(index, pixel)| pixel[3] == u8::MAX && is_part_of_the_head(*index))
                .map(|(index, _)| image.anchor.1 - i32::try_from(index / width).unwrap())
                .unwrap();
            // Hair may touch the point of it, but not the sign inside.
            assert!(
                top - PAIR * height_of_head(pose) <= 12,
                "{role:?} {pose:?}: {top}"
            );
        }
    }
}

/// The canvas is far larger than any of them, so an image that touches its border was cut.
#[test]
fn every_object_is_in_every_style_and_is_whole() {
    for style in OfficeStyle::ALL {
        for kind in every_object() {
            let is_games = style == OfficeStyle::GamerStudio;
            let image = Picture::Thing(thing(kind)).paint(style);
            // A figure of light is nothing else.
            let image = match kind {
                ObjectKind::WallPiece(_) if is_games => Picture::LightOf(thing(kind)).paint(style),
                _ => image,
            };
            let is_missing = is_games && matches!(kind, ObjectKind::Lamp { .. });
            assert_eq!(image.is_none(), is_missing, "{style:?} {kind:?}");
            if let Some(image) = image {
                assert!(count_of_seen(&image) > 20, "{style:?} {kind:?}");
                let (width, height) = image.size();
                assert!(width < 280 && height < 180, "{style:?} {kind:?}");
            }
        }
    }
}

#[test]
fn two_styles_never_have_the_same_furniture() {
    for kind in every_object() {
        let images: Vec<_> = OfficeStyle::ALL
            .into_iter()
            .filter_map(|style| Picture::Thing(thing(kind)).paint(style))
            .map(|image| (image.width, image.rgba))
            .collect();
        let different: HashSet<_> = images.iter().collect();
        assert_eq!(different.len(), images.len(), "{kind:?}");
    }
}

/// The light goes over the thing: a part of it anywhere else would be in the air.
#[test]
fn the_light_of_an_object_is_over_it() {
    for style in OfficeStyle::ALL {
        for kind in every_object() {
            let Some(light) = Picture::LightOf(thing(kind)).paint(style) else {
                continue;
            };
            let Some(image) = Picture::Thing(thing(kind)).paint(style) else {
                continue;
            };
            let edges = |image: &PixelImage| {
                let (left, top) = (-image.anchor.0, -image.anchor.1);
                let (width, height) = (image.width.cast_signed(), image.height.cast_signed());
                [left, top, -(left + width), -(top + height)]
            };
            for (light, image) in edges(&light).into_iter().zip(edges(&image)) {
                assert!(light >= image - 2, "{style:?} {kind:?}");
            }
        }
    }
}

#[test]
fn only_what_gives_light_has_a_light() {
    for style in OfficeStyle::ALL {
        let has_light = |kind| Picture::LightOf(thing(kind)).paint(style).is_some();
        assert!(has_light(ObjectKind::Computer(Screen::On)), "{style:?}");
        assert!(has_light(ObjectKind::StandingLight { is_on: true }));
        assert!(!has_light(ObjectKind::Computer(Screen::Off)), "{style:?}");
        assert!(!has_light(ObjectKind::Chair {
            facing: Direction::SouthEast,
            role: Role::Implementer(1),
        }));
    }
}

#[test]
fn the_doors_carpets_and_signs_are_seen_in_every_style() {
    let seen = |picture: Picture, style| {
        let image = picture.paint(style);
        assert!(
            image.is_some_and(|image| count_of_seen(&image) >= 10),
            "{style:?} {picture:?}"
        );
    };
    for style in OfficeStyle::ALL {
        for side in [Direction::SouthWest, Direction::SouthEast] {
            for is_fine in [false, true] {
                seen(Picture::DoorLeaf { side, is_fine }, style);
            }
            for room in looks_of_the_rooms() {
                for is_locked in [false, true] {
                    let door = Thing::DoorFront {
                        room,
                        side,
                        is_locked,
                    };
                    seen(Picture::Thing(door), style);
                }
            }
        }
        for picture in [
            Picture::Thing(Thing::Entrance),
            Picture::Doormat,
            Picture::WallCorner,
            Picture::PadlockOfTheDesk,
            Picture::BuildingSite,
            Picture::ScreenLightOnDesk,
        ] {
            seen(picture, style);
        }
        for kind in Balloon::ALL {
            seen(Picture::Balloon(kind), style);
        }
    }
}

/// From the center of the tile to the highest pixel.
fn height_of(image: &PixelImage) -> i32 {
    let first = pixels(image).position(is_seen).unwrap();
    image.anchor.1 - i32::try_from(first / image.width as usize).unwrap()
}

/// Higher ones would hide the desks behind them.
#[test]
fn the_walls_in_front_are_low() {
    for style in OfficeStyle::ALL {
        for room in looks_of_the_rooms() {
            for side in [Direction::SouthWest, Direction::SouthEast] {
                let wall = Thing::Partition {
                    room,
                    side,
                    tiles: 1,
                    end: EndOfALowWall::Post,
                };
                let image = Picture::Thing(wall).paint(style).unwrap();
                assert!(height_of(&image) <= 24 * PAIR, "{style:?} {room:?}");
            }
        }
    }
}

fn back_wall(room: RoomLook, side: Direction, has_window: bool) -> Picture {
    Picture::Thing(Thing::BackWall {
        room,
        side,
        tiles: 4,
        has_window,
    })
}

#[test]
fn each_kind_of_room_is_known_by_its_wall() {
    for style in OfficeStyle::ALL {
        let looks: HashSet<_> = looks_of_the_rooms()
            .map(|room| {
                let wall = back_wall(room, Direction::NorthEast, true);
                let Picture::Thing(thing) = wall else {
                    unreachable!("a wall is a thing");
                };
                let light = Picture::LightOf(thing).paint(style);
                (
                    wall.paint(style).unwrap().rgba,
                    light.map(|light| light.rgba),
                )
            })
            .collect();
        // The tubes have only two colors.
        let least = if style == OfficeStyle::GamerStudio {
            2
        } else {
            5
        };
        assert!(looks.len() >= least, "{style:?}: {}", looks.len());
    }
}

/// What is outside is drawn behind the building, so the glass has to be really empty.
#[test]
fn a_window_lets_the_street_be_seen() {
    for style in OfficeStyle::ALL {
        for side in [Direction::NorthWest, Direction::NorthEast] {
            let count_of_solid = |has_window| {
                let wall = back_wall(RoomLook::Review, side, has_window).paint(style);
                let wall = wall.unwrap();
                pixels(&wall).filter(|pixel| pixel[3] > 128).count()
            };
            assert!(
                count_of_solid(true) + 250 < count_of_solid(false),
                "{style:?} {side:?}"
            );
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
        assert!((0..height.cast_signed().max(1)).contains(&y));
    }
}

#[test]
fn the_light_of_the_screen_stays_on_who_types() {
    for frame in 0..Pose::Typing.frames() {
        let role = Role::Reviewer(1);
        let person = body(role, Pose::Typing, Direction::NorthWest, frame);
        let light = screen_light_on_person(PersonLook::of(role), Direction::NorthWest, frame);
        assert_eq!(light.anchor, person.anchor);
        assert!(count_of_seen(&light) > 0);
        let pixels = pixels(&light).zip(pixels(&person));
        for (light, person) in pixels {
            assert!(!is_seen(light) || is_seen(person));
        }
    }
}

/// Nothing of the street goes higher than this over the line where the ground starts.
#[test]
fn the_sun_and_the_moon_never_touch_the_street() {
    for height in [150, 200, 300, 540, 720, 1080, 2160] {
        for at_height in 0..=100 {
            let at = SkyPoint {
                across: 0.5,
                height: f64::from(at_height) / 100.0,
            };
            let (_, y) = place_of_light(at, 960, height);
            for light in [sun(), moon()] {
                assert!(y >= light.anchor.1, "a sky of {height}: it is cut at {y}");
                let lowest = y - light.anchor.1 + light.height.cast_signed();
                assert!(
                    lowest < height.cast_signed() - HIGHEST_OF_THE_STREET,
                    "a sky of {height}: the light ends at {lowest}"
                );
            }
        }
    }
}

/// It does not come out of the ground anymore, so without this it would appear, and the other one with it.
#[test]
fn the_sun_and_the_moon_come_and_go_little_by_little() {
    let opacity_at = |minute: i32| {
        let hour = i8::try_from(minute / 60).unwrap();
        let sky = Sky::at(time(hour, i8::try_from(minute % 60).unwrap(), 0, 0));
        (sky.light, opacity_of_light(sky.light_at))
    };
    for minute in 1..24 * 60 {
        let (before, now) = (opacity_at(minute - 1), opacity_at(minute));
        let jump = if before.0 == now.0 {
            (before.1 - now.1).abs()
        } else {
            before.1 + now.1
        };
        assert!(jump < 0.15, "{jump} at the minute {minute}");
    }
    assert!((opacity_at(12 * 60).1 - 1.0).abs() < 0.01);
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
