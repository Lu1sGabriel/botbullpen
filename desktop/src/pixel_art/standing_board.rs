//! A board on wheels, two tiles wide, with what the team thinks about.
//!
//! It has 64x32 pixels in each tile, as the desks.

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use super::shapes::{Art, add_outlined, canvas_for, cuboid, on_screen, paint_sides};
use crate::office_style::OfficeStyle;

/// The part that is written on, inside of its frame. A place on it is a column from the left and a row from the top.
const SURFACE: (i32, i32) = (60, 40);
const FRAME: i32 = 2;

pub(super) fn standing_board(style: OfficeStyle) -> Art {
    let metal = if style == OfficeStyle::Startup {
        Material::Steel
    } else {
        Material::Graphite
    };
    let panel = cuboid(-16..48, 0..4, 24..68);
    let mut board = canvas_for(-20..52, -14..16, 0..72);
    for a in [-11, 41] {
        foot_on_wheels(&mut board, a, metal);
    }
    let place_of = |a: i32, h: i32| (a - panel.a.start - FRAME, panel.h.end - FRAME - 1 - h);
    add_outlined(&mut board, |layer| {
        paint_sides(layer, &panel, [metal.light(), metal.base(), metal.shade()]);
        panel.paint_left(layer, |a, h| {
            let (column, row) = place_of(a, h);
            let is_surface = (0..SURFACE.0).contains(&column) && (0..SURFACE.1).contains(&row);
            Some(match style {
                // Its frame gets light on the upper and on the left side.
                _ if !is_surface && (column < 0 || row < 0) => metal.light(),
                _ if !is_surface => metal.shade(),
                OfficeStyle::Startup => notes_of_the_team(column, row),
                OfficeStyle::Corporate => numbers_of_the_company(column, row),
                OfficeStyle::GamerStudio if column == 0 || row == 0 => Material::Night.line(),
                OfficeStyle::GamerStudio => Material::Night.deep(),
            })
        });
    });
    tray_with_pens(&mut board, metal);
    if style != OfficeStyle::GamerStudio {
        return board.into();
    }
    // Black glass with pens of light: the map of a level.
    let mut light = board.another();
    panel.paint_left(&mut light, |a, h| {
        let (column, row) = place_of(a, h);
        map_of_a_level(column, row)
    });
    Art::with_glow(board, light)
}

/// From the farthest wheel to the closest one, with a column in the middle.
fn foot_on_wheels(board: &mut Canvas, a: i32, metal: Material) {
    for b in [-10, 11] {
        let (x, y) = on_screen(a, b, 0);
        add_outlined(board, |wheel| {
            wheel.fill(x - 1, y - 3, 3, 3, Material::Ebony.shade());
            wheel.set(x - 1, y - 3, Material::Ebony.light());
        });
    }
    let bar = cuboid(a - 1..a + 1, -12..13, 3..5);
    let column = cuboid(a - 1..a + 1, 0..2, 5..24);
    add_outlined(board, |layer| {
        for part in [&bar, &column] {
            paint_sides(layer, part, [metal.light(), metal.light(), metal.shade()]);
        }
    });
}

/// Below the board, before it.
fn tray_with_pens(board: &mut Canvas, metal: Material) {
    let tray: IsoBox = cuboid(0..32, 4..7, 24..26);
    add_outlined(board, |layer| tray.paint(layer, metal));
    for (a, color) in [
        (3, Material::Ocean),
        (10, Material::Coral),
        (17, Material::Mint),
    ] {
        let pen = cuboid(a..a + 5, 5..6, 26..27);
        pen.paint_left(board, |along, _| {
            Some(if along == a + 4 {
                Material::Ebony.base()
            } else {
                color.base()
            })
        });
        pen.paint_top(board, |_, _| Some(color.light()));
    }
    let eraser = cuboid(25..30, 4..7, 26..29);
    eraser.paint(board, Material::Ebony);
}

/// Paper of each color, with something written, and the drawing of what will be done.
fn notes_of_the_team(column: i32, row: i32) -> Ink {
    const NOTES: [(i32, i32, Material); 9] = [
        (4, 7, Material::Mustard),
        (14, 9, Material::CodePink),
        (24, 6, Material::Mint),
        (4, 18, Material::Mint),
        (15, 20, Material::Mustard),
        (44, 5, Material::Tangerine),
        (50, 17, Material::CodePink),
        (4, 29, Material::Tangerine),
        (14, 30, Material::Mint),
    ];
    let white = Material::Paper;
    for (left, top, color) in NOTES {
        let (x, y) = (column - left, row - top);
        if (0..8).contains(&x) && (0..8).contains(&y) {
            return match (x, y) {
                // One corner of the paper is no longer flat.
                (7, 7) => white.deep(),
                (6, 7) | (7, 6) => color.shade(),
                (_, 0) => color.light(),
                (1..=5, 3) | (1..=4, 5) => color.deep(),
                _ => color.base(),
            };
        }
        if (1..9).contains(&x) && y == 8 {
            return white.shade();
        }
    }
    if is_line_of_a_box((column, row), (30, 17), (12, 8))
        || is_line_of_a_box((column, row), (38, 29), (14, 8))
    {
        return Material::Ocean.shade();
    }
    match (column, row) {
        // From one box to the other.
        (36, 25..=33) | (36..=37, 33) | (35, 32) | (37, 32..=34) => Material::Coral.base(),
        (33..=38, 20) | (33..=36, 22) | (41..=48, 32) | (41..=46, 34) => Material::Ocean.light(),
        // The names of the columns.
        (4..=18 | 24..=34, 3) | (44..=54, 2) => Material::Charcoal.base(),
        // The board shines.
        _ if (column + row).rem_euclid(56) < 3 => white.light(),
        _ => white.base(),
    }
}

/// Bars that grow, a circle in parts, and a list of what is already done.
fn numbers_of_the_company(column: i32, row: i32) -> Ink {
    /// Where each bar is and how high.
    const BARS: [(i32, i32); 5] = [(7, 4), (12, 8), (17, 7), (22, 14), (27, 18)];
    let white = Material::Paper;
    let from_floor = 27 - row;
    for (left, height) in BARS {
        if (left..left + 3).contains(&column) && (0..height).contains(&from_floor) {
            return if column == left {
                Material::Ocean.light()
            } else if left == 27 {
                Material::Mint.shade()
            } else {
                Material::Ocean.shade()
            };
        }
    }
    // Doubled, for the middle to be between two pixels.
    let (x, y) = (2 * (column - 46) + 1, 2 * (row - 12) + 1);
    let distance = x * x + y * y;
    if distance < 290 {
        return match () {
            () if distance > 240 => Material::Charcoal.base(),
            () if x > 0 && y < 0 => Material::Coral.base(),
            () if x > 0 && y < x => Material::Mustard.base(),
            () => Material::Ocean.base(),
        };
    }
    match (column, row) {
        (4, 5..=28) | (4..=32, 28) => Material::Charcoal.base(),
        // The line that everybody wants to see.
        _ if (6..=27).contains(&column) && row == 29 - column => Material::Coral.base(),
        (37 | 40, 25 | 30 | 35) | (38, 27 | 32) => Material::Mint.shade(),
        (43..=55, 26 | 31) | (5..=20, 33) | (5..=27 | 43..=51, 36) => Material::Charcoal.light(),
        (4..=16, 2) => Material::Charcoal.base(),
        _ if (column + row).rem_euclid(56) < 3 => white.light(),
        _ => white.base(),
    }
}

/// Its upper left corner, its size, and the color of its light.
type Room = ((i32, i32), (i32, i32), Material);

/// Rooms with the way between them, what is in each one, and what to remember.
fn map_of_a_level(column: i32, row: i32) -> Option<Ink> {
    const ROOMS: [Room; 4] = [
        ((4, 5), (15, 11), Material::Cyan),
        ((37, 4), (17, 12), Material::Magenta),
        ((5, 23), (13, 11), Material::Glow),
        ((29, 24), (10, 8), Material::Cyan),
    ];
    let place = (column, row);
    for (corner, size, color) in ROOMS {
        if is_line_of_a_box(place, corner, size) {
            return Some(color.base());
        }
    }
    let is_way = matches!(
        place,
        (19..=27, 10)
            | (27, 10..=19)
            | (27..=45, 19)
            | (45, 16..=19)
            | (34, 19..=23)
            | (18..=28, 28)
    );
    if is_way && (column + row) % 3 != 0 {
        return Some(Material::Cyan.shade());
    }
    match place {
        // Who plays, a chest, and the one to be afraid of.
        (10..=12, 9..=11) => Some(Material::CodeGreen.base()),
        (9..=13, 28..=30) if row != 29 || column != 11 => Some(Material::Glow.shade()),
        (42 | 48, 7..=8) | (43..=47, 8..=11) if !matches!(place, (44 | 46, 9)) => {
            Some(Material::Magenta.shade())
        }
        (33 | 35, 27 | 29) | (34, 28) => Some(Material::Coral.base()),
        (44..=52, 25) | (44..=55, 28) | (44..=49, 31) => Some(Material::Cyan.shade()),
        (5..=17 | 20..=26, 37) => Some(Material::CodeGreen.shade()),
        _ => None,
    }
}

fn is_line_of_a_box((x, y): (i32, i32), corner: (i32, i32), size: (i32, i32)) -> bool {
    let (x, y) = (x - corner.0, y - corner.1);
    let is_part = (0..size.0).contains(&x) && (0..size.1).contains(&y);
    is_part && (x == 0 || y == 0 || x == size.0 - 1 || y == size.1 - 1)
}
