//! What is on the screens of the computers, pixel by pixel. Nothing here can be read: it only looks like code, a page or a
//! sheet of numbers.

use super::palette::{Ink, Material};
use super::shapes::cycle;
use crate::office_life::Screen;
use crate::office_style::OfficeStyle;

/// What is done on a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Content {
    Main,
    /// The page that is being made, on the second screen.
    Page,
}

/// From the left end and from the top, for who looks at the screen.
type Place = (i32, i32);
type Size = (i32, i32);

/// A row of code: how far it is moved to the right, and the length and color of each word.
type RowOfCode = (i32, &'static [(i32, Material)]);

/// The ink of one place of a screen of that size.
pub(super) fn ink_of_the_screen(
    style: OfficeStyle,
    screen: Screen,
    content: Content,
    at: Place,
    size: Size,
) -> Ink {
    match (screen, content) {
        (Screen::Off, _) => turned_off(at),
        (Screen::Smoking { .. }, _) => broken(at, size),
        (Screen::On, _) => match style {
            OfficeStyle::Startup => window_over_a_wall(at, size, content),
            OfficeStyle::Corporate => sheet_of_numbers(at, size),
            OfficeStyle::GamerStudio => hills_of_light(at, size),
        },
        (Screen::Lines { .. }, Content::Page) => page(at, size),
        (Screen::Lines { frame }, Content::Main) => code(at, size, i32::from(frame)),
    }
}

/// Dark glass, with the window of the room on it: a wide mark and a thin one.
fn turned_off((column, row): Place) -> Ink {
    match (column + row).rem_euclid(48) {
        8..=12 | 15 => Material::Night.shade(),
        _ => Material::Night.deep(),
    }
}

/// Torn lines, and a whole one across the middle.
fn broken((column, row): Place, (_, height): Size) -> Ink {
    let (band, inside) = (row / 4, row % 4);
    // Each line starts at another place, and its pieces are not of one size.
    let place = (column + band * 11 + band * band * 5).rem_euclid(19);
    let is_piece = matches!(place, 0..=6 | 9..=11 | 14);
    match inside {
        _ if row == height / 2 => Material::Coral.light(),
        1 if is_piece => Material::Coral.base(),
        2 if is_piece => Material::Coral.deep(),
        3 if (column * 5 + band * 3).rem_euclid(11) == 0 => Material::Night.light(),
        _ => Material::Night.deep(),
    }
}

/// Lines of code that go up. After the last frame comes the first one, without a jump: the program starts again there.
fn code((column, row): Place, (width, height): Size, frame: i32) -> Ink {
    const HEADER: i32 = 2;
    const FILES: i32 = 8;
    const LINES_OF_A_FRAME: i32 = 2;
    let night = Material::Night;
    if row < HEADER {
        // The first tab is the one in use.
        return match column {
            0..=9 if row == 0 => Material::Ocean.light(),
            0..=9 => night.base(),
            11..=18 => night.shade(),
            _ => night.deep(),
        };
    }
    if row == height - 1 {
        return if column < 4 {
            Material::Mint.base()
        } else {
            Material::Ocean.shade()
        };
    }
    let row = row - HEADER;
    // A wide screen has the files at the side, and a very wide one shows two of them.
    let (column, width) = if width < 40 {
        (column, width)
    } else if column < FILES {
        return file_list(column, row);
    } else {
        (column - FILES, width - FILES)
    };
    let part_width = if width < 40 { width } else { width / 2 };
    let (part, column) = (column / part_width, column % part_width);
    if part > 0 && column == 0 {
        return night.deep();
    }
    let line = row / 2 + frame * LINES_OF_A_FRAME + part * 3;
    if row % 2 == 0 {
        return night.base();
    }
    match column {
        1 => night.light(),
        0 | 2 => night.base(),
        _ => word_at(line, column - 4).map_or(night.base(), Material::base),
    }
}

fn file_list(column: i32, row: i32) -> Ink {
    let start = if row / 2 % 4 == 0 { 1 } else { 2 };
    let end = 5 + (row / 2 * 5).rem_euclid(3);
    let is_name = row % 2 == 1 && row < 16 && (start..end).contains(&column);
    match () {
        () if is_name && row == 5 => Material::Mist.shade(),
        () if is_name => Material::Night.light(),
        () => Material::Night.shade(),
    }
}

/// The color of the word at that column. The number of lines is the one of all the frames together, see [`code`].
fn word_at(line: i32, column: i32) -> Option<Material> {
    use Material::{CodeGreen, CodePink, Glow, Lavender, Mist};
    const LINES: [RowOfCode; 8] = [
        (0, &[(4, CodePink), (7, Mist), (2, Glow)]),
        (2, &[(3, CodePink), (5, CodeGreen), (4, Glow)]),
        (2, &[(6, CodeGreen), (8, CodeGreen)]),
        (4, &[(3, Lavender), (6, Mist), (3, Glow)]),
        (4, &[(9, CodeGreen), (3, CodePink)]),
        (6, &[(5, Glow), (7, Mist)]),
        (2, &[(3, CodePink), (4, Lavender)]),
        (0, &[(2, Mist)]),
    ];
    let (mut start, words) = cycle(&LINES, line);
    for (length, color) in words {
        if (start..start + length).contains(&column) {
            return Some(*color);
        }
        start += length + 1;
    }
    None
}

/// A bar with a menu, a picture with a hill under the sun, a title, a text and a button.
fn page((column, row): Place, (width, height): Size) -> Ink {
    let (half, low) = (width / 2, height * 2 / 3);
    let is_in_the_menu = row == 1 && column > half && column % 4 != 3 && column < width - 2;
    let in_the_text = half + 1..width - 2;
    let end_of_the_line = in_the_text.end - (row * 5).rem_euclid(4);
    match row {
        0..=2 if row == 1 && (1..4).contains(&column) => Material::Paper.light(),
        0..=2 if is_in_the_menu => Material::Mint.light(),
        2 => Material::Mint.shade(),
        0..=1 => Material::Mint.base(),
        _ if (4..low).contains(&row) && (2..half - 1).contains(&column) => {
            let hill = low - 2 - (column - 2) / 2;
            let is_sun = (5..8).contains(&row) && (half - 6..half - 3).contains(&column);
            match () {
                () if row > hill => Material::Mint.shade(),
                () if row == hill => Material::Mint.base(),
                () if is_sun => Material::Glow.light(),
                () => Material::Coral.base(),
            }
        }
        4 | 5 if (in_the_text.start..in_the_text.end - 2).contains(&column) => {
            Material::Denim.base()
        }
        _ if (7..low).contains(&row)
            && row % 2 == 1
            && (in_the_text.start..end_of_the_line).contains(&column) =>
        {
            Material::Fog.deep()
        }
        _ if (low + 2..height - 2).contains(&row) && (2..10).contains(&column) => {
            if row == low + 2 {
                Material::Tangerine.light()
            } else {
                Material::Tangerine.base()
            }
        }
        _ if row == low + 3 && (12..width - 3).contains(&column) => Material::Fog.deep(),
        _ if row == low + 1 => Material::Fog.light(),
        _ => Material::Paper.base(),
    }
}

/// At rest: a window with a text over a blue wall. The second screen has only the wall, and a calendar.
fn window_over_a_wall((column, row): Place, (width, height): Size, content: Content) -> Ink {
    if row >= height - 2 {
        let is_icon = column % 3 != 2 && (1..12).contains(&column);
        return match column / 3 {
            0 if is_icon => Material::Paper.light(),
            1 if is_icon => Material::Tangerine.base(),
            2 if is_icon => Material::Mint.base(),
            _ => Material::Ocean.deep(),
        };
    }
    let (across, down) = match content {
        Content::Main => (4..width - 6, 3..height - 5),
        Content::Page => (width - 12..width - 2, 3..12),
    };
    if across.contains(&column) && down.contains(&row) {
        let (inside, below) = (column - across.start, row - down.start);
        let last = across.end - across.start - 1;
        return match (content, below) {
            (Content::Main, 0 | 1) if below == 0 && last - inside < 5 && inside % 2 == 0 => {
                Material::Coral.base()
            }
            (Content::Main, 0 | 1) => Material::Paper.shade(),
            (Content::Page, 0 | 1) => Material::Coral.base(),
            (Content::Main, _) if below % 2 == 1 && (2..last - 1 - below % 5).contains(&inside) => {
                Material::Fog.shade()
            }
            (Content::Page, _)
                if below % 2 == 1 && inside % 2 == 1 && inside < last && below < 8 =>
            {
                Material::Fog.deep()
            }
            _ => Material::Paper.light(),
        };
    }
    // The shadow of the window, and a soft wave behind it.
    let is_below_it = (across.start + 1..=across.end).contains(&column)
        && (down.start + 1..=down.end).contains(&row);
    match column - row * 2 + (row * row) / 12 {
        _ if is_below_it => Material::Ocean.shade(),
        -4..=2 => Material::Ocean.light(),
        ..-20 => Material::Ocean.shade(),
        _ => Material::Ocean.base(),
    }
}

/// A sheet of numbers, with what they add up to in a small chart.
fn sheet_of_numbers((column, row): Place, (width, height): Size) -> Ink {
    const HEADER: i32 = 4;
    const CELL: (i32, i32) = (8, 3);
    let (fog, paper) = (Material::Fog, Material::Paper);
    let (left, top) = (width - 17, height - 12);
    if (left..width - 2).contains(&column) && (top..height - 2).contains(&row) {
        let (across, up) = (column - left, height - 4 - row);
        let is_edge = across == 0 || column == width - 3 || row == top || row == height - 3;
        let bar = cycle(&[3, 5, 4, 6], (across - 2).div_euclid(3));
        let is_bar = (2..13).contains(&across) && (across - 2) % 3 < 2 && (0..bar).contains(&up);
        return match () {
            () if is_edge => fog.deep(),
            () if is_bar && (5..8).contains(&across) => Material::Tangerine.base(),
            () if is_bar => Material::Ocean.base(),
            () => paper.light(),
        };
    }
    if row < HEADER {
        return match (row, column) {
            (1, 2..=6 | 9..=12 | 15..=20) => Material::Mint.light(),
            (3, _) if column % CELL.0 == 0 => fog.deep(),
            (3, _) => fog.shade(),
            _ => Material::Mint.shade(),
        };
    }
    if column < 3 {
        return if row % CELL.1 == 2 && column == 1 {
            fog.deep()
        } else {
            fog.shade()
        };
    }
    let (cell, inside) = ((column - 3) / CELL.0, (column - 3) % CELL.0);
    let (line, below) = ((row - HEADER) / CELL.1, (row - HEADER) % CELL.1);
    let digits = 3 + (cell * 5 + line * 3) % 3;
    let is_number = below == 1 && (CELL.0 - 1 - digits..CELL.0 - 1).contains(&inside);
    let is_marked = (cell * 3 + line * 2) % 7 == 0;
    match () {
        () if inside == CELL.0 - 1 || below == CELL.1 - 1 => fog.base(),
        () if is_number && cell == 0 => Material::Ocean.shade(),
        () if is_number => fog.line(),
        () if is_marked => Material::Ocean.light(),
        () => paper.base(),
    }
}

/// Hills of light under a sun with stripes, and a floor of lines that go to it.
fn hills_of_light((column, row): Place, (width, height): Size) -> Ink {
    let horizon = height * 2 / 3;
    let middle = width * 2 / 3;
    if row >= horizon {
        let near = row - horizon;
        let is_across = matches!(near, 0 | 2 | 5);
        let is_along = ((column - middle) * 4).rem_euclid(near * 6 + 14) < 4;
        return match () {
            () if near == 0 => Material::Magenta.light(),
            () if is_across || is_along => Material::Magenta.deep(),
            () => Material::Night.deep(),
        };
    }
    // From the top of a hill to that place. Below zero it is over the hill.
    let below_the_top = |peak: i32, high: i32| row - (horizon - high) - (column - peak).abs();
    let hills = [(5, 9), (14, 5), (22, 8), (width - 5, 8)];
    let hill = hills
        .into_iter()
        .map(|(peak, high)| (peak, below_the_top(peak, high)))
        .find(|(_, below)| *below >= 0);
    if let Some((peak, below)) = hill {
        return match below {
            0 => Material::Cyan.base(),
            _ if column < peak => Material::Cyan.shade(),
            _ => Material::Cyan.deep(),
        };
    }
    let (across, down) = (2 * (column - middle) + 1, 2 * (row - 9) + 1);
    let is_sun = across * across + down * down < 15 * 15;
    match () {
        () if is_sun && row > 8 && row % 2 == 0 => Material::Magenta.deep(),
        () if is_sun && row < 6 => Material::Magenta.light(),
        () if is_sun => Material::Magenta.base(),
        () if (column * 7 + row * 13).rem_euclid(53) == 0 => Material::Night.light(),
        () if row > horizon - 4 => Material::Abyss.shade(),
        () => Material::Night.base(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines go up by the same number in every frame, so the last one has to be followed by the first one.
    #[test]
    fn the_code_goes_up_without_a_jump_from_the_last_frame_to_the_first() {
        let frames = i32::from(Screen::LINES_FRAMES);
        for size in [(28, 21), (42, 27), (52, 23)] {
            let ink = |at, frame| code(at, size, frame);
            for (column, row) in (0..size.1).flat_map(|row| (0..size.0).map(move |x| (x, row))) {
                let at = (column, row);
                assert_eq!(ink(at, 0), ink(at, frames), "{size:?} {at:?}");
            }
        }
    }
}
