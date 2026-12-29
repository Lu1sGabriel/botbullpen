//! What only the room of the orchestrator has: the desk where the others are received, a picture in a frame of gold, and
//! something to smile about. It has to be known at first sight, without a word.

use super::PAIR;
use super::canvas::Canvas;
use super::desks::smoke;
use super::palette::{Ink, Material};
use super::shapes::{Art, Turn, add_box, add_grid, canvas, cuboid, on_screen, paint_sides};
use super::wall_decorations::add_framed;
use crate::office_life::{Direction, Screen};
use crate::office_style::OfficeStyle;

/// Lower than the hands of who sits behind it.
const DESK_HEIGHT: i32 = 14;
/// The metal of everything here.
const GOLD: Material = Material::Mustard;

/// Closed to the front, of dark wood with a line of gold. Nothing on it hides who sits behind: a plan on paper, one small
/// thing, and a laptop that is drawn apart.
pub(super) fn executive_desk(style: OfficeStyle) -> Art {
    let wood = match style {
        OfficeStyle::Startup => Material::Walnut,
        OfficeStyle::Corporate => Material::Espresso,
        OfficeStyle::GamerStudio => Material::Ebony,
    };
    let turn = Turn(Direction::SouthEast);
    let mut desk = canvas();
    let body = cuboid(-5..7, -6..21, 0..DESK_HEIGHT - 2);
    body.paint(&mut desk, wood);
    turn.paint_front(&body, &mut desk, |along, h| Some(panel_ink(wood, along, h)));
    body.paint_left(&mut desk, |a, h| {
        let is_edge = h == 0 || a == -5 || a == 6;
        Some(if is_edge { wood.deep() } else { wood.base() })
    });
    desk.outline();
    let mut top = desk.another();
    let plate = cuboid(-6..8, -7..22, DESK_HEIGHT - 2..DESK_HEIGHT);
    paint_sides(&mut top, &plate, [wood.base(), GOLD.base(), GOLD.shade()]);
    plate.paint_top(&mut top, |a, b| {
        let is_rim = a == 7 || b == 21;
        // A pad of leather where the papers are.
        let is_pad = (-4..6).contains(&a) && (-6..8).contains(&b);
        Some(match () {
            () if is_rim => wood.light(),
            () if is_pad => Material::Plum.shade(),
            () => wood.base(),
        })
    });
    top.outline();
    desk.put(&top, false);
    plan_on_paper(&mut desk);
    let corner = on_screen(-3, 18, DESK_HEIGHT);
    match style {
        OfficeStyle::Startup => rubber_duck(&mut desk, corner),
        OfficeStyle::Corporate => swinging_balls(&mut desk, corner),
        OfficeStyle::GamerStudio => {
            let mut light = desk.another();
            turn.light_front(&plate, &mut light, |_, h| {
                (h == DESK_HEIGHT - 1).then(|| Material::Glow.shade())
            });
            plate.paint_left(&mut light, |_, h| {
                (h == DESK_HEIGHT - 1).then(|| Material::Glow.shade())
            });
            turn.light_front(&body, &mut light, |along, h| {
                is_in_the_crown(along - 8, h - 2).then(|| Material::Glow.shade())
            });
            game_pad(&mut desk, corner);
            return Art::with_glow(desk, light);
        }
    }
    desk.into()
}

/// Seen from behind, with a mark on the lid that is on while the computer is. It is so low that the face and the hands of who
/// uses it are over it.
pub(super) fn laptop(style: OfficeStyle, screen: Screen) -> Art {
    let (case, mark) = match style {
        OfficeStyle::Startup => (Material::Steel, Material::Tangerine),
        OfficeStyle::Corporate => (Material::Graphite, GOLD),
        OfficeStyle::GamerStudio => (Material::Foam, Material::Glow),
    };
    let mut image = canvas();
    let keys = cuboid(-3..4, -5..7, DESK_HEIGHT..DESK_HEIGHT + 1);
    keys.paint(&mut image, case);
    let lid = cuboid(4..5, -5..7, DESK_HEIGHT..DESK_HEIGHT + 9);
    paint_sides(&mut image, &lid, [case.light(), case.shade(), case.base()]);
    image.outline();
    let mut light = image.another();
    let is_on = screen != Screen::Off;
    let target = if is_on { &mut light } else { &mut image };
    let ink = match screen {
        Screen::Off => case.deep(),
        // It changes with the lines on the screen, which nobody sees from here.
        Screen::Lines { frame } if frame % 2 == 0 => mark.light(),
        Screen::Smoking { .. } => Material::Coral.base(),
        Screen::On | Screen::Lines { .. } => mark.base(),
    };
    lid.paint_right(target, |b, h| {
        let is_mark = (0..2).contains(&b) && (DESK_HEIGHT + 4..DESK_HEIGHT + 6).contains(&h);
        is_mark.then_some(ink)
    });
    if let Screen::Smoking { frame } = screen {
        // It goes up beside the head. The laptop is still of the old size, with a pixel for each pair.
        let smoke = smoke(frame);
        for (x, y) in image.positions() {
            if let Some(ink) = smoke.get(x * PAIR, y * PAIR) {
                image.set(x + 14, y + 6, ink);
            }
        }
    }
    if is_on {
        Art::with_glow(image, light)
    } else {
        image.into()
    }
}

/// Low, for the board over it: what the office won, and the world.
pub(super) fn credenza(style: OfficeStyle) -> Art {
    const HEIGHT: i32 = 13;
    const CUP: [&str; 9] = [
        "ggggggg", "g.ggg.g", "g.ggg.g", ".ggggg.", "..ggg..", "...g...", "...g...", "..www..",
        ".wwwww.",
    ];
    const GLOBE: [&str; 10] = [
        "..sss..", ".slsss.", "sllssls", "slsslls", "sssslls", ".sslss.", "..sss..", "...g...",
        "..ggg..", ".ggggg.",
    ];
    let wood = match style {
        OfficeStyle::Startup => Material::Walnut,
        OfficeStyle::Corporate => Material::Espresso,
        OfficeStyle::GamerStudio => Material::Ebony,
    };
    let turn = Turn(Direction::SouthEast);
    let mut cabinet = canvas();
    let body = cuboid(-7..3, -6..22, 0..HEIGHT);
    body.paint(&mut cabinet, wood);
    turn.paint_front(&body, &mut cabinet, |along, h| {
        let across = along % 9;
        Some(match () {
            () if h == 0 => wood.line(),
            () if across == 0 || h == HEIGHT - 1 => wood.deep(),
            () if across == 7 && (6..9).contains(&h) => GOLD.base(),
            () => wood.base(),
        })
    });
    cabinet.outline();
    let ink_of = |letter| {
        Some(match letter {
            'w' => wood.deep(),
            's' => Material::Ocean.base(),
            'l' => Material::Mint.base(),
            _ => GOLD.base(),
        })
    };
    for (b, rows) in [(0, CUP.as_slice()), (13, GLOBE.as_slice())] {
        let (x, y) = on_screen(-2, b, HEIGHT);
        let height = i32::try_from(rows.len()).unwrap_or(0);
        add_grid(&mut cabinet, rows, (x - 3, y - height + 1), ink_of);
    }
    cabinet.into()
}

/// Two raised panels.
fn panel_ink(wood: Material, along: i32, h: i32) -> Ink {
    let across = along % 13;
    let is_groove = across == 2 || across == 11 || h == 2 || h == 9;
    let is_inside = (2..=11).contains(&across) && (2..=9).contains(&h);
    match () {
        () if h == 0 => wood.line(),
        () if is_inside && is_groove => wood.deep(),
        () if is_inside => wood.light(),
        () => wood.base(),
    }
}

/// The work of who sits here: to plan and to read.
fn plan_on_paper(desk: &mut Canvas) {
    let sheet = cuboid(-2..6, 9..19, DESK_HEIGHT..DESK_HEIGHT);
    sheet.paint_top(desk, |a, b| {
        let is_line = (a == 1 && (11..17).contains(&b)) || (b == 14 && (0..4).contains(&a));
        Some(if is_line {
            Material::Ocean.base()
        } else {
            Material::Paper.light()
        })
    });
}

/// To explain a problem to, until the answer comes by itself.
fn rubber_duck(desk: &mut Canvas, (x, y): (i32, i32)) {
    const DUCK: [&str; 7] = [
        "...yyy..", "..yyyey.", "..yyyoo.", "y.yyyy..", "yyyyyyy.", "yyyyyyy.", ".yyyyy..",
    ];
    add_grid(desk, &DUCK, (x - 4, y - 6), |letter| {
        Some(match letter {
            'e' => Material::Raven.line(),
            'o' => Material::Tangerine.shade(),
            _ => GOLD.light(),
        })
    });
}

/// Balls that hit each other, on threads.
fn swinging_balls(desk: &mut Canvas, (x, y): (i32, i32)) {
    const BALLS: [&str; 9] = [
        "ggggggggg",
        "g.......g",
        "g.t.t.t.g",
        "g.t.t.t.g",
        "g.t.t.t.g",
        "gsssssssg",
        "gsssssssg",
        "g.......g",
        "ggggggggg",
    ];
    let mut balls = desk.another();
    balls.grid(&BALLS, (x - 5, y - 8), |letter| {
        Some(match letter {
            'g' => GOLD.base(),
            't' => Material::Steel.shade(),
            _ => Material::Steel.light(),
        })
    });
    balls.outline();
    desk.put(&balls, false);
}

fn game_pad(desk: &mut Canvas, (x, y): (i32, i32)) {
    const PAD: [&str; 5] = [
        "..yy..yy..",
        ".yyyyyyyy.",
        "yykyyyycyy",
        "yyyyyyyyyy",
        "yy......yy",
    ];
    add_grid(desk, &PAD, (x - 5, y - 4), |letter| {
        Some(match letter {
            'k' => Material::Ebony.deep(),
            'c' => Material::Magenta.shade(),
            _ => GOLD.base(),
        })
    });
}

/// Three points on a band. The numbers count from its lower left end.
fn is_in_the_crown(x: i32, y: i32) -> bool {
    const ROWS: [&[u8; 11]; 8] = [
        b"###########",
        b"###########",
        b"...........",
        b"###########",
        b"#####.#####",
        b"###..#..###",
        b"#...###...#",
        b"#....#....#",
    ];
    let cell = usize::try_from(y)
        .ok()
        .and_then(|y| ROWS.get(y))
        .zip(usize::try_from(x).ok())
        .and_then(|(row, x)| row.get(x));
    cell == Some(&b'#')
}

/// What hangs on the wall behind the desk.
pub(super) fn piece_of_honour(style: OfficeStyle) -> Art {
    const PLACE: (std::ops::Range<i32>, std::ops::Range<i32>) = (-7..9, 29..48);
    let mut wall = canvas();
    let side = Direction::NorthEast;
    let is_frame = |x: i32, y: i32| x == 0 || x == 15 || y == 0 || y == 18;
    match style {
        // Large shapes in the colors of the office.
        OfficeStyle::Startup => {
            add_framed(&mut wall, side, PLACE, GOLD, |x, y| {
                let is_in_the_circle = |(center_x, center_y): (i32, i32), reach: i32| {
                    (x - center_x).pow(2) + (y - center_y).pow(2) < reach
                };
                match () {
                    () if is_frame(x, y) => GOLD.base(),
                    () if is_in_the_circle((10, 13), 12) => Material::Coral.base(),
                    () if is_in_the_circle((5, 5), 26) => Material::Lagoon.base(),
                    () if x + y < 12 => Material::Lime.base(),
                    () if x > 10 && y < 8 => Material::Navy.base(),
                    () => Material::Linen.base(),
                }
            });
            wall.into()
        }
        // The one who founded the company.
        OfficeStyle::Corporate => {
            const CAT: [&[u8; 14]; 17] = [
                b"rrrrrrrrrrrrrr",
                b"rrrrrrrrrrrrrr",
                b"rrcrrrrrrrcrrr",
                b"rrccrrrrrccrrr",
                b"rrcpcccccpcrrr",
                b"rrccccccccccrr",
                b"rrccccccccccrr",
                b"rrceeccceeccrr",
                b"rrceeccceeccrr",
                b"rrcccwpwccccrr",
                b"rrccwwwwwccrrr",
                b"rrrrccccccrrrr",
                b"rrrnwwtwwnnrrr",
                b"rrnnnwtwnnnnrr",
                b"rnnnnntnnnnnnr",
                b"rnnnnntnnnnnnr",
                b"rnnnnntnnnnnnr",
            ];
            add_framed(&mut wall, side, PLACE, GOLD, |x, y| {
                let row = usize::try_from(17 - y).ok().and_then(|row| CAT.get(row));
                let column = usize::try_from(x - 1).ok();
                match row.zip(column).and_then(|(row, column)| row.get(column)) {
                    Some(b'c') => Material::Tangerine.base(),
                    Some(b'p') => Material::Coral.base(),
                    Some(b'e') => Material::Raven.line(),
                    Some(b'w') => Material::Paper.base(),
                    Some(b't') => Material::Berry.shade(),
                    Some(b'n') => Material::Navy.deep(),
                    Some(_) => Material::Lagoon.deep(),
                    None => GOLD.base(),
                }
            });
            wall.into()
        }
        // A crown of light, in a frame.
        OfficeStyle::GamerStudio => {
            add_framed(&mut wall, side, PLACE, GOLD, |x, y| {
                if is_frame(x, y) {
                    GOLD.shade()
                } else {
                    Material::Night.line()
                }
            });
            let mut light = wall.another();
            cuboid(PLACE.0, -9..-7, PLACE.1).paint_left(&mut light, |a, h| {
                let (x, y) = (a + 7 - 3, h - 29 - 5);
                match () {
                    () if is_in_the_crown(x, y) => Some(Material::Glow.base()),
                    () if is_in_the_crown(x - 1, y) || is_in_the_crown(x + 1, y) => {
                        Some(Material::Halo.base())
                    }
                    () => None,
                }
            });
            Art::with_glow(wall, light)
        }
    }
}

/// Beside the way in.
pub(super) fn keepsake(style: OfficeStyle) -> Art {
    match style {
        OfficeStyle::Startup => gong().into(),
        OfficeStyle::Corporate => golf().into(),
        OfficeStyle::GamerStudio => golden_stick(),
    }
}

/// For when something is ready. People pass behind it, so it is lower than a real one.
fn gong() -> Canvas {
    let turn = Turn(Direction::SouthEast);
    let wood = Material::Walnut;
    let mut gong = canvas();
    for side in [-9, 7] {
        add_box(&mut gong, &cuboid(-4..4, side..side + 2, 0..2), wood);
        add_box(&mut gong, &cuboid(-1..1, side..side + 2, 2..22), wood);
    }
    add_box(&mut gong, &cuboid(-1..1, -11..11, 20..23), wood);
    let mut plate = gong.another();
    let disc = cuboid(-1..0, -8..8, 3..19);
    turn.paint_across(&disc, &mut plate, |side, h| {
        // Doubled, for the middle to be between two pixels.
        let (x, y) = (2 * side + 1, 2 * (h - 11) + 1);
        Some(match x * x + y * y {
            190.. => return None,
            140.. => GOLD.shade(),
            90.. => GOLD.base(),
            16.. => GOLD.light(),
            _ => GOLD.shade(),
        })
    });
    plate.outline();
    gong.put(&plate, false);
    gong
}

/// A strip of green with a hole, a flag, a ball and a club. The ball never moves.
fn golf() -> Canvas {
    let green = Material::Foliage;
    let mut golf = canvas();
    let strip = cuboid(-6..6, -7..14, 0..1);
    strip.paint(&mut golf, green);
    strip.paint_top(&mut golf, |a, b| {
        let is_hole = (-1..=1).contains(&a) && (-3..=-1).contains(&b);
        Some(match () {
            () if is_hole => green.line(),
            () if (b + 7) % 6 < 3 => green.base(),
            () => green.light(),
        })
    });
    golf.outline();
    let (x, y) = on_screen(0, -2, 0);
    let mut flag = golf.another();
    flag.fill(x, y - 24, 1, 24, Material::Paper.light());
    for (row, width) in [8, 7, 5, 3].into_iter().enumerate() {
        let row = i32::try_from(row).unwrap_or(0);
        flag.fill(x + 1, y - 24 + row, width, 1, Material::Coral.base());
    }
    flag.outline();
    golf.put(&flag, false);
    let (x, y) = on_screen(1, 7, 1);
    let mut ball = golf.another();
    ball.fill(x - 1, y - 2, 3, 3, Material::Paper.light());
    ball.outline();
    golf.put(&ball, false);
    golf
}

/// The controls of an arcade, won or bought.
fn golden_stick() -> Art {
    const BALL: [&str; 7] = [
        "..yyy..", ".yyyyy.", "yyyyyyy", "yyyyyyy", "yyyyyyy", ".yyyyy.", "..yyy..",
    ];
    let mut stick = canvas();
    add_box(&mut stick, &cuboid(-6..6, -6..6, 0..11), Material::Ebony);
    add_box(&mut stick, &cuboid(-5..5, -5..5, 11..15), GOLD);
    let (x, y) = on_screen(0, 0, 15);
    let mut column = stick.another();
    column.fill(x - 1, y - 9, 2, 9, GOLD.shade());
    column.outline();
    stick.put(&column, false);
    add_grid(&mut stick, &BALL, (x - 4, y - 15), |_| Some(GOLD.base()));
    stick.outline();
    let mut light = stick.another();
    let band = cuboid(-6..6, -6..6, 8..9);
    band.paint_left(&mut light, |_, _| Some(Material::Glow.shade()));
    band.paint_right(&mut light, |_, _| Some(Material::Glow.shade()));
    Art::with_glow(stick, light)
}
