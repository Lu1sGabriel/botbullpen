//! The light on the ground at night. It goes over the ground as it is, without the colors of the hour.

use super::voxels::{Face, front_and_right, voxels};
use crate::office_life::Direction;
use crate::office_style::OfficeStyle;
use crate::pixel_art::canvas::{Canvas, PixelImage};
use crate::pixel_art::palette::{Ink, Material};

/// How far the light of a street lamp goes on `a` and on `b`.
pub(super) const REACH_OF_A_POOL: i32 = 54;

/// It gets weaker in many small steps, so that no ring is seen on the road.
pub(super) fn pool_of_a_street_lamp() -> PixelImage {
    const STEPS: i32 = 9;
    let (width, height) = (4 * REACH_OF_A_POOL, 2 * REACH_OF_A_POOL);
    let [red, green, blue, _] = Material::Halo.light().rgba();
    let opacity_at = |x: i32, y: i32| {
        let far = (x * x + 4 * y * y).isqrt() * 100 / width.max(1) * 2;
        let left = (100 - far).max(0);
        // In hundredths of a step. The pixels of two steps that meet alternate.
        let steps = left * left / 100 * STEPS + if (x + y) % 2 == 0 { 50 } else { 0 };
        u8::try_from(steps / 100 * 13).unwrap_or(0)
    };
    let rgba = (-height / 2..height / 2)
        .flat_map(|y| (-width / 2..width / 2).map(move |x| (x, y)))
        .flat_map(|(x, y)| [red, green, blue, opacity_at(x, y)])
        .collect();
    PixelImage {
        width: width.unsigned_abs(),
        height: height.unsigned_abs(),
        anchor: (width / 2, height / 2),
        rgba,
        enlarged: 1,
    }
}

/// Two cones that become one. `nose` is how far from its middle the vehicle ends, and `apart` is how far from the middle
/// each of the two lamps is: a bicycle has only one.
pub(super) fn headlights(to: Direction, nose: i32, apart: i32) -> Canvas {
    const LONG: i32 = 58;
    let reach = nose + LONG;
    on_the_ground(-reach..reach, -reach..reach, |a, b| {
        let (front, right) = front_and_right(to, a, b);
        let out = front - nose + 2;
        let from_the_beam = (right.abs() - apart).abs();
        if !(0..=LONG).contains(&out) || from_the_beam > 3 + out / 4 {
            return None;
        }
        let level = (out + from_the_beam * 2 + dots(a, b) * 3) / 16;
        match level {
            0 => Some(Material::Halo.shade()),
            1 => Some(Material::Halo.deep()),
            2 | 3 => Some(Material::Halo.line()),
            _ => None,
        }
    })
}

/// How far the light of the office goes out of its open sides.
const REACH_OF_THE_OFFICE: i32 = 45;

/// A part of the light around the office. They fit together for a building of any size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum LightOfTheOffice {
    /// Before one tile of an open side.
    Side(Direction),
    /// After the end of that side.
    End(Direction),
    Corner,
}

impl LightOfTheOffice {
    /// The anchor is the first step of the part, beside the building.
    pub(super) fn paint(self, style: OfficeStyle) -> Canvas {
        let light_of_the_style = match style {
            OfficeStyle::Startup => Material::Halo,
            OfficeStyle::Corporate => Material::CoolLight,
            OfficeStyle::GamerStudio => Material::MagentaLight,
        };
        let (whole, tile) = (0..REACH_OF_THE_OFFICE, 0..16);
        let light = |far_a: i32, far_b: i32, a: i32, b: i32| {
            let out = far_a.max(far_b) + far_a.min(far_b) / 2 + dots(a, b) * 2;
            match out / 15 {
                0 => Some(light_of_the_style.shade()),
                1 => Some(light_of_the_style.deep()),
                2 => Some(light_of_the_style.line()),
                _ => None,
            }
        };
        let is_along_a = |side| side == Direction::SouthWest;
        match self {
            Self::Side(side) if is_along_a(side) => {
                on_the_ground(tile, whole, |a, b| light(0, b, a, b))
            }
            Self::Side(_) => on_the_ground(whole, tile, |a, b| light(a, 0, a, b)),
            Self::End(side) if is_along_a(side) => {
                on_the_ground(-REACH_OF_THE_OFFICE..0, whole, |a, b| light(-a, b, a, b))
            }
            Self::End(_) => {
                on_the_ground(whole, -REACH_OF_THE_OFFICE..0, |a, b| light(a, -b, a, b))
            }
            Self::Corner => on_the_ground(whole.clone(), whole, |a, b| light(a, b, a, b)),
        }
    }
}

/// From 0 to 3, and never the same for two neighbours: two levels of light that meet get dots between them. With whole rows
/// of the same number they would get lines.
fn dots(a: i32, b: i32) -> i32 {
    match (a.rem_euclid(2), b.rem_euclid(2)) {
        (0, 0) => 0,
        (1, 1) => 1,
        (0, _) => 2,
        _ => 3,
    }
}

fn on_the_ground(
    a: std::ops::Range<i32>,
    b: std::ops::Range<i32>,
    ink_of: impl Fn(i32, i32) -> Option<Ink>,
) -> Canvas {
    voxels(a, b, -1..0, |a, b, _, face| {
        (face == Face::Top).then(|| ink_of(a, b)).flatten()
    })
}
