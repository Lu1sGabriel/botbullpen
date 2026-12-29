//! The art where one of its pixels is not a whole number of pixels of the monitor, for who puts a picture together in the
//! memory. The window does the same in the graphics card (`sharp_pixels.wgsl`).

use super::{PAIR, PixelImage};

/// The two pixels of the art below one pixel of the monitor, along one side: each one is below half of it. They are the same
/// one when `scale`, the pixels of the monitor in each pair, is even.
#[must_use]
pub fn below_a_pixel_of_the_monitor(at: usize, scale: usize) -> [usize; 2] {
    [2 * at / scale, (2 * at + 1) / scale]
}

/// The color of a pixel of the monitor over a part of each one of these. Their light is mixed, as the graphics card does. The
/// middle of the numbers would be darker.
#[must_use]
pub fn mixed_light(colors: [[u8; 3]; 4]) -> [u8; 3] {
    if colors == [colors[0]; 4] {
        return colors[0];
    }
    [0, 1, 2].map(|channel| {
        let light: f32 = colors.iter().map(|color| light_of(color[channel])).sum();
        number_of(light / 4.0)
    })
}

impl PixelImage {
    /// The same picture with each pixel as four. Drawn at one and a half times the size with a smooth filter, each pixel of
    /// the monitor has either one color of the art or the middle of two, and the pixels of the art stay sharp and equal.
    #[must_use]
    pub fn with_doubled_pixels(&self) -> Self {
        let (pixels, _) = self.rgba.as_chunks::<4>();
        let rows = pixels.chunks_exact(self.width.max(1) as usize);
        let rgba = rows
            .flat_map(|row| [row, row])
            .flatten()
            .flat_map(|pixel| [*pixel, *pixel])
            .flatten()
            .collect();
        Self {
            width: self.width * 2,
            height: self.height * 2,
            anchor: (self.anchor.0 * 2, self.anchor.1 * 2),
            rgba,
            enlarged: self.enlarged,
        }
    }

    /// For the smallest size, where a pixel of the monitor has four of the art below it: each one of the new picture is the
    /// mean of what is drawn in the four, and it is empty when only one is. So a line of one pixel stays, a little lighter.
    #[must_use]
    pub fn at_half_the_size(self) -> Self {
        if self.enlarged != 1 {
            return self;
        }
        // Each four begin at a whole pair, as the pixels of the monitor do.
        let start = |anchor: i32| (-anchor).div_euclid(PAIR);
        let end = |anchor: i32, length: u32| (length.cast_signed() - anchor + 1).div_euclid(PAIR);
        let (left, top) = (start(self.anchor.0), start(self.anchor.1));
        let right = end(self.anchor.0, self.width);
        let bottom = end(self.anchor.1, self.height);
        let (pixels, _) = self.rgba.as_chunks::<4>();
        let pixel_at = |x: i32, y: i32| {
            let column = u32::try_from(x + self.anchor.0).ok()?;
            let row = u32::try_from(y + self.anchor.1).ok()?;
            let is_inside = column < self.width && row < self.height;
            let pixel = pixels.get((row * self.width + column) as usize)?;
            (is_inside && pixel[3] > 0).then_some(*pixel)
        };
        let rgba = (top..bottom)
            .flat_map(|y| (left..right).map(move |x| (x * PAIR, y * PAIR)))
            .flat_map(|(x, y)| {
                let four = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
                mean_of(four.map(|(x, y)| pixel_at(x, y)))
            })
            .collect();
        Self {
            width: (right - left).cast_unsigned(),
            height: (bottom - top).cast_unsigned(),
            anchor: (-left, -top),
            rgba,
            enlarged: PAIR.cast_unsigned(),
        }
    }
}

/// The color and the opacity of what is drawn in the four.
fn mean_of(four: [Option<[u8; 4]>; 4]) -> [u8; 4] {
    let drawn = || four.iter().flatten();
    let share = match drawn().count() {
        0 | 1 => return [0; 4],
        2 => 1.0 / 2.0,
        3 => 1.0 / 3.0,
        _ => 1.0 / 4.0,
    };
    // The opacity has no curve, but four equal ones, which are most of them, stay the same with it too.
    [0, 1, 2, 3].map(|channel| {
        let light: f32 = drawn().map(|pixel| light_of(pixel[channel])).sum();
        number_of(light * share)
    })
}

/// From 0 to 1, for a number of sRGB.
fn light_of(number: u8) -> f32 {
    let part = f32::from(number) / 255.0;
    if part <= 0.040_45 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "it is kept between the two limits of a byte"
)]
fn number_of(light: f32) -> u8 {
    let part = if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    };
    (part * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [200, 0, 0, 255];
    const WHITE: [u8; 4] = [255; 4];
    const EMPTY: [u8; 4] = [0; 4];

    fn image(width: u32, anchor: (i32, i32), pixels: &[[u8; 4]]) -> PixelImage {
        PixelImage {
            width,
            height: u32::try_from(pixels.len()).unwrap() / width,
            anchor,
            rgba: pixels.as_flattened().to_vec(),
            enlarged: 1,
        }
    }

    #[test]
    fn each_doubled_pixel_is_four_of_the_same_color() {
        let doubled = image(2, (1, 0), &[RED, WHITE]).with_doubled_pixels();
        assert_eq!((doubled.width, doubled.height), (4, 2));
        assert_eq!(doubled.anchor, (2, 0));
        let row = [RED, RED, WHITE, WHITE];
        assert_eq!(doubled.rgba, [row, row].as_flattened().as_flattened());
    }

    #[test]
    fn at_half_the_size_a_pixel_is_the_mean_of_what_is_drawn_in_four() {
        let four = |pixels: [[u8; 4]; 4]| image(2, (0, 0), &pixels).at_half_the_size().rgba;
        assert_eq!(four([RED; 4]), RED);
        assert_eq!(four([RED, EMPTY, EMPTY, RED]), RED);
        assert_eq!(four([RED, EMPTY, EMPTY, EMPTY]), EMPTY);
        // Half of the light is far more than half of the number.
        let black = [0, 0, 0, 255];
        assert_eq!(four([black, WHITE, black, WHITE]), [188, 188, 188, 255]);
        assert_eq!(four([[9, 9, 9, 120]; 4]), [9, 9, 9, 120]);
    }

    /// Or a pixel of the window would show two halves.
    #[test]
    fn at_half_the_size_everything_begins_at_a_whole_pair_and_stays_in_its_place() {
        // Its only column is the one before the anchor, so the four that have it begin two before.
        let line = image(1, (1, 1), &[RED; 3]).at_half_the_size();
        assert_eq!((line.width, line.height), (1, 2));
        assert_eq!(line.corner_at((0, 0)), (-2, -2));
        assert_eq!(line.rgba, [EMPTY, RED].as_flattened());

        let whole = image(4, (2, 2), &[RED; 16]);
        let half = whole.clone().at_half_the_size();
        assert_eq!(half.size(), whole.size());
        assert_eq!(half.corner_at((3, 5)), whole.corner_at((3, 5)));
        // One of the old size already has a pixel for each pair.
        let old = PixelImage {
            enlarged: 2,
            ..whole
        };
        assert_eq!(old.clone().at_half_the_size(), old);
    }

    #[test]
    fn of_three_pixels_of_the_monitor_only_the_middle_one_is_over_two_of_the_art() {
        let below = [0, 1, 2, 3, 4, 5].map(|at| below_a_pixel_of_the_monitor(at, 3));
        assert_eq!(below, [[0, 0], [0, 1], [1, 1], [2, 2], [2, 3], [3, 3]]);
        let whole = [0, 1, 2, 3].map(|at| below_a_pixel_of_the_monitor(at, 4));
        assert_eq!(whole, [[0, 0], [0, 0], [1, 1], [1, 1]]);
    }

    #[test]
    fn half_white_and_half_black_has_half_of_the_light() {
        let (white, black) = ([255; 3], [0; 3]);
        assert_eq!(mixed_light([white, black, black, white]), [188; 3]);
    }

    #[test]
    fn a_color_alone_does_not_change() {
        for number in 0..=255 {
            let color = [number, 255 - number, 128];
            assert_eq!(mixed_light([color; 4]), color);
            assert_eq!(number_of(light_of(number)), number);
        }
    }
}
