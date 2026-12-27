//! Every picture of the living office, drawn in the code: the people, the furniture, the rooms, the street and the sky.
//!
//! The art is original. It is written as small grids of letters and isometric shapes, all with the colors of one
//! [`palette`], and becomes images in memory. There is no file, no Bevy and no clock here: who draws asks for the
//! picture of something that `office_life` wants to show, and puts its anchor on the tile.
//!
//! The light always comes from the upper left. That is why shadows are never written in the grids: they are found
//! after a picture is mirrored, in [`canvas`].

mod balloons;
mod canvas;
mod composition;
mod computer;
mod furniture;
mod isometric;
mod night_light;
mod palette;
mod people;
mod rooms;
mod sky_view;
mod street;
#[cfg(test)]
mod tests;

pub use balloons::balloon;
pub use canvas::PixelImage;
pub use composition::{Picture, PlacedPicture, office_pictures, place_on_the_screen, sky_pictures};
pub use furniture::{ObjectPicture, object};
pub use night_light::{lamp_light_on_floor, lamp_light_on_wall, screen_light_on_desk};
pub use people::{height_of_head, person, screen_light_on_person};
pub use rooms::{
    BackWallPart, DoorPicture, Ground, TILES_OF_THE_BOARDS, back_wall, building_site, door,
    floor_edge, floor_tile, highlighted_floor, low_wall, low_wall_corner, padlock_of_the_desk, rug,
    rug_tile, wall_corner,
};
pub use sky_view::{
    SkyColors, cloud, moon, opacity_of_light, place_of_cloud, place_of_light, sky_gradient,
    skyline, stars, sun,
};
pub use street::{FOUNDATION_HEIGHT, StreetComposer, StreetPicture, StreetPictures};

/// How wide a tile of the floor is on the screen. It is twice as wide as high.
pub const TILE_WIDTH: i32 = 32;
pub const TILE_HEIGHT: i32 = 16;
