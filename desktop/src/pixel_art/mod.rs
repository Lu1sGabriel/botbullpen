//! Every picture of the living office, drawn in the code: the people, the furniture, the rooms, the street and the sky.
//!
//! The art is original. It is written as small grids of letters and isometric shapes, all with the colors of one
//! [`palette`], and becomes images in memory. There is no file, no Bevy and no clock here: who draws asks for the
//! picture of something that `office_life` wants to show, and puts its anchor on the tile.
//!
//! The light always comes from the upper left. That is why shadows are never written in the grids: they are found
//! after a picture is mirrored, in [`canvas`].

mod back_walls;
mod balloons;
mod bicycle_and_printer;
mod brush;
#[cfg(test)]
mod building_tests;
mod canvas;
mod composition;
mod contents_of_the_screens;
mod desks;
mod drawing_order;
mod enlarged_pixels;
mod executive_furniture;
mod floor_lights;
mod floors;
mod furniture;
#[cfg(test)]
mod furniture_tests;
mod isometric;
mod kitchen;
mod leisure_furniture;
mod palette;
mod partitions_and_doors;
mod people;
mod picture;
mod plants;
mod portraits;
mod program_icon;
mod rugs;
mod seats;
mod shapes;
mod shell;
mod signs;
mod sky_view;
mod standing_board;
mod standing_lights;
mod storage_furniture;
mod street;
mod style_sample;
mod table_ahead;
mod tables;
#[cfg(test)]
mod tests;
mod wall_decorations;

pub use balloons::balloon;
pub use canvas::PixelImage;
pub use composition::{
    OfficeDrawing, PlacedPicture, office_pictures, place_on_the_screen, sky_pictures,
};
pub use enlarged_pixels::{below_a_pixel_of_the_monitor, blended, mixed_light};
pub use floor_lights::FloorLight;
pub use floors::{Carpet, Ground};
pub use palette::Material;
pub use partitions_and_doors::EndOfALowWall;
pub use people::{
    Accessory, Beard, BodyShape, Bottom, Glasses, HairStyle, LookClash, LookPart, PersonLook,
    PersonPicture, TeamLooks, Top, VARIED_PEOPLE, height_of_head, over_a_table, person,
    screen_light_on_person, varied_person,
};
pub use picture::{PartOfTheChair, PartOfThePerson, Picture, Thing};
pub use portraits::{
    HEIGHT_OF_A_PORTRAIT, Portrait, SIDE_OF_A_CLOSEUP, WIDTH_OF_A_PORTRAIT, closeup,
    color_of_the_chair, portrait, tones_of,
};
pub use program_icon::{PROGRAM_ICON_SIZES, program_icon};
pub use shell::{FOUNDATION_HEIGHT, RoomLook};
pub use sky_view::{
    SkyColors, cloud, moon, opacity_of_light, place_of_cloud, place_of_light, sky_gradient,
    skyline, stars, sun,
};
pub use street::{StreetComposer, StreetPicture, StreetPictures, place_of_somebody};
pub use style_sample::style_sample;
pub use table_ahead::TableAhead;

/// Every place is counted in pairs of pixels of the art, and never in single ones: who walks always moves by whole pairs.
/// Where a pixel of the art is not a whole number of pixels of the monitor, a step of one pixel would change which ones
/// are mixed, and the whole person would shimmer.
pub const PAIR: i32 = 2;

/// How wide a tile of the floor is on the screen, in pairs: 64 pixels of the art. It is twice as wide as high.
pub const TILE_WIDTH: i32 = 32;
pub const TILE_HEIGHT: i32 = 16;
