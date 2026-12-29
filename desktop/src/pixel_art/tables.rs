//! The tables that everybody uses: the long one for meetings, the round one, and the one before the sofa.
//!
//! They have 64x32 pixels in each tile, as the desks.

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::kitchen::cup;
use super::palette::{Ink, Material, Tone};
use super::shapes::{
    Art, add_grid, add_outlined, canvas_for, cuboid, darken_below, from_the_edge, is_in_the_round,
    light_across, on_screen, paint_turned,
};
use crate::office_style::OfficeStyle;

/// How high the long table is, where people have their hands.
const TOP: i32 = 28;
/// Three tiles long, and a little wider than one.
const LONG: (i32, i32) = (-14, 76);
const WIDE: (i32, i32) = (-28, 26);

/// With what somebody left on it.
pub(super) fn meeting_table(style: OfficeStyle) -> Art {
    let plate = long_plate();
    let (wood, metal) = match style {
        OfficeStyle::Startup => (Material::Birch, Material::Ebony),
        OfficeStyle::Corporate => (Material::Espresso, Material::Steel),
        OfficeStyle::GamerStudio => (Material::Foam, Material::Ebony),
    };
    let mut table = canvas_for(plate.a.clone(), plate.b.clone(), 0..48);
    if style == OfficeStyle::Startup {
        for a in [-4, LONG.1 - 10] {
            trestle(&mut table, a, metal);
        }
    } else {
        for a in [0, LONG.1 - 16] {
            leg_of_metal(&mut table, a, metal);
        }
    }
    add_outlined(&mut table, |layer| {
        plate.paint_top(layer, |a, b| {
            is_part_of_the_plate(a, b).then(|| surface_of_the_plate(style, wood, &plate, (a, b)))
        });
        plate.paint_left(layer, |a, h| {
            is_part_of_the_plate(a, WIDE.1 - 1).then(|| edge_of_the_plate(wood, h))
        });
        plate.paint_right(layer, |b, h| {
            let is_part = is_part_of_the_plate(LONG.1 - 1, b);
            is_part.then(|| edge_of_the_plate(wood, h).darker())
        });
        corners_of_the_plate(layer, wood);
    });
    lay_what_somebody_left(&mut table, style);
    if style != OfficeStyle::GamerStudio {
        return table.into();
    }
    let mut light = table.another();
    let is_line = |h: i32| h == TOP - 2 || h == TOP - 3;
    plate.paint_left(&mut light, |a, h| {
        let is_seen = is_line(h) && is_part_of_the_plate(a, WIDE.1 - 1);
        is_seen.then(|| Material::Cyan.base())
    });
    plate.paint_right(&mut light, |b, h| {
        let is_seen = is_line(h) && is_part_of_the_plate(LONG.1 - 1, b);
        is_seen.then(|| Material::Magenta.base())
    });
    Art::with_glow(table, light)
}

fn long_plate() -> IsoBox {
    cuboid(LONG.0..LONG.1, WIDE.0..WIDE.1, TOP - 4..TOP)
}

/// The last row of its top in that column, with the line around it.
pub(super) fn end_of_the_long_table(x: i32) -> i32 {
    let is_cut = (x - LONG.1 + WIDE.1).abs() <= CUT;
    let last = if is_cut {
        end_of_the_cut_corner()
    } else {
        long_plate().lowest_row_at(x)
    };
    last + 1
}

/// The last row of the side that goes across the screen.
fn end_of_the_cut_corner() -> i32 {
    (LONG.1 + WIDE.1 - CUT).div_euclid(2) - TOP + 4
}

fn lay_what_somebody_left(table: &mut Canvas, style: OfficeStyle) {
    match style {
        OfficeStyle::Startup => {
            sheets(table, (2, 6));
            fruit(table, (24, -10));
            closed_laptop(table, (40, 2));
            notebook(table, (62, -12), Material::Mustard);
            place_a_cup(table, (46, -19), Material::Coral);
        }
        OfficeStyle::Corporate => {
            for place in [(2, -16), (48, -16), (8, 7), (56, 7)] {
                sheets(table, place);
            }
            telephone_for_everybody(table, (37, -1));
            place_a_cup(table, (30, -18), Material::Paper);
        }
        OfficeStyle::GamerStudio => game_on_the_table(table),
    }
}

/// Its corners are cut.
const CUT: i32 = 6;

fn is_part_of_the_plate(a: i32, b: i32) -> bool {
    from_the_corners(a, b) >= CUT
}

fn from_the_corners(a: i32, b: i32) -> i32 {
    (a - LONG.0).min(LONG.1 - 1 - a) + (b - WIDE.0).min(WIDE.1 - 1 - b)
}

fn surface_of_the_plate(
    style: OfficeStyle,
    wood: Material,
    plate: &IsoBox,
    (a, b): (i32, i32),
) -> Ink {
    let is_closer_edge = a == LONG.1 - 1 || b == WIDE.1 - 1;
    let is_cut_edge = from_the_corners(a, b) <= CUT + 1 && (a > 40 || b > 0);
    let from_edge = from_the_edge(plate, (a, b), 0);
    let board = (b - WIDE.0).div_euclid(9);
    let is_grain = (a + board * 29).rem_euclid(43) < 14 && (b - WIDE.0) % 9 == 4;
    match style {
        _ if is_closer_edge || is_cut_edge => wood.light(),
        // Long boards side by side.
        OfficeStyle::Startup if (b - WIDE.0) % 9 == 8 || is_grain => wood.shade(),
        // A thin line of another wood, and what the lamps leave on the polish.
        OfficeStyle::Corporate if from_edge == Some(5) => wood.light(),
        OfficeStyle::Corporate if is_grain => wood.shade(),
        OfficeStyle::GamerStudio if from_edge == Some(4) => wood.shade(),
        _ => wood.base(),
    }
}

fn edge_of_the_plate(wood: Material, h: i32) -> Ink {
    match TOP - 1 - h {
        0 => wood.base(),
        3 => wood.deep(),
        _ => wood.shade(),
    }
}

/// Where a corner is cut, the side of the plate goes across the screen.
fn corners_of_the_plate(layer: &mut Canvas, wood: Material) {
    for x in LONG.1 - WIDE.1 - CUT..=LONG.1 - WIDE.1 + CUT {
        let bottom = end_of_the_cut_corner() - 4;
        for down in 0..=4 {
            if layer.get(x, bottom + down).is_none() {
                layer.set(
                    x,
                    bottom + down,
                    edge_of_the_plate(wood, TOP - 1 - down.min(3)),
                );
            }
        }
    }
}

/// Two legs that lean on each other, with a bar between them.
fn trestle(table: &mut Canvas, a: i32, metal: Material) {
    const HEIGHT: i32 = TOP - 4;
    add_outlined(table, |layer| {
        for side in [-1, 1] {
            for h in 0..HEIGHT {
                let b = side * (15 - h / 3);
                let part = cuboid(a..a + 3, b - 1..b + 1, h..h + 1);
                part.paint_right(layer, |_, _| Some(metal.shade()));
                part.paint_left(layer, |_, _| Some(metal.light()));
            }
        }
        let bar = cuboid(a..a + 2, -11..11, 8..10);
        bar.paint_right(layer, |_, h| {
            Some(if h == 9 { metal.base() } else { metal.shade() })
        });
    });
}

fn leg_of_metal(table: &mut Canvas, a: i32, metal: Material) {
    let foot = cuboid(a..a + 12, -10..12, 0..4);
    let column = cuboid(a + 4..a + 8, -4..6, 4..TOP - 4);
    add_outlined(table, |layer| {
        foot.paint(layer, metal);
        darken_below(layer, &cuboid(a + 6..a + 12, -4..8, 4..4));
    });
    add_outlined(table, |layer| {
        column.paint(layer, metal);
        column.paint_left(layer, |along, _| {
            Some(if along == a + 4 {
                metal.light()
            } else {
                metal.base()
            })
        });
        column.paint_right(layer, |b, _| {
            Some(if b == 5 { metal.base() } else { metal.shade() })
        });
    });
}

/// Something flat on the table, with what it darkens there.
fn lay(table: &mut Canvas, shape: &IsoBox, draw: impl FnOnce(&mut Canvas)) {
    let shadow = cuboid(
        shape.a.start + 1..shape.a.end + 3,
        shape.b.start..shape.b.end + 1,
        shape.h.start..shape.h.start,
    );
    darken_below(table, &shadow);
    add_outlined(table, draw);
}

/// Two sheets, one a little away from the other, and a pen.
fn sheets(table: &mut Canvas, (a, b): (i32, i32)) {
    let paper = Material::Paper;
    let below = cuboid(a - 1..a + 12, b + 2..b + 11, TOP..TOP);
    lay(table, &below, |layer| {
        below.paint_top(layer, |_, _| Some(paper.base()));
    });
    let above = cuboid(a..a + 13, b..b + 9, TOP..TOP + 1);
    add_outlined(table, |layer| {
        above.paint(layer, paper);
        above.paint_top(layer, |along, across| {
            let (column, row) = (along - a, across - b);
            let is_title = row == 1 && (1..6).contains(&column);
            let is_text = row % 2 == 1 && row > 2 && (1..12 - row % 4).contains(&column);
            Some(match () {
                () if is_title => Material::Ocean.shade(),
                () if is_text => paper.deep(),
                () => paper.light(),
            })
        });
    });
    let pen = cuboid(a + 2..a + 11, b + 17..b + 18, TOP..TOP + 1);
    pen.paint_top(table, |along, _| {
        Some(if along > a + 8 {
            Material::Steel.light()
        } else {
            Material::Ocean.shade()
        })
    });
    pen.paint_left(table, |_, _| Some(Material::Ocean.deep()));
}

fn closed_laptop(table: &mut Canvas, (a, b): (i32, i32)) {
    let metal = Material::Steel;
    let shape = cuboid(a..a + 18, b..b + 14, TOP..TOP + 2);
    lay(table, &shape, |layer| {
        shape.paint(layer, metal);
        shape.paint_top(layer, |along, across| {
            let (x, y) = (along - a - 9, across - b - 7);
            let from_edge = from_the_edge(&shape, (along, across), 0)?;
            Some(match () {
                () if x * x + y * y < 5 => metal.light(),
                // What somebody stuck on it.
                () if (4..8).contains(&x) && (1..5).contains(&y) => Material::Coral.base(),
                () if from_edge == 0 && (along > a + 15 || across > b + 11) => metal.light(),
                () => metal.base(),
            })
        });
    });
}

/// Closed, with a band around it and a mark between the pages.
fn notebook(table: &mut Canvas, (a, b): (i32, i32), color: Material) {
    let shape = cuboid(a..a + 10, b..b + 9, TOP..TOP + 3);
    lay(table, &shape, |layer| {
        shape.paint(layer, color);
        shape.paint_top(layer, |along, _| {
            Some(match along - a {
                7 => Material::Ebony.base(),
                0 => color.shade(),
                9 => color.light(),
                _ => color.base(),
            })
        });
        shape.paint_left(layer, |_, h| {
            Some(if h == TOP + 1 {
                Material::Paper.base()
            } else {
                color.shade()
            })
        });
    });
    let (x, y) = on_screen(a + 4, b + 9, TOP);
    table.fill(x, y, 2, 3, Material::Coral.shade());
}

fn place_a_cup(table: &mut Canvas, (a, b): (i32, i32), color: Material) {
    darken_below(table, &cuboid(a - 1..a + 6, b - 2..b + 4, TOP..TOP));
    cup(table, on_screen(a, b, TOP), color);
}

/// Oranges, an apple and a lime in a bowl.
fn fruit(table: &mut Canvas, (a, b): (i32, i32)) {
    /// Where each one is from the middle of the bowl, and its color. The closest one is last.
    const FRUIT: [((i32, i32), Material); 5] = [
        ((-6, -14), Material::Tangerine),
        ((0, -16), Material::Coral),
        ((5, -13), Material::Tangerine),
        ((-3, -12), Material::Lime),
        ((2, -11), Material::Tangerine),
    ];
    const ROUND: [&str; 6] = [".cccc.", "cccccc", "cccccc", "cccccc", "cccccc", ".cccc."];
    let (x, y) = on_screen(a, b, TOP);
    darken_below(table, &cuboid(a - 6..a + 11, b - 7..b + 8, TOP..TOP));
    for ((across, up), color) in FRUIT {
        add_outlined(table, |layer| {
            add_grid(layer, &ROUND, (x + across - 2, y + up), |_| {
                Some(color.base())
            });
            layer.set(x + across - 1, y + up + 1, color.light());
        });
    }
    let white = Material::Chalk;
    add_outlined(table, |bowl| {
        for h in 0..8 {
            let half: i32 = 5 + h * 5 / 7;
            for across in -half..half {
                // Only its closer side is before what is in it.
                let down = (half * half - across * across).max(0).isqrt() / 2;
                let tone = light_across(across, half);
                let ink = match h {
                    7 => white.light(),
                    4 => Material::Ocean.with(tone),
                    _ => white.with(tone),
                };
                bowl.set(x + across, y + down - h, ink);
                if h == 0 {
                    bowl.set(x + across, y + down - 1, white.with(tone));
                }
            }
        }
    });
}

/// With three ends that hear, for somebody who is far away.
fn telephone_for_everybody(table: &mut Canvas, (a, b): (i32, i32)) {
    let (dark, metal) = (Material::Ebony, Material::Steel);
    let (x, y) = on_screen(a, b, TOP);
    darken_below(table, &cuboid(a - 8..a + 12, b - 9..b + 10, TOP..TOP));
    add_outlined(table, |layer| {
        for (across, down) in [(0, -4), (-9, 2), (9, 2)] {
            paint_turned(
                layer,
                (x + across, y + down),
                0..3,
                |_| 5,
                |_, tone| dark.with(tone),
                |across, down| {
                    // Small holes, for the voice.
                    let is_hole = across.rem_euclid(2) == 0 && down.rem_euclid(2) == 0;
                    if is_hole { dark.line() } else { dark.base() }
                },
            );
        }
        paint_turned(
            layer,
            (x, y),
            0..5,
            |_| 7,
            |_, tone| dark.with(tone),
            |across, down| match (across, down) {
                (-3..=2, -2..=-1) => Material::Mint.base(),
                (-3 | -1 | 1, 1) => metal.light(),
                _ => dark.shade(),
            },
        );
    });
}

/// A board with pieces, cards and a control. Nothing of it is of a game that exists.
fn game_on_the_table(table: &mut Canvas) {
    board_with_pieces(table);
    cards(table);
    control(table, (66, -10));
}

fn board_with_pieces(table: &mut Canvas) {
    let pearl = Material::Pearl;
    let board = cuboid(24..52, -11..13, TOP..TOP + 1);
    lay(table, &board, |layer| {
        board.paint(layer, Material::Abyss);
        board.paint_top(layer, |a, b| {
            let (column, row) = (a - 26, b + 9);
            if !(0..24).contains(&column) || !(0..20).contains(&row) {
                return Some(Material::Abyss.light());
            }
            let is_light = (column / 4 + row / 4) % 2 == 0;
            Some(if is_light {
                pearl.shade()
            } else {
                Material::Magenta.shade()
            })
        });
    });
    for (a, b, color) in [
        (32, -5, Material::Cyan),
        (44, 3, Material::Glow),
        (32, 7, Material::Cyan),
        (40, -5, Material::Glow),
    ] {
        let (x, y) = on_screen(a, b, TOP + 1);
        add_outlined(table, |piece| {
            piece.fill(x - 2, y - 2, 4, 2, color.shade());
            piece.fill(x - 1, y - 5, 2, 3, color.base());
            piece.fill(x - 1, y - 7, 2, 2, color.light());
        });
    }
}

/// Three in a row, and what is left of the others.
fn cards(table: &mut Canvas) {
    let pearl = Material::Pearl;
    let cards = [
        (-20, Material::Coral),
        (-14, Material::Cyan),
        (-8, Material::Magenta),
    ];
    for (number, (b, color)) in (0..).zip(cards) {
        let card = cuboid(4 + number..11 + number, b..b + 5, TOP..TOP);
        lay(table, &card, |layer| {
            card.paint_top(layer, |a, across| {
                let is_mark =
                    (2..=3).contains(&(a - 5 - number)) && (1..=3).contains(&(across - b));
                Some(if is_mark {
                    color.shade()
                } else {
                    pearl.light()
                })
            });
        });
    }
    let others = cuboid(6..14, 6..13, TOP..TOP + 4);
    lay(table, &others, |layer| {
        others.paint(layer, Material::Magenta);
        others.paint_left(layer, |_, h| {
            Some(if h % 2 == 0 {
                pearl.shade()
            } else {
                pearl.base()
            })
        });
        others.paint_right(layer, |_, h| {
            Some(if h % 2 == 0 {
                pearl.deep()
            } else {
                pearl.shade()
            })
        });
    });
}

fn control(table: &mut Canvas, (a, b): (i32, i32)) {
    const CONTROL: [&str; 9] = [
        "...pppppppp...",
        ".pppppppppppp.",
        "pppkppppppcppp",
        "ppkkkppppmpgpp",
        "pppkppddppyppp",
        "pppppppppppppp",
        "ppppp....ppppp",
        "pppp......pppp",
        ".pp........pp.",
    ];
    let (x, y) = on_screen(a, b, TOP);
    darken_below(table, &cuboid(a - 6..a + 9, b - 6..b + 8, TOP..TOP));
    add_grid(table, &CONTROL, (x - 7, y - 5), |letter| {
        Some(match letter {
            'k' | 'd' => Material::Ebony.shade(),
            'c' => Material::Cyan.shade(),
            'm' => Material::Magenta.shade(),
            'g' => Material::Mint.shade(),
            'y' => Material::Glow.shade(),
            _ => Material::Pearl.base(),
        })
    });
}

const HEIGHT_OF_THE_ROUND_TABLE: i32 = 19;
const HALF_OF_THE_ROUND_TABLE: i32 = 15;

/// The last row of its top in that column, with the line around it. Beside it, as at its side.
pub(super) fn end_of_the_round_table(x: i32) -> i32 {
    let half = HALF_OF_THE_ROUND_TABLE;
    let deep = (0..half)
        .take_while(|down| is_in_the_round((x, *down), half))
        .count();
    // The first row below the round, three pixels lower.
    i32::try_from(deep).unwrap_or(half) - HEIGHT_OF_THE_ROUND_TABLE + 3
}

/// On one leg, with a cup on it.
pub(super) fn round_table(style: OfficeStyle) -> Canvas {
    const HEIGHT: i32 = HEIGHT_OF_THE_ROUND_TABLE;
    const HALF: i32 = HALF_OF_THE_ROUND_TABLE;
    let (top, edge, metal) = match style {
        OfficeStyle::Startup => (Material::Chalk, Material::Birch, Material::Ebony),
        OfficeStyle::Corporate => (Material::Fog, Material::Steel, Material::Steel),
        OfficeStyle::GamerStudio => (Material::Pearl, Material::Foam, Material::Ebony),
    };
    let mut table = canvas_for(-16..16, -16..16, 0..40);
    add_outlined(&mut table, |foot| {
        paint_turned(
            foot,
            (0, 0),
            0..3,
            |h| 9 - h,
            |_, tone| metal.with(tone),
            |across, _| metal.with(light_across(across, 8)),
        );
        foot.fill(-2, -HEIGHT, 4, HEIGHT, metal.base());
        foot.fill(-1, -HEIGHT, 1, HEIGHT, metal.light());
        foot.fill(1, -HEIGHT, 1, HEIGHT, metal.shade());
    });
    add_outlined(&mut table, |plate| {
        paint_turned(
            plate,
            (0, 0),
            HEIGHT - 3..HEIGHT,
            |_| HALF,
            |_, tone| edge.with(tone),
            |across, down| match () {
                () if !is_in_the_round((across, down), HALF - 1) => top.light(),
                // What the cup darkens.
                () if (-2..7).contains(&across) && (-1..4).contains(&down) => top.shade(),
                () => top.base(),
            },
        );
    });
    let y = 1 - HEIGHT;
    add_outlined(&mut table, |plate| {
        for (across, down) in plate.positions() {
            if is_in_the_round((across, down - y), 6) {
                plate.set(across, down, Material::Paper.with(Tone::Light));
            }
        }
    });
    cup(&mut table, (-1, y), Material::Coral);
    // Something sweet, already bitten.
    table.fill(-10, y - 2, 3, 2, Material::Oak.base());
    table.set(-10, y - 2, Material::Leather.base());
    table.fill(-10, y, 2, 1, Material::Oak.deep());
    table
}

/// Before a sofa. In the studio of games it is a low cabinet with the game on its top, for two who sit.
pub(super) fn low_table(style: OfficeStyle) -> Art {
    if style == OfficeStyle::GamerStudio {
        low_arcade()
    } else {
        round_table(style).into()
    }
}

fn low_arcade() -> Art {
    const HEIGHT: i32 = 24;
    let shape = cuboid(-14..14, -16..16, 0..HEIGHT);
    let mut cabinet = canvas_for(shape.a.clone(), shape.b.clone(), shape.h.clone());
    body_of_the_arcade(&mut cabinet, &shape);
    let mut light = cabinet.another();
    light_of_the_arcade(&mut light, &shape);
    for (a, b) in [(-13, 5), (12, -6)] {
        let (x, y) = on_screen(a, b, HEIGHT);
        let mut stick = cabinet.another();
        stick.fill(x, y - 3, 1, 3, Material::Steel.light());
        stick.fill(x - 1, y - 6, 3, 3, Material::Coral.shade());
        stick.set(x - 1, y - 6, Material::Coral.light());
        stick.outline();
        cabinet.put(&stick, false);
        light.cut_out(&stick);
    }
    Art::with_glow(cabinet, light)
}

fn body_of_the_arcade(cabinet: &mut Canvas, shape: &IsoBox) {
    let foam = Material::Foam;
    add_outlined(cabinet, |cabinet| {
        shape.paint(cabinet, foam);
        shape.paint_top(cabinet, |a, b| {
            let is_edge = a == shape.a.end - 1 || b == shape.b.end - 1;
            Some(if is_edge { foam.light() } else { foam.base() })
        });
        shape.paint_left(cabinet, |a, h| {
            Some(match (a, h) {
                (_, 0..=1) => foam.line(),
                // The door for the coins.
                (3..=4, 14..=16) => Material::Steel.light(),
                (-10 | 9, 6..=18) | (-10..=9, 6 | 18) => foam.deep(),
                (-14, _) | (_, 23) => foam.light(),
                (-9..=8, 7..=17) => foam.shade(),
                _ => foam.base(),
            })
        });
        shape.paint_right(cabinet, |b, h| {
            let is_slit = (-6..=5).contains(&b) && matches!(h, 9 | 12 | 15);
            Some(match h {
                0..=1 => foam.line(),
                _ if is_slit => foam.line(),
                23 => foam.base(),
                _ => foam.shade(),
            })
        });
    });
}

/// The game, its buttons, and a line of light above the floor.
fn light_of_the_arcade(light: &mut Canvas, shape: &IsoBox) {
    shape.paint_left(light, |_, h| match h {
        2..=3 => Some(Material::Cyan.base()),
        4 => Some(Material::CyanLight.deep()),
        _ => None,
    });
    shape.paint_right(light, |_, h| match h {
        2..=3 => Some(Material::Magenta.base()),
        4 => Some(Material::MagentaLight.deep()),
        _ => None,
    });
    // The controls are at the two ends, one for each player.
    shape.paint_top(light, |a, b| {
        if (-10..10).contains(&a) && (-13..13).contains(&b) {
            return Some(game_on_the_top(a + 10, b + 13));
        }
        match (a, b) {
            (-13..=-12, -6..=-5) | (11..=12, 4..=5) => Some(Material::Coral.base()),
            (-13..=-12, -2..=-1) | (11..=12, 0..=1) => Some(Material::Glow.base()),
            _ => None,
        }
    });
}

/// Two paddles, a ball, and stars between them. 20 by 26 pixels.
fn game_on_the_top(a: i32, b: i32) -> Ink {
    match (a, b) {
        (0 | 19, _) | (_, 0 | 25) => Material::Magenta.base(),
        (2..=3, 8..=14) | (16..=17, 11..=17) => Material::Paper.light(),
        (12..=13, 8..=9) => Material::Glow.light(),
        // The way that it came.
        (8, 5) | (10, 7) => Material::Glow.deep(),
        (9..=10, _) if b % 4 < 2 => Material::Cyan.shade(),
        _ if (a * 7 + b * 11) % 37 == 0 => Material::Night.light(),
        _ => Material::Night.shade(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::PAIR;
    use super::super::desks::DESK_HEIGHT;
    use super::*;

    /// Whoever sits there has the edge before the legs: nothing may be over it.
    #[test]
    fn nothing_on_the_long_table_hangs_over_its_front_edges() {
        let (last_a, last_b) = (LONG.1 - 1, WIDE.1 - 1);
        // The lowest pixel of the top in that column: of its right edge, or of its left one.
        let edge_at = |x: i32| on_screen(last_a.min(x + last_b), last_b.min(last_a - x), TOP).1;
        for style in OfficeStyle::ALL {
            let mut things = canvas_for(LONG.0..LONG.1, WIDE.0..WIDE.1, 0..48);
            lay_what_somebody_left(&mut things, style);
            for (x, y) in things.positions() {
                let is_seen = things.get(x, y).is_some();
                assert!(!is_seen || y <= edge_at(x), "{style:?}: {x}, {y}");
            }
        }
    }

    /// Who sits at it holds the hands as at a desk.
    #[test]
    fn the_long_table_is_as_high_as_the_hands() {
        let below_the_desks = DESK_HEIGHT * PAIR - TOP;
        assert!((0..=2).contains(&below_the_desks), "{below_the_desks}");
        for style in OfficeStyle::ALL {
            let table = meeting_table(style).image;
            for (a, b) in [(10, 20), (70, 0), (30, -24)] {
                let (x, y) = on_screen(a, b, TOP);
                let ink = table.get(x, y);
                assert!(
                    ink.is_some_and(|ink| ink.tone != Tone::Line),
                    "{style:?}: {a}, {b}"
                );
            }
            let (x, y) = on_screen(LONG.0 + CUT, WIDE.0, TOP);
            assert_eq!(table.get(x, y - 2), None, "{style:?}: it is higher");
        }
    }
}
