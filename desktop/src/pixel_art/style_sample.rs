//! A small picture of a style, for the user to choose one: the corner of an ordinary room, with somebody at work. The one of
//! the orchestrator is special in every style, and would say less about the rest of the office.

use botbullpen::orchestration::Role;
use jiff::civil::time;

use super::composition::place_on_the_screen;
use super::drawing_order::Standing;
use super::floors::{Carpet, Ground};
use super::picture::{Picture, Thing};
use super::shell::RoomLook;
use super::{PAIR, PixelImage, SkyColors, blended};
use crate::office_life::{Direction, ObjectKind, Pose, Screen, Sky, Tile};
use crate::office_style::OfficeStyle;

/// In pairs of pixels of the art, as every place.
const WIDTH: u32 = 108;
const HEIGHT: u32 = 92;
/// Where the farthest tile is in it.
const ORIGIN: (i32, i32) = (44, 58);
const ROOM: RoomLook = RoomLook::Implementer(0);

/// At noon, whatever the hour is: the colors of the day tell more of a style. The anchor is the upper left corner.
#[must_use]
pub fn style_sample(style: OfficeStyle) -> PixelImage {
    let (width, height) = (WIDTH * PAIR.unsigned_abs(), HEIGHT * PAIR.unsigned_abs());
    let mut sample = PixelImage {
        width,
        height,
        anchor: (0, 0),
        rgba: vec![0; (width * height * 4) as usize],
        enlarged: 1,
    };
    let sky = Picture::Sky {
        height: HEIGHT,
        colors: SkyColors::of(&Sky::at(time(12, 0, 0, 0))),
    };
    if let Some(sky) = sky.paint(style) {
        for x in [0, sky.size().0.cast_signed() / PAIR] {
            put(&mut sample, &sky, (x, 0));
        }
    }
    for (x, y, picture) in pictures() {
        if let Some(image) = picture.paint(style) {
            let (across, down) = place_on_the_screen(Tile { x, y }.into());
            put(&mut sample, &image, (ORIGIN.0 + across, ORIGIN.1 + down));
        }
    }
    sample
}

fn pictures() -> Vec<(i32, i32, Picture)> {
    let mut pictures = Vec::new();
    let mut thing = |x, y, thing| {
        pictures.push((x, y, Picture::Thing(thing)));
        pictures.push((x, y, Picture::LightOf(thing)));
    };
    for (side, tiles, has_window) in [
        (Direction::NorthEast, 5, true),
        (Direction::NorthWest, 4, false),
    ] {
        let wall = Thing::BackWall {
            room: ROOM,
            side,
            tiles,
            has_window,
        };
        thing(0, 0, wall);
    }
    let object = |kind| Thing::Object { kind, look: 1 };
    thing(0, 0, object(ObjectKind::WallPiece(0)));
    pictures.push((0, 0, Picture::WallCorner));
    let floor = Picture::Floor {
        ground: Ground::Room,
        size: (5, 4),
        phase: (0, 0),
    };
    pictures.push((0, 0, floor));
    let carpet = Picture::Carpet {
        carpet: Carpet::Room(ROOM),
        size: (3, 2),
    };
    pictures.push((0, 1, carpet));
    let sun = Picture::SunOnTheFloor {
        wall: Direction::NorthEast,
        tiles: 5,
    };
    pictures.push((0, 0, sun));
    let screen = Screen::Lines { frame: 0 };
    for (x, y, kind) in [
        (3, 0, ObjectKind::Plant),
        (0, 1, ObjectKind::Desk),
        (0, 1, ObjectKind::Computer(screen)),
    ] {
        pictures.push((x, y, Picture::Thing(object(kind))));
        pictures.push((x, y, Picture::LightOf(object(kind))));
    }
    let facing = Direction::NorthWest;
    let role = Role::Implementer(1);
    let person = |part| Picture::Person {
        role,
        pose: Pose::Typing,
        facing,
        frame: 0,
        part,
    };
    let at_work = Standing::chair_with(ObjectKind::Chair { facing, role }, person, None);
    pictures.extend(at_work.into_iter().map(|(picture, _)| (1, 1, picture)));
    pictures
}

/// Over what is already there, with its anchor at that place.
pub(super) fn put(sample: &mut PixelImage, image: &PixelImage, at: (i32, i32)) {
    let (width, height) = (sample.width, sample.height);
    let (pixels, _) = sample.rgba.as_chunks_mut::<4>();
    for ((x, y), above) in image.pixels_at(at) {
        let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
            continue;
        };
        if x < width && y < height {
            mix(&mut pixels[(y * width + x) as usize], above);
        }
    }
}

/// What is translucent is only over something solid, so the result is solid as soon as one of them is.
fn mix(below: &mut [u8; 4], above: [u8; 4]) {
    let ([red, green, blue, solid], [above @ .., opacity]) = (*below, above);
    let opacity_of_it = f32::from(opacity) / 255.0;
    let [red, green, blue] = blended([red, green, blue], above, [1.0; 3], opacity_of_it);
    *below = [red, green, blue, solid.max(opacity)];
}
