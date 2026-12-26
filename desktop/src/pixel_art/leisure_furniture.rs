//! What makes a part of the common area different from the one beside it: the table of a game, a tree, a booth to talk
//! without disturbing anybody and a small round table.

use std::ops::Range;

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use super::shapes::{Art, Turn, add_box, add_grid, canvas, cuboid, cycle, on_screen};
use crate::office_style::OfficeStyle;

/// Three tiles along `x` and two along `y`: from the farthest side of the first one.
const GAME: (Range<i32>, Range<i32>) = (-5..37, -5..21);
const GAME_HEIGHT: i32 = 13;

/// Table tennis, billiards, or air hockey with lines of light.
pub(super) fn game_table(style: OfficeStyle) -> Art {
    let mut table = canvas();
    let (a, b) = GAME;
    let (legs, border, thickness) = match style {
        OfficeStyle::Startup => (Material::Steel, Material::Lagoon, 2),
        OfficeStyle::Corporate => (Material::Espresso, Material::Espresso, 6),
        OfficeStyle::GamerStudio => (Material::Ebony, Material::Foam, 6),
    };
    for (leg_a, leg_b) in [
        (a.end - 5, b.start + 2),
        (a.start + 2, b.end - 5),
        (a.end - 5, b.end - 5),
    ] {
        let leg = cuboid(leg_a..leg_a + 3, leg_b..leg_b + 3, 0..GAME_HEIGHT - 3);
        add_box(&mut table, &leg, legs);
    }
    let top = cuboid(a, b, GAME_HEIGHT - thickness..GAME_HEIGHT);
    add_box(&mut table, &top, border);
    match style {
        OfficeStyle::Startup => {
            top.paint_top(&mut table, |along, across| {
                let is_line = distance_from_the_border(along, across) == 0 || across == 8;
                Some(if is_line {
                    Material::Paper.light()
                } else {
                    border.base()
                })
            });
            net(&mut table);
            for (along, across, color) in [(1, 13, Material::Coral), (31, 1, Material::Ebony)] {
                let (x, y) = on_screen(along, across, GAME_HEIGHT);
                add_grid(
                    &mut table,
                    &["mmm.", "mmmm", ".mm."],
                    (x - 2, y - 2),
                    |_| Some(color.base()),
                );
            }
            let (x, y) = on_screen(6, 5, GAME_HEIGHT);
            table.fill(x, y - 1, 2, 2, Material::Tangerine.light());
            table.into()
        }
        OfficeStyle::Corporate => {
            top.paint_top(&mut table, |along, across| {
                Some(match () {
                    () if is_a_pocket(along, across) => Material::Ebony.line(),
                    () if distance_from_the_border(along, across) < 3 => border.light(),
                    () if along == 6 => Material::Foliage.light(),
                    () => Material::Foliage.base(),
                })
            });
            for (along, across, color) in [
                (24, 8, Material::Mustard),
                (28, 5, Material::Coral),
                (28, 11, Material::Ocean),
                (32, 8, Material::Ebony),
                (9, 9, Material::Paper),
            ] {
                let (x, y) = on_screen(along, across, GAME_HEIGHT);
                table.fill(x, y - 1, 2, 2, color.base());
                table.set(x, y - 1, color.light());
            }
            table.into()
        }
        OfficeStyle::GamerStudio => {
            let light = lines_of_air_hockey(&table, &top);
            Art::with_glow(table, light)
        }
    }
}

fn distance_from_the_border(along: i32, across: i32) -> i32 {
    let (a, b) = GAME;
    let from_end = (along - a.start).min(a.end - 1 - along);
    let from_side = (across - b.start).min(b.end - 1 - across);
    from_end.min(from_side)
}

/// One at each corner and one at the middle of each long side.
fn is_a_pocket(along: i32, across: i32) -> bool {
    let (a, b) = GAME;
    let from_end = (along - a.start).min(a.end - 1 - along);
    let from_side = (across - b.start).min(b.end - 1 - across);
    let is_near = |distance| (1..4).contains(&distance);
    is_near(from_side) && (is_near(from_end) || (along - 16).abs() < 2)
}

fn net(table: &mut Canvas) {
    let mut net = table.another();
    let shape = cuboid(16..17, -7..23, GAME_HEIGHT..GAME_HEIGHT + 5);
    shape.paint_right(&mut net, |across, h| {
        Some(match () {
            () if across == -7 || across == 22 => Material::Ebony.base(),
            () if h == GAME_HEIGHT + 4 => Material::Paper.light(),
            () if (across + h) % 2 == 0 => Material::Paper.shade(),
            () => Material::Steel.base(),
        })
    });
    table.put(&net, false);
}

/// The table is a screen, with one color for each player.
fn lines_of_air_hockey(table: &Canvas, top: &IsoBox) -> Canvas {
    let mut light = table.another();
    top.paint_top(&mut light, |along, across| {
        let from_middle = (along - 16).pow(2) + (across - 8).pow(2);
        Some(match () {
            () if distance_from_the_border(along, across) < 2 && along < 16 => {
                Material::Cyan.base()
            }
            () if distance_from_the_border(along, across) < 2 => Material::Magenta.base(),
            () if along == 16 || (18..=30).contains(&from_middle) => Material::Coral.base(),
            () if (along + across) % 4 == 0 && along % 2 == 0 => Material::Mist.shade(),
            () => Material::Mist.light(),
        })
    });
    for (along, across, color) in [
        (3, 9, Material::Cyan),
        (28, 6, Material::Magenta),
        (20, 11, Material::Ebony),
    ] {
        let (x, y) = on_screen(along, across, GAME_HEIGHT);
        add_grid(
            &mut light,
            &[".mm.", "mmmm", ".mm."],
            (x - 2, y - 2),
            |_| Some(color.base()),
        );
    }
    top.paint_left(&mut light, |_, h| {
        (h == GAME_HEIGHT - 5).then(|| Material::Cyan.base())
    });
    top.paint_right(&mut light, |_, h| {
        (h == GAME_HEIGHT - 5).then(|| Material::Magenta.base())
    });
    light
}

/// In a large pot, higher than everybody. Of a studio of games it has small lights between the leaves.
pub(super) fn tree(style: OfficeStyle) -> Art {
    /// The middle of each group of leaves and its radius, from the back to the front.
    const CROWN: [(i32, i32, i32); 7] = [
        (0, -47, 8),
        (-10, -40, 8),
        (10, -41, 8),
        (0, -38, 9),
        (-13, -31, 7),
        (12, -31, 7),
        (0, -29, 9),
    ];
    let pot = match style {
        OfficeStyle::Startup => Material::Chalk,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Foam,
    };
    let bark = Material::Walnut;
    let mut tree = canvas();
    for (x, y, radius) in CROWN {
        let mut leaves = tree.another();
        for down in -radius..=radius {
            for across in -radius..=radius {
                // Rough at the edge, as leaves are.
                let rough = (across * 5 + down * 3 + x).rem_euclid(4);
                if across * across + down * down <= radius * radius - rough * 2 {
                    leaves.set(x + across, y + down, leaf((across, down), radius));
                }
            }
        }
        tree.put(&leaves, true);
    }
    tree.outline();
    let mut below = tree.another();
    cuboid(-7..7, -7..7, 0..11).paint(&mut below, pot);
    below.outline();
    cuboid(-5..5, -5..5, 11..11).paint_top(&mut below, |a, b| {
        Some(if (a * 3 + b) % 5 == 0 {
            Material::Foliage.shade()
        } else {
            Material::Leather.shade()
        })
    });
    // The trunk goes from the soil into the leaves.
    below.fill(-2, -23, 3, 13, bark.base());
    below.fill(1, -23, 1, 13, bark.shade());
    tree.put(&below, false);
    if style != OfficeStyle::GamerStudio {
        return tree.into();
    }
    let light = small_lights(&tree);
    Art::with_glow(tree, light)
}

fn small_lights(tree: &Canvas) -> Canvas {
    const PLACES: [(i32, i32); 9] = [
        (-2, -51),
        (-13, -42),
        (7, -44),
        (-4, -40),
        (13, -38),
        (-15, -32),
        (4, -33),
        (-6, -28),
        (11, -28),
    ];
    let mut light = tree.another();
    for (number, (x, y)) in (0..).zip(PLACES) {
        let (bulb, shine) = cycle(
            &[
                (Material::Magenta, Material::MagentaLight),
                (Material::Cyan, Material::CyanLight),
                (Material::Glow, Material::Halo),
            ],
            number,
        );
        light.fill(x - 1, y, 4, 2, shine.base());
        light.fill(x, y - 1, 2, 4, shine.base());
        light.fill(x, y, 2, 2, bulb.light());
    }
    light
}

/// The light comes from the upper left, and falls on some leaves more than on others.
fn leaf((across, down): (i32, i32), radius: i32) -> Ink {
    let green = Material::Foliage;
    let toward_the_light = -(across + down * 2) * 4 / radius;
    let texture = (across * 7 + down * 11).rem_euclid(5) - 2;
    match toward_the_light + texture {
        5.. => green.light(),
        -1..=4 => green.base(),
        -6..=-2 => green.shade(),
        _ => green.deep(),
    }
}

/// For one person, with a door of glass.
pub(super) fn phone_booth(style: OfficeStyle, turn: Turn) -> Art {
    const HEIGHT: i32 = 38;
    let (body, inside) = match style {
        OfficeStyle::Startup => (Material::Tangerine, Material::Linen),
        OfficeStyle::Corporate => (Material::Graphite, Material::Oak),
        OfficeStyle::GamerStudio => (Material::Abyss, Material::Plum),
    };
    let mut booth = canvas();
    let shape = turn.cuboid(-7..7, -7..7, 0..HEIGHT);
    shape.paint(&mut booth, body);
    turn.paint_front(&shape, &mut booth, |along, h| {
        let is_door = (2..12).contains(&along) && (2..HEIGHT - 4).contains(&h);
        if !is_door {
            return Some(body.base());
        }
        Some(match () {
            // The shelf for the telephone or the laptop, and the seat.
            () if h == 15 => Material::Paper.shade(),
            () if h == 14 => body.deep(),
            () if (4..10).contains(&along) && (6..9).contains(&h) => body.deep(),
            () if along == 10 && (15..20).contains(&h) => Material::Steel.light(),
            () if (h - along * 2).rem_euclid(26) < 4 => inside.light(),
            () if h > HEIGHT - 9 => inside.base(),
            () => inside.shade(),
        })
    });
    booth.outline();
    let mut light = booth.another();
    turn.light_front(&shape, &mut light, |along, h| {
        let is_lamp = h == HEIGHT - 5 && (4..10).contains(&along);
        let is_sign = h == HEIGHT - 2 && (6..8).contains(&along);
        match style {
            _ if is_lamp => Some(Material::Glow.light()),
            // Nobody is inside.
            _ if is_sign => Some(Material::CodeGreen.base()),
            OfficeStyle::GamerStudio if along == 0 || along == 13 || h == HEIGHT - 1 => {
                Some(Material::Cyan.base())
            }
            _ => None,
        }
    });
    Art::with_glow(booth, light)
}

/// With a cup on it.
pub(super) fn round_table(style: OfficeStyle) -> Canvas {
    let (top, metal) = match style {
        OfficeStyle::Startup => (Material::Chalk, Material::Ebony),
        OfficeStyle::Corporate => (Material::Fog, Material::Steel),
        OfficeStyle::GamerStudio => (Material::Pearl, Material::Ebony),
    };
    let mut table = canvas();
    table.fill(-1, -8, 2, 9, metal.base());
    table.fill(-4, 0, 8, 2, metal.shade());
    let plate = [
        "....tttttt....",
        ".tttttttttttt.",
        "tttttttttttttt",
        "tttttttttttttt",
        ".tttttttttttt.",
        "....tttttt....",
    ];
    add_grid(&mut table, &plate, (-7, -12), |_| Some(top.base()));
    let cup = ["ccc.", "cccc", "ccc."];
    add_grid(&mut table, &cup, (-2, -13), |_| {
        Some(Material::Coral.base())
    });
    table.outline();
    table
}
