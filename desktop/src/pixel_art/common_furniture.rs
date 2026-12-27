//! The longer pieces of the common area. Each one goes on its farthest tile, and what can be used looks to the lower left.

use super::canvas::Canvas;
use super::leisure_furniture::round_table;
use super::palette::Material;
use super::shapes::{Art, add_box, add_grid, canvas, cuboid, cycle, on_screen, paint_sides};
use super::wall_decorations::whiteboard_ink;
use crate::office_style::OfficeStyle;

const COUNTER_HEIGHT: i32 = 16;
/// From the farthest side of the first tile to the end of the third one.
const END_OF_THREE_TILES: i32 = 39;

/// A counter with a coffee machine, a sink, water and cups. People walk right behind it, so all of it is low.
pub(super) fn kitchenette(style: OfficeStyle) -> Art {
    let (front, top, machine) = match style {
        OfficeStyle::Startup => (Material::Chalk, Material::Birch, Material::Tangerine),
        OfficeStyle::Corporate => (Material::Espresso, Material::Fog, Material::Steel),
        OfficeStyle::GamerStudio => (Material::Foam, Material::Abyss, Material::Magenta),
    };
    let mut kitchen = canvas();
    let counter = cuboid(-7..END_OF_THREE_TILES, -6..7, 0..COUNTER_HEIGHT - 2);
    counter.paint(&mut kitchen, front);
    counter.paint_left(&mut kitchen, |a, h| {
        let (door, along) = ((a + 7) / 12, (a + 7) % 12);
        let has_color = style == OfficeStyle::Startup && door % 3 == 1;
        let color = if has_color { Material::Lime } else { front };
        Some(match h {
            0..=1 => Material::Ebony.shade(),
            _ if along == 11 => color.deep(),
            11 if (4..8).contains(&along) => Material::Steel.light(),
            _ => color.base(),
        })
    });
    let slab = cuboid(
        -8..END_OF_THREE_TILES + 1,
        -7..8,
        COUNTER_HEIGHT - 2..COUNTER_HEIGHT,
    );
    slab.paint(&mut kitchen, top);
    kitchen.outline();
    let mut light = kitchen.another();
    coffee_machine(&mut kitchen, &mut light, machine);
    sink(&mut kitchen);
    if style == OfficeStyle::GamerStudio {
        bottles(&mut kitchen);
        counter.paint_left(&mut light, |_, h| match h {
            1 => Some(Material::Cyan.base()),
            2..=3 => Some(Material::CyanLight.shade()),
            _ => None,
        });
        counter.paint_right(&mut light, |_, h| (h == 1).then(|| Material::Cyan.shade()));
    } else {
        jug(&mut kitchen);
    }
    for (a, color) in [
        (25, Material::Paper),
        (29, Material::Coral),
        (33, Material::Paper),
    ] {
        let (x, y) = on_screen(a, 5, COUNTER_HEIGHT);
        add_grid(&mut kitchen, &["ccc", "ccc", "ccc"], (x - 1, y - 3), |_| {
            Some(color.base())
        });
    }
    Art::with_glow(kitchen, light)
}

/// With a cup under it, and clean ones on top.
fn coffee_machine(kitchen: &mut Canvas, light: &mut Canvas, color: Material) {
    let shape = cuboid(-5..5, -2..6, COUNTER_HEIGHT..COUNTER_HEIGHT + 10);
    let mut machine = kitchen.another();
    shape.paint(&mut machine, color);
    shape.paint_left(&mut machine, |a, h| {
        let (across, up) = (a + 5, h - COUNTER_HEIGHT);
        Some(match (across, up) {
            (4..=6, 1..=2) => Material::Paper.light(),
            (5, 3) => Material::Leather.shade(),
            (4..=6, 4..=5) => Material::Steel.base(),
            (1..=8, 1..=5) => Material::Ebony.line(),
            (_, 6) => color.light(),
            (1..=8, 7..=8) => Material::Ebony.base(),
            _ => color.base(),
        })
    });
    machine.outline();
    kitchen.put(&machine, false);
    for a in [-2, 2] {
        let (x, y) = on_screen(a, 2, COUNTER_HEIGHT + 10);
        add_grid(kitchen, &["ccc", "ccc"], (x - 1, y - 2), |_| {
            Some(Material::Paper.base())
        });
    }
    shape.paint_left(light, |a, h| match (a + 5, h - COUNTER_HEIGHT) {
        (2, 8) => Some(Material::CodeGreen.base()),
        (5, 8) => Some(Material::Glow.shade()),
        _ => None,
    });
}

fn sink(kitchen: &mut Canvas) {
    let metal = Material::Steel;
    let basin = cuboid(11..21, -4..5, COUNTER_HEIGHT..COUNTER_HEIGHT);
    basin.paint_top(kitchen, |a, b| {
        Some(match () {
            () if a == 11 || b == -4 => metal.shade(),
            () if a == 20 || b == 4 => metal.light(),
            () => metal.base(),
        })
    });
    let (x, y) = on_screen(16, -5, COUNTER_HEIGHT);
    kitchen.fill(x, y - 7, 1, 7, metal.shade());
    kitchen.fill(x - 3, y - 8, 4, 1, metal.light());
    kitchen.set(x - 3, y - 7, metal.shade());
}

fn bottles(kitchen: &mut Canvas) {
    for (a, color) in [
        (25, Material::Cyan),
        (29, Material::Lime),
        (33, Material::Coral),
    ] {
        let (x, y) = on_screen(a, -3, COUNTER_HEIGHT);
        let bottle = [".w.", "mmm", "mmm", "mmm", "mmm"];
        add_grid(kitchen, &bottle, (x - 1, y - 4), |letter| {
            Some(if letter == 'w' {
                Material::Paper.base()
            } else {
                color.base()
            })
        });
    }
}

/// Water with a tap.
fn jug(kitchen: &mut Canvas) {
    let (x, y) = on_screen(END_OF_THREE_TILES - 6, -2, COUNTER_HEIGHT);
    let jug = [
        "sssssss", ".wwwww.", ".wwwww.", ".vvvvv.", ".vvvvv.", ".vvvvv.", ".vvvvv.", "sssssss",
    ];
    add_grid(kitchen, &jug, (x - 3, y - 7), |letter| {
        Some(match letter {
            's' => Material::Steel.base(),
            'w' => Material::Mist.light(),
            _ => Material::Ocean.light(),
        })
    });
    kitchen.set(x - 1, y - 1, Material::Ebony.base());
}

const TABLE_HEIGHT: i32 = 14;

/// Three tiles long, and a little wider than one, with what somebody left on it.
pub(super) fn meeting_table(style: OfficeStyle) -> Art {
    let end = END_OF_THREE_TILES - 1;
    let (wood, metal) = match style {
        OfficeStyle::Startup => (Material::Birch, Material::Ebony),
        OfficeStyle::Corporate => (Material::Espresso, Material::Steel),
        OfficeStyle::GamerStudio => (Material::Foam, Material::Ebony),
    };
    let mut table = canvas();
    if style == OfficeStyle::Startup {
        for a in [-2, end - 5] {
            trestle(&mut table, a, metal);
        }
    } else {
        for a in [0, end - 8] {
            let mut leg = table.another();
            cuboid(a..a + 6, -5..6, 0..2).paint(&mut leg, metal);
            cuboid(a + 2..a + 4, -2..3, 2..TABLE_HEIGHT - 2).paint(&mut leg, metal);
            leg.outline();
            table.put(&leg, false);
        }
    }
    let shape = cuboid(-7..end, -14..13, TABLE_HEIGHT - 2..TABLE_HEIGHT);
    // Its corners are cut.
    let is_part = |a: i32, b: i32| (a + 7).min(end - 1 - a) + (b + 14).min(12 - b) >= 3;
    let mut top = table.another();
    shape.paint_top(&mut top, |a, b| {
        let is_grain =
            style == OfficeStyle::Startup && b % 7 == 0 && (a * 3 + b).rem_euclid(40) > 9;
        is_part(a, b).then(|| match () {
            () if a == end - 1 || b == 12 => wood.light(),
            () if is_grain => wood.shade(),
            () => wood.base(),
        })
    });
    shape.paint_left(&mut top, |a, _| is_part(a, 12).then(|| wood.shade()));
    shape.paint_right(&mut top, |b, _| is_part(end - 1, b).then(|| wood.deep()));
    top.outline();
    table.put(&top, false);
    match style {
        OfficeStyle::Startup => {
            papers(
                &mut table,
                &[
                    (2, -6, 7, 5, Material::Paper),
                    (20, 1, 9, 7, Material::Steel),
                    (32, -5, 5, 4, Material::Mustard),
                ],
            );
            fruit(&mut table);
        }
        OfficeStyle::Corporate => {
            papers(
                &mut table,
                &[
                    (1, -7, 7, 5, Material::Paper),
                    (24, -7, 7, 5, Material::Paper),
                    (4, 4, 7, 5, Material::Paper),
                    (28, 4, 7, 5, Material::Paper),
                    (16, -2, 6, 5, Material::Ebony),
                ],
            );
        }
        OfficeStyle::GamerStudio => {
            game_on_the_table(&mut table);
            let mut light = table.another();
            let is_line = |h: i32| h == TABLE_HEIGHT - 1;
            shape.paint_left(&mut light, |a, h| {
                (is_line(h) && is_part(a, 12)).then(|| Material::Cyan.base())
            });
            shape.paint_right(&mut light, |b, h| {
                (is_line(h) && is_part(end - 1, b)).then(|| Material::Magenta.base())
            });
            return Art::with_glow(table, light);
        }
    }
    table.into()
}

/// Two legs that lean on each other.
fn trestle(table: &mut Canvas, a: i32, metal: Material) {
    for h in 0..TABLE_HEIGHT - 2 {
        let lean = h / 3;
        for b in [-7 + lean, 7 - lean] {
            let part = cuboid(a..a + 1, b..b + 1, h..h + 1);
            part.paint_right(table, |_, _| Some(metal.shade()));
            part.paint_left(table, |_, _| Some(metal.base()));
        }
    }
}

/// Flat things on the table: where each one is, its size and its material.
fn papers(table: &mut Canvas, things: &[(i32, i32, i32, i32, Material)]) {
    for (a, b, width, depth, material) in things {
        let shape = cuboid(*a..a + width, *b..b + depth, TABLE_HEIGHT..TABLE_HEIGHT + 1);
        add_box(table, &shape, *material);
    }
}

fn fruit(table: &mut Canvas) {
    let (x, y) = on_screen(12, 2, TABLE_HEIGHT);
    let bowl = ["oo.oo.", "oooggo", "bbbbbb", ".bbbb."];
    add_grid(table, &bowl, (x - 3, y - 3), |letter| {
        Some(match letter {
            'o' => Material::Tangerine.base(),
            'g' => Material::Lime.base(),
            _ => Material::Chalk.base(),
        })
    });
}

/// A board with squares, cards, and a control.
fn game_on_the_table(table: &mut Canvas) {
    papers(
        table,
        &[
            (4, -6, 4, 5, Material::Pearl),
            (30, 2, 5, 4, Material::Pearl),
        ],
    );
    let board = cuboid(12..26, -5..6, TABLE_HEIGHT..TABLE_HEIGHT);
    board.paint_top(table, |a, b| {
        Some(if (a / 3 + (b + 6) / 3) % 2 == 0 {
            Material::Pearl.shade()
        } else {
            Material::Magenta.shade()
        })
    });
    let (x, y) = on_screen(33, -5, TABLE_HEIGHT);
    let control = [".pppp.", "pppppp", "pp..pp"];
    add_grid(table, &control, (x - 3, y - 2), |_| {
        Some(Material::Pearl.base())
    });
}

/// On wheels, two tiles wide.
pub(super) fn standing_board(style: OfficeStyle) -> Art {
    let metal = if style == OfficeStyle::Startup {
        Material::Steel
    } else {
        Material::Graphite
    };
    let mut board = canvas();
    for a in [-6, 21] {
        let mut leg = board.another();
        cuboid(a..a + 1, -5..6, 1..2).paint(&mut leg, metal);
        cuboid(a..a + 1, 0..1, 2..12).paint(&mut leg, metal);
        leg.outline();
        board.put(&leg, false);
    }
    let (width, height) = (32, 22);
    let shape = cuboid(-8..24, 0..2, 12..12 + height);
    let mut panel = board.another();
    paint_sides(
        &mut panel,
        &shape,
        [metal.light(), metal.base(), metal.shade()],
    );
    let place_of = |a: i32, h: i32| (a + 8, 11 + height - h);
    if style != OfficeStyle::GamerStudio {
        shape.paint_left(&mut panel, |a, h| {
            Some(whiteboard_ink(place_of(a, h), (width, height)))
        });
        panel.outline();
        board.put(&panel, false);
        return board.into();
    }
    // Black glass with pens of light: the map of a level.
    shape.paint_left(&mut panel, |a, h| {
        let (column, row) = place_of(a, h);
        let is_frame = column == 0 || row == 0 || column == width - 1 || row == height - 1;
        Some(if is_frame {
            Material::Foam.base()
        } else {
            Material::Night.deep()
        })
    });
    panel.outline();
    board.put(&panel, false);
    let mut light = board.another();
    shape.paint_left(&mut light, |a, h| {
        const MAP: [&[u8; 26]; 16] = [
            b"cccccccc........mmmmmmm...",
            b"c......c........m.....m...",
            b"c..gg..cccccc...m.gg..m...",
            b"c..gg..c....c...m.gg..m...",
            b"c......c....c...m.....m...",
            b"cccccccc....c...mmmmmmm...",
            b"............c......m......",
            b"............cccccccm......",
            b"...................m......",
            b"..yyyyyy...........m......",
            b"..y....y....mmmmmmmm......",
            b"..y....y....m.............",
            b"..yyyyyy....m...ccc.ccc.cc",
            b"............m.............",
            b"..gggg.gg.......cccc.ccc..",
            b"..........................",
        ];
        let (column, row) = place_of(a, h);
        let row = MAP.get(usize::try_from(row - 3).ok()?)?;
        match row.get(usize::try_from(column - 3).ok()?)? {
            b'c' => Some(Material::Cyan.base()),
            b'm' => Some(Material::Magenta.base()),
            b'g' => Some(Material::CodeGreen.base()),
            b'y' => Some(Material::Glow.base()),
            _ => None,
        }
    });
    Art::with_glow(board, light)
}

/// Three tiles of green along the right side, low enough for the light to pass.
pub(super) fn planter(style: OfficeStyle) -> Art {
    const TILES: i32 = 3;
    let end = TILES * 16 - 9;
    let material = match style {
        OfficeStyle::Startup => Material::Birch,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Foam,
    };
    let mut planter = canvas();
    let shape = cuboid(-4..5, -6..end, 0..9);
    shape.paint(&mut planter, material);
    if style == OfficeStyle::Startup {
        // Boards that stand side by side.
        shape.paint_right(&mut planter, |b, h| {
            Some(if b.rem_euclid(5) == 4 || h == 0 {
                material.deep()
            } else {
                material.shade()
            })
        });
        shape.paint_left(&mut planter, |a, _| {
            Some(if a == 0 {
                material.shade()
            } else {
                material.base()
            })
        });
    }
    planter.outline();
    // From the farthest to the closest one.
    for (number, b) in (-4..end - 1).step_by(4).enumerate() {
        let (x, y) = on_screen((b * 7).rem_euclid(3) - 1, b, 9);
        let rows = match (style, number % 2) {
            (OfficeStyle::Corporate, _) => ["g..l..", "gl.lg.", "gllgg.", ".lggd.", ".ggdd."],
            (_, 0) => [".gll..", "glllg.", "ggllg.", ".gggd.", "..dd.."],
            _ => ["..gl..", ".gllg.", "glllgg", ".ggggd", "..ddd."],
        };
        let mut leaves = planter.another();
        leaves.grid(&rows, (x - 3, y - 4), |letter| match letter {
            'l' => Some(Material::Foliage.light()),
            'g' => Some(Material::Foliage.base()),
            'd' => Some(Material::Foliage.deep()),
            _ => None,
        });
        planter.put(&leaves, true);
    }
    planter.outline();
    if style != OfficeStyle::GamerStudio {
        return planter.into();
    }
    let mut light = planter.another();
    shape.paint_right(&mut light, |_, h| {
        (h == 2).then(|| Material::Magenta.base())
    });
    shape.paint_left(&mut light, |_, h| (h == 2).then(|| Material::Cyan.base()));
    Art::with_glow(planter, light)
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
    const PLAYERS: [Material; 2] = [Material::Coral, Material::Glow];
    let mut cabinet = canvas();
    let shape = cuboid(-7..7, -8..8, 0..12);
    shape.paint(&mut cabinet, Material::Foam);
    shape.paint_left(&mut cabinet, |a, h| {
        let is_door = (3..=9).contains(&h) && (-5..5).contains(&a);
        Some(if is_door {
            Material::Foam.deep()
        } else {
            Material::Foam.base()
        })
    });
    cabinet.outline();
    let mut light = cabinet.another();
    shape.paint_left(&mut light, |_, h| (h == 1).then(|| Material::Cyan.base()));
    shape.paint_right(&mut light, |_, h| {
        (h == 1).then(|| Material::Magenta.base())
    });
    // The controls are at the two ends, one for each player.
    shape.paint_top(&mut light, |a, b| {
        if !(-5..5).contains(&a) || !(-7..7).contains(&b) {
            let is_button = (a == -7 || a == 6) && (b == -3 || b == 2);
            return is_button.then(|| cycle(&PLAYERS, b).base());
        }
        Some(match (a, b) {
            (-5 | 4, _) | (_, -7 | 6) => Material::Magenta.base(),
            (-4, -2..=1) | (3, 0..=3) => Material::Paper.light(),
            (1, -3) => Material::Glow.light(),
            (0, _) if b % 3 == 0 => Material::Cyan.shade(),
            _ => Material::Night.shade(),
        })
    });
    Art::with_glow(cabinet, light)
}
