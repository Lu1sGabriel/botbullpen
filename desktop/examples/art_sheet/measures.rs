//! What all the art costs: how long it takes to make, and how much memory it holds. Only a release build tells it.

use std::hint::black_box;
use std::time::Instant;

use botbullpen::orchestration::Role;
use botbullpen_desktop::office_life::{
    Balloon, Direction, ObjectKind, Pose, RoomKind, Screen, Sky, Tile,
};
use botbullpen_desktop::pixel_art::{
    BackWallPart, Ground, PixelImage, SkyColors, TILES_OF_THE_BOARDS, TILES_OF_THE_CITY, back_wall,
    balloon, building_site, city_behind_window, cloud, door, floor_edge, floor_tile,
    lamp_light_on_floor, lamp_light_on_wall, low_wall, low_wall_corner, moon, object,
    padlock_of_the_desk, person, rug, screen_light_on_desk, screen_light_on_person, sky_gradient,
    skyline, stars, sun, wall_corner,
};
use jiff::civil::time;

const TIMES: u32 = 20;
/// Of a large screen at twice the size of the art.
const HEIGHT_OF_THE_SKY: u32 = 720;

pub fn print() {
    if cfg!(debug_assertions) {
        println!("this is not a release build, so the times mean nothing");
    }
    measure("people of a team of 1+1+1", || people(1, 1));
    measure("people of a team of 1+5+4", || people(5, 4));
    measure("furniture, balloons and doors", furniture);
    measure("walls, floors, rugs and lights", rooms);
    measure("sun, moon and stars", || vec![sun(), moon(), stars()]);
    measure("layers that change with the colors", || {
        layers_with_colors(&Sky::at(time(17, 50, 0, 0)))
    });
    measure("everything, for 1+5+4", || {
        let mut all = people(5, 4);
        all.extend(furniture());
        all.extend(rooms());
        all.extend([sun(), moon(), stars()]);
        all.extend(layers_with_colors(&Sky::at(time(17, 50, 0, 0))));
        all
    });
}

fn measure(name: &str, make: impl Fn() -> Vec<PixelImage>) {
    let images = make();
    let start = Instant::now();
    for _ in 0..TIMES {
        black_box(make());
    }
    let milliseconds = start.elapsed().as_secs_f64() * 1000.0 / f64::from(TIMES);
    let kibibytes = images.iter().map(|image| image.rgba.len()).sum::<usize>() / 1024;
    println!(
        "{name}: {} images, {milliseconds:.2} ms, {kibibytes} KiB",
        images.len()
    );
}

fn people(implementers: usize, reviewers: usize) -> Vec<PixelImage> {
    let team = std::iter::once(Role::Orchestrator)
        .chain((1..=implementers).map(Role::Implementer))
        .chain((1..=reviewers).map(Role::Reviewer));
    let mut images = Vec::new();
    for role in team {
        for pose in Pose::ALL {
            for facing in pose.directions() {
                images.extend((0..pose.frames()).map(|frame| person(role, pose, *facing, frame)));
            }
        }
        images.extend((0..Pose::Typing.frames()).map(|frame| screen_light_on_person(role, frame)));
    }
    images
}

fn furniture() -> Vec<PixelImage> {
    let screens = [Screen::Off, Screen::On]
        .into_iter()
        .chain((0..Screen::LINES_FRAMES).map(|frame| Screen::Lines { frame }))
        .chain((0..Screen::SMOKE_FRAMES).map(|frame| Screen::Smoking { frame }))
        .map(ObjectKind::Computer);
    let chairs =
        [Direction::NorthWest, Direction::SouthEast].map(|facing| ObjectKind::Chair { facing });
    let others = [
        ObjectKind::Desk,
        ObjectKind::Lamp { is_on: false },
        ObjectKind::Lamp { is_on: true },
        ObjectKind::Plant,
        ObjectKind::Bookshelf,
        ObjectKind::Board,
        ObjectKind::CoffeeMachine,
    ];
    let mut images = Vec::new();
    for kind in screens.chain(chairs).chain(others) {
        let picture = object(kind);
        images.push(picture.image);
        images.extend(picture.glow);
    }
    images.extend([Balloon::Exclamation, Balloon::Cross, Balloon::Sleep].map(balloon));
    for side in [Direction::SouthWest, Direction::SouthEast] {
        for is_locked in [false, true] {
            let picture = door(side, is_locked);
            images.push(picture.front);
            images.extend(picture.behind);
        }
    }
    images.extend([padlock_of_the_desk(), building_site()]);
    images
}

fn rooms() -> Vec<PixelImage> {
    let kinds = std::iter::once(RoomKind::Orchestrator)
        .chain((1..=4).map(RoomKind::Implementer))
        .chain([RoomKind::Review]);
    let window = |is_first, is_last| BackWallPart::Window { is_first, is_last };
    let parts = [
        BackWallPart::Plain,
        window(true, false),
        window(false, false),
        window(false, true),
    ];
    let mut images = vec![wall_corner(), lamp_light_on_floor(), screen_light_on_desk()];
    for kind in kinds {
        for part in parts {
            for side in [Direction::NorthWest, Direction::NorthEast] {
                images.push(back_wall(kind, side, part));
            }
        }
        for side in [Direction::SouthWest, Direction::SouthEast] {
            images.push(low_wall(kind, side));
        }
        images.extend([low_wall_corner(kind), rug(kind)]);
    }
    for part in parts {
        images.extend((-2..=1).map(|from_lamp| lamp_light_on_wall(part, from_lamp)));
    }
    for side in [Direction::SouthWest, Direction::SouthEast] {
        images.push(floor_edge(side));
    }
    let (along_x, along_y) = TILES_OF_THE_BOARDS;
    for x in 0..along_x {
        images.extend((0..along_y).map(|y| floor_tile(Ground::Room, Tile { x, y })));
    }
    images.extend([0, 1].map(|x| floor_tile(Ground::Corridor, Tile { x, y: 0 })));
    images
}

fn layers_with_colors(sky: &Sky) -> Vec<PixelImage> {
    let colors = SkyColors::of(sky);
    let mut images = vec![sky_gradient(HEIGHT_OF_THE_SKY, colors), skyline(colors)];
    images.extend((0..sky.clouds.len()).map(|number| cloud(number, colors)));
    for side in [Direction::NorthWest, Direction::NorthEast] {
        images
            .extend((0..TILES_OF_THE_CITY).map(|number| city_behind_window(side, number, colors)));
    }
    images
}
