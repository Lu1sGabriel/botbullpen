//! A small painter that does what the window will do: pictures over pictures, darker when it is dark.

use botbullpen_desktop::pixel_art::{PAIR, PixelImage, below_a_pixel_of_the_monitor, mixed_light};

pub const FULL_LIGHT: [f32; 3] = [1.0; 3];

pub struct Stage {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<[u8; 3]>,
}

impl Stage {
    /// The size is in pairs of pixels of the art, as every place of a picture.
    pub fn of_the_art(width: i32, height: i32) -> Self {
        Self::new(width * PAIR, height * PAIR)
    }

    pub fn new(width: i32, height: i32) -> Self {
        let area = usize::try_from(width * height).unwrap_or_default();
        Self {
            width,
            height,
            pixels: vec![[150, 178, 176]; area],
        }
    }

    /// With the anchor of the image there. `light` multiplies its colors.
    pub fn draw(&mut self, image: &PixelImage, at: (i32, i32), light: [f32; 3], opacity: f32) {
        for ((x, y), pixel) in image.pixels_at(at) {
            if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
                continue;
            }
            let index = usize::try_from(y * self.width + x).unwrap_or_default();
            let opacity = f32::from(pixel[3]) / 255.0 * opacity;
            for channel in 0..3 {
                let below = f32::from(self.pixels[index][channel]);
                let above = f32::from(pixel[channel]) * light[channel];
                self.pixels[index][channel] = to_byte(below + (above - below) * opacity);
            }
        }
    }

    /// All of the same size, from the left to the right, in rows of that many.
    pub fn side_by_side(stages: Vec<Self>, columns: i32) -> Self {
        const GAP: i32 = 6 * PAIR;
        let (width, height) = stages
            .first()
            .map_or((0, 0), |stage| (stage.width + GAP, stage.height + GAP));
        let count = i32::try_from(stages.len()).unwrap_or_default();
        let rows = (count + columns - 1) / columns;
        let mut all = Self::new(width * columns, height * rows);
        for (index, stage) in (0..).zip(stages) {
            let (left, top) = (index % columns * width, index / columns * height);
            let positions = (0..stage.height).flat_map(|y| (0..stage.width).map(move |x| (x, y)));
            for ((x, y), pixel) in positions.zip(stage.pixels) {
                let place = usize::try_from((top + y) * all.width + left + x);
                all.pixels[place.unwrap_or_default()] = pixel;
            }
        }
        all
    }

    /// Only that part: where it starts, and how large it is. In pairs.
    pub fn part(&self, start: (i32, i32), size: (i32, i32)) -> Self {
        let (left, top) = (start.0 * PAIR, start.1 * PAIR);
        let (width, height) = (size.0 * PAIR, size.1 * PAIR);
        let mut part = Self::new(width, height);
        part.pixels = (top..top + height)
            .flat_map(|y| (left..left + width).map(move |x| (x, y)))
            .map(|(x, y)| self.pixels[usize::try_from(y * self.width + x).unwrap_or_default()])
            .collect();
        part
    }

    /// As a monitor shows it, with that many of its pixels in each pair of the art. One that is over two pixels of the art
    /// gets a part of each.
    pub fn on_a_monitor(&self, scale: i32) -> Self {
        let mut large = Self::new(self.width * scale / PAIR, self.height * scale / PAIR);
        let below = |at: i32| {
            let at = usize::try_from(at).unwrap_or_default();
            let scale = usize::try_from(scale).unwrap_or_default();
            below_a_pixel_of_the_monitor(at, scale)
        };
        let width = usize::try_from(self.width).unwrap_or_default();
        large.pixels = (0..large.height)
            .flat_map(|y| (0..large.width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let ([left, right], [above, below]) = (below(x), below(y));
                let four = [(left, above), (right, above), (left, below), (right, below)]
                    .map(|(x, y)| self.pixels[y * width + x]);
                mixed_light(four)
            })
            .collect();
        large
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "limited to a byte"
)]
fn to_byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}
