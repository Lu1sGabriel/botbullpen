//! The warm light of a room when it is dark outside. These images are only for then: they go over what is already
//! drawn, without the colors of the hour.

use super::canvas::{Canvas, PixelImage};
use super::furniture::DESK_HEIGHT;
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use super::rooms::{BackWallPart, left_wall, wall_canvas, wall_pixel};

/// The light of a lamp on the floor and on the rug of its room. It goes on the tile of the lamp, over the floor and
/// below the furniture.
#[must_use]
pub fn lamp_light_on_floor() -> PixelImage {
    let mut light = Canvas::new(120, 72, (40, 32));
    // Not over the walls of the room.
    let room = IsoBox {
        a: -8..62,
        b: -40..24,
        h: 0..0,
    };
    room.paint_top(&mut light, |a, b| ring(a - 8, b, 1));
    light.into_image()
}

/// The light of a lamp on the wall at the left of the office. It goes on the tile beside that wall.
///
/// `from_lamp` is the `y` of the tile without the one of the lamp. From -2 to 1 there is light.
#[must_use]
pub fn lamp_light_on_wall(part: BackWallPart, from_lamp: i32) -> PixelImage {
    let mut light = wall_canvas();
    left_wall().paint_right(&mut light, |b, h| {
        // Nothing on the open window.
        let wall = wall_pixel(Material::Blush, part, b + 8, h)?;
        wall.is_solid()
            .then(|| ring(b + 16 * from_lamp, h - DESK_HEIGHT - 9, 0))
            .flatten()
    });
    light.into_image()
}

/// The light of the screen on the desk before it. It goes on the tile of the desk, over the computer.
#[must_use]
pub fn screen_light_on_desk() -> PixelImage {
    let mut light = Canvas::new(48, 40, (30, 36));
    let desk = IsoBox {
        a: -2..7,
        b: -8..16,
        h: DESK_HEIGHT..DESK_HEIGHT,
    };
    desk.paint_top(&mut light, |a, b| {
        let distance = (a + 2) * (a + 2) * 3 + (b - 3) * (b - 3);
        Some(match distance {
            0..=70 => Material::ScreenLight.shade(),
            71..=170 => Material::ScreenLight.deep(),
            _ => return None,
        })
    });
    light.into_image()
}

/// Steps of light from the middle to the outside. Where two of them meet, the pixels alternate.
fn ring(across: i32, along: i32, weaker: usize) -> Option<Ink> {
    let halo = Material::Halo;
    let steps = [halo.base(), halo.shade(), halo.deep(), halo.line()];
    let distance = across * across + along * along;
    let limits = [170, 520, 1050, 1750];
    let is_even = (across + along).rem_euclid(2) == 0;
    let step = limits
        .into_iter()
        .position(|limit| distance < if is_even { limit } else { limit * 5 / 4 })?;
    steps.get(step + weaker).copied()
}
