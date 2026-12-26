//! A small painter that does what the window will do: pictures over pictures, darker when it is dark.

use botbullpen_desktop::pixel_art::PixelImage;

pub const FULL_LIGHT: [f32; 3] = [1.0; 3];

pub struct Stage {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<[u8; 3]>,
}

impl Stage {
    pub fn new(width: i32, height: i32) -> Self {
        let area = usize::try_from(width * height).unwrap_or_default();
        Self {
            width,
            height,
            pixels: vec![[150, 178, 176]; area],
        }
    }

    /// With the anchor of the image there. `light` multiplies its colors.
    pub fn draw(&mut self, image: &PixelImage, at: (i32, i32), light: [f32; 3]) {
        self.blend(image, at, light, 1.0);
    }

    fn blend(&mut self, image: &PixelImage, at: (i32, i32), light: [f32; 3], opacity: f32) {
        let width = image.width.cast_signed();
        let positions = (0..).flat_map(|row| (0..width).map(move |column| (column, row)));
        for ((column, row), pixel) in positions.zip(image.rgba.as_chunks::<4>().0) {
            let x = at.0 - image.anchor.0 + column;
            let y = at.1 - image.anchor.1 + row;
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

    /// Side by side and one below the other, over everything from that row.
    pub fn repeat(&mut self, image: &PixelImage, top: i32, opacity: f32) {
        for y in (top..self.height).step_by(image.height as usize) {
            for x in (0..self.width).step_by(image.width as usize) {
                self.blend(image, (x, y), FULL_LIGHT, opacity);
            }
        }
    }

    /// Only side by side, with the anchor on that row.
    pub fn repeat_row(&mut self, image: &PixelImage, row: i32) {
        for x in (0..self.width).step_by(image.width as usize) {
            self.draw(image, (x, row), FULL_LIGHT);
        }
    }

    /// All of the same size, from the left to the right, in rows of that many.
    pub fn side_by_side(stages: Vec<Self>, columns: i32) -> Self {
        const GAP: i32 = 6;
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

    pub fn enlarged(&self, scale: i32) -> Self {
        let mut large = Self::new(self.width * scale, self.height * scale);
        large.pixels = (0..large.height)
            .flat_map(|y| (0..large.width).map(move |x| (x / scale, y / scale)))
            .map(|(x, y)| self.pixels[usize::try_from(y * self.width + x).unwrap_or_default()])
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
