//! The icon of the program: somebody of the office who looks over the computer.
//!
//! A small picture is not a large one made smaller. Each grid is drawn for its own size, and the smaller it is, the
//! less it tells: at 16 pixels there are no hands. The other sizes are one of the grids, enlarged by a whole number.

use super::canvas::{Canvas, PixelImage};
use super::palette::{Ink, Material};

/// The sizes of the file of the icon. Windows asks for the first ones in lists, in the title of a window and in the
/// taskbar, with the display at 100 %, 125 %, 150 % and more.
pub const PROGRAM_ICON_SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

/// The icon as a square of `size` pixels. The pixels of a drawing are never cut nor mixed: in a size between two of
/// them, the smaller one is in the middle of the square.
#[must_use]
pub fn program_icon(size: u32) -> PixelImage {
    let size = size.cast_signed();
    let grid = grid_for(size);
    let scale = size / side_of(grid);
    let margin = (size - side_of(grid) * scale) / 2;
    let mut icon = Canvas::new(size, size, (0, 0));
    for (y, row) in (0..).zip(grid) {
        for (x, letter) in (0..).zip(row.chars()) {
            if let Some(ink) = ink_of(letter) {
                icon.fill(margin + x * scale, margin + y * scale, scale, scale, ink);
            }
        }
    }
    icon.into_image()
}

/// The one that fills the most of the square, enlarged by a whole number. From equal ones, the one with the most
/// details, which `max_by_key` finds because it is the last.
fn grid_for(size: i32) -> &'static [&'static str] {
    [AT_16, AT_20, AT_24, AT_32, AT_64]
        .into_iter()
        .max_by_key(|grid| size - size % side_of(grid))
        .unwrap_or(AT_16)
}

fn side_of(grid: &[&str]) -> i32 {
    i32::try_from(grid.len()).unwrap_or(1)
}

/// A capital letter is the darker part of the same thing. A dot is empty.
fn ink_of(letter: char) -> Option<Ink> {
    Some(match letter {
        // The hair, from the light to the outline.
        'H' => Material::Copper.light(),
        'h' => Material::Copper.base(),
        'j' => Material::Copper.shade(),
        'J' => Material::Copper.deep(),
        'O' => Material::Copper.line(),
        // The face and the hands.
        't' => Material::Porcelain.light(),
        's' => Material::Porcelain.base(),
        'S' => Material::Porcelain.shade(),
        'b' => Material::Coral.light(),
        'e' => Material::Raven.line(),
        // The box of the computer.
        'q' => Material::Plastic.light(),
        'p' => Material::Plastic.base(),
        'P' => Material::Plastic.shade(),
        'Q' => Material::Plastic.deep(),
        'L' => Material::Plastic.line(),
        // The screen and what is written on it.
        'v' => Material::Night.light(),
        'n' => Material::Night.base(),
        'N' => Material::Night.shade(),
        'g' => Material::CodeGreen.base(),
        'k' => Material::CodePink.base(),
        'y' => Material::Mustard.base(),
        'x' => Material::Ocean.light(),
        'X' => Material::Ocean.line(),
        'w' => Material::Paper.light(),
        _ => return None,
    })
}

const AT_16: &[&str] = &[
    ".....OOOOOO.....",
    "...OOhHHHhhOO...",
    "..OhHHhhhhhhjO..",
    "..OhHhhshhhhjO..",
    "..OhhssssshsjO..",
    "..OhsesssesSjO..",
    "..OhsesssesSjO..",
    ".LLLLLLLLLLLLLL.",
    "LqqqqqqqqqqqqpPL",
    "LqNNNNNNNNNNNNPL",
    "LqNggggNkkNNNNPL",
    "LqNNNNNNNNNNNNPL",
    "LqNNwwNgggggNNPL",
    "LpNNNNNNNNNNNNPL",
    "LpPPPPPPPPPPPPPL",
    ".LLLLLLLLLLLLLL.",
];
const AT_20: &[&str] = &[
    "......OOOOOOOO......",
    "....OOhhHHHhhhOO....",
    "...OhhHHHhhhhhhjO...",
    "...OhHHhhhhhhhhjO...",
    "..OhhHhhhhhhhhhjjO..",
    "..OhhhhhshhhhshjjO..",
    "..OhhsssssshsssjjO..",
    "..OhssessssesssSjO..",
    "..OhssessssesssSjO..",
    "..OhssessssesssSjO..",
    ".LLLLLLLLLLLLLLLLLL.",
    "LqqqqqqqqqqqqqqqqpPL",
    "LqNNNNNNNNNNNNNNNNPL",
    "LqNggggNkkkNNNNNNNPL",
    "LqNNNNNNNNNNNNNNNNPL",
    "LqNNNwwwNgggggNNNNPL",
    "LqNNNNNNNNNNNNNNNNPL",
    "LpNNNNNNNNNNNNNNNNPL",
    "LpPPPPPPPPPPPPPPgPPL",
    ".LLLLLLLLLLLLLLLLLL.",
];
const AT_24: &[&str] = &[
    ".......OOOOOOOOOO.......",
    ".....OOhhHHHHhhhhOO.....",
    "....OhhHHHHhhhhhhhhO....",
    "...OhhHHHhhhhhhhhhhjO...",
    "...OhHHHhhhhhhhhhhhjO...",
    "...OhHHhhhhhhhhhhhjjO...",
    "...OhhhhhhshhhhhshjjO...",
    "...OhhhhssshhhssshjjO...",
    "...OhhssssssssssssSjO...",
    "...OhsssesssssesssSjO...",
    "...OhsssesssssesssSjO...",
    ".OOOhsssesssssesssSjOOO.",
    "OssSOsbbsssssssbbsSOssSO",
    "LssSLLLLLLLLLLLLLLLLssSL",
    "LOOOqqqqqqqqqqqqqqqqOOOL",
    "LqLLLLLLLLLLLLLLLLLLLLPL",
    "LqLNNNNNNNNNNNNNNNNNNLPL",
    "LqLNggggNkkkNNNNNNNNNLPL",
    "LqLNNNNNNNNNNNNNNNNNNLPL",
    "LqLNNNwwwNgggggNNNNNNLPL",
    "LqLNNNNNNNNNNNNNNNNNNLPL",
    "LpLLLLLLLLLLLLLLLLLLLLPL",
    "LpPPPPPPPPPPPPPPPPPgPPPL",
    ".LLLLLLLLLLLLLLLLLLLLLL.",
];
const AT_32: &[&str] = &[
    "..........OOOOOOOOOOO...........",
    "........OOhhhHHHHhhhhOO.........",
    "......OOhhhHHHHHhhhhhhhOO.......",
    ".....OhhhHHHHHHhhhhhhhhhhO......",
    ".....OhhHHHHhhhhhhhhhhhhhjO.....",
    "....OhhHHHhhhhhhhhhhhhhhhjO.....",
    "....OhhHHhhhhhhhhhhhhhhhhjjO....",
    "....OhhHhhhhhhhhhhhhhhhhjjjO....",
    "....OhhhhhhhhshhhhhhhshhjjjO....",
    "....OhhhhhhsshhhhhhssshhhjjO....",
    "....OhhhhssssshhhssssssshjjO....",
    "....OhhhsssssssssssssssShjjO....",
    "....OhhssweesssssweesssSSjjO....",
    "....OhjssseesssssseesssSSjjO....",
    "....OjjssseesssssseesssSSjJO....",
    ".OOOOjjssseesssssseesssSSjJOOOO.",
    "OssssOjsbbsssssssssssbbSSJOssssO",
    "OsssSOLLLLLLLLLLLLLLLLLLLLOsssSO",
    "LsSsSLqqqqqqqqqqqqqqqqqqqqLsSsSL",
    "LOOOOLppppppppppppppppppppLOOOOL",
    "LqppLLLLLLLLLLLLLLLLLLLLLLLLpPPL",
    "LqpLNNNNNNNNNNNNNNNNNNNNNNNNLPPL",
    "LqpLNnnnnnnnnnnnnnnnnnnnnnnNLPPL",
    "LqpLNngggggnkkknnnnnnnnnnnnNLPPL",
    "LqpLNnnnnnnnnnnnnnnnnnnnnnnNLPPL",
    "LqpLNnnnnwwwwngggggggnnnnnnNLPPL",
    "LqpLNnnnnnnnnnnnnnnnnnnnnnnNLPPL",
    "LqpLNnnnnyynnnnnnnnnnnnnnnnNLPPL",
    "LqpLNNNNNNNNNNNNNNNNNNNNNNNNLPPL",
    "LqppLLLLLLLLLLLLLLLLLLLLLLLLpPPL",
    "LpPPPPPPPPPPPPPPPPPPPPPPPPgPPPQL",
    ".LLLLLLLLLLLLLLLLLLLLLLLLLLLLLL.",
];
const AT_64: &[&str] = &[
    ".....................OOOOOOOOOOOOOOOOOOOO.......................",
    "...................OOOOOOOOOOOOOOOOOOOOOOOO.....................",
    ".................OOOOhhhhhHHHHHHHHhhhhhhhOOOO...................",
    "...............OOOOhhhhhhHHHHHHHHhhhhhhhhhhOOOO.................",
    ".............OOOOhhhhhhHHHHHHHhhHhhhhhhhhhhhhOOOO...............",
    "...........OOOOhhhhhhHHHHHHHHhHhhhhhhhhhhhhhhhhOOOO.............",
    "...........OOhhhhhhHHHHHHHHHhHHhhhhhhhhhhhhhhhhhhOO.............",
    "..........OOhhhhhHHHHHHHHHHhHhhhhhhhhhhhhhhhhhhhhhOOO...........",
    "..........OOhhhhhHHHHHHHHhjhhhhhhhhhhhhhhhhjhhhhhhjOO...........",
    ".........OOhhhhHHHHHHHHhhjhhhhhhhhhhhhhhhhjhhhhhhhjjOO..........",
    ".........OOhhhhHHHHHHhhhjhhhhhhhhhhhhhhhhjhhhhhhhhjjOO..........",
    "........OOhhhhHHHHHhhhhjhhhhhhhhhhhhhhhhhjhhhhhhhhjjjOO.........",
    "........OOhhhhHHHHHhhhjhhhhhhhhhhhhhhhhhjhhhhhhhhhjjjOO.........",
    "........OOhhhhHHHhhhhhhhhhhhhhhhhhhhhhhhjhhhhhhhhjjjjjOO........",
    "........OOhhhhHHHhhhhhhhhhhhhhhhhhhhhhhhjhhhhhhhhjjjjjOO........",
    "........OOhhhhHHhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhjjjjjjOO........",
    "........OOhhhhhhhhhhhhhhhhsshhhhhhhhhhhhhhsshhhhjjjjjjOO........",
    "........OOhhhhhhhhhhhhhhhssshhhhhhhhhhhhhssshhhhhjjjjjOO........",
    "........OOhhhhhhhhhhhhhsshhhhhhhhhhhhhhssssshhhhhjjjjjOO........",
    "........OOhhhhhhhhhhhssssshhhhhhhhhhhsssssssshhhhhjjjjOO........",
    "........OOhhhhhhhhhsssssssshhhhhhhhsssssssssssshhhjjjjOO........",
    "........OOhhhhhhhjjjjjjsssssshhhhjjjjjjssssssssshhjjjjOO........",
    "........OOhhhhhhhssssssssssssssssssssssssssssssShhjjjjOO........",
    "........OOhhhhhsssssssssssssssssssssssssssssssSSShjjjjOO........",
    "........OOhhhhhsssseeeesssssssssssseeeesssssssSSSSjjjjOO........",
    "........OOhhhhssssewweeessssssssssewweeessssssSSSSjjjjOO........",
    "........OOhhhjssssewweeessssssssssewweeessssssSSSSjjjjOO........",
    "........OOhjjjssssewweeessssssssssewweeessssssSSSSjjjjOO........",
    "........OOjjjjsssseeeeeesssssssssseeeeeessssssSSSSjjjJOO........",
    ".......OOOjjjjsssseeeXXesssssssssseeeXXessssssSSSSjjJJOOO.......",
    "...OOOOOOOjjjjsssseeeXXesssssssssseeeXXessssssSSSSjjJJOOOOOOO...",
    ".OOOOOOOOOOjjsbbbseeeeeesssssssssseeeeeesbbbbsSSSSjJJOOOOOOOOOO.",
    ".OtsssssSOOjjbbbbbbssssssssssssssssssssssbbbbbSSSSJJJOOtsssssSO.",
    "OtssssssSSOOjbbbbbbbsssssssssssssssssssssbbbbbSSSSJJOOtssssssSSO",
    "OsssssssSSOLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLOsssssssSSO",
    "OssSssSssSOLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLOssSssSssSO",
    "OssSssSssSOqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqOssSssSssSO",
    "OssSssSssSOqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqOssSssSssSO",
    "LOOOOOOOOOppppppppppppppppppppppppppppppppppppppppppppOOOOOOOOOL",
    "LLqqppppppppppppppppppppppppppppppppppppppppppppppppppppppPPQQLL",
    "LLqqpppLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLPpPPQQLL",
    "LLqqppLNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNLpPPQQLL",
    "LLqqppLNvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvNLpPPQQLL",
    "LLqqppLNvvnnxxxxxxnnvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvNLpPPQQLL",
    "LLqqppLNvvnnnnnnnnnnvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvNLpPPQQLL",
    "LLqqppLNnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnNLpPPQQLL",
    "LLqqppLNnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnNLpPPQQLL",
    "LLqqppLNnnkkkkknggggggggnwwwwnnnnnnnnnnnnnnnnnnnnnnnvvnNLpPPQQLL",
    "LLqqppLNnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnvvnnNLpPPQQLL",
    "LLqqppLNnnnnnggggggnxxxxxxxxxnnnnnnnnnnnnnnnnnnnnnvvnnnNLpPPQQLL",
    "LLqqppLNnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnvvnnnnNLpPPQQLL",
    "LLqqppLNnnnnnyyyynggggggggggggnkkknnnnnnnnnnnnnnvvnnnvnNLpPPQQLL",
    "LLqqppLNnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnvvnnnvnnNLpPPQQLL",
    "LLqqppLNnnnnnwwwwwwwwnxxxxnnnnnnnnnnnnnnnnnnnnvvnnnvnnnNLpPPQQLL",
    "LLqqppLNnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnvvnnnvnnnnNLpPPQQLL",
    "LLqqppLNnnkkkkknwwnnnnnnnnnnnnnnnnnnnnnnnnnnvvnnnvnnnnnNLpPPQQLL",
    "LLqqppLNnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnNLpPPQQLL",
    "LLqqppLNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNNLpPPQQLL",
    "LLqqpppLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLPpPPQQLL",
    "LLqqppppppppppppppppppppppppppppppppppppppppppppppppppppppPPQQLL",
    "LLPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPgggPQQPPPPQQLL",
    "LLPPQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQLL",
    "LLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLL",
    ".LLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLL.",
];

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_grid_is_a_square_of_known_letters() {
        for (grid, side) in [
            (AT_16, 16),
            (AT_20, 20),
            (AT_24, 24),
            (AT_32, 32),
            (AT_64, 64),
        ] {
            assert_eq!(grid.len(), side);
            for row in grid {
                assert_eq!(row.len(), side, "{row}");
                for letter in row.chars() {
                    assert!(letter == '.' || ink_of(letter).is_some(), "{letter}");
                }
            }
        }
    }

    /// A blurred reduction would have colors that are in no palette, and half transparent borders.
    #[test]
    fn every_size_has_its_pixels_whole() {
        for size in PROGRAM_ICON_SIZES {
            let icon = program_icon(size);
            assert_eq!((icon.width, icon.height), (size, size));
            assert_eq!(icon.rgba.len(), (size * size * 4) as usize);
            let (pixels, _) = icon.rgba.as_chunks::<4>();
            assert!(
                pixels
                    .iter()
                    .all(|[.., opacity]| [0, 255].contains(opacity)),
                "{size}"
            );
            let colors: HashSet<_> = pixels.iter().collect();
            assert!(
                (10..=26).contains(&colors.len()),
                "{size}: {}",
                colors.len()
            );
        }
    }

    #[test]
    fn it_fills_the_square_in_every_size_of_the_file() {
        for size in PROGRAM_ICON_SIZES {
            let icon = program_icon(size);
            let is_seen = |x: u32, y: u32| icon.rgba[((y * size + x) * 4 + 3) as usize] > 0;
            assert!((0..size).any(|x| is_seen(x, 0)), "{size}: top");
            assert!((0..size).any(|x| is_seen(x, size - 1)), "{size}: bottom");
            assert!((0..size).any(|y| is_seen(0, y)), "{size}: left");
            assert!((0..size).any(|y| is_seen(size - 1, y)), "{size}: right");
        }
    }

    /// Windows asks for 28 pixels with the display at 175 %.
    #[test]
    fn a_size_between_two_has_the_smaller_one_whole_in_the_middle() {
        for (size, drawn) in [(28, 24), (36, 32), (56, 48), (72, 72)] {
            let (icon, inside) = (program_icon(size), program_icon(drawn));
            let margin = (size - drawn) / 2;
            assert_eq!((icon.width, icon.height), (size, size));
            for (y, x) in (0..size).flat_map(|y| (0..size).map(move |x| (y, x))) {
                let place = (x.checked_sub(margin), y.checked_sub(margin));
                let expected = match place {
                    (Some(x), Some(y)) if x < drawn && y < drawn => pixel(&inside, x, y),
                    _ => [0; 4],
                };
                assert_eq!(pixel(&icon, x, y), expected, "{size}: {x}, {y}");
            }
        }
    }

    fn pixel(icon: &PixelImage, x: u32, y: u32) -> [u8; 4] {
        let (pixels, _) = icon.rgba.as_chunks::<4>();
        pixels[(y * icon.width + x) as usize]
    }

    #[test]
    fn the_small_ones_are_drawn_for_themselves() {
        assert_eq!(grid_for(16).len(), 16);
        assert_eq!(grid_for(24).len(), 24);
        assert_eq!(grid_for(32).len(), 32);
        assert_eq!(grid_for(48).len(), 24);
        assert_eq!(grid_for(256).len(), 64);
    }
}
