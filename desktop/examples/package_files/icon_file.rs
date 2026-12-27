//! The icon of the program as a file `.ico`, with every size as pixels and without compression: one way to write all
//! of them, which everything that reads icons knows.
//!
//! The format: <https://learn.microsoft.com/previous-versions/ms997538(v=msdn.10)>.

use botbullpen_desktop::pixel_art::{PROGRAM_ICON_SIZES, PixelImage, program_icon};

const HEAD_BYTES: usize = 6;
const ENTRY_BYTES: usize = 16;
const BITMAP_HEAD_BYTES: u32 = 40;
const BITS_OF_A_PIXEL: u16 = 32;

pub fn content() -> Vec<u8> {
    let pictures = PROGRAM_ICON_SIZES.map(|size| bitmap(&program_icon(size)));
    let count = u16::try_from(pictures.len()).unwrap_or(0);
    let mut file = Vec::new();
    for word in [0, 1, count] {
        file.extend(u16::to_le_bytes(word));
    }
    let mut start = HEAD_BYTES + ENTRY_BYTES * pictures.len();
    for (size, picture) in PROGRAM_ICON_SIZES.into_iter().zip(&pictures) {
        // A zero is how the format writes 256.
        let side = u8::try_from(size).unwrap_or(0);
        file.extend([side, side, 0, 0]);
        file.extend(1_u16.to_le_bytes());
        file.extend(BITS_OF_A_PIXEL.to_le_bytes());
        file.extend(number(picture.len()).to_le_bytes());
        file.extend(number(start).to_le_bytes());
        start += picture.len();
    }
    file.extend(pictures.concat());
    file
}

/// From the lowest row to the highest one: the colors, and then a mask for programs that do not know opacity.
fn bitmap(image: &PixelImage) -> Vec<u8> {
    let mut bitmap = BITMAP_HEAD_BYTES.to_le_bytes().to_vec();
    bitmap.extend(image.width.to_le_bytes());
    // The colors and the mask, one over the other.
    bitmap.extend((image.height * 2).to_le_bytes());
    bitmap.extend(1_u16.to_le_bytes());
    bitmap.extend(BITS_OF_A_PIXEL.to_le_bytes());
    // Without compression, and what else may be zero.
    bitmap.extend([0; 24]);

    let (pixels, _) = image.rgba.as_chunks::<4>();
    let rows = || pixels.chunks(image.width as usize).rev();
    for [red, green, blue, opacity] in rows().flatten() {
        bitmap.extend([blue, green, red, opacity]);
    }
    for row in rows() {
        let mut mask: Vec<u8> = row
            .chunks(8)
            .map(|eight| {
                (0..).zip(eight).fold(0, |bits, (index, [.., opacity])| {
                    bits | (u8::from(*opacity == 0) << (7 - index))
                })
            })
            .collect();
        mask.resize(mask.len().next_multiple_of(4), 0);
        bitmap.extend(mask);
    }
    bitmap
}

fn number(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// The program is compiled with the file, and not with the drawing.
    #[test]
    fn the_file_in_the_repository_is_what_the_code_draws() {
        let file = fs::read(crate::ICON).unwrap();

        assert!(
            file == content(),
            "run: cargo run -p botbullpen-desktop --example package_files -- --icon"
        );
    }

    #[test]
    fn each_entry_leads_to_a_picture_of_its_size() {
        let file = content();
        let at = |start: usize| u32::from_le_bytes(file[start..start + 4].try_into().unwrap());
        let mut end = HEAD_BYTES + ENTRY_BYTES * PROGRAM_ICON_SIZES.len();
        for (index, size) in PROGRAM_ICON_SIZES.into_iter().enumerate() {
            let entry = HEAD_BYTES + ENTRY_BYTES * index;
            assert_eq!(u32::from(file[entry]), size % 256);
            let (length, start) = (at(entry + 8) as usize, at(entry + 12) as usize);
            assert_eq!(start, end);
            assert_eq!(
                [at(start), at(start + 4), at(start + 8)],
                [BITMAP_HEAD_BYTES, size, size * 2]
            );
            let mask_row = size.div_ceil(8).next_multiple_of(4);
            assert_eq!(number(length), 40 + size * size * 4 + mask_row * size);
            end = start + length;
        }
        assert_eq!(file.len(), end);
    }
}
