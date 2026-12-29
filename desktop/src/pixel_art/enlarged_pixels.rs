//! The art where one of its pixels is not a whole number of pixels of the monitor, for who puts a picture together in the
//! memory. The window does the same in the graphics card (`sharp_pixels.wgsl`).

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
