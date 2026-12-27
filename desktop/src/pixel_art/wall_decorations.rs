//! What hangs on the walls at the back.

use std::ops::Range;

use super::canvas::Canvas;
use super::palette::{Ink, Material};
use super::shapes::{Art, add_box, add_grid, canvas, cuboid, cycle, on_screen};
use crate::office_life::Direction;
use crate::office_style::OfficeStyle;

/// Something flat in a frame. `ink_of` gets how far it is from the left end, for who looks at it, and from the lower one.
pub(super) fn add_framed(
    wall: &mut Canvas,
    side: Direction,
    (along, h): (Range<i32>, Range<i32>),
    frame: Material,
    ink_of: impl Fn(i32, i32) -> Ink,
) {
    let mut picture = wall.another();
    let low = h.start;
    if side == Direction::NorthWest {
        let last = along.end - 1;
        let shape = cuboid(-9..-7, along, h);
        shape.paint_top(&mut picture, |_, _| Some(frame.light()));
        shape.paint_left(&mut picture, |_, _| Some(frame.shade()));
        shape.paint_right(&mut picture, |b, h| Some(ink_of(last - b, h - low)));
    } else {
        let first = along.start;
        let shape = cuboid(along, -9..-7, h);
        shape.paint_top(&mut picture, |_, _| Some(frame.light()));
        shape.paint_right(&mut picture, |_, _| Some(frame.shade()));
        shape.paint_left(&mut picture, |a, h| Some(ink_of(a - first, h - low)));
    }
    picture.outline();
    wall.put(&picture, false);
}

/// White, with notes and a drawing of a box. `column` is from the left and `row` from the top.
pub(super) fn whiteboard_ink((column, row): (i32, i32), (width, height): (i32, i32)) -> Ink {
    const NOTES: [(i32, i32, Material); 9] = [
        (3, 4, Material::Mustard),
        (8, 5, Material::CodePink),
        (13, 3, Material::Mint),
        (3, 10, Material::Mint),
        (9, 11, Material::Mustard),
        (24, 3, Material::Tangerine),
        (29, 4, Material::Mustard),
        (25, 9, Material::CodePink),
        (30, 10, Material::Ocean),
    ];
    if column == 0 || row == 0 || column == width - 1 || row == height - 1 {
        return Material::Steel.base();
    }
    let note = NOTES.into_iter().find(|(x, y, _)| {
        x + 4 < width && (*x..x + 4).contains(&column) && (*y..y + 4).contains(&row)
    });
    if let Some((_, y, color)) = note {
        return if row == y + 3 {
            color.shade()
        } else {
            color.base()
        };
    }
    let (x, y) = (column - 16, row - 9);
    let is_in_the_box = (0..7).contains(&x) && (0..5).contains(&y);
    let is_line = x == 0 || x == 6 || y == 0 || y == 4;
    if width > 30 && is_in_the_box && is_line {
        return Material::Ocean.shade();
    }
    if row == height - 3 && (4..width - 8).contains(&column) && column % 7 < 5 {
        return Material::Coral.base();
    }
    Material::Paper.light()
}

/// Over the desk of the orchestrator, on the left wall: the work of the team. It goes on the tile of the desk.
pub(super) fn task_board(style: OfficeStyle) -> Art {
    let mut wall = canvas();
    let side = Direction::NorthWest;
    match style {
        OfficeStyle::Startup => {
            let place = (-6..32, 33..52);
            add_framed(&mut wall, side, place, Material::Steel, |x, y| {
                whiteboard_ink((x, 18 - y), (38, 19))
            });
            wall.into()
        }
        // The bars of the year.
        OfficeStyle::Corporate => {
            const BARS: [i32; 6] = [2, 3, 3, 5, 6, 8];
            let place = (1..29, 34..49);
            add_framed(&mut wall, side, place, Material::Graphite, |x, y| {
                if x == 0 || x == 27 || y == 0 || y == 14 {
                    return Material::Graphite.base();
                }
                let bar = (x - 3).div_euclid(4);
                let is_bar = (x - 3).rem_euclid(4) < 3 && (0..6).contains(&bar) && y >= 2;
                match () {
                    () if is_bar && y < 4 + cycle(&BARS, bar) && bar == 5 => {
                        Material::Tangerine.base()
                    }
                    () if is_bar && y < 4 + cycle(&BARS, bar) => Material::Navy.light(),
                    () if y == 1 => Material::Fog.deep(),
                    () => Material::Paper.base(),
                }
            });
            wall.into()
        }
        // Three columns of lit cards.
        OfficeStyle::GamerStudio => {
            const CARDS: [(i32, i32, Material); 7] = [
                (2, 11, Material::Magenta),
                (2, 7, Material::Glow),
                (2, 3, Material::Magenta),
                (11, 11, Material::Cyan),
                (11, 7, Material::Glow),
                (20, 11, Material::CodeGreen),
                (20, 7, Material::CodeGreen),
            ];
            let mut light = wall.another();
            let place = (0..29, 31..48);
            add_framed(&mut wall, side, place, Material::Foam, |x, y| {
                let is_frame = x == 0 || x == 28 || y == 0 || y == 16;
                match () {
                    () if is_frame => Material::Foam.base(),
                    () if x == 9 || x == 18 => Material::Night.base(),
                    () => Material::Night.deep(),
                }
            });
            let shape = cuboid(-9..-7, 0..29, 31..48);
            shape.paint_right(&mut light, |b, h| {
                let (x, y) = (28 - b, h - 31);
                let card = CARDS.into_iter().find(|(left, low, _)| {
                    (*left..left + 6).contains(&x) && (*low..low + 3).contains(&y)
                });
                card.map(|(_, low, color)| {
                    if y == low {
                        color.shade()
                    } else {
                        color.base()
                    }
                })
            });
            Art::with_glow(wall, light)
        }
    }
}

/// Something on the right wall, on the first tile of a room.
pub(super) fn wall_piece(style: OfficeStyle, number: u8) -> Art {
    match (style, number % 3) {
        (OfficeStyle::Startup, number) => shelves(number % 2 == 0).into(),
        (OfficeStyle::Corporate, 0) => clock().into(),
        (OfficeStyle::Corporate, 1) => painting().into(),
        (OfficeStyle::Corporate, _) => calendar().into(),
        (OfficeStyle::GamerStudio, number) => tube_of_light(number),
    }
}

/// Two shelves with books and plants.
fn shelves(has_books_below: bool) -> Canvas {
    const BOOKS: [(i32, i32, Material); 4] = [
        (-6, 7, Material::Coral),
        (-4, 9, Material::Chalk),
        (-2, 8, Material::Ocean),
        (0, 6, Material::Mustard),
    ];
    const OTHERS: [(i32, i32, Material); 3] = [
        (4, 7, Material::Chalk),
        (6, 8, Material::Berry),
        (8, 6, Material::Chalk),
    ];
    const PLANT: [&str; 6] = [
        "..g...g", "g.gg.gg", "ggggggg", ".ggggg.", "..www..", "..www..",
    ];
    let mut wall = canvas();
    for (h, has_books) in [(24, has_books_below), (38, !has_books_below)] {
        add_box(
            &mut wall,
            &cuboid(-7..10, -8..-3, h..h + 2),
            Material::Birch,
        );
        let (things, plant): (&[(i32, i32, Material)], i32) = if has_books {
            (&BOOKS, 6)
        } else {
            (&OTHERS, -3)
        };
        for (a, height, color) in things {
            cuboid(*a..a + 2, -7..-4, h + 2..h + 2 + height).paint(&mut wall, *color);
        }
        let (x, y) = on_screen(plant, -5, h + 2);
        add_grid(&mut wall, &PLANT, (x - 3, y - 5), |letter| {
            Some(if letter == 'g' {
                Material::Foliage.base()
            } else {
                Material::Chalk.base()
            })
        });
    }
    wall
}

fn clock() -> Canvas {
    let mut wall = canvas();
    cuboid(-7..8, -9..-8, 32..48).paint_left(&mut wall, |a, h| {
        // Doubled, for the middle to be between two pixels.
        let (x, y) = (2 * a, 2 * (h - 40) + 1);
        Some(match x * x + y * y {
            197.. => return None,
            109.. => Material::Graphite.base(),
            _ if a == 0 && (39..44).contains(&h) => Material::Ebony.shade(),
            _ if h == 39 && (0..4).contains(&a) => Material::Coral.base(),
            _ => Material::Paper.base(),
        })
    });
    wall.outline();
    wall
}

const PICTURE: (Range<i32>, Range<i32>) = (-6..8, 31..46);

/// Hills, in the colors of the furniture.
fn painting() -> Canvas {
    let mut wall = canvas();
    let side = Direction::NorthEast;
    add_framed(&mut wall, side, PICTURE, Material::Graphite, |x, y| {
        let (near, far) = (3 + (x - 4).abs() / 2, 9 - (x - 9).abs());
        match () {
            () if x == 0 || x == 13 || y == 0 || y == 14 => Material::Graphite.base(),
            () if y <= near.min(6) => Material::Navy.base(),
            () if y <= far => Material::Slate.base(),
            () if (x - 4).pow(2) + (y - 11).pow(2) < 4 => Material::Glow.shade(),
            () => Material::Blush.base(),
        }
    });
    wall
}

fn calendar() -> Canvas {
    let mut wall = canvas();
    let side = Direction::NorthEast;
    add_framed(&mut wall, side, PICTURE, Material::Steel, |x, y| match () {
        () if y >= 12 => Material::Coral.base(),
        () if x == 13 || x % 3 == 0 || y % 3 == 0 => Material::Fog.shade(),
        () if (x / 3 + y / 3 * 5) % 7 == 3 => Material::Ocean.base(),
        () => Material::Paper.base(),
    });
    wall
}

/// A planet with a ring, a bolt or a heart.
fn tube_of_light(number: u8) -> Art {
    const RING: [(i32, i32); 8] = [
        (-9, 2),
        (-9, 0),
        (-6, -2),
        (-2, -3),
        (2, -3),
        (6, -2),
        (9, 0),
        (9, 2),
    ];
    const BOLT: [(i32, i32); 8] = [
        (1, 11),
        (-5, 0),
        (-1, 0),
        (-3, -11),
        (5, 2),
        (1, 2),
        (5, 11),
        (1, 11),
    ];
    const HEART: [(i32, i32); 11] = [
        (0, -8),
        (-7, -1),
        (-7, 4),
        (-5, 6),
        (-2, 6),
        (0, 4),
        (2, 6),
        (5, 6),
        (7, 4),
        (7, -1),
        (0, -8),
    ];
    let wall = canvas();
    let mut light = wall.another();
    let mut lines: Vec<(&[(i32, i32)], Material)> = Vec::new();
    match number {
        0 => lines.push((&RING, Material::Cyan)),
        1 => lines.push((&BOLT, Material::Glow)),
        _ => lines.push((&HEART, Material::Magenta)),
    }
    let is_planet = number == 0;
    cuboid(-7..14, -9..-8, 20..48).paint_left(&mut light, |a, h| {
        let (x, y) = (a - 3, h - 34);
        let on_a_line = lines.iter().find(|(points, _)| {
            points
                .windows(2)
                .any(|ends| matches!(ends, [from, to] if is_on_the_line((x, y), *from, *to)))
        });
        // The ring hides a part of it.
        let is_behind_the_ring = (-4 + x.abs() / 3..=-1 + x.abs() / 3).contains(&y);
        let is_body = is_planet && x * x + y * y <= 41 && !is_behind_the_ring;
        match on_a_line {
            Some((_, color)) => Some(color.base()),
            None => is_body.then(|| Material::Magenta.base()),
        }
    });
    add_shine(&mut light);
    Art::with_glow(wall, light)
}

/// One pixel wide, in the steps of a drawing by hand.
fn is_on_the_line(point: (i32, i32), from: (i32, i32), to: (i32, i32)) -> bool {
    let (across, up) = (to.0 - from.0, to.1 - from.1);
    let steps = across.abs().max(up.abs()).max(1);
    let after = |length: i32, step: i32| (length * step * 2 + steps).div_euclid(2 * steps);
    (0..=steps).any(|step| point == (from.0 + after(across, step), from.1 + after(up, step)))
}

/// The light around the tubes.
fn add_shine(light: &mut Canvas) {
    let tubes = light.clone();
    for (x, y) in tubes.positions() {
        if tubes.get(x, y).is_some() {
            continue;
        }
        let near = [(-1, 0), (1, 0), (0, 1), (0, -1)]
            .into_iter()
            .find_map(|(dx, dy)| tubes.get(x + dx, y + dy));
        if let Some(ink) = near {
            let shine = match ink.material {
                Material::Cyan => Material::CyanLight,
                Material::Magenta => Material::MagentaLight,
                _ => Material::Halo,
            };
            light.set(x, y, shine.base());
        }
    }
}

/// It hangs from an arm of the wall. The studio of games has its tubes, and needs none.
pub(super) fn lamp(style: OfficeStyle, wall: Direction, is_on: bool) -> Option<Art> {
    let (image, light) = match style {
        OfficeStyle::Startup => dome(),
        OfficeStyle::Corporate => panel_of_light(),
        OfficeStyle::GamerStudio => return None,
    };
    // This one is on all day, as in any office.
    let is_on = is_on || style == OfficeStyle::Corporate;
    let turned = |picture: Canvas| {
        if wall == Direction::NorthWest {
            picture.mirrored()
        } else {
            picture
        }
    };
    Some(Art {
        image: turned(image),
        glow: is_on.then(|| turned(light)),
    })
}

const HEIGHT_OF_THE_LAMPS: i32 = 58;

fn dome() -> (Canvas, Canvas) {
    let mut lamp = canvas();
    for b in -10..4 {
        let (x, y) = on_screen(0, b, HEIGHT_OF_THE_LAMPS);
        lamp.set(x, y, Material::Ebony.shade());
    }
    let (x, y) = on_screen(0, 3, HEIGHT_OF_THE_LAMPS);
    lamp.fill(x, y, 1, 9, Material::Ebony.base());
    let dome = [
        ".....mmm.....",
        "...mmmmmmm...",
        ".mmmmmmmmmmm.",
        "mmmmmmmmmmmmm",
    ];
    add_grid(&mut lamp, &dome, (x - 6, y + 7), |_| {
        Some(Material::Ebony.base())
    });
    let mut light = lamp.another();
    let bulb = [".wwwwwwwwwww.", "...wwwwwww..."];
    light.grid(&bulb, (x - 6, y + 11), |letter| {
        (letter == 'w').then(|| Material::Glow.light())
    });
    (lamp, light)
}

/// Flat, on two arms. It begins after what hangs on the wall beside it.
fn panel_of_light() -> (Canvas, Canvas) {
    let mut lamp = canvas();
    for a in [-4, 12] {
        for b in -10..-2 {
            let (x, y) = on_screen(a, b, HEIGHT_OF_THE_LAMPS);
            lamp.set(x, y, Material::Graphite.base());
        }
    }
    let panel = cuboid(
        -9..18,
        -3..5,
        HEIGHT_OF_THE_LAMPS - 1..HEIGHT_OF_THE_LAMPS + 1,
    );
    add_box(&mut lamp, &panel, Material::Fog);
    let mut light = lamp.another();
    panel.paint_left(&mut light, |_, _| Some(Material::Paper.light()));
    panel.paint_right(&mut light, |_, _| Some(Material::Mist.light()));
    (lamp, light)
}
