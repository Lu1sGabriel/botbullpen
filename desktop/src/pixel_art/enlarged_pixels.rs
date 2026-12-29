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

/// A pixel over another one. `light` multiplies its colors, and `opacity` goes from 0 to 1. The graphics card mixes the light
/// of the two, so something pale over something dark is seen much more than in the middle of their numbers.
#[must_use]
pub fn blended(below: [u8; 3], above: [u8; 3], light: [f32; 3], opacity: f32) -> [u8; 3] {
    // Most of the pixels of a picture are one of these two, and the exact mix is slow.
    if opacity <= 0.0 {
        return below;
    }
    let is_as_painted = opacity >= 1.0 && light.iter().all(|part| *part >= 1.0);
    if is_as_painted {
        return above;
    }
    let mut channels = below.into_iter().zip(above).zip(light);
    [(); 3].map(|()| {
        channels.next().map_or(0, |((below, above), light)| {
            let below = light_of(below);
            let above = light_of(above) * light_of_part(light);
            number_of(below + (above - below) * opacity)
        })
    })
}

/// From 0 to 1, for a number of sRGB.
fn light_of(number: u8) -> f32 {
    light_of_part(f32::from(number) / 255.0)
}

/// The same for a number of sRGB that is written from 0 to 1.
fn light_of_part(part: f32) -> f32 {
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
    fn half_of_something_white_over_black_has_half_of_the_light() {
        assert_eq!(blended([0; 3], [255; 3], [1.0; 3], 0.5), [188; 3]);
        let red = [200, 40, 90];
        assert_eq!(blended([9; 3], red, [1.0; 3], 1.0), red);
        assert_eq!(blended(red, [255; 3], [1.0; 3], 0.0), red);
        // The light multiplies the number, and not only the light of it.
        let half = blended([0; 3], [200; 3], [0.5; 3], 1.0);
        assert!((95..=108).contains(&half[0]), "{half:?}");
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
