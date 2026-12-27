//! Draws a whole [`Scene`] in its street, with the same list of pictures that the window follows.

use botbullpen_desktop::office_life::{
    GridRect, HORIZON, Passer, Scene, Street, StreetScene, ViewOfTheStreet, building_outline,
};
use botbullpen_desktop::pixel_art::{
    PlacedPicture, StreetComposer, TILE_WIDTH, office_pictures, sky_pictures,
};

use crate::stage::Stage;

/// How much sky is over the walls.
const ROOM_OVER_THE_WALLS: i32 = 40;
const HEIGHT_OF_THE_WALLS: i32 = 60;

pub fn paint(scene: &Scene, size: (i32, i32)) -> Stage {
    let origin = (
        middle_of_the_office(scene, size.0),
        ROOM_OVER_THE_WALLS + HEIGHT_OF_THE_WALLS,
    );
    paint_with(scene, size, origin, Vec::new())
}

/// `origin` is where the center of the tile (0, 0) is.
pub fn paint_with(
    scene: &Scene,
    (width, height): (i32, i32),
    origin: (i32, i32),
    passers: Vec<Passer>,
) -> Stage {
    let mut stage = Stage::new(width, height);
    let horizon = (origin.1 + HORIZON).max(0);
    let sky = (width.unsigned_abs(), horizon.unsigned_abs());
    draw(&mut stage, sky_pictures(&scene.sky, sky), (0, 0));
    let street = StreetScene {
        before: None,
        now: Street {
            building: building_outline(scene),
            passers,
            presence: 1.0,
        },
        slow_frame: 0,
        next_frame: None,
    };
    let view = ViewOfTheStreet {
        left: -origin.0,
        top: -origin.1,
        right: width - origin.0,
        bottom: height - origin.1,
    };
    let street = StreetComposer::default().pictures(&street, &scene.sky, view);
    draw(&mut stage, street.behind_the_office, origin);
    draw(&mut stage, office_pictures(scene), origin);
    draw(&mut stage, street.before_the_office, origin);
    stage
}

fn draw(stage: &mut Stage, pictures: Vec<PlacedPicture>, origin: (i32, i32)) {
    for placed in pictures {
        let at = (origin.0 + placed.at.0, origin.1 + placed.at.1);
        if let Some(image) = placed.picture.paint() {
            stage.draw(&image, at, placed.light, placed.opacity);
        }
    }
}

/// Where the center of the tile (0, 0) is across, for the office to be in the middle of the picture.
fn middle_of_the_office(scene: &Scene, width: i32) -> i32 {
    let GridRect {
        width: tiles_along_x,
        depth: tiles_along_y,
        ..
    } = scene.bounds;
    (width - (tiles_along_x - tiles_along_y) * TILE_WIDTH / 2) / 2
}
