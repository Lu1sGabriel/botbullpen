//! The sky behind the whole office, in layers, and the city that is seen through the windows.
//!
//! No image has the size of the screen. The gradient and the city are narrow and repeat to the side, the stars repeat
//! to all sides, and the sun, the moon and the clouds are small images that move. So nothing is painted again in a
//! frame: only the layers that take [`SkyColors`] are, when those change.
//!
//! The colors change little by little with the hour, so they are mixed here and do not come from the palette.

use super::canvas::{Canvas, PixelImage};
use super::isometric::IsoBox;
use super::palette::{Ink, Material, Tone};
use crate::office_life::{Direction, Sky, SkyPhase, SkyPoint};

type Color = [f64; 3];
const WHITE: Color = [255.0; 3];

/// From the top to the horizon.
const DAY: [Color; 3] = [
    [74.0, 157.0, 226.0],
    [132.0, 199.0, 240.0],
    [214.0, 240.0, 246.0],
];
const TWILIGHT: [Color; 3] = [
    [92.0, 84.0, 160.0],
    [234.0, 128.0, 142.0],
    [255.0, 205.0, 128.0],
];
const NIGHT: [Color; 3] = [[17.0, 21.0, 56.0], [32.0, 40.0, 94.0], [66.0, 72.0, 138.0]];
/// When the sun gets low, or is up for a short time. The blue of the day and the orange of the twilight are opposites,
/// and mixed they would be grey, so the sky goes through a lilac.
const LOW_SUN: [Color; 3] = [
    [82.0, 122.0, 208.0],
    [184.0, 152.0, 226.0],
    [255.0, 212.0, 176.0],
];
/// When only the last light is left. It is between the twilight and the night for the same reason.
const LAST_LIGHT: [Color; 3] = [
    [42.0, 40.0, 104.0],
    [124.0, 72.0, 140.0],
    [214.0, 112.0, 132.0],
];
/// The sky for how much daylight there is, from 0 to 1. Between two of them it is a mix of both.
const SKIES: [(f64, [Color; 3]); 6] = [
    (0.0, NIGHT),
    (0.2, LAST_LIGHT),
    (0.5, TWILIGHT),
    (0.7, TWILIGHT),
    (0.86, LOW_SUN),
    (1.0, DAY),
];
/// How many bands of color the sky has.
const BANDS: f64 = 12.0;

/// The colors of a moment. They stay the same during the whole day and the whole night, and change in some steps
/// while the sun rises or sets. Keep the last ones, and make the layers again only when they are different.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SkyColors {
    /// From 0 at night to [`Self::STEPS`] at day.
    step: u8,
    is_dark: bool,
}

impl SkyColors {
    /// Of a twilight. One takes an hour, so each step stays for a minute. With less of them the sky is seen to jump.
    const STEPS: u8 = 60;

    #[must_use]
    pub fn of(sky: &Sky) -> Self {
        let step = match sky.phase {
            SkyPhase::Night => 0,
            SkyPhase::Day => Self::STEPS,
            // The closest one, so that the step of a whole minute never depends on a rounding error.
            SkyPhase::Dawn | SkyPhase::Dusk => (0..=Self::STEPS)
                .rev()
                .find(|step| sky.daylight() * f64::from(Self::STEPS) >= f64::from(*step) - 0.5)
                .unwrap_or(0),
        };
        Self {
            step,
            is_dark: sky.is_dark,
        }
    }

    /// From the top to the horizon.
    fn of_the_sky(self) -> [Color; 3] {
        let daylight = self.daylight();
        let next = SKIES.iter().position(|(from, _)| *from >= daylight);
        let next = next.unwrap_or(SKIES.len() - 1).max(1);
        let ((start, before), (end, after)) = (SKIES[next - 1], SKIES[next]);
        let part = (daylight - start) / (end - start);
        [0, 1, 2].map(|index| mix(before[index], after[index], part))
    }

    fn daylight(self) -> f64 {
        f64::from(self.step) / f64::from(Self::STEPS)
    }

    fn mix(self, day: Color, twilight: Color, night: Color) -> Color {
        let daylight = self.daylight();
        // While the sun is seen it is strong, because between the day and the night alone there would be only grey. After
        // that it goes slowly.
        let to_twilight = if daylight < 0.5 {
            (2.0 * daylight).powi(2)
        } else {
            1.0 - (2.0 * daylight - 1.0).powi(4)
        };
        mix(mix(night, day, daylight), twilight, to_twilight)
    }

    /// By how much the colors of everything in the office are multiplied, from 0 to 1, except of what gives light. At
    /// night it is darker, but warm: the cold is outside.
    #[must_use]
    pub fn light_in_the_office(self) -> [f32; 3] {
        let color = self.mix([1.0, 1.0, 1.0], [1.0, 0.86, 0.79], [0.74, 0.61, 0.60]);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a part from 0 to 1 needs no more precision"
        )]
        color.map(|part| part as f32)
    }

    /// How much the stars are seen, from 0 to 1.
    #[must_use]
    pub fn opacity_of_stars(self) -> f32 {
        // The sun rises and sets in the middle of the steps, and then there are none.
        let daylight = f32::from(self.step) / f32::from(Self::STEPS);
        (1.0 - 2.0 * daylight).max(0.0)
    }
}

fn mix(from: Color, to: Color, part: f64) -> Color {
    [0, 1, 2].map(|index| from[index] + (to[index] - from[index]) * part)
}

/// Where the sun or the moon is, from the upper left corner of a sky of that size. When it rises and when it sets it is
/// below the lower edge, behind the [`skyline`], so one of them comes only after the other one is gone.
#[must_use]
pub fn place_of_light(at: SkyPoint, width: u32, height: u32) -> (i32, i32) {
    let highest = f64::from(height) * HIGHEST_PLACE;
    let lowest = f64::from(height) + LIGHT_BELOW_THE_EDGE;
    // A power below 1 keeps it higher for longer, so it is still seen over the city when the dusk starts. It goes
    // through the last part faster.
    let y = rounded(lowest + (highest - lowest) * at.height.powf(0.85));
    (part_of(width, at.across), y)
}

/// The same for a cloud. It starts and ends outside, because it comes back on the other side.
#[must_use]
pub fn place_of_cloud(at: SkyPoint, width: u32, height: u32) -> (i32, i32) {
    let way = width.saturating_add(CLOUD_WIDTH);
    let x = part_of(way, at.across) - CLOUD_WIDTH.cast_signed() / 2;
    // Always far over the city.
    let y = part_of(height, 0.80 + (HIGHEST_PLACE - 0.80) * at.height);
    (x, y)
}

/// A little below the upper edge, as a part of the height of the sky.
const HIGHEST_PLACE: f64 = 0.12;
/// Enough for the highest pixel of the sun, with its glow, to be behind the lowest house. In pixels, because the city
/// has the same height in every window.
const LIGHT_BELOW_THE_EDGE: f64 = 10.0;

fn part_of(length: u32, part: f64) -> i32 {
    rounded(f64::from(length) * part)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a place on a screen is far from the limits"
)]
fn rounded(place: f64) -> i32 {
    place.round() as i32
}

/// Mixed colors, which a [`Canvas`] cannot have. Every position is from the upper left corner.
struct Picture {
    width: i32,
    height: i32,
    rgba: Vec<u8>,
}

impl Picture {
    fn new(width: i32, height: i32) -> Self {
        let area = usize::try_from(width * height).unwrap_or(0);
        Self {
            width,
            height,
            rgba: vec![0; area * 4],
        }
    }

    fn set(&mut self, x: i32, y: i32, color: Color, opacity: u8) {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return;
        }
        let start = usize::try_from((y * self.width + x) * 4).unwrap_or(usize::MAX);
        if let Some(pixel) = self.rgba.get_mut(start..start.saturating_add(4)) {
            let [red, green, blue] = color.map(to_byte);
            pixel.copy_from_slice(&[red, green, blue, opacity]);
        }
    }

    /// Around the middle of the picture, moved by `offset`.
    fn disc(&mut self, offset: i32, radius: i32, color: Color, opacity: u8) {
        let (x, y) = (self.width / 2 + offset, self.height / 2 + offset);
        self.disc_at((x, y), radius, color, opacity);
    }

    fn disc_at(&mut self, (x, y): (i32, i32), radius: i32, color: Color, opacity: u8) {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx * dx + dy * dy <= radius * radius + radius / 2 {
                    self.set(x + dx, y + dy, color, opacity);
                }
            }
        }
    }

    fn into_image(self, anchor: (i32, i32)) -> PixelImage {
        PixelImage {
            width: self.width.unsigned_abs(),
            height: self.height.unsigned_abs(),
            anchor,
            rgba: self.rgba,
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "limited to a byte"
)]
fn to_byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// The pattern has only two columns, but a wider image needs less copies of it to fill a large window.
pub(super) const SKY_WIDTH: u32 = 64;

/// The colors of the sky from the top to the horizon. It repeats to the side.
#[must_use]
pub fn sky_gradient(height: u32, colors: SkyColors) -> PixelImage {
    let height = i32::try_from(height).unwrap_or(0);
    let mut picture = Picture::new(SKY_WIDTH.cast_signed(), height);
    let stops = colors.of_the_sky();
    for y in 0..height {
        let position = f64::from(y) / f64::from(height) * BANDS;
        for x in 0..picture.width {
            // Where two bands meet, their pixels alternate.
            let is_next = (x + y) % 2 == 0 && position.fract() > 0.75;
            let band = (position.floor() + f64::from(u8::from(is_next))) / BANDS;
            let color = if band < 0.5 {
                mix(stops[0], stops[1], band * 2.0)
            } else {
                mix(stops[1], stops[2], band * 2.0 - 1.0)
            };
            picture.set(x, y, color, u8::MAX);
        }
    }
    picture.into_image((0, 0))
}

pub(super) const STARS_SIZE: (u32, u32) = (191, 157);

/// It repeats to all sides.
#[must_use]
pub fn stars() -> PixelImage {
    let (width, height) = (STARS_SIZE.0.cast_signed(), STARS_SIZE.1.cast_signed());
    let mut picture = Picture::new(width, height);
    for number in 0..70 {
        // Numbers that share nothing with the size, so that no pattern is seen.
        let x = (number * 7919 + 131) % width;
        let y = (number * number * 31 + number * 577) % height;
        if number % 11 == 0 {
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                picture.set(x + dx, y + dy, [200.0, 206.0, 255.0], 110);
            }
        }
        let opacity = if number % 4 == 0 { 240 } else { 120 };
        picture.set(x, y, [255.0, 246.0, 214.0], opacity);
    }
    picture.into_image((0, 0))
}

/// The anchor is the middle of it, and of the moon and of a cloud too.
#[must_use]
pub fn sun() -> PixelImage {
    let mut sun = Picture::new(47, 47);
    sun.disc(0, 22, [255.0, 240.0, 180.0], 46);
    sun.disc(0, 16, [255.0, 238.0, 160.0], 108);
    sun.disc(0, 11, [255.0, 201.0, 77.0], u8::MAX);
    sun.disc(-1, 9, [255.0, 226.0, 120.0], u8::MAX);
    sun.disc(-3, 4, [255.0, 246.0, 190.0], u8::MAX);
    sun.into_image((23, 23))
}

#[must_use]
pub fn moon() -> PixelImage {
    let mut moon = Picture::new(37, 37);
    moon.disc(0, 17, [180.0, 190.0, 255.0], 30);
    moon.disc(0, 13, [190.0, 200.0, 255.0], 70);
    moon.disc(0, 9, [196.0, 200.0, 226.0], u8::MAX);
    moon.disc(-1, 7, [240.0, 238.0, 226.0], u8::MAX);
    for (x, y, radius) in [(20, 15, 1), (15, 19, 2), (21, 21, 1)] {
        moon.disc_at((x, y), radius, [205.0, 206.0, 222.0], u8::MAX);
    }
    moon.into_image((18, 18))
}

const CLOUD_WIDTH: u32 = 64;
/// The last row of a cloud, below its middle, and how many of the last ones are dark.
const CLOUD_BOTTOM: i32 = 5;
const CLOUD_SHADE: i32 = 2;
/// The balls of each cloud: where their middle is, and how large they are.
const CLOUDS: [[(i32, i32, i32); 5]; 3] = [
    [
        (-18, 2, 5),
        (-9, -2, 8),
        (3, -5, 10),
        (14, 0, 7),
        (22, 3, 4),
    ],
    [(-15, 2, 4), (-6, 0, 6), (4, -2, 7), (12, 1, 5), (18, 3, 3)],
    [
        (-24, 3, 4),
        (-15, -1, 7),
        (-3, -3, 8),
        (9, -4, 9),
        (21, 1, 6),
    ],
];

/// `number` is the one of the cloud in [`Sky::clouds`].
#[must_use]
pub fn cloud(number: usize, colors: SkyColors) -> PixelImage {
    let light = colors.mix(WHITE, [255.0, 206.0, 190.0], [92.0, 98.0, 156.0]);
    let dark = colors.mix(
        [208.0, 228.0, 244.0],
        [214.0, 138.0, 160.0],
        [60.0, 66.0, 120.0],
    );
    let (x, y) = (CLOUD_WIDTH.cast_signed() / 2, 17);
    let mut picture = Picture::new(CLOUD_WIDTH.cast_signed(), 26);
    // The lower side is flat, so each column goes from the top of its highest ball down to it.
    let top_of = |column: i32| {
        CLOUDS[number % CLOUDS.len()]
            .into_iter()
            .filter_map(|(middle, height, radius)| {
                let from_middle = column - middle;
                (0..=radius)
                    .rev()
                    .find(|rise| from_middle.pow(2) + rise.pow(2) <= radius.pow(2))
                    .map(|rise| height - rise)
            })
            .min()
    };
    for column in -x..x {
        let Some(top) = top_of(column) else { continue };
        for row in top - CLOUD_SHADE..=CLOUD_BOTTOM {
            let is_shade = row > CLOUD_BOTTOM - CLOUD_SHADE;
            let color = if is_shade { dark } else { light };
            picture.set(x + column, y + row, color, u8::MAX);
        }
    }
    picture.into_image((x, y))
}

/// How wide and how high each house of the city is. Together they are as wide as 7 tiles.
const CITY: [(i32, i32); 12] = [
    (9, 12),
    (7, 19),
    (11, 8),
    (8, 15),
    (6, 23),
    (10, 11),
    (7, 17),
    (12, 7),
    (8, 21),
    (9, 14),
    (6, 10),
    (19, 5),
];
const CITY_WIDTH: i32 = 112;
/// Each time that the houses come again they are a little higher or lower, until this many times.
const CITY_ROWS: i32 = 3;
/// After this many tiles the city behind the windows is the same again.
pub const TILES_OF_THE_CITY: i32 = CITY_WIDTH * CITY_ROWS / 16;

/// What a point of the city shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CityPart {
    Wall,
    /// The same, a little darker, so that each house is seen.
    OtherWall,
    Window,
    LitWindow,
}

/// `along` is the way along the city, and `height` is from its ground.
fn city_part(along: i32, height: i32, is_dark: bool) -> Option<CityPart> {
    let row = along.div_euclid(CITY_WIDTH).rem_euclid(CITY_ROWS);
    let mut left = along.rem_euclid(CITY_WIDTH);
    for (house, (width, usual_top)) in (0..).zip(CITY) {
        if left >= width {
            left -= width;
            continue;
        }
        let from_top = usual_top + (row * 5 + house * 4) % 7 - 3 - height;
        if from_top <= 0 {
            return None;
        }
        let is_window = left % 3 == 1 && left < width - 1 && from_top % 4 == 3;
        let is_lit = is_dark && (left * 5 + from_top * 3 + (house + row) * 7) % 5 < 3;
        return Some(match (is_window, is_lit) {
            (true, true) => CityPart::LitWindow,
            (true, false) => CityPart::Window,
            (false, _) if house % 2 == 0 => CityPart::Wall,
            (false, _) => CityPart::OtherWall,
        });
    }
    None
}

fn city_color(part: CityPart, colors: SkyColors) -> Color {
    let [day, twilight, night] = match part {
        CityPart::Wall => [
            [126.0, 164.0, 208.0],
            [150.0, 96.0, 142.0],
            [42.0, 46.0, 96.0],
        ],
        CityPart::OtherWall => [
            [110.0, 148.0, 197.0],
            [134.0, 84.0, 134.0],
            [34.0, 38.0, 84.0],
        ],
        CityPart::Window => [
            [166.0, 201.0, 232.0],
            [196.0, 130.0, 150.0],
            [56.0, 60.0, 114.0],
        ],
        CityPart::LitWindow => return [255.0, 209.0, 112.0],
    };
    colors.mix(day, twilight, night)
}

pub(super) const SKYLINE_WIDTH: u32 = (CITY_WIDTH * CITY_ROWS).unsigned_abs();

/// The city below the whole office. It goes at the lower edge of the sky, and repeats to the side. The anchor is the
/// lower left corner.
#[must_use]
pub fn skyline(colors: SkyColors) -> PixelImage {
    const HEIGHT: i32 = 44;
    let mut picture = Picture::new(SKYLINE_WIDTH.cast_signed(), HEIGHT);
    // There is more air before the far houses, so they are paler.
    let air = colors.mix(DAY[2], TWILIGHT[1], NIGHT[2]);
    for y in 0..HEIGHT {
        for x in 0..picture.width {
            let height = HEIGHT - 1 - y;
            let far = city_part(x + 37, height - 14, false)
                .map(|part| mix(city_color(part, colors), air, 0.55));
            let near = city_part(x, height, colors.is_dark).map(|part| city_color(part, colors));
            // Below the far houses there is only air.
            let ground = (height < 14).then_some(air);
            if let Some(color) = near.or(far).or(ground) {
                picture.set(x, y, color, u8::MAX);
            }
        }
    }
    picture.into_image((0, HEIGHT))
}

/// The city behind the window of one tile. `number` is the one of the tile along the wall. It goes on the tile, before
/// the wall, and it already has the colors of the hour.
#[must_use]
pub fn city_behind_window(side: Direction, number: i32, colors: SkyColors) -> PixelImage {
    let mut city = Canvas::new(40, 60, (20, 48));
    // The tones only carry the part until the colors are known.
    let ink_of = |along: i32, h: i32| {
        city_part(along + 8 + number * 16, h - 16, colors.is_dark).map(|part| match part {
            CityPart::LitWindow => Material::Mist.light(),
            CityPart::Wall => Material::Mist.base(),
            CityPart::OtherWall => Material::Mist.shade(),
            CityPart::Window => Material::Mist.deep(),
        })
    };
    // The same surface as the wall.
    let (tile, behind, h) = (-8..8, -10..-8, 14..48);
    if side == Direction::NorthWest {
        IsoBox {
            a: behind,
            b: tile,
            h,
        }
        .paint_right(&mut city, ink_of);
    } else {
        IsoBox {
            a: tile,
            b: behind,
            h,
        }
        .paint_left(&mut city, ink_of);
    }
    city.into_image_with(|Ink { tone, .. }| {
        let part = match tone {
            Tone::Light => CityPart::LitWindow,
            Tone::Base => CityPart::Wall,
            Tone::Shade => CityPart::OtherWall,
            Tone::Deep | Tone::Line => CityPart::Window,
        };
        let [red, green, blue] = city_color(part, colors).map(to_byte);
        [red, green, blue, u8::MAX]
    })
}
