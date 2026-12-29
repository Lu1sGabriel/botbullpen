//! What only the room of the orchestrator has: the desk where the others are received, a picture in a frame of gold, and
//! something to smile about. It has to be known at first sight, without a word.
//!
//! They have 64x32 pixels in each tile, as the other desks.

use super::canvas::Canvas;
use super::desks::smoke;
use super::isometric::IsoBox;
use super::palette::{Ink, Material, Tone};
use super::shapes::{
    Art, Turn, add_grid, add_outlined, canvas_for, cuboid, darken_below, from_the_edge, is_a_vein,
    on_screen, paint_ball, paint_sides, paint_soft_shadow, paint_turned,
};
use crate::office_life::{Direction, Screen};
use crate::office_style::OfficeStyle;

/// Lower than the hands of who sits behind it.
const DESK_HEIGHT: i32 = 28;
/// The metal of everything here.
const GOLD: Material = Material::Mustard;
/// Of the desk: where it stands and what lies on it.
const BODY: ((i32, i32), (i32, i32)) = ((-10, 14), (-12, 42));
const PLATE: ((i32, i32), (i32, i32)) = ((-12, 16), (-14, 44));
/// Where the small thing is that makes who comes in smile.
const CORNER: (i32, i32) = (-6, 36);

fn wood_of(style: OfficeStyle) -> Material {
    match style {
        OfficeStyle::Startup => Material::Walnut,
        OfficeStyle::Corporate => Material::Espresso,
        OfficeStyle::GamerStudio => Material::Ebony,
    }
}

fn plate_of_the_desk() -> IsoBox {
    cuboid(
        PLATE.0.0..PLATE.0.1,
        PLATE.1.0..PLATE.1.1,
        DESK_HEIGHT - 4..DESK_HEIGHT,
    )
}

/// The last row of its top in that column, with the line around it.
pub(super) fn end_of_the_executive_desk(x: i32) -> i32 {
    plate_of_the_desk().lowest_row_at(x) + 1
}

/// Closed to the front, of dark wood with lines of gold. Nothing on it hides who sits behind: a plan on paper, a plate for
/// the name, one small thing, and a laptop that is drawn apart.
pub(super) fn executive_desk(style: OfficeStyle) -> Art {
    let wood = wood_of(style);
    let turn = Turn(Direction::SouthEast);
    let body = cuboid(BODY.0.0..BODY.0.1, BODY.1.0..BODY.1.1, 0..DESK_HEIGHT - 4);
    let plate = plate_of_the_desk();
    let has_a_crown = style == OfficeStyle::GamerStudio;
    let mut desk = canvas_for(plate.a.clone(), plate.b.clone(), 0..64);
    add_outlined(&mut desk, |layer| {
        turn.paint_front(&body, layer, |along, h| {
            Some(if has_a_crown {
                front_for_the_crown(wood, along, h)
            } else {
                front_of_the_desk(wood, along, h)
            })
        });
        turn.paint_flank(&body, layer, |a, h| {
            Some(side_of_the_desk(wood, a - BODY.0.0, h))
        });
    });
    add_outlined(&mut desk, |layer| {
        plate.paint_left(layer, |a, h| Some(edge_of_gold(a, h)));
        plate.paint_right(layer, |b, h| Some(edge_of_gold(b, h).darker()));
        plate.paint_top(layer, |a, b| Some(top_of_the_desk(wood, &plate, (a, b))));
    });
    lay_what_is_flat(&mut desk);
    let corner = on_screen(CORNER.0, CORNER.1, DESK_HEIGHT);
    let mut thing = desk.another();
    match style {
        OfficeStyle::Startup => rubber_duck(&mut thing, corner),
        OfficeStyle::Corporate => swinging_balls(&mut thing),
        OfficeStyle::GamerStudio => game_pad(&mut thing, corner),
    }
    let mut art = if has_a_crown {
        let mut light = desk.another();
        let line = |h: i32| (h == DESK_HEIGHT - 2).then(|| Material::Glow.shade());
        plate.paint_left(&mut light, |_, h| line(h));
        plate.paint_right(&mut light, |_, h| line(h));
        turn.light_front(&body, &mut light, |along, h| {
            part_of_the_crown(along - 16, h - 5)
        });
        Art::with_glow(desk, light)
    } else {
        desk.into()
    };
    art.put_before(&thing);
    art
}

/// The papers and the plate for the name, and what the thing in the corner darkens.
fn lay_what_is_flat(desk: &mut Canvas) {
    plan_on_paper(desk);
    plate_with_the_name(desk);
    let (a, b) = CORNER;
    darken_below(
        desk,
        &cuboid(a - 3..a + 9, b - 5..b + 6, DESK_HEIGHT..DESK_HEIGHT),
    );
}

/// Gold, with a small notch at every few pixels.
fn edge_of_gold(along: i32, h: i32) -> Ink {
    match DESK_HEIGHT - 1 - h {
        0 => GOLD.light(),
        3 => GOLD.deep(),
        _ if along.rem_euclid(6) == 0 => GOLD.shade(),
        _ => GOLD.base(),
    }
}

/// A frame around a panel that stands out: lit at its upper left, dark at its lower right, with a thin line of gold in it.
/// `None` outside of the frame.
fn raised_panel(wood: Material, (x, y): (i32, i32), (width, height): (i32, i32)) -> Option<Ink> {
    let (right, top) = (width - 1 - x, height - 1 - y);
    let from_edge = x.min(right).min(y).min(top);
    let is_lit = x == from_edge || top == from_edge;
    Some(match from_edge {
        ..0 => return None,
        0 if is_lit => wood.deep(),
        0 => wood.light(),
        1 if is_lit => wood.light(),
        1 => wood.deep(),
        3 => GOLD.shade(),
        _ => wood.base(),
    })
}

/// 54 pixels wide and 24 high: two raised panels, with a small shield of gold between them.
fn front_of_the_desk(wood: Material, along: i32, h: i32) -> Ink {
    if let Some(ink) = foot_of_the_furniture(wood, h) {
        return ink;
    }
    let from_middle = if along < 27 { 26 - along } else { along - 27 };
    match (from_middle, h) {
        (0..=1, 9..=17) | (2, 11..=17) if along < 27 => return GOLD.light(),
        (0..=1, 9..=17) | (2, 11..=17) => return GOLD.base(),
        (3, 12..=18) | (0..=2, 18) => return GOLD.deep(),
        (0..=1, 8) | (2, 8..=10) => return wood.deep(),
        _ => {}
    }
    let panel = |left: i32| raised_panel(wood, (along - left, h - 5), (20, 17));
    panel(3)
        .or_else(|| panel(31))
        .unwrap_or(if h == DESK_HEIGHT - 5 {
            wood.deep()
        } else {
            wood.shade()
        })
}

/// One wide panel, dark enough for the light on it.
fn front_for_the_crown(wood: Material, along: i32, h: i32) -> Ink {
    if let Some(ink) = foot_of_the_furniture(wood, h) {
        return ink;
    }
    match raised_panel(wood, (along - 3, h - 5), (48, 17)) {
        Some(ink) if ink.material == wood && ink.tone == Tone::Base => wood.shade(),
        Some(ink) => ink,
        None => wood.base(),
    }
}

/// Dark where shoes touch it, and a line of gold over it.
fn foot_of_the_furniture(wood: Material, h: i32) -> Option<Ink> {
    match h {
        0..=1 => Some(wood.line()),
        2 => Some(GOLD.shade()),
        3 => Some(wood.deep()),
        _ => None,
    }
}

/// 24 pixels wide.
fn side_of_the_desk(wood: Material, along: i32, h: i32) -> Ink {
    foot_of_the_furniture(wood, h)
        .or_else(|| raised_panel(wood, (along - 3, h - 5), (18, 17)))
        .unwrap_or(if h == DESK_HEIGHT - 5 {
            wood.deep()
        } else {
            wood.base()
        })
}

/// Polished wood with a thin line of gold in it, and a pad of leather where the papers are.
fn top_of_the_desk(wood: Material, plate: &IsoBox, (a, b): (i32, i32)) -> Ink {
    let pad = (a + 8).min(10 - a).min(b + 11).min(15 - b);
    let is_corner = (a + 8).min(10 - a) + (b + 11).min(15 - b) < 5;
    match () {
        () if a == plate.a.end - 1 || b == plate.b.end - 1 => wood.light(),
        () if pad >= 0 && is_corner => GOLD.base(),
        () if pad == 2 => Material::Plum.base(),
        () if pad >= 0 => Material::Plum.shade(),
        () if from_the_edge(plate, (a, b), 0) == Some(2) => GOLD.shade(),
        () if is_a_vein(a, b) => wood.shade(),
        () => wood.base(),
    }
}

/// The work of who sits here: to plan and to read. Boxes with what comes after what, and the pen of gold.
fn plan_on_paper(desk: &mut Canvas) {
    let (paper, ink) = (Material::Paper, Material::Ocean);
    let sheet = cuboid(-5..11, 17..37, DESK_HEIGHT..DESK_HEIGHT);
    darken_below(desk, &cuboid(-4..12, 17..38, DESK_HEIGHT..DESK_HEIGHT));
    add_outlined(desk, |layer| {
        sheet.paint_top(layer, |a, b| {
            let (down, along) = (a + 5, 36 - b);
            Some(match (down, along) {
                (2, 2..=9) => ink.deep(),
                (5..=8, 2..=6 | 13..=17) => ink.light(),
                (11..=13, 7..=12) => Material::Coral.light(),
                (6..=7, 7..=12) | (9..=10, 9..=10) => ink.shade(),
                (12, 14..=17) => paper.deep(),
                (15, _) | (_, 19) => paper.shade(),
                _ => paper.light(),
            })
        });
    });
    let pen = cuboid(-9..-8, 14..26, DESK_HEIGHT..DESK_HEIGHT + 1);
    pen.paint_top(desk, |_, b| {
        Some(if b > 23 {
            Material::Raven.base()
        } else {
            GOLD.light()
        })
    });
    pen.paint_right(desk, |_, _| Some(GOLD.deep()));
}

/// Of brass, on the edge that a visitor sees. The letters are too small to be read.
fn plate_with_the_name(desk: &mut Canvas) {
    let plate = cuboid(12..15, 20..38, DESK_HEIGHT..DESK_HEIGHT + 6);
    add_outlined(desk, |layer| {
        paint_sides(layer, &plate, [GOLD.light(), GOLD.base(), GOLD.shade()]);
        plate.paint_right(layer, |b, h| {
            let (along, up) = (37 - b, h - DESK_HEIGHT);
            Some(match (along, up) {
                (0 | 17, _) | (_, 0 | 5) => GOLD.base(),
                (3..=14, 2..=3) if along % 4 != 2 => GOLD.light(),
                _ => Material::Ebony.shade(),
            })
        });
    });
}

/// Seen from behind, with a mark on the lid that is on while the computer is. It is so low that the face and the hands of who
/// uses it are over it.
pub(super) fn laptop(style: OfficeStyle, screen: Screen) -> Art {
    let (case, mark) = match style {
        OfficeStyle::Startup => (Material::Steel, Material::Tangerine),
        OfficeStyle::Corporate => (Material::Graphite, GOLD),
        OfficeStyle::GamerStudio => (Material::Foam, Material::Glow),
    };
    // High enough for the smoke.
    let mut image = canvas_for(-16..16, -32..32, 0..132);
    paint_soft_shadow(
        &mut image,
        &cuboid(-6..14, -11..15, DESK_HEIGHT..DESK_HEIGHT),
    );
    let keys = cuboid(-6..8, -10..14, DESK_HEIGHT..DESK_HEIGHT + 2);
    let lid = cuboid(8..10, -10..14, DESK_HEIGHT..DESK_HEIGHT + 18);
    add_outlined(&mut image, |layer| {
        keys.paint(layer, case);
        keys.paint_left(layer, |a, h| {
            // Where a cable goes in.
            let is_hole = h == DESK_HEIGHT && matches!(a, -2..=-1 | 2..=3);
            Some(if is_hole { case.line() } else { case.base() })
        });
        paint_sides(layer, &lid, [case.light(), case.light(), case.base()]);
        lid.paint_right(layer, |b, h| {
            Some(match (b, h - DESK_HEIGHT) {
                // The hinges.
                (-7..=-4 | 7..=10, 0..=1) => case.line(),
                (_, 0..=1) => case.deep(),
                (13, _) => case.light(),
                (-10, _) => case.shade(),
                // The lid shines.
                _ if (b + h).rem_euclid(24) < 3 => case.light(),
                _ => case.base(),
            })
        });
    });
    let mut light = image.another();
    let is_on = screen != Screen::Off;
    let color = match screen {
        Screen::Off => case.deep(),
        // It changes with the lines on the screen, which nobody sees from here.
        Screen::Lines { frame } if frame % 2 == 0 => mark.light(),
        Screen::Smoking { .. } => Material::Coral.base(),
        Screen::On | Screen::Lines { .. } => mark.base(),
    };
    lid.paint_right(if is_on { &mut light } else { &mut image }, |b, h| {
        // A plain square: any figure here would look like the mark of somebody.
        let is_mark = (0..4).contains(&b) && (8..12).contains(&(h - DESK_HEIGHT));
        is_mark.then_some(color)
    });
    let mut art = Art {
        image,
        glow: is_on.then_some(light),
    };
    if let Screen::Smoking { frame } = screen {
        art.put_before(&smoke_beside_the_head(&art.image, frame));
    }
    art
}

/// The one of every computer, from where this one stands.
fn smoke_beside_the_head(size: &Canvas, frame: u8) -> Canvas {
    const FROM_THE_DESK: (i32, i32) = (28, 12);
    let smoke = smoke(frame);
    let mut moved = size.another();
    for (x, y) in smoke.positions() {
        if let Some(ink) = smoke.get(x, y) {
            moved.set(x + FROM_THE_DESK.0, y + FROM_THE_DESK.1, ink);
        }
    }
    moved
}

/// Low, for the board over it: what the office won, some books, and the world.
pub(super) fn credenza(style: OfficeStyle) -> Art {
    const HEIGHT: i32 = 26;
    let wood = wood_of(style);
    let turn = Turn(Direction::SouthEast);
    let body = cuboid(-14..5, -11..43, 0..HEIGHT - 3);
    let plate = cuboid(-14..6, -12..44, HEIGHT - 3..HEIGHT);
    let mut cabinet = canvas_for(plate.a.clone(), plate.b.clone(), 0..56);
    add_outlined(&mut cabinet, |layer| {
        turn.paint_front(&body, layer, |along, h| {
            Some(doors_of_the_cabinet(wood, along, h))
        });
        turn.paint_flank(&body, layer, |a, h| {
            let panel = raised_panel(wood, (a + 12, h - 5), (15, 16));
            Some(
                foot_of_the_furniture(wood, h)
                    .or(panel)
                    .unwrap_or(wood.base()),
            )
        });
    });
    add_outlined(&mut cabinet, |layer| {
        paint_sides(layer, &plate, [wood.base(), wood.shade(), wood.deep()]);
        plate.paint_left(layer, |_, h| (h == HEIGHT - 1).then(|| wood.light()));
        plate.paint_right(layer, |_, h| (h == HEIGHT - 1).then(|| wood.base()));
        plate.paint_top(layer, |a, b| {
            let is_edge = a == plate.a.end - 1 || b == plate.b.end - 1;
            Some(match () {
                () if is_edge => wood.light(),
                () if is_a_vein(a, b) => wood.shade(),
                () => wood.base(),
            })
        });
    });
    for b in [-1, 26] {
        let shadow = cuboid(-7..3, b - 5..b + 6, HEIGHT..HEIGHT);
        darken_below(&mut cabinet, &shadow);
    }
    cup_that_was_won(&mut cabinet, on_screen(-4, 0, HEIGHT));
    lying_books(&mut cabinet, HEIGHT);
    globe(&mut cabinet, on_screen(-4, 27, HEIGHT));
    cabinet.into()
}

/// Four doors, each two of them with their handles side by side. 54 pixels wide.
fn doors_of_the_cabinet(wood: Material, along: i32, h: i32) -> Ink {
    const DOOR: i32 = 13;
    if let Some(ink) = foot_of_the_furniture(wood, h) {
        return ink;
    }
    let (door, across) = ((along - 1).div_euclid(DOOR), (along - 1).rem_euclid(DOOR));
    if along == 0 || along == 53 {
        return wood.base();
    }
    let from_the_other = if door % 2 == 0 {
        DOOR - 1 - across
    } else {
        across
    };
    match (from_the_other, h) {
        (1, 12..=16) => GOLD.light(),
        (1, 11) => GOLD.deep(),
        (0, _) if door % 2 == 0 => wood.line(),
        (DOOR.., _) => wood.base(),
        _ => raised_panel(wood, (across - 1, h - 5), (DOOR - 1, 16)).unwrap_or(wood.shade()),
    }
}

/// Of gold, with two handles, on a foot of dark wood.
fn cup_that_was_won(cabinet: &mut Canvas, (x, y): (i32, i32)) {
    add_outlined(cabinet, |cup| {
        for (across, down, width, height) in [
            (-9, -20, 3, 1),
            (-9, -20, 1, 6),
            (-8, -14, 3, 1),
            (6, -20, 3, 1),
            (8, -20, 1, 6),
            (5, -14, 3, 1),
        ] {
            let ink = if across < 0 {
                GOLD.base()
            } else {
                GOLD.shade()
            };
            cup.fill(x + across, y + down, width, height, ink);
        }
        paint_turned(
            cup,
            (x, y),
            0..4,
            |h| 6 - h / 2,
            |_, tone| Material::Raven.with(tone),
            |_, _| Material::Raven.base(),
        );
        paint_turned(
            cup,
            (x, y),
            4..21,
            |h| match h {
                4 => 4,
                5..=8 => 1,
                9 => 3,
                10..=11 => 5,
                _ => 6,
            },
            |h, tone| {
                if h == 18 {
                    GOLD.with(tone.darker())
                } else {
                    GOLD.with(tone)
                }
            },
            |across, down| {
                let is_inside = across * across + 4 * down * down < 20;
                if is_inside { GOLD.deep() } else { GOLD.light() }
            },
        );
        // A star.
        cup.fill(x - 2, y - 13, 3, 1, Material::Paper.light());
        cup.fill(x - 1, y - 14, 1, 3, Material::Paper.light());
    });
}

/// One over the other, with letters of gold on their backs.
fn lying_books(cabinet: &mut Canvas, height: i32) {
    for (number, color) in (0..).zip([Material::Navy, Material::Berry]) {
        let low = height + number * 4;
        let book = cuboid(-9 + number..3 - number, 9 + number * 2..19, low..low + 4);
        add_outlined(cabinet, |layer| {
            book.paint(layer, color);
            book.paint_right(layer, |b, h| {
                Some(match (b, h - low) {
                    (12 | 16, 1..=2) => GOLD.shade(),
                    (13..=15, 2) => GOLD.base(),
                    (_, 3) => color.base(),
                    _ => color.shade(),
                })
            });
            // Its pages.
            book.paint_left(layer, |_, h| {
                Some(match h - low {
                    0 | 3 => color.shade(),
                    1 => Material::Paper.shade(),
                    _ => Material::Paper.base(),
                })
            });
        });
    }
}

/// The world, in an arc of gold on a foot.
fn globe(cabinet: &mut Canvas, (x, y): (i32, i32)) {
    /// Land that does not try to be any country.
    const LAND: [&str; 15] = [
        ".....##........",
        "...#####..#....",
        "..#######.##...",
        "..######...##..",
        "...####.....#..",
        "...##......###.",
        "....#.....####.",
        "....##...#####.",
        "...####...####.",
        "...#####...##..",
        "...#####...#...",
        "....###........",
        "....##.....#...",
        "....#.....##...",
        "...............",
    ];
    const RADIUS: i32 = 7;
    let middle = (x, y - 13);
    add_outlined(cabinet, |foot| {
        paint_turned(
            foot,
            (x, y),
            0..2,
            |_| 5,
            |_, tone| GOLD.with(tone),
            |_, _| GOLD.base(),
        );
        foot.fill(x - 1, y - 5, 2, 4, GOLD.shade());
    });
    add_outlined(cabinet, |arc| {
        // It leans a little, as the world does.
        for (across, down) in arc.positions() {
            let (dx, dy) = (across - middle.0, down - middle.1);
            let is_arc = (76..=98).contains(&(dx * dx + dy * dy)) && 2 * dx - dy < 6;
            if is_arc {
                let ink = if dy < 0 { GOLD.light() } else { GOLD.base() };
                arc.set(across, down, ink);
            }
        }
    });
    add_outlined(cabinet, |world| {
        paint_ball(world, middle, RADIUS, |(across, down), tone| {
            let row = usize::try_from(down + RADIUS).ok();
            let letter = row
                .and_then(|row| LAND.get(row))
                .zip(usize::try_from(across + RADIUS).ok())
                .and_then(|(row, column)| row.as_bytes().get(column));
            if letter == Some(&b'#') {
                Material::Mint.with(tone)
            } else {
                Material::Ocean.with(tone)
            }
        });
    });
}

/// To explain a problem to, until the answer comes by itself.
fn rubber_duck(desk: &mut Canvas, (x, y): (i32, i32)) {
    const DUCK: [&str; 14] = [
        ".......yyyy.....",
        "......yyyyyy....",
        ".....yLyyyyyy...",
        ".....yLyyeeyy...",
        ".....yyyyeeyooo.",
        ".....yyyyyyooooo",
        ".s....yyyyyyoo..",
        ".yy...syyyys....",
        "syyyyyyyyyyyy...",
        "yyyLLyyyyyyyyy..",
        "yyyyyssyyyyyyy..",
        "yyyysyyyyssyyy..",
        ".yyyyyssssyyy...",
        "..ssyyyyyyss....",
    ];
    add_outlined(desk, |duck| {
        add_grid(duck, &DUCK, (x - 8, y - 12), |letter| {
            Some(match letter {
                'e' => Material::Raven.line(),
                'o' => Material::Tangerine.shade(),
                'L' => Material::Glow.light(),
                's' => GOLD.shade(),
                _ => Material::Glow.with(Tone::Shade),
            })
        });
        duck.set(x + 2, y - 9, Material::Paper.light());
    });
}

/// Balls that hit each other, on threads between two frames, in a row along the desk. They never move: a movement here would
/// never end.
fn swinging_balls(desk: &mut Canvas) {
    const HEIGHT: i32 = 17;
    let foot = cuboid(
        CORNER.0 - 4..CORNER.0 + 2,
        CORNER.1 - 10..CORNER.1 + 5,
        DESK_HEIGHT..DESK_HEIGHT + 2,
    );
    let (first, last) = (foot.b.start + 1, foot.b.end - 2);
    let frame = |layer: &mut Canvas, a: i32| {
        let bar = cuboid(
            a..a + 1,
            first..last + 1,
            foot.h.end + HEIGHT - 1..foot.h.end + HEIGHT,
        );
        for b in [first, last] {
            let (x, y) = on_screen(a, b, foot.h.end);
            layer.fill(x, y - HEIGHT + 1, 1, HEIGHT, GOLD.shade());
        }
        bar.paint_right(layer, |_, _| Some(GOLD.light()));
    };
    add_outlined(desk, |layer| foot.paint(layer, Material::Raven));
    frame(desk, foot.a.start + 1);
    let middle = foot.a.start + 3;
    for number in 0..4 {
        let (x, y) = on_screen(middle, first + 2 + number * 3, foot.h.end);
        desk.fill(x, y - HEIGHT + 1, 1, HEIGHT - 6, Material::Steel.deep());
        paint_ball(desk, (x, y - 5), 2, |_, tone| match tone {
            Tone::Deep => Material::Steel.deep(),
            _ => Material::Fog.with(tone),
        });
    }
    frame(desk, foot.a.end - 1);
}

/// The first one that the studio made, in gold.
fn game_pad(layer: &mut Canvas, (x, y): (i32, i32)) {
    const PAD: [&str; 11] = [
        "...yyyy.....yyyy...",
        "..yyyyyyyyyyyyyyy..",
        ".yyykyyyyyyyyycyyy.",
        ".yykkkyyyyyyymyLyy.",
        "yyyykyyykykyyygyyyy",
        "yyyyyyyyyyyyyyyyyyy",
        "yyyyyykkyyykkyyyyyy",
        "yyyyyykkyyykkyyyyyy",
        "yyyyyy.......yyyyyy",
        "yyyyy.........yyyyy",
        ".yyy...........yyy.",
    ];
    add_outlined(layer, |pad| {
        add_grid(pad, &PAD, (x - 9, y - 9), |letter| {
            Some(match letter {
                'k' => Material::Ebony.deep(),
                'c' => Material::Cyan.shade(),
                'm' => Material::Magenta.shade(),
                'g' => Material::Mint.shade(),
                'L' => Material::Coral.shade(),
                _ => GOLD.base(),
            })
        });
    });
}

/// Three points on a band with stones, from its lower left end: 22 pixels wide and 14 high.
fn part_of_the_crown(x: i32, up: i32) -> Option<Ink> {
    const CROWN: [&[u8; 22]; 14] = [
        b"..........##..........",
        b".##......####......##.",
        b".##......####......##.",
        b"..#.......##.......#..",
        b"..##.....####.....##..",
        b"..###....####....###..",
        b"..####..######..####..",
        b"..#####.######.#####..",
        b"..##################..",
        b"..##################..",
        b"......................",
        b"..###m####cc####m###..",
        b"..###m####cc####m###..",
        b"..##################..",
    ];
    let row = usize::try_from(13 - up).ok()?;
    match CROWN.get(row)?.get(usize::try_from(x).ok()?)? {
        b'#' if up > 11 => Some(Material::Glow.light()),
        b'#' if up < 3 => Some(Material::Glow.shade()),
        b'#' => Some(Material::Glow.base()),
        b'm' => Some(Material::Magenta.base()),
        b'c' => Some(Material::Cyan.base()),
        _ => None,
    }
}

/// How large the picture on the wall is inside of its frame.
const PICTURE: (i32, i32) = (26, 32);

/// What hangs on the wall behind the desk.
pub(super) fn piece_of_honour(style: OfficeStyle) -> Art {
    const FRAME: i32 = 3;
    let shape = cuboid(-14..18, -18..-14, 58..96);
    let mut wall = canvas_for(shape.a.clone(), shape.b.clone(), shape.h.clone());
    let place_of = |a: i32, h: i32| (a - shape.a.start - FRAME, h - shape.h.start - FRAME);
    add_outlined(&mut wall, |layer| {
        paint_sides(layer, &shape, [GOLD.light(), GOLD.base(), GOLD.shade()]);
        shape.paint_left(layer, |a, h| {
            let (x, y) = place_of(a, h);
            let is_inside = (0..PICTURE.0).contains(&x) && (0..PICTURE.1).contains(&y);
            Some(if is_inside {
                match style {
                    OfficeStyle::Startup => shapes_of_the_office(x, y),
                    OfficeStyle::Corporate => who_founded_the_company(x, y),
                    OfficeStyle::GamerStudio => Material::Night.line(),
                }
            } else {
                frame_of_gold(x, y)
            })
        });
    });
    if style != OfficeStyle::GamerStudio {
        return wall.into();
    }
    // A crown of light, with its halo.
    let mut light = wall.another();
    shape.paint_left(&mut light, |a, h| {
        let (x, y) = place_of(a, h);
        let crown = |x: i32, y: i32| part_of_the_crown(x - 2, y - 9);
        let is_near = |reach: i32| {
            (-reach..=reach)
                .any(|down| (-reach..=reach).any(|across| crown(x + across, y + down).is_some()))
        };
        let is_inside = (0..PICTURE.0).contains(&x) && (0..PICTURE.1).contains(&y);
        match () {
            () if !is_inside => None,
            () if crown(x, y).is_some() => crown(x, y),
            () if is_near(1) => Some(Material::Halo.base()),
            () if is_near(3) => Some(Material::Halo.deep()),
            () => None,
        }
    });
    Art::with_glow(wall, light)
}

/// Lit on its outer edge at the upper left, with leaves along it.
fn frame_of_gold(x: i32, y: i32) -> Ink {
    let (from_left, from_right) = (x + 3, PICTURE.0 + 2 - x);
    let (from_floor, from_top) = (y + 3, PICTURE.1 + 2 - y);
    let from_edge = from_left.min(from_right).min(from_floor).min(from_top);
    let is_lit = from_edge == from_left || from_edge == from_top;
    // The small plate that tells what it is.
    if (8..18).contains(&x) && y == -2 {
        return GOLD.line();
    }
    match (from_edge, is_lit) {
        (0, true) | (2, false) => GOLD.light(),
        (2, true) | (0, false) => GOLD.deep(),
        _ if (x + y).rem_euclid(4) == 0 => GOLD.shade(),
        _ => GOLD.base(),
    }
}

/// Large ones, in its colors.
fn shapes_of_the_office(x: i32, y: i32) -> Ink {
    let distance = |(center_x, center_y): (i32, i32)| (x - center_x).pow(2) + (y - center_y).pow(2);
    // The brush leaves lines.
    let is_stroke = (x * 3 + y).rem_euclid(7) == 0;
    let paint = |color: Material| {
        if is_stroke {
            color.light()
        } else {
            color.base()
        }
    };
    let (sun, hill) = (distance((17, 23)), distance((7, 4)));
    match () {
        () if sun < 40 => paint(Material::Coral),
        () if (48..60).contains(&sun) => Material::Mustard.base(),
        () if hill < 72 && x > y / 2 + 6 => Material::Lagoon.shade(),
        () if hill < 100 => paint(Material::Lagoon),
        () if x > 19 && y < 14 => paint(Material::Navy),
        () if x + y < 24 && y > 12 => paint(Material::Lime),
        () if y == 17 && x > 13 => Material::Charcoal.base(),
        () if is_stroke => Material::Linen.light(),
        () => Material::Linen.base(),
    }
}

/// A cat with a tie, who looks at everybody who comes in.
fn who_founded_the_company(x: i32, y: i32) -> Ink {
    const CAT: [&[u8; 26]; 32] = [
        b"rrrrrrrrrrrrrrrrrrrrrrrrrr",
        b"rrrrrrrrrrrrrrrrrrrrrrrrrr",
        b"rrrrrrrrrrrrrrrrrrrrrrrrrr",
        b"rrrrcrrrrrrrrrrrrrcrrrrrrr",
        b"rrrccdrrrrrrrrrrrccdrrrrrr",
        b"rrrcpcdrrrrrrrrrccpdrrrrrr",
        b"rrrcppccccccccccccpdrrrrrr",
        b"rrrcpcccdccdccdcccpdrrrrrr",
        b"rrrcccccdccdccdccccdrrrrrr",
        b"rrrLccccccccccccccccdrrrrr",
        b"rrLcccccccccccccccccdrrrrr",
        b"rrLccgggcccccccgggccdrrrrr",
        b"rrLcgkkggcccccgkkggcdrrrrr",
        b"rrLcgkkggcccccgkkggcdrrrrr",
        b"rrLccgggccwwwccgggccdrrrrr",
        b"rrddccccwwpppwwccccddrrrrr",
        b"rrLccccwwwwpwwwwccccdrrrrr",
        b"rrddcccwwkkwkkwwcccddrrrrr",
        b"rrrLcccwwwwwwwwwcccdrrrrrr",
        b"rrrrLccccwwwwwccccdrrrrrrr",
        b"rrrrrddcccccccccddrrrrrrrr",
        b"rrrrrrwwwddddddwwwrrrrrrrr",
        b"rrrrnnwwwwwttwwwwwnnrrrrrr",
        b"rrrnnnnwwwtttswwwnnnnrrrrr",
        b"rrnnnNnnwwwttwwwnnNnnnrrrr",
        b"rrnnnnNnnwwtswwnnNnnnnmrrr",
        b"rnnnnnnNnnwtswnnNnnnnnnrrr",
        b"rnnynnnnNnnttsnNnnnnnnnmrr",
        b"rnnnnnnnnNnttsNnnnnnnnnnrr",
        b"rnnnnnnnnnNtsNnnnnnnnnnnrr",
        b"rnnnnnnnnnnttnnnnnnnnnnnrr",
        b"rnnnnnnnnnnttnnnnnnnnnnnrr",
    ];
    let letter = usize::try_from(PICTURE.1 - 1 - y)
        .ok()
        .and_then(|row| CAT.get(row))
        .zip(usize::try_from(x).ok())
        .and_then(|(row, column)| row.get(column));
    let (fur, coat) = (Material::Tangerine, Material::Navy);
    match letter {
        Some(b'c') => fur.base(),
        Some(b'L') => fur.light(),
        Some(b'd') => fur.shade(),
        Some(b'p') => Material::Coral.light(),
        Some(b'g') => Material::Lime.light(),
        Some(b'k') => Material::Raven.line(),
        Some(b'w') => Material::Paper.light(),
        Some(b't') => Material::Berry.base(),
        Some(b's') => Material::Berry.deep(),
        Some(b'n') => coat.shade(),
        Some(b'N') => coat.light(),
        Some(b'm') => coat.deep(),
        Some(b'y') => GOLD.light(),
        // Darker away from the light behind him.
        _ if (x - 12).pow(2) + (y - 20).pow(2) < 190 => Material::Lagoon.shade(),
        _ => Material::Lagoon.deep(),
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
    let wood = Material::Walnut;
    let mut gong = canvas_for(-8..8, -24..24, 0..52);
    for side in [-18, 14] {
        let (foot, post) = (
            cuboid(-8..8, side..side + 4, 0..4),
            cuboid(-2..2, side..side + 4, 4..42),
        );
        add_outlined(&mut gong, |layer| foot.paint(layer, wood));
        add_outlined(&mut gong, |layer| {
            post.paint(layer, wood);
            // A ring of gold at each end.
            post.paint_left(layer, |_, h| matches!(h, 8 | 38).then(|| GOLD.light()));
            post.paint_right(layer, |_, h| matches!(h, 8 | 38).then(|| GOLD.shade()));
        });
    }
    let beam = cuboid(-2..2, -22..22, 40..46);
    add_outlined(&mut gong, |layer| {
        beam.paint(layer, wood);
        beam.paint_right(layer, |b, h| {
            Some(match (b, h) {
                (-22..=-20 | 19..=21, _) => GOLD.shade(),
                (_, 45) => wood.base(),
                _ if (b + h * 7).rem_euclid(13) == 0 => wood.deep(),
                _ => wood.shade(),
            })
        });
        beam.paint_left(layer, |_, _| Some(GOLD.base()));
    });
    // The two ropes that hold it.
    for side in [-7, 7] {
        let (x, y) = on_screen(1, side, 40);
        gong.fill(x, y - 1, 1, 8, Material::Linen.shade());
    }
    add_outlined(&mut gong, |layer| {
        for (x, y) in layer.positions() {
            // From its middle, on the plane between the posts. Doubled, for the middle to be between two pixels, and for
            // its edge to be round: a whole height would give it teeth.
            let place = (-2 * x - 1, -x - 2 * y - 43);
            if let Some(ink) = ink_of_the_gong(place) {
                layer.set(x, y, ink);
            }
        }
    });
    // What it is hit with, on a post.
    let (x, y) = on_screen(3, 16, 34);
    add_outlined(&mut gong, |mallet| {
        mallet.fill(x, y, 1, 14, Material::Birch.shade());
        mallet.fill(x - 1, y + 12, 4, 5, Material::Linen.base());
        mallet.fill(x + 1, y + 13, 2, 4, Material::Linen.shade());
    });
    gong
}

/// Beaten metal: a rim, a flat ring, and a round middle.
fn ink_of_the_gong((x, y): (i32, i32)) -> Option<Ink> {
    // The light comes from the left, where `x` is larger, and from above.
    let is_lit = x + y > 0;
    let is_a_mark = (x.div_euclid(2) * 5 + y.div_euclid(2) * 3).rem_euclid(11) == 0;
    Some(match x * x + y * y {
        790.. => return None,
        640.. if is_lit => GOLD.light(),
        130..=170 | 640.. => GOLD.shade(),
        540.. => GOLD.deep(),
        ..130 if is_lit => Material::Glow.base(),
        ..130 => GOLD.light(),
        _ if is_a_mark && is_lit => GOLD.light(),
        _ if is_a_mark => GOLD.shade(),
        _ => GOLD.base(),
    })
}

/// A strip of green with a hole, a flag, a ball and a club. The ball never moves.
fn golf() -> Canvas {
    let strip = cuboid(-12..12, -14..28, 0..2);
    let mut golf = canvas_for(strip.a.clone(), strip.b.clone(), 0..52);
    strip_of_green(&mut golf, &strip);
    club(&mut golf);
    flag(&mut golf);
    ball(&mut golf);
    golf
}

fn strip_of_green(golf: &mut Canvas, strip: &IsoBox) {
    let green = Material::Foliage;
    add_outlined(golf, |layer| {
        paint_sides(layer, strip, [green.base(), green.shade(), green.deep()]);
        strip.paint_top(layer, |a, b| {
            let from_edge = from_the_edge(strip, (a, b), 0)?;
            let is_lighter = (b + 14) % 12 < 6;
            let is_blade = (a * 7 + b * 5).rem_euclid(17) == 0;
            // Where the ball has to go.
            let (x, y) = (2 * a + 1, 2 * (b + 5) + 1);
            Some(match x * x + y * y {
                ..=22 => Material::Raven.line(),
                23..=44 => Material::Paper.shade(),
                _ if from_edge == 0 => green.shade(),
                _ if is_blade => green.shade(),
                _ if is_lighter => green.light(),
                _ => green.base(),
            })
        });
    });
}

/// It lies beside the way of the ball.
fn club(golf: &mut Canvas) {
    let handle = cuboid(8..9, -8..20, 2..3);
    handle.paint_top(golf, |_, b| {
        Some(if b < 0 {
            Material::Raven.base()
        } else {
            Material::Steel.light()
        })
    });
    handle.paint_right(golf, |b, _| {
        Some(if b < 0 {
            Material::Raven.line()
        } else {
            Material::Steel.deep()
        })
    });
    let head = cuboid(4..9, 20..22, 2..5);
    add_outlined(golf, |layer| head.paint(layer, Material::Steel));
}

fn flag(golf: &mut Canvas) {
    let (x, y) = on_screen(0, -5, 1);
    add_outlined(golf, |flag| {
        flag.fill(x - 1, y - 48, 2, 48, Material::Paper.light());
        flag.fill(x, y - 48, 1, 48, Material::Paper.shade());
        for row in 0..14_i32 {
            let width = 18 - (row - 6).abs() * 2 - row / 3;
            // It hangs in a wave.
            for across in 0..width.max(2) {
                let ink = match (across + row / 3) % 9 {
                    0..=4 => Material::Coral.base(),
                    5..=6 => Material::Coral.light(),
                    _ => Material::Coral.shade(),
                };
                flag.set(x + 1 + across, y - 48 + row, ink);
            }
        }
    });
}

fn ball(golf: &mut Canvas) {
    darken_below(golf, &cuboid(-2..5, 9..15, 2..2));
    let (x, y) = on_screen(-1, 11, 2);
    add_outlined(golf, |ball| {
        paint_ball(ball, (x, y - 2), 3, |(across, down), tone| {
            if (across + down * 2).rem_euclid(4) == 0 && tone != Tone::Light {
                Material::Chalk.with(tone.darker())
            } else {
                Material::Chalk.with(tone)
            }
        });
    });
}

/// The controls of an arcade, won or bought.
fn golden_stick() -> Art {
    let (stone, body) = (Material::Ebony, cuboid(-12..12, -12..12, 0..22));
    let mut stick = canvas_for(-16..16, -16..16, 0..68);
    add_outlined(&mut stick, |layer| {
        body.paint(layer, stone);
        body.paint_left(layer, |a, h| Some(side_of_the_stone(a + 12, h)));
        body.paint_right(layer, |b, h| Some(side_of_the_stone(11 - b, h).darker()));
    });
    let metal = cuboid(-10..10, -10..10, 22..30);
    add_outlined(&mut stick, |layer| {
        paint_sides(layer, &metal, [GOLD.base(), GOLD.shade(), GOLD.deep()]);
        metal.paint_left(layer, |_, h| (h == 29).then(|| GOLD.light()));
        metal.paint_right(layer, |_, h| (h == 29).then(|| GOLD.base()));
        metal.paint_top(layer, |a, b| {
            let is_edge = a == 9 || b == 9;
            let (x, y) = (2 * a + 1, 2 * b + 1);
            Some(match x * x + y * y {
                _ if is_edge => GOLD.light(),
                // The ring where the stick comes out.
                ..=60 => GOLD.line(),
                61..=120 => GOLD.light(),
                _ => GOLD.base(),
            })
        });
    });
    let (x, y) = on_screen(0, 0, 30);
    add_outlined(&mut stick, |layer| {
        layer.fill(x - 2, y - 18, 4, 18, GOLD.base());
        layer.fill(x - 2, y - 18, 1, 18, GOLD.light());
        layer.fill(x + 1, y - 18, 1, 18, GOLD.deep());
    });
    add_outlined(&mut stick, |layer| {
        paint_ball(layer, (x, y - 24), 8, |(across, down), tone| {
            // Where the lamps are seen in it.
            if (-5..=-3).contains(&across) && (-5..=-4).contains(&down) {
                Material::Paper.light()
            } else {
                GOLD.with(tone)
            }
        });
    });
    let mut light = stick.another();
    let band = cuboid(-12..12, -12..12, 17..19);
    band.paint_left(&mut light, |_, _| Some(Material::Glow.shade()));
    band.paint_right(&mut light, |_, _| Some(Material::Glow.shade()));
    Art::with_glow(stick, light)
}

/// With a small plate of gold that tells what it was won for. 24 pixels wide and 22 high.
fn side_of_the_stone(along: i32, h: i32) -> Ink {
    let stone = Material::Ebony;
    match (along, h) {
        (6..=17, 6 | 13) | (6 | 17, 6..=13) => GOLD.shade(),
        (8..=15, 8 | 11) => GOLD.deep(),
        (7..=16, 7..=12) => GOLD.base(),
        (_, 0..=1) => stone.line(),
        (_, 21) | (0, _) => stone.light(),
        // The stone has veins.
        _ if (along * 2 + h * 3).rem_euclid(29) == 0 => stone.base(),
        _ => stone.shade(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_on_the_desk_hangs_over_its_front_edges() {
        let (last_a, last_b) = (PLATE.0.1 - 1, PLATE.1.1 - 1);
        let edge_at =
            |x: i32| on_screen(last_a.min(x + last_b), last_b.min(last_a - x), DESK_HEIGHT).1;
        let mut things = canvas_for(PLATE.0.0..PLATE.0.1, PLATE.1.0..PLATE.1.1, 0..64);
        lay_what_is_flat(&mut things);
        let corner = on_screen(CORNER.0, CORNER.1, DESK_HEIGHT);
        rubber_duck(&mut things, corner);
        swinging_balls(&mut things);
        game_pad(&mut things, corner);
        for (x, y) in things.positions() {
            let is_seen = things.get(x, y).is_some();
            assert!(!is_seen || y <= edge_at(x), "{x}, {y}");
        }
    }

    #[test]
    fn a_laptop_that_fails_is_the_same_laptop_with_smoke() {
        for style in OfficeStyle::ALL {
            let off = laptop(style, Screen::Off).image;
            for frame in 0..Screen::SMOKE_FRAMES {
                let failed = laptop(style, Screen::Smoking { frame }).image;
                let smoke = smoke_beside_the_head(&off, frame);
                let count = |canvas: &Canvas| {
                    let seen = canvas
                        .positions()
                        .filter(|(x, y)| canvas.get(*x, *y).is_some());
                    seen.count()
                };
                assert_eq!(count(&smoke), count(&super::smoke(frame)), "it is cut");
                for (x, y) in off.positions() {
                    let is_there = off.get(x, y).or(smoke.get(x, y)).is_some();
                    assert_eq!(failed.get(x, y).is_some(), is_there, "{style:?}: {x}, {y}");
                }
            }
        }
    }

    /// The face and the hands of who uses it are over it.
    #[test]
    fn the_laptop_is_low() {
        for style in OfficeStyle::ALL {
            let laptop = laptop(style, Screen::On).image;
            let seen = laptop
                .positions()
                .filter(|(x, y)| laptop.get(*x, *y).is_some());
            let highest = seen.map(|(_, y)| y).min();
            assert_eq!(
                highest,
                Some(on_screen(8, -10, DESK_HEIGHT + 19).1),
                "{style:?}"
            );
        }
    }

    /// The light comes from the upper left, also for the panels that stand out.
    #[test]
    fn a_raised_panel_is_lit_at_its_upper_left() {
        let size = (20, 17);
        let ink = |place| raised_panel(Material::Walnut, place, size).unwrap().tone;
        assert_eq!((ink((1, 8)), ink((10, 15))), (Tone::Light, Tone::Light));
        assert_eq!((ink((18, 8)), ink((10, 1))), (Tone::Deep, Tone::Deep));
        assert_eq!(raised_panel(Material::Walnut, (20, 8), size), None);
    }
}
