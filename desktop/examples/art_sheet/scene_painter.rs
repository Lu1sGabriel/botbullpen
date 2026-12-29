//! Draws a whole [`Scene`] in its street, with the same list of pictures that the window follows.

use botbullpen_desktop::office_life::{
    GridRect, HORIZON, Passer, Scene, SeenPart, Street, StreetScene, building_outline,
};
use botbullpen_desktop::office_style::OfficeStyle;
use botbullpen_desktop::pixel_art::{
    PlacedPicture, StreetComposer, TILE_WIDTH, office_pictures, sky_pictures,
};

use crate::stage::Stage;

/// How much sky is over the walls.
const ROOM_OVER_THE_WALLS: i32 = 40;
const HEIGHT_OF_THE_WALLS: i32 = 68;

pub fn paint(scene: &Scene, style: OfficeStyle, size: (i32, i32)) -> Stage {
    paint_with(scene, style, size, origin_of(scene, size.0), Vec::new())
}

/// `origin` is where the center of the tile (0, 0) is.
pub fn paint_with(
    scene: &Scene,
    style: OfficeStyle,
    (width, height): (i32, i32),
    origin: (i32, i32),
    passers: Vec<Passer>,
) -> Stage {
    let mut stage = Stage::of_the_art(width, height);
    let horizon = (origin.1 + HORIZON).max(0);
    let sky = (width.unsigned_abs(), horizon.unsigned_abs());
    draw(&mut stage, style, sky_pictures(&scene.sky, sky), (0, 0));
    let mut street = quiet_street_of(scene);
    street.now.passers = passers;
    let view = SeenPart {
        left: -origin.0,
        top: -origin.1,
        right: width - origin.0,
        bottom: height - origin.1,
    };
    let street = StreetComposer::default().pictures(&street, &scene.sky, &scene.characters, view);
    draw(&mut stage, style, street.behind_the_office, origin);
    draw(&mut stage, style, office_pictures(scene, style), origin);
    draw(&mut stage, style, street.before_the_office, origin);
    stage
}

/// The one around that office, where nobody passes.
pub fn quiet_street_of(scene: &Scene) -> StreetScene {
    StreetScene {
        before: None,
        now: Street {
            building: building_outline(scene),
            passers: Vec::new(),
            presence: 1.0,
        },
        slow_frame: 0,
        next_frame: None,
    }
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
