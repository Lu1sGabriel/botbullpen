//! What people drink: the counter with the coffee machine, and the water. What is used looks to the lower left.
//!
//! They have 64x32 pixels in each tile, as the desks. People walk right behind them, so all of them are lower than real ones.

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::palette::{Ink, Material, Tone};
use super::shapes::{
    Art, add_outlined, canvas_for, cuboid, cycle, from_the_edge, is_in_the_round, on_screen,
    paint_sides, paint_turned,
};
use crate::office_style::OfficeStyle;

const COUNTER_HEIGHT: i32 = 32;
/// From the farthest side of the first tile to the end of the third one.
const COUNTER: (i32, i32) = (-14, 78);

/// A counter with a coffee machine, a sink, water and cups.
pub(super) fn kitchenette(style: OfficeStyle) -> Art {
    let machine = match style {
        OfficeStyle::Startup => Material::Tangerine,
        OfficeStyle::Corporate => Material::Steel,
        OfficeStyle::GamerStudio => Material::Magenta,
    };
    let body = cuboid(COUNTER.0..COUNTER.1, -12..14, 0..COUNTER_HEIGHT - 4);
    let slab = cuboid(
        COUNTER.0 - 2..COUNTER.1 + 2,
        -14..16,
        COUNTER_HEIGHT - 4..COUNTER_HEIGHT,
    );
    let mut kitchen = canvas_for(slab.a.clone(), slab.b.clone(), 0..64);
    front_of_the_counter(&mut kitchen, style, &body);
    top_of_the_counter(&mut kitchen, style, &slab);
    towel_on_a_door(&mut kitchen, style, &body);
    sink(&mut kitchen);
    let mut light = kitchen.another();
    if style == OfficeStyle::GamerStudio {
        body.paint_left(&mut light, |_, h| light_of_the_base(h));
        body.paint_right(&mut light, |_, h| light_of_the_base(h).map(Ink::darker));
        for (a, color) in [
            (50, Material::Cyan),
            (58, Material::Lime),
            (66, Material::Coral),
        ] {
            bottle(&mut kitchen, on_screen(a, -6, COUNTER_HEIGHT), color);
        }
    } else {
        jug(&mut kitchen, on_screen(66, -4, COUNTER_HEIGHT));
    }
    for (a, color) in [
        (50, Material::Paper),
        (59, Material::Coral),
        (68, Material::Paper),
    ] {
        cup(&mut kitchen, on_screen(a, 9, COUNTER_HEIGHT), color);
    }
    coffee_machine(&mut kitchen, &mut light, machine);
    Art::with_glow(kitchen, light)
}

/// Below the doors, with a halo over it.
fn light_of_the_base(h: i32) -> Option<Ink> {
    Some(match h {
        2..=3 => Material::Cyan.base(),
        4..=5 => Material::CyanLight.shade(),
        6..=7 => Material::CyanLight.deep(),
        _ => return None,
    })
}

/// From one door of the counter to the next one.
const DOOR: i32 = 23;

fn front_of_the_counter(kitchen: &mut Canvas, style: OfficeStyle, body: &IsoBox) {
    let front = match style {
        OfficeStyle::Startup => Material::Chalk,
        OfficeStyle::Corporate => Material::Espresso,
        OfficeStyle::GamerStudio => Material::Foam,
    };
    add_outlined(kitchen, |layer| {
        body.paint_left(layer, |a, h| {
            let (door, along) = ((a - COUNTER.0) / DOOR, (a - COUNTER.0) % DOOR);
            let is_lime = style == OfficeStyle::Startup && door % 3 == 1;
            let color = if is_lime { Material::Lime } else { front };
            Some(match h {
                0..=3 => Material::Ebony.shade(),
                _ if door == 2 => front_of_the_drawers(color, along, h - 4),
                _ => door_of_the_counter(color, along, h - 4),
            })
        });
        body.paint_right(layer, |b, h| {
            let from_edge = (b + 12).min(13 - b).min(h - 4).min(27 - h);
            Some(match (h, from_edge) {
                (0..=3, _) => Material::Ebony.deep(),
                (_, 3) | (27, _) => front.deep(),
                _ => front.shade(),
            })
        });
    });
}

fn top_of_the_counter(kitchen: &mut Canvas, style: OfficeStyle, slab: &IsoBox) {
    let top = match style {
        OfficeStyle::Startup => Material::Birch,
        OfficeStyle::Corporate => Material::Fog,
        OfficeStyle::GamerStudio => Material::Abyss,
    };
    add_outlined(kitchen, |layer| {
        paint_sides(layer, slab, [top.base(), top.shade(), top.deep()]);
        slab.paint_left(layer, |_, h| (h == COUNTER_HEIGHT - 1).then(|| top.base()));
        slab.paint_top(layer, |a, b| {
            let is_edge = a == slab.a.end - 1 || b == slab.b.end - 1;
            Some(if is_edge {
                top.light()
            } else {
                surface_of_the_slab(style, top, (a, b))
            })
        });
    });
}

/// For who washed a cup.
fn towel_on_a_door(kitchen: &mut Canvas, style: OfficeStyle, body: &IsoBox) {
    let towel = match style {
        OfficeStyle::Startup => Material::Coral,
        OfficeStyle::Corporate => Material::Ocean,
        OfficeStyle::GamerStudio => Material::Magenta,
    };
    body.paint_left(kitchen, |a, h| {
        let across = a - COUNTER.0 - DOOR - 8;
        ((0..8).contains(&across) && (9..=22).contains(&h)).then(|| match (across, h) {
            (0, _) | (_, 9) => towel.line(),
            (7, _) => Material::Linen.deep(),
            (_, 12 | 13 | 16) => towel.base(),
            (_, 22) => Material::Linen.light(),
            _ => Material::Linen.base(),
        })
    });
}

/// Boards, stone with small spots, or a dark plate with few of them.
fn surface_of_the_slab(style: OfficeStyle, top: Material, (a, b): (i32, i32)) -> Ink {
    let spot = (a * 7 + b * 13 + a * b).rem_euclid(47);
    match style {
        OfficeStyle::Startup if (b + 14) % 10 == 9 => top.shade(),
        OfficeStyle::Startup if b % 5 == 0 && (a + b * 7).rem_euclid(23) < 8 => top.shade(),
        OfficeStyle::Corporate if spot < 3 => top.shade(),
        OfficeStyle::Corporate if spot == 9 => top.light(),
        OfficeStyle::GamerStudio if spot < 2 => top.light(),
        _ => top.base(),
    }
}

/// With a frame around it. `along` is from its left end and `up` from the lower one: 23 and 24 pixels.
fn door_of_the_counter(color: Material, along: i32, up: i32) -> Ink {
    let from_edge = along.min(21 - along).min(up).min(23 - up);
    match (along, up) {
        (22, _) => color.line(),
        // Its handle, with the shadow of it.
        (7..=14, 19) => Material::Steel.light(),
        (7..=14, 18) => Material::Steel.deep(),
        (_, 23) => color.shade(),
        (0, _) => color.light(),
        _ if from_edge == 3 && (along == 3 || up == 20) => color.shade(),
        _ if from_edge == 3 => color.light(),
        _ => color.base(),
    }
}

/// Three of them, for what one stirs the coffee with.
fn front_of_the_drawers(color: Material, along: i32, up: i32) -> Ink {
    match (along, up % 8) {
        (22, _) | (_, 7) => color.line(),
        (7..=14, 4) => Material::Steel.light(),
        (7..=14, 3) => Material::Steel.deep(),
        (0, _) | (_, 6) => color.light(),
        (_, 0) => color.shade(),
        _ => color.base(),
    }
}

/// With a cup under it, where who takes a coffee finds it, and clean ones on top.
fn coffee_machine(kitchen: &mut Canvas, light: &mut Canvas, color: Material) {
    const HEIGHT: i32 = 20;
    let shape = cuboid(-10..10, -4..12, COUNTER_HEIGHT..COUNTER_HEIGHT + HEIGHT);
    let metal = Material::Steel;
    let mut machine = kitchen.another();
    paint_sides(
        &mut machine,
        &shape,
        [color.base(), color.shade(), color.deep()],
    );
    shape.paint_top(&mut machine, |a, b| {
        // The cups get warm on a grate.
        Some(match from_the_edge(&shape, (a, b), 0)? {
            0 if a == 9 || b == 11 => color.light(),
            0..=1 => color.base(),
            2 => metal.light(),
            _ if a % 3 == 0 => metal.deep(),
            _ => metal.shade(),
        })
    });
    shape.paint_left(&mut machine, |a, h| {
        Some(front_of_the_machine(color, a + 10, h - COUNTER_HEIGHT))
    });
    shape.paint_right(&mut machine, |b, h| {
        Some(match (b, h - COUNTER_HEIGHT) {
            (_, 0..=1) => Material::Ebony.shade(),
            // Slits for the heat.
            (0..=7, 13 | 15 | 17) => color.line(),
            (11, _) => color.shade(),
            _ => color.deep(),
        })
    });
    machine.outline();
    kitchen.put(&machine, false);
    for (a, b) in [(-4, 0), (4, 0), (-4, 7), (4, 7)] {
        let place = on_screen(a, b, COUNTER_HEIGHT + HEIGHT);
        cup(kitchen, place, Material::Paper);
    }
    light.cut_out(&machine);
    shape.paint_left(light, |a, h| match (a + 10, h - COUNTER_HEIGHT) {
        (4..=5, 16) => Some(Material::CodeGreen.base()),
        (7..=8, 16) => Some(Material::Glow.shade()),
        _ => None,
    });
}

/// 20 pixels wide and high. The coffee falls into the cup, which stands in the hollow.
fn front_of_the_machine(color: Material, across: i32, up: i32) -> Ink {
    let (metal, dark, cup) = (Material::Steel, Material::Ebony, Material::Paper);
    match (across, up) {
        // The grate for the drops. The other place that is dark has the small lights.
        (2..=17, 0..=1) if across % 2 == 0 => metal.base(),
        (_, 0..=1) | (2..=10, 14..=17) => dark.shade(),
        // The cup and its handle.
        (8..=12, 6) | (8, 3..=5) => cup.light(),
        (9..=11, 2) | (12, 3..=5) => cup.shade(),
        (9..=11, 3..=5) => cup.base(),
        (13, 3 | 5) | (14, 4) => cup.deep(),
        // What falls into it, and where it comes from. The pipe at its left is for the milk, and the round thing above
        // tells how much pressure there is.
        (10, 7..=8) => Material::Leather.base(),
        (9..=11, 9) | (3, 4..=5) | (13..=16, 14 | 18) | (12 | 17, 15..=17) => metal.shade(),
        (7..=13, 10..=11) | (4, 5..=11) => metal.light(),
        (6, 10) => dark.light(),
        (2..=17, 2..=11) => dark.line(),
        (_, 12) => color.light(),
        (14, 16) | (15, 17) => Material::Coral.shade(),
        (13..=16, 15..=17) => cup.light(),
        (19, _) => color.shade(),
        (0, _) | (_, 19) => color.light(),
        _ => color.base(),
    }
}

/// The place is the middle of its lower end, and its handle is at the right.
pub(super) fn cup(canvas: &mut Canvas, (x, y): (i32, i32), color: Material) {
    add_outlined(canvas, |cup| {
        cup.fill(x + 3, y - 4, 2, 3, color.shade());
        cup.clear(x + 3, y - 3);
        paint_turned(
            cup,
            (x, y),
            0..6,
            |h| if h == 0 { 2 } else { 3 },
            |_, tone| color.with(tone),
            |across, down| {
                if is_in_the_round((across, down), 2) {
                    color.deep()
                } else {
                    color.light()
                }
            },
        );
    });
}

/// Set into the counter: its farther sides are what is seen of it.
fn sink(kitchen: &mut Canvas) {
    let metal = Material::Steel;
    let basin = cuboid(22..44, -9..11, COUNTER_HEIGHT..COUNTER_HEIGHT);
    basin.paint_top(kitchen, |a, b| {
        let (from_left, from_right) = (a - basin.a.start, b - basin.b.start);
        let is_edge = from_the_edge(&basin, (a, b), 3)? < 2;
        let is_drain = is_in_the_round((a - b - 27, i32::midpoint(a, b) - 19), 3);
        Some(match from_left.min(from_right) {
            _ if is_edge => metal.light(),
            _ if is_drain => metal.line(),
            // One of the two sides looks away from the light.
            2..=6 if from_left < from_right => metal.deep(),
            2..=6 => metal.shade(),
            _ => metal.base(),
        })
    });
    let (x, y) = on_screen(32, -11, COUNTER_HEIGHT);
    add_outlined(kitchen, |tap| {
        tap.fill(x - 1, y - 2, 4, 2, metal.shade());
        tap.fill(x, y - 15, 2, 14, metal.base());
        tap.fill(x, y - 15, 1, 14, metal.light());
        tap.fill(x - 6, y - 16, 8, 2, metal.light());
        tap.fill(x - 6, y - 14, 2, 3, metal.base());
        tap.fill(x + 2, y - 7, 3, 1, metal.shade());
    });
    // Soap, away from the bottles.
    let (x, y) = on_screen(18, -9, COUNTER_HEIGHT);
    add_outlined(kitchen, |soap| {
        soap.fill(x, y - 7, 4, 7, Material::Mint.base());
        soap.fill(x, y - 7, 1, 7, Material::Mint.light());
        soap.fill(x + 1, y - 5, 2, 2, Material::Paper.light());
        soap.fill(x + 1, y - 10, 1, 3, Material::Ebony.base());
        soap.fill(x - 1, y - 10, 3, 1, Material::Ebony.base());
    });
}

/// Of glass, with something of one color to drink.
fn bottle(kitchen: &mut Canvas, place: (i32, i32), color: Material) {
    add_outlined(kitchen, |bottle| {
        paint_turned(
            bottle,
            place,
            0..14,
            |h| if h < 9 { 3 } else { 1 },
            |h, tone| match h {
                3..=5 => Material::Paper.with(tone),
                12.. => Material::Ebony.base(),
                _ => color.with(tone),
            },
            |_, _| Material::Ebony.light(),
        );
    });
}

/// Water with slices of lemon, and a tap.
fn jug(kitchen: &mut Canvas, (x, y): (i32, i32)) {
    let (metal, water) = (Material::Steel, Material::Ocean);
    add_outlined(kitchen, |jug| {
        paint_turned(
            jug,
            (x, y),
            0..18,
            |h| if (2..16).contains(&h) { 6 } else { 7 },
            |h, tone| match (h, tone) {
                (0..=1 | 16.., _) => metal.with(tone),
                (13..=15, Tone::Light) => Material::Mist.light(),
                (13..=15, _) => Material::Mist.base(),
                (12, _) => Material::Paper.light(),
                (_, Tone::Light) => Material::Mist.light(),
                (_, Tone::Base) => water.light(),
                _ => water.base(),
            },
            |across, down| {
                if is_in_the_round((across, down), 3) {
                    metal.base()
                } else {
                    metal.light()
                }
            },
        );
        jug.fill(x - 1, y - 20, 2, 2, metal.shade());
    });
    for (across, up) in [(0, 9), (-4, 6), (2, 4)] {
        kitchen.fill(x + across, y - up, 3, 2, Material::Glow.base());
        kitchen.set(x + across + 1, y - up, Material::Glow.light());
    }
    // It is over the edge, for a cup to go below it.
    kitchen.fill(x - 2, y + 1, 3, 2, Material::Ebony.base());
    kitchen.set(x - 2, y + 3, Material::Ebony.shade());
}

pub(super) fn water(style: OfficeStyle) -> Art {
    match style {
        OfficeStyle::Startup => water_cooler(Material::Chalk, Material::Steel).into(),
        OfficeStyle::Corporate => water_cooler(Material::Fog, Material::Graphite).into(),
        OfficeStyle::GamerStudio => fridge(),
    }
}

/// With a tap for cold water and one for hot water.
fn water_cooler(body: Material, dark: Material) -> Canvas {
    const HEIGHT: i32 = 36;
    let mut cooler = canvas_for(-16..16, -16..16, 0..60);
    let shape = cuboid(-10..10, -10..10, 0..HEIGHT);
    add_outlined(&mut cooler, |cooler| {
        paint_sides(cooler, &shape, [body.light(), body.base(), body.shade()]);
        shape.paint_left(cooler, |a, h| {
            Some(front_of_the_cooler((body, dark), a + 10, h))
        });
        shape.paint_right(cooler, |b, h| {
            Some(match (b, h) {
                (_, 0..=1) => Material::Ebony.shade(),
                // The cups that nobody used yet, one in the other.
                (-2..=2, 14..=30) => match (b, h) {
                    (-2, _) => Material::Paper.shade(),
                    (2, _) => Material::Paper.deep(),
                    _ if h % 3 == 0 => Material::Paper.deep(),
                    _ => Material::Paper.base(),
                },
                (-3 | 3, 14..=32) | (-3..=3, 31..=32) => dark.shade(),
                (_, 35) => body.base(),
                _ => body.shade(),
            })
        });
    });
    add_outlined(&mut cooler, |bottle| {
        let (glass, water) = (Material::Mist, Material::Ocean);
        paint_turned(
            bottle,
            (0, 0),
            HEIGHT..HEIGHT + 19,
            |h| match h - HEIGHT {
                ..=1 => 5,
                2 | 17 => 9,
                18 => 7,
                _ => 10,
            },
            |h, tone| match (h - HEIGHT, tone) {
                // Up to where it is full.
                (..=11, Tone::Light) => glass.light(),
                (..=11, Tone::Base) => water.light(),
                (..=11, _) => water.base(),
                (12, _) | (_, Tone::Light) => Material::Paper.light(),
                (15, _) => glass.deep(),
                (_, Tone::Base) => glass.base(),
                _ => glass.shade(),
            },
            |_, _| glass.light(),
        );
        // Bubbles that go up.
        for (x, y) in [(2, -40), (3, -44), (-1, -42)] {
            bottle.set(x, y, Material::Paper.light());
        }
    });
    cooler
}

/// 20 pixels wide and 36 high.
fn front_of_the_cooler((body, dark): (Material, Material), across: i32, h: i32) -> Ink {
    match (across, h) {
        (_, 0..=1) => Material::Ebony.shade(),
        // Two small signs: cold and hot.
        (5..=7, 31..=32) => Material::Ocean.base(),
        (12..=14, 31..=32) => Material::Coral.base(),
        // The taps, in a hollow with a grate for the drops.
        (6, 24..=27) | (5..=7, 28) => Material::Ocean.shade(),
        (13, 24..=27) | (12..=14, 28) => Material::Coral.shade(),
        (4..=15, 14..=15) if across % 2 == 0 => Material::Steel.light(),
        (4..=15, 14..=15) => dark.line(),
        (4..=15, 28..=29) | (4, 16..=27) => dark.deep(),
        (4..=15, 16..=27) => dark.shade(),
        // The door below.
        (3 | 16, 4..=10) | (3..=16, 10) => body.shade(),
        (13..=14, 7) => dark.base(),
        (_, 35) | (0, _) | (3..=16, 13) => body.light(),
        _ => body.base(),
    }
}

/// A glass door with cans, lit from the inside.
fn fridge() -> Art {
    const HEIGHT: i32 = 50;
    let foam = Material::Foam;
    let mut fridge = canvas_for(-16..16, -16..16, 0..HEIGHT);
    let shape = cuboid(-12..12, -12..12, 0..HEIGHT);
    add_outlined(&mut fridge, |fridge| {
        shape.paint(fridge, foam);
        shape.paint_left(fridge, |a, h| {
            Some(match (a, h) {
                (_, 0..=1) => foam.line(),
                (9, 14..=34) => Material::Steel.light(),
                (10, 14..=34) => Material::Steel.deep(),
                (-12, _) | (_, 49) => foam.light(),
                _ => foam.base(),
            })
        });
        shape.paint_right(fridge, |b, h| {
            let is_slit = (-7..=6).contains(&b) && matches!(h, 5 | 8 | 11);
            Some(match (b, h) {
                (_, 0..=1) => foam.line(),
                _ if is_slit => foam.line(),
                (_, 49) => foam.base(),
                // What somebody stuck on it.
                (-6..=-1, 32..=37) => sticker(-1 - b, h - 32).unwrap_or(foam.shade()),
                _ => foam.shade(),
            })
        });
    });
    let mut light = fridge.another();
    shape.paint_left(&mut light, |a, h| {
        let (across, up) = (a + 10, h - 4);
        if h == 46 {
            return (0..=18).contains(&across).then(|| Material::Cyan.shade());
        }
        ((0..18).contains(&across) && (0..40).contains(&up)).then(|| behind_the_glass(across, up))
    });
    Art::with_glow(fridge, light)
}

/// Three shelves of 13 pixels with four cans each.
fn behind_the_glass(across: i32, up: i32) -> Ink {
    const CANS: [Material; 5] = [
        Material::Cyan,
        Material::Coral,
        Material::Lime,
        Material::Magenta,
        Material::Glow,
    ];
    let (metal, mist) = (Material::Steel, Material::Mist);
    let (shelf, on_the_shelf) = (up / 13, up % 13);
    let (can, along) = ((across - 1).div_euclid(4), (across - 1).rem_euclid(4));
    // One can is missing: somebody was thirsty.
    let is_a_can = along < 3 && can < 4 && (shelf, can) != (1, 2) && shelf < 3;
    let color = cycle(&CANS, can * 2 + shelf);
    match on_the_shelf {
        _ if shelf == 3 => mist.light(),
        0 => metal.shade(),
        1 => metal.light(),
        2..=8 if is_a_can => match (along, on_the_shelf) {
            (_, 8) => metal.light(),
            (1, 4..=6) => Material::Paper.light(),
            (0, _) => color.light(),
            (1, _) => color.base(),
            _ => color.shade(),
        },
        // The glass shines.
        _ if (across + up / 2) % 18 < 2 => Material::Paper.light(),
        _ => mist.base(),
    }
}

/// A small smile.
fn sticker(across: i32, up: i32) -> Option<Ink> {
    let yellow = Material::Glow;
    Some(match (across, up) {
        (0 | 5, 0 | 5) => return None,
        (1 | 4, 2..=4) | (2..=3, 1) => yellow.line(),
        _ => yellow.shade(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Who takes a coffee stands before the first tile, at the lower left: the cup is there, right below what falls.
    #[test]
    fn the_coffee_falls_into_the_cup() {
        let is_cup = |across, up| {
            front_of_the_machine(Material::Steel, across, up).material == Material::Paper
        };
        let is_coffee = |across, up| {
            front_of_the_machine(Material::Steel, across, up).material == Material::Leather
        };
        let falls: Vec<(i32, i32)> = (0..20)
            .flat_map(|across| (0..20).map(move |up| (across, up)))
            .filter(|(across, up)| is_coffee(*across, *up))
            .collect();
        assert_ne!(falls, []);
        for (across, up) in falls {
            let below = (0..up).rev().find(|up| !is_coffee(across, *up));
            assert!(below.is_some_and(|up| is_cup(across, up)), "{across}, {up}");
            assert!(
                is_cup(across - 1, 4) && is_cup(across + 1, 4),
                "it is in the middle"
            );
        }
        for style in OfficeStyle::ALL {
            let kitchen = kitchenette(style).image;
            let coffee: Vec<(i32, i32)> = kitchen
                .positions()
                .filter(|(x, y)| {
                    let ink = kitchen.get(*x, *y);
                    ink == Some(Material::Leather.base())
                })
                .collect();
            assert!(!coffee.is_empty(), "{style:?}: nobody sees it");
            // The front of the machine, on the left half of the first tile.
            assert!(
                coffee.iter().all(|(x, _)| (-24..0).contains(x)),
                "{style:?}: {coffee:?}"
            );
        }
    }
}
