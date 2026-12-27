//! Draws a whole [`Scene`] with the same list of pictures that the window follows.

use botbullpen_desktop::office_life::{GridRect, Scene};
use botbullpen_desktop::office_style::OfficeStyle;
use botbullpen_desktop::pixel_art::{PlacedPicture, TILE_WIDTH, office_pictures, sky_pictures};

use crate::stage::Stage;

/// How much sky is over the walls.
const ROOM_OVER_THE_WALLS: i32 = 40;
const HEIGHT_OF_THE_WALLS: i32 = 68;

pub fn paint(scene: &Scene, style: OfficeStyle, (width, height): (i32, i32)) -> Stage {
    let mut stage = Stage::new(width, height);
    let size = (width.unsigned_abs(), height.unsigned_abs());
    draw(&mut stage, style, sky_pictures(&scene.sky, size), (0, 0));
    let office = office_pictures(scene, style);
    draw(&mut stage, style, office, origin_of(scene, width));
    stage
}

fn draw(stage: &mut Stage, style: OfficeStyle, pictures: Vec<PlacedPicture>, origin: (i32, i32)) {
    for placed in pictures {
        let at = (origin.0 + placed.at.0, origin.1 + placed.at.1);
        if let Some(image) = placed.picture.paint(style) {
            stage.draw(&image, at, placed.light, placed.opacity);
        }
    }
}

/// Where the center of the tile (0, 0) is, for the office to be in the middle of the picture.
pub fn origin_of(scene: &Scene, width: i32) -> (i32, i32) {
    let GridRect {
        width: tiles_along_x,
        depth: tiles_along_y,
        ..
    } = scene.bounds;
    let x = (width - (tiles_along_x - tiles_along_y) * TILE_WIDTH / 2) / 2;
    (x, ROOM_OVER_THE_WALLS + HEIGHT_OF_THE_WALLS)
}
