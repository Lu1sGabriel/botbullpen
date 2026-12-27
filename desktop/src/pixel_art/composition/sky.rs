//! What is behind the office: the sky, its light, the clouds and the city.

use super::super::picture::Picture;
use super::super::sky_view::{
    SKY_WIDTH, SKYLINE_WIDTH, STARS_SIZE, SkyColors, place_of_cloud, place_of_light,
};
use super::{FULL_LIGHT, PlacedPicture};
use crate::office_life::{Sky, SkyLight};

/// Everything behind the office, for a sky of that size in pixels of the art. The positions are from its upper left
/// corner. It never moves with the office.
#[must_use]
pub fn sky_pictures(sky: &Sky, (width, height): (u32, u32)) -> Vec<PlacedPicture> {
    let colors = SkyColors::of(sky);
    let mut pictures = Vec::new();
    let mut place = |picture, at, opacity| {
        pictures.push(PlacedPicture {
            picture,
            at,
            light: FULL_LIGHT,
            opacity,
        });
    };
    for x in starts(width, SKY_WIDTH) {
        place(Picture::Sky { height, colors }, (x, 0), 1.0);
    }
    let opacity_of_stars = colors.opacity_of_stars();
    if opacity_of_stars > 0.0 {
        for y in starts(height, STARS_SIZE.1) {
            for x in starts(width, STARS_SIZE.0) {
                place(Picture::Stars, (x, y), opacity_of_stars);
            }
        }
    }
    let light = match sky.light {
        SkyLight::Sun => Picture::Sun,
        SkyLight::Moon => Picture::Moon,
    };
    place(light, place_of_light(sky.light_at, width, height), 1.0);
    for (number, at) in sky.clouds.into_iter().enumerate() {
        let picture = Picture::Cloud { number, colors };
        place(picture, place_of_cloud(at, width, height), 1.0);
    }
    for x in starts(width, SKYLINE_WIDTH) {
        place(Picture::Skyline(colors), (x, height.cast_signed()), 1.0);
    }
    pictures
}

/// Where each copy of an image starts, side by side, until they fill that length.
fn starts(length: u32, of_one: u32) -> impl Iterator<Item = i32> {
    (0..length).step_by(of_one as usize).map(u32::cast_signed)
}
