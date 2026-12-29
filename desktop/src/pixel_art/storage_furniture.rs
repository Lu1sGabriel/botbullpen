//! Where things are kept: a shelf of open cubes, a cabinet with drawers, and shelves with what was won.
//!
//! They have 64x32 pixels in each tile, as the desks.

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use super::plants::plant_on_a_shelf;
use super::shapes::{
    Art, Turn, add_box, add_grid, add_outlined, canvas_for, on_screen, paint_sides,
};
use crate::office_style::OfficeStyle;

pub(super) fn storage(style: OfficeStyle, turn: Turn) -> Art {
    match style {
        OfficeStyle::Startup => cubes(turn).into(),
        OfficeStyle::Corporate => filing_cabinet(turn).into(),
        OfficeStyle::GamerStudio => trophies(turn),
    }
}

fn sheet() -> Canvas {
    canvas_for(-16..16, -16..16, 0..80)
}

/// Two rows of open cubes, with baskets and books, and a plant on top.
fn cubes(turn: Turn) -> Canvas {
    const HEIGHT: i32 = 50;
    /// From one board to the next one, and how thick a board is.
    const CUBE: (i32, i32) = (13, 24);
    const BOARD: i32 = 2;
    let mut cubes = sheet();
    let shape = turn.cuboid(-14..14, -14..14, 0..HEIGHT);
    let wood = Material::Birch;
    add_outlined(&mut cubes, |cubes| {
        shape.paint(cubes, wood);
        shape.paint_top(cubes, |a, b| Some(top_of_wood(wood, (a, b), 14)));
        turn.paint_front(&shape, cubes, |along, h| {
            let (across, up) = (along % CUBE.0, h % CUBE.1);
            if across < BOARD || along >= 2 * CUBE.0 || up < BOARD || h >= 2 * CUBE.1 {
                // Its edge gets light at the top.
                let is_lit = up == 1 || h == HEIGHT - 1;
                return Some(if is_lit { wood.light() } else { wood.base() });
            }
            let cube = along / CUBE.0 + h / CUBE.1 * 2;
            Some(inside_a_cube(cube, across - BOARD, up - BOARD))
        });
        // Its closed side, of one board with a frame.
        turn.paint_flank(&shape, cubes, |along, h| {
            let from_edge = (along + 14).min(13 - along).min(h).min(HEIGHT - 1 - h);
            Some(match from_edge {
                0..=1 => wood.shade(),
                2 => wood.deep(),
                _ if is_grain(along, h) => wood.shade(),
                _ => wood.base(),
            })
        });
    });
    let (x, y) = on_screen(0, 0, HEIGHT);
    plant_on_a_shelf(&mut cubes, (x, y + 1));
    cubes
}

/// Short lines along the board.
fn is_grain(across: i32, along: i32) -> bool {
    across.rem_euclid(5) == 2 && (along + across * 3).rem_euclid(17) < 6
}

/// A plate of wood, that far from its middle to each side: the edges to who looks at it get light.
fn top_of_wood(wood: Material, (a, b): (i32, i32), half: i32) -> Ink {
    if a == half - 1 || b == half - 1 {
        wood.light()
    } else if is_grain(a, b) {
        wood.shade()
    } else {
        wood.base()
    }
}

/// Eleven pixels wide and 22 high. Two of them have a basket, and two have books.
fn inside_a_cube(cube: i32, across: i32, up: i32) -> Ink {
    let wood = Material::Birch;
    let empty = match up {
        // The board over it has a shadow.
        19.. => wood.line(),
        0 => wood.shade(),
        _ => Material::Walnut.deep(),
    };
    match cube {
        0 | 3 => {
            let color = if cube == 0 {
                Material::Tangerine
            } else {
                Material::Ocean
            };
            if across == 0 || across == 10 || up > 14 {
                return empty;
            }
            match (across, up) {
                (4..=6, 10..=11) => color.line(),
                (_, 13) => color.shade(),
                (4..=6, 9) | (_, 14) | (1, _) => color.light(),
                // It is woven.
                _ if (across + up / 2 * 2) % 4 == 0 => color.shade(),
                _ => color.base(),
            }
        }
        _ => {
            /// How wide each book is, its height and its color.
            const BOOKS: [[(i32, i32, Material); 4]; 2] = [
                [
                    (3, 17, Material::Chalk),
                    (2, 14, Material::Coral),
                    (3, 16, Material::Mint),
                    (2, 13, Material::Chalk),
                ],
                [
                    (2, 15, Material::Lime),
                    (3, 17, Material::Lime),
                    (2, 13, Material::Chalk),
                    (3, 15, Material::Mustard),
                ],
            ];
            let mut left = 0;
            for (width, height, color) in BOOKS[usize::from(cube == 2)] {
                if (left..left + width).contains(&across) {
                    return match up {
                        _ if up >= height => empty,
                        _ if up == height - 1 => color.light(),
                        // Its title.
                        _ if up == height - 4 || up == 3 => color.deep(),
                        _ if across == left + width - 1 => color.shade(),
                        _ => color.base(),
                    };
                }
                left += width;
            }
            empty
        }
    }
}

/// Three drawers of metal, each one with its label, and a folder on top.
fn filing_cabinet(turn: Turn) -> Canvas {
    const HEIGHT: i32 = 54;
    const DRAWER: i32 = 17;
    let mut cabinet = sheet();
    let shape = turn.cuboid(-14..12, -12..12, 0..HEIGHT);
    let metal = Material::Steel;
    add_outlined(&mut cabinet, |cabinet| {
        paint_sides(
            cabinet,
            &shape,
            [metal.light(), metal.base(), metal.shade()],
        );
        turn.paint_front(&shape, cabinet, |along, h| {
            Some(if h < 3 {
                metal.deep()
            } else {
                front_of_a_drawer((along, (h - 3) % DRAWER), (h - 3) / DRAWER == 2)
            })
        });
        turn.paint_flank(&shape, cabinet, |along, h| {
            Some(match (along, h) {
                (_, 0..=2) => metal.deep(),
                (_, _) if h == HEIGHT - 1 => metal.light(),
                // Slits for the air.
                (-4..=3, 42 | 45 | 48) => metal.deep(),
                (-4..=3, 41 | 44 | 47) => metal.light(),
                _ => metal.base(),
            })
        });
    });
    // A folder with papers that stick out of it, and one more over it.
    let folder = turn.cuboid(-10..4, -8..6, HEIGHT..HEIGHT + 2);
    add_box(&mut cabinet, &folder, Material::Mustard);
    let papers = turn.cuboid(-9..3, -6..7, HEIGHT + 2..HEIGHT + 4);
    add_outlined(&mut cabinet, |layer| {
        papers.paint(layer, Material::Paper);
        papers.paint_top(layer, |a, b| {
            let (along, row) = if turn.looks_along_a() { (b, a) } else { (a, b) };
            let is_line = row.rem_euclid(3) == 0 && (-4..5).contains(&along);
            Some(if is_line {
                Material::Paper.shade()
            } else {
                Material::Paper.light()
            })
        });
    });
    cabinet
}

/// 24 pixels wide and 17 high.
fn front_of_a_drawer((along, up): (i32, i32), has_a_lock: bool) -> Ink {
    let metal = Material::Steel;
    let is_middle = (7..17).contains(&along);
    match up {
        0 => metal.line(),
        1 => metal.shade(),
        16 => metal.light(),
        _ if along == 0 => metal.light(),
        _ if along == 23 => metal.shade(),
        14 if has_a_lock && (20..22).contains(&along) => Material::Graphite.base(),
        13 if has_a_lock && (20..22).contains(&along) => Material::Graphite.line(),
        // What is in it.
        10..=13 if (9..15).contains(&along) => match (along, up) {
            (9 | 14, _) | (_, 10 | 13) => metal.deep(),
            _ => Material::Paper.light(),
        },
        // The handle, and the shadow of it.
        7 if is_middle => Material::Fog.light(),
        6 if is_middle => Material::Fog.shade(),
        4..=5 if is_middle => metal.line(),
        _ => metal.base(),
    }
}

/// Of each letter: what was won, and toys. Not of any game that exists.
const CUP: [&str; 10] = [
    "mmmmmmmm", "m.mmmm.m", "m.mmmm.m", "mmmmmmmm", "..mmmm..", "...mm...", "...mm...", "..mmmm..",
    "..eeee..", "..eeee..",
];
const ROBOT: [&str; 10] = [
    "...e....", ".pppppp.", ".pccpcc.", ".pppppp.", "...ee...", "pppppppp", "p.pppp.p", "..pppp..",
    "..p..p..", ".pp..pp.",
];
const ROCKET: [&str; 10] = [
    "...rr...", "..rrrr..", "..pppp..", "..pccp..", "..pccp..", "..pppp..", ".rppppr.", ".rppppr.",
    ".r.mm.r.", "..eeee..",
];
const CRYSTAL: [&str; 10] = [
    "...gg...", "..gggg..", "..gggg..", ".gggggg.", ".gggggg.", "..gggg..", "..gggg..", "...gg...",
    "..eeee..", ".eeeeee.",
];

const HEIGHT_OF_THE_TROPHIES: i32 = 64;
/// From one shelf of them to the next one.
const SHELF: i32 = 20;

/// Open shelves with cups that were won and small toys, with a strip of light at each one.
fn trophies(turn: Turn) -> Art {
    /// How high each one is, where along the shelf, and its picture.
    const THINGS: [(i32, i32, &[&str; 10]); 6] = [
        (3, 5, &CUP),
        (3, -6, &ROBOT),
        (23, 6, &ROCKET),
        (23, -5, &CUP),
        (43, 5, &CRYSTAL),
        (43, -6, &ROBOT),
    ];
    let mut shelf = sheet();
    let shape = turn.cuboid(-12..12, -14..14, 0..HEIGHT_OF_THE_TROPHIES);
    shelves(&mut shelf, turn, &shape);
    for (h, side, picture) in THINGS {
        let (a, b) = turn.point(11, side);
        let (x, y) = on_screen(a, b, h);
        add_grid(&mut shelf, picture, (x - 4, y - 9), |letter| {
            Some(match letter {
                'm' => Material::Mustard.base(),
                'p' => Material::Pearl.base(),
                'c' => Material::Cyan.shade(),
                'r' => Material::Coral.base(),
                'g' => Material::Mint.base(),
                'e' => Material::Ebony.base(),
                _ => return None,
            })
        });
    }
    let mut light = shelf.another();
    turn.light_front(&shape, &mut light, |along, h| {
        if !(2..26).contains(&along) || h < SHELF {
            return None;
        }
        match h % SHELF {
            1 => Some(Material::Cyan.base()),
            0 => Some(Material::Cyan.shade()),
            _ => None,
        }
    });
    Art::with_glow(shelf, light)
}

fn shelves(shelf: &mut Canvas, turn: Turn, shape: &IsoBox) {
    const HEIGHT: i32 = HEIGHT_OF_THE_TROPHIES;
    let foam = Material::Foam;
    add_outlined(shelf, |shelf| {
        shape.paint(shelf, foam);
        shape.paint_top(shelf, |a, b| {
            let far = shape.a.start.max(shape.b.start);
            let is_edge = a == shape.a.end - 1 || b == shape.b.end - 1 || a.min(b) == far;
            Some(if is_edge { foam.light() } else { foam.base() })
        });
        turn.paint_front(shape, shelf, |along, h| {
            let up = h % SHELF;
            let is_side = !(2..26).contains(&along);
            Some(match up {
                _ if h >= HEIGHT - 4 || is_side => foam.light(),
                0..=2 => foam.light(),
                // The light of the strip on the wall behind it.
                16.. => foam.shade(),
                13..=15 => foam.deep(),
                _ => foam.line(),
            })
        });
        turn.paint_flank(shape, shelf, |along, h| {
            Some(match (along, h) {
                // A sticker: a bolt of light.
                (-5..=3, 34..=46) => bolt(along + 5, h - 34).unwrap_or(foam.base()),
                (_, 0..=2) => foam.deep(),
                (_, _) if h == HEIGHT - 1 => foam.light(),
                (-10 | 9, 3..=60) | (_, 3 | 60) => foam.shade(),
                _ => foam.base(),
            })
        });
    });
}

/// Nine pixels wide and thirteen high, from its lower end.
fn bolt(across: i32, up: i32) -> Option<Ink> {
    const BOLT: [&[u8; 9]; 13] = [
        b"....####.",
        b"...####..",
        b"...####..",
        b"..####...",
        b"..#######",
        b".#######.",
        b"#######..",
        b"...####..",
        b"...###...",
        b"..###....",
        b"..##.....",
        b".##......",
        b".#.......",
    ];
    let row = BOLT.get(usize::try_from(12 - up).ok()?)?;
    let letter = row.get(usize::try_from(across).ok()?)?;
    (*letter == b'#').then(|| Material::Glow.shade())
}
