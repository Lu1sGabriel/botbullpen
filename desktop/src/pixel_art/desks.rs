//! The desks and the computers. Both are around the farthest tile of the desk, and the screen looks to the chair.
//!
//! They have 64x32 pixels in each tile: here a tile has 32 units of each side, from -16 to 16, and one `h` is one pixel.

use std::ops::Range;

use super::PAIR;
use super::canvas::Canvas;
use super::contents_of_the_screens::{Content, ink_of_the_screen};
use super::palette::{Ink, Material};
use super::shapes::{
    Art, add_outlined, canvas_for, cuboid, cycle, on_screen, paint_round_box, paint_sides,
    paint_soft_shadow,
};
use crate::office_life::Screen;
use crate::office_style::OfficeStyle;

/// How high the top of every desk is, in pairs of pixels: the hands of who types have to be there.
pub(super) const DESK_HEIGHT: i32 = 15;
/// The same in pixels of the art.
const TOP: i32 = DESK_HEIGHT * PAIR;
/// The part of the floor that is below the top of a desk.
const TABLE: (Range<i32>, Range<i32>) = (-14..14, -16..48);

/// Large enough for a desk, or for what is on it with the smoke.
fn sheet(height: i32) -> Canvas {
    canvas_for(-16..18, -24..52, 0..height)
}

/// `look` makes two desks side by side a little different.
pub(super) fn desk(style: OfficeStyle, look: i32) -> Art {
    match style {
        OfficeStyle::Startup => startup_desk(look).into(),
        OfficeStyle::Corporate => corporate_desk().into(),
        OfficeStyle::GamerStudio => gamer_desk(look),
    }
}

/// White, over two frames of thin metal, with drawers of one color.
fn startup_desk(look: i32) -> Canvas {
    let metal = Material::Ebony;
    let mut desk = sheet(TOP);
    let bar = |desk: &mut Canvas, a: Range<i32>, b: i32, h: Range<i32>| {
        let shape = cuboid(a, b..b + 2, h);
        paint_sides(desk, &shape, [metal.light(), metal.base(), metal.deep()]);
    };
    for b in [-12, 42] {
        bar(&mut desk, -12..-10, b, 0..TOP - 4);
        bar(&mut desk, -10..10, b, 0..2);
        bar(&mut desk, 10..12, b, 0..TOP - 4);
    }
    drawers_on_wheels(&mut desk, look);
    // This leg is before the drawers.
    bar(&mut desk, 10..12, 42, 0..TOP - 4);

    let shape = cuboid(TABLE.0, TABLE.1, TOP - 4..TOP);
    let (wood, white) = (Material::Birch, Material::Chalk);
    add_outlined(&mut desk, |top| {
        shape.paint_top(top, |a, b| {
            let is_rim = a == shape.a.end - 1 || b == shape.b.end - 1;
            // Two long marks of light on the white.
            let is_shine = matches!((a - b / 3).rem_euclid(52), 0 | 1 | 4) && b > 16;
            Some(match () {
                () if is_rim => wood.light(),
                () if is_shine => white.light(),
                () => white.base(),
            })
        });
        // The layers of the wood are seen at its edge, with a knot here and there.
        shape.paint_left(top, |a, h| {
            Some(match shape.h.end - 1 - h {
                0 => wood.light(),
                2 if a.rem_euclid(9) < 5 => wood.shade(),
                3 => wood.shade(),
                _ => wood.base(),
            })
        });
        shape.paint_right(top, |b, h| {
            Some(match shape.h.end - 1 - h {
                0 => wood.base(),
                2 if b.rem_euclid(13) < 8 => wood.deep(),
                3 => wood.deep(),
                _ => wood.shade(),
            })
        });
    });
    desk
}

/// Three drawers in a white box. They are not joined to the desk.
fn drawers_on_wheels(desk: &mut Canvas, look: i32) {
    let (metal, white) = (Material::Ebony, Material::Chalk);
    let color = cycle(&[Material::Lime, Material::Tangerine, Material::Aqua], look);
    for (a, b) in [(-9, 36), (4, 22), (4, 36)] {
        cuboid(a..a + 3, b..b + 3, 0..3).paint(desk, metal);
    }
    let shape = cuboid(-10..8, 20..40, 3..23);
    add_outlined(desk, |drawers| {
        shape.paint(drawers, white);
        shape.paint_left(drawers, |a, h| {
            let is_edge = a == shape.a.start || a == shape.a.end - 1 || h == shape.h.start;
            Some(if is_edge { white.base() } else { white.shade() })
        });
        shape.paint_right(drawers, |b, h| {
            let (side, up) = (b - shape.b.start, h - shape.h.start);
            let is_frame = side == 0 || side == 19 || up == 0 || up == 19;
            // From the lower edge of the drawer of that row, and how high this one is.
            let (inside, height) = match up {
                ..=6 => (up - 1, 6),
                7..=12 => (up - 7, 6),
                _ => (up - 13, 6),
            };
            let is_handle = (7..13).contains(&side);
            Some(match height - 1 - inside {
                _ if is_frame => white.deep(),
                0 => color.base(),
                2 if is_handle => metal.base(),
                3 if is_handle => color.base(),
                5 => color.deep(),
                _ => color.shade(),
            })
        });
    });
}

/// Dark wood over a closed side, with drawers.
fn corporate_desk() -> Canvas {
    let mut desk = sheet(TOP);
    let (metal, panel) = (Material::Graphite, Material::Fog);
    let body = cuboid(-12..12, -14..46, 0..TOP - 4);
    add_outlined(&mut desk, |body_of_the_desk| {
        body.paint_right(body_of_the_desk, |b, h| {
            Some(match b {
                -14 | 44 => panel.shade(),
                -13 | 20 | 45 => panel.deep(),
                // Below the desk: the panel at the back, and the shadow of the top on it.
                ..20 => match h {
                    0 | 20.. => metal.line(),
                    _ if (b + 14) % 17 == 0 => metal.line(),
                    _ => metal.deep(),
                },
                _ => drawer_of_metal(b - 21, h),
            })
        });
        body.paint_left(body_of_the_desk, |a, h| {
            let from_edge = (a - body.a.start).min(body.a.end - 1 - a);
            let is_groove =
                from_edge == 3 && (4..22).contains(&h) || from_edge > 3 && matches!(h, 4 | 21);
            Some(match () {
                () if h < 2 => panel.deep(),
                () if is_groove => panel.shade(),
                () if from_edge == 0 => panel.light(),
                () => panel.base(),
            })
        });
    });
    let wood = Material::Espresso;
    let shape = cuboid(TABLE.0, TABLE.1, TOP - 4..TOP);
    add_outlined(&mut desk, |top| {
        shape.paint_top(top, |a, b| {
            let is_rim = a == shape.a.end - 1 || b == shape.b.end - 1;
            // The lines of the wood go along the desk, and bend a little.
            let bend = (b + 16) * (b - 40) / 260;
            let is_line = matches!((a + bend).rem_euclid(9), 0 | 5) && (b + a * 7) % 23 > 5;
            Some(match () {
                () if is_rim => wood.light(),
                () if is_line => wood.shade(),
                () => wood.base(),
            })
        });
        let edge = |h: i32, light: Ink, middle: Ink, low: Ink| match shape.h.end - 1 - h {
            0 => light,
            3 => low,
            _ => middle,
        };
        shape.paint_left(top, |_, h| {
            Some(edge(h, wood.base(), wood.shade(), wood.deep()))
        });
        shape.paint_right(top, |_, h| {
            Some(edge(h, wood.shade(), wood.deep(), wood.line()))
        });
    });
    desk
}

/// One place of the front of three drawers, 23 wide, each one with a lock or a handle.
fn drawer_of_metal(side: i32, h: i32) -> Ink {
    let (metal, panel) = (Material::Graphite, Material::Fog);
    if h < 2 {
        return metal.deep();
    }
    // The lowest one is for folders, and is higher.
    let from_top = match h {
        18.. => 25 - h,
        11..18 => 17 - h,
        _ => 10 - h,
    };
    let is_handle = (7..16).contains(&side);
    match from_top {
        0 => panel.base(),
        2 if is_handle => panel.light(),
        3 if is_handle => metal.shade(),
        2 if h > 18 && side == 19 => metal.base(),
        6 if h < 18 && h > 10 => panel.line(),
        8 if h == 2 => panel.deep(),
        7 if h == 18 => panel.line(),
        _ => panel.shade(),
    }
}

/// Thick and dark, with a line of light around it.
fn gamer_desk(look: i32) -> Art {
    let mut desk = sheet(TOP);
    let metal = Material::Ebony;
    for b in [-12, 40] {
        // The foot is lower at its ends.
        add_outlined(&mut desk, |leg| {
            cuboid(-12..12, b..b + 4, 0..2).paint(leg, metal);
            cuboid(-7..7, b..b + 4, 2..4).paint(leg, metal);
            let column = cuboid(-4..2, b..b + 4, 4..TOP - 6);
            column.paint(leg, metal);
            column.paint_left(leg, |a, h| {
                Some(match h {
                    // Two parts, one inside of the other: the desk goes up and down.
                    14 => metal.line(),
                    15.. if a == -4 || a == 1 => metal.deep(),
                    _ if a == -4 => metal.light(),
                    _ => metal.base(),
                })
            });
        });
    }
    let shape = cuboid(-14..16, -16..48, TOP - 6..TOP);
    let foam = Material::Foam;
    add_outlined(&mut desk, |top| {
        paint_sides(top, &shape, [foam.base(), foam.shade(), foam.deep()]);
        shape.paint_top(top, |a, b| {
            let is_rim = a == shape.a.end - 1 || b == shape.b.end - 1;
            // It looks like carbon: small squares, in turns.
            let is_woven = (a.div_euclid(2) + b.div_euclid(2)).rem_euclid(4) == 0;
            Some(match () {
                () if is_rim => foam.light(),
                () if is_woven => foam.shade(),
                () => foam.base(),
            })
        });
        // The light comes out of a groove.
        shape.paint_left(top, |_, h| (h == TOP - 5).then(|| foam.line()));
        shape.paint_right(top, |_, h| (h == TOP - 5).then(|| foam.line()));
    });
    let mut light = desk.another();
    let color = light_of_the_desk(look);
    let line = |h: i32| match TOP - 1 - h {
        2 => Some(color.light()),
        3 => Some(color.base()),
        _ => None,
    };
    shape.paint_right(&mut light, |_, h| line(h));
    shape.paint_left(&mut light, |_, h| line(h));
    Art::with_glow(desk, light)
}

fn light_of_the_desk(look: i32) -> Material {
    cycle(&[Material::Magenta, Material::Cyan], look)
}

/// The computer, and what else is on the desk.
pub(super) fn computer(style: OfficeStyle, screen: Screen, look: i32) -> Art {
    let mut art = Art::with_glow(sheet(100), sheet(100));
    match style {
        OfficeStyle::Startup => startup_computer(&mut art, screen, look),
        OfficeStyle::Corporate => corporate_computer(&mut art, screen),
        OfficeStyle::GamerStudio => gamer_computer(&mut art, screen, look),
    }
    if let Screen::Smoking { frame } = screen {
        art.put_before(&smoke(frame));
    }
    let has_light = |light: &Canvas| light.positions().any(|(x, y)| light.get(x, y).is_some());
    art.glow = art.glow.filter(has_light);
    art
}

/// Something that stands on the desk, with a line around it.
fn stand(art: &mut Art, draw: impl FnOnce(&mut Canvas)) {
    let mut layer = art.image.another();
    draw(&mut layer);
    layer.outline();
    art.put_before(&layer);
}

/// What a thing darkens on the desk, away from the light.
fn shadow_on_the_desk(art: &mut Art, a: &Range<i32>, b: &Range<i32>) {
    let shape = cuboid(
        a.start.max(TABLE.0.start)..(a.end + 3).min(TABLE.0.end - 1),
        b.start.max(TABLE.1.start)..(b.end + 1).min(TABLE.1.end - 1),
        TOP..TOP,
    );
    paint_soft_shadow(&mut art.image, &shape);
}

/// Two screens on their feet, and a plant or a mug.
fn startup_computer(art: &mut Art, screen: Screen, look: i32) {
    for (b, content) in [(0, Content::Main), (32, Content::Page)] {
        let monitor = Monitor {
            middle: b,
            b: b - 16..b + 14,
            h: TOP + 8..TOP + 32,
            case: Material::Steel,
            content,
        };
        monitor.paint(art, OfficeStyle::Startup, screen);
    }
    keyboard_and_mouse(art, OfficeStyle::Startup, look);
    pad_of_notes(art);
    let (x, y) = on_screen(6, 40, TOP);
    shadow_on_the_desk(art, &(3..9), &(37..43));
    if look % 2 == 0 {
        stand(art, |layer| small_plant(layer, (x, y)));
    } else {
        stand(art, |layer| mug(layer, (x, y)));
    }
}

/// Where they are on the desk of each style.
fn keyboard_and_mouse(art: &mut Art, style: OfficeStyle, look: i32) {
    match style {
        OfficeStyle::Startup => {
            let steel = Material::Steel;
            keyboard(art, 2..12, -10..16, steel, Material::Paper.light());
            mouse(art, (6, -14), Material::Paper, steel.shade());
        }
        OfficeStyle::Corporate => {
            let black = Material::Ebony;
            keyboard(art, 2..12, -10..16, black, Material::Graphite.light());
            mouse(art, (6, -14), Material::Graphite, black.line());
        }
        OfficeStyle::GamerStudio => {
            let (foam, color) = (Material::Foam, light_of_the_desk(look));
            keyboard(art, 2..10, -8..18, foam, color.light());
            mouse(art, (6, -11), foam, color.base());
        }
    }
}

/// Yellow paper.
fn pad_of_notes(art: &mut Art) {
    let pad = cuboid(1..11, 20..28, TOP..TOP + 1);
    shadow_on_the_desk(art, &pad.a, &pad.b);
    stand(art, |layer| {
        pad.paint(layer, Material::Glow);
        pad.paint_top(layer, |a, b| {
            let is_written = a % 2 == 1 && (22..27 - a % 3).contains(&b) && a < 8;
            Some(match () {
                () if a < 3 => Material::Glow.shade(),
                () if is_written => Material::Glow.deep(),
                () => Material::Glow.base(),
            })
        });
    });
}

/// Thick leaves in a pot. The place is the middle of its lower end.
fn small_plant(layer: &mut Canvas, (x, y): (i32, i32)) {
    const PLANT: [&str; 15] = [
        ".....L.......",
        ".L...Lg..g...",
        ".Lg..Lg..g..s",
        "..Lg.Lgs.g.s.",
        "g.Lg.LgsLgss.",
        ".LgLgLgsLgs..",
        "..LggLgsgs.s.",
        "...LggggssS..",
        "..PPPPPPPpd..",
        "..pppppppdd..",
        "...ddddddd...",
        "...Pppppdd...",
        "...Pppppdd...",
        "...ppppddd...",
        "....pppdd....",
    ];
    let (leaf, pot) = (Material::Foliage, Material::Tangerine);
    layer.grid(&PLANT, (x - 6, y - 13), |letter| {
        Some(match letter {
            'L' => leaf.light(),
            'g' => leaf.base(),
            's' => leaf.shade(),
            'S' => leaf.deep(),
            'P' => pot.light(),
            'p' => pot.base(),
            _ => pot.shade(),
        })
    });
}

fn mug(layer: &mut Canvas, (x, y): (i32, i32)) {
    const MUG: [&str; 9] = [
        "..PPPPP....",
        ".PkkkkkP...",
        ".pPkkkPdpp.",
        ".PpPPPpd.pd",
        ".Ppppppd.dd",
        ".Ppppppddd.",
        ".Ppppppd...",
        ".ppppppd...",
        "..ppppd....",
    ];
    let color = Material::Tangerine;
    layer.grid(&MUG, (x - 5, y - 7), |letter| {
        Some(match letter {
            'k' => Material::Leather.deep(),
            'P' => color.light(),
            'p' => color.base(),
            _ => color.shade(),
        })
    });
}

/// One large screen, paper, and a phone.
fn corporate_computer(art: &mut Art, screen: Screen) {
    let monitor = Monitor {
        middle: 6,
        b: -16..28,
        h: TOP + 8..TOP + 38,
        case: Material::Ebony,
        content: Content::Main,
    };
    monitor.paint(art, OfficeStyle::Corporate, screen);
    keyboard_and_mouse(art, OfficeStyle::Corporate, 0);
    tray_with_papers(art);
    phone(art);
}

fn tray_with_papers(art: &mut Art) {
    let (tray, papers) = (
        cuboid(-10..5, 32..46, TOP..TOP + 2),
        cuboid(-8..3, 34..44, TOP + 2..TOP + 6),
    );
    shadow_on_the_desk(art, &tray.a, &tray.b);
    stand(art, |layer| tray.paint(layer, Material::Graphite));
    let paper = Material::Paper;
    stand(art, |layer| {
        // Each sheet is a line of the stack.
        let sheet = |h: i32, light: Ink, dark: Ink| Some(if h % 2 == 0 { light } else { dark });
        papers.paint_left(layer, |_, h| sheet(h, paper.base(), paper.shade()));
        papers.paint_right(layer, |_, h| sheet(h, paper.shade(), paper.deep()));
        papers.paint_top(layer, |a, b| {
            let (down, along) = (a - papers.a.start, papers.b.end - 1 - b);
            let is_title = down == 1 && (1..5).contains(&along);
            let is_text = down % 2 == 1 && down > 2 && (1..9 - down % 4).contains(&along);
            Some(match () {
                () if is_title => Material::Ocean.shade(),
                () if is_text => paper.shade(),
                () => paper.light(),
            })
        });
    });
}

fn phone(art: &mut Art) {
    let (fog, black) = (Material::Fog, Material::Ebony);
    let base = cuboid(6..13, 30..44, TOP..TOP + 2);
    shadow_on_the_desk(art, &base.a, &base.b);
    stand(art, |layer| {
        base.paint(layer, fog);
        base.paint_top(layer, |a, b| {
            let (down, along) = (a - base.a.start, base.b.end - 1 - b);
            // Only the places where one of the two is even and the other is odd are seen.
            let is_key = matches!(down, 3 | 5) && matches!(along, 4 | 8 | 12);
            Some(match () {
                () if is_key => fog.line(),
                () if a == base.a.end - 1 || b == base.b.end - 1 => fog.light(),
                () => fog.base(),
            })
        });
    });
    // The part for the hand lies across it, behind the keys: thick at the ear and at the mouth, and thin between them.
    stand(art, |layer| {
        cuboid(6..8, 31..43, TOP + 3..TOP + 5).paint(layer, black);
        for b in [31..34, 40..43] {
            cuboid(6..9, b, TOP + 2..TOP + 5).paint(layer, black);
        }
    });
}

/// A wide screen, a mat with a border of light, and a tower with two lit fans.
fn gamer_computer(art: &mut Art, screen: Screen, look: i32) {
    let color = light_of_the_desk(look);
    let monitor = Monitor {
        middle: 6,
        b: -22..32,
        h: TOP + 8..TOP + 34,
        case: Material::Foam,
        content: Content::Main,
    };
    mat_with_a_border(art, color);
    monitor.paint(art, OfficeStyle::GamerStudio, screen);
    keyboard_and_mouse(art, OfficeStyle::GamerStudio, look);
    tower(art, screen);
}

/// Of cloth, below the keyboard and the mouse.
fn mat_with_a_border(art: &mut Art, color: Material) {
    let mat = cuboid(-2..14, -14..30, TOP..TOP);
    mat.paint_top(&mut art.image, |a, b| {
        let from_a = (a - mat.a.start).min(mat.a.end - 1 - a);
        let from_edge = from_a.min((b - mat.b.start).min(mat.b.end - 1 - b));
        Some(match from_edge {
            0 => color.base(),
            1 => color.deep(),
            // A sign without any meaning, in the corner.
            _ if (20..27).contains(&b) && (b + a) % 5 < 2 && a > 6 => Material::Night.shade(),
            _ => Material::Night.deep(),
        })
    });
}

/// At the end of the desk, with a side of glass.
fn tower(art: &mut Art, screen: Screen) {
    let shape = cuboid(-12..8, 34..46, TOP..TOP + 30);
    let (foam, night) = (Material::Foam, Material::Night);
    shadow_on_the_desk(art, &shape.a, &shape.b);
    stand(art, |layer| {
        shape.paint(layer, foam);
        shape.paint_top(layer, |a, b| {
            let is_rim = a == shape.a.end - 1 || b == shape.b.end - 1;
            let is_grid = (-8..4).contains(&a) && (37..43).contains(&b) && a % 2 == 0;
            Some(match () {
                () if is_rim => foam.light(),
                () if is_grid => foam.line(),
                () => foam.base(),
            })
        });
        shape.paint_right(layer, |b, h| {
            let (side, up) = (b - shape.b.start, h - TOP);
            let is_hole = (2..10).contains(&side) && (3..20).contains(&up) && (up + side) % 2 == 0;
            let is_groove = side == 1 || side == 10;
            Some(match () {
                () if is_hole || is_groove => foam.line(),
                () if up == 23 && (4..8).contains(&side) => foam.base(),
                () => foam.deep(),
            })
        });
        shape.paint_left(layer, |a, h| {
            let from_edge = (a - shape.a.start)
                .min(shape.a.end - 1 - a)
                .min(h - TOP)
                .min(shape.h.end - 1 - h);
            Some(match from_edge {
                0 => foam.light(),
                1 => foam.shade(),
                // What is inside: a card across, and cables.
                _ if (TOP + 14..TOP + 16).contains(&h) => night.light(),
                _ if (a + h) % 16 == 0 => night.shade(),
                _ => night.deep(),
            })
        });
    });
    let Some(light) = &mut art.glow else { return };
    if screen == Screen::Off {
        return;
    }
    for (low, color) in [(TOP + 2, Material::Cyan), (TOP + 16, Material::Magenta)] {
        shape.paint_left(light, |a, h| ink_of_a_fan((a + 8, h - low), color));
    }
    // The button that turns it on.
    shape.paint_right(light, |b, h| {
        (h == TOP + 25 && (39..41).contains(&b)).then(|| Material::Cyan.light())
    });
}

/// A ring of light of 12 pixels, with blades in it.
fn ink_of_a_fan((across, up): (i32, i32), color: Material) -> Option<Ink> {
    if !(0..12).contains(&across) || !(0..12).contains(&up) {
        return None;
    }
    // Twice as far, for the middle to be between two pixels.
    let (x, y) = (2 * across - 11, 2 * up - 11);
    let is_blade = x * y > 0 && x.abs() != y.abs() || (x * y < 0 && x.abs() == y.abs());
    match x * x + y * y {
        ..=10 => Some(color.light()),
        11..=74 if is_blade => Some(color.deep()),
        90..=134 => Some(color.base()),
        75..=89 => Some(color.shade()),
        _ => None,
    }
}

/// Three rows of keys, the last one with a long one, on a low case.
fn keyboard(art: &mut Art, a: Range<i32>, b: Range<i32>, case: Material, key: Ink) {
    let shape = cuboid(a, b, TOP..TOP + 2);
    shadow_on_the_desk(art, &shape.a, &shape.b);
    stand(art, |layer| {
        shape.paint(layer, case);
        shape.paint_top(layer, |a, b| {
            let (row, column) = (a - shape.a.start, shape.b.end - 1 - b);
            let last = (
                shape.a.end - 1 - shape.a.start,
                shape.b.end - 1 - shape.b.start,
            );
            let is_edge = row == 0 || row == last.0 || column == 0 || column == last.1;
            // Each row starts a little after the one before it.
            let place = (column + row / 3) % 4;
            let is_long = row > 6 && (8..18).contains(&column);
            Some(match () {
                () if row == last.0 => case.light(),
                () if is_edge => case.base(),
                () if row % 3 == 0 => case.shade(),
                () if place == 0 && !is_long => case.base(),
                () => key,
            })
        });
    });
}

/// The place is `a` and `b` of its middle.
fn mouse(art: &mut Art, (a, b): (i32, i32), body: Material, wheel: Ink) {
    let (x, y) = on_screen(a, b, TOP);
    shadow_on_the_desk(art, &(a - 1..a + 2), &(b - 1..b + 2));
    stand(art, |layer| {
        layer.grid(&["..WLL", ".LLbb", "bbbs."], (x - 2, y - 2), |letter| {
            Some(match letter {
                'W' => wheel,
                'L' => body.light(),
                'b' => body.base(),
                _ => body.shade(),
            })
        });
    });
}

/// A flat screen that looks to the chair, on its foot.
struct Monitor {
    /// Where its foot is, along `b`.
    middle: i32,
    b: Range<i32>,
    h: Range<i32>,
    case: Material,
    content: Content,
}

impl Monitor {
    fn paint(&self, art: &mut Art, style: OfficeStyle, screen: Screen) {
        /// Below the glass, where the light is that tells if it is on.
        const CHIN: i32 = 2;
        let case = self.case;
        let shape = cuboid(-9..-6, self.b.clone(), self.h.clone());
        shadow_on_the_desk(art, &(-10..-4), &(self.b.start + 2..self.b.end - 2));
        self.foot(art);
        stand(art, |layer| {
            paint_sides(layer, &shape, [case.light(), case.base(), case.shade()]);
            shape.paint_right(layer, |_, h| (h == self.h.start).then(|| case.deep()));
        });
        let is_on = screen != Screen::Off;
        let target = match &mut art.glow {
            Some(light) if is_on => light,
            _ => &mut art.image,
        };
        let size =
            [self.b.len() - 2, self.h.len() - 1].map(|length| i32::try_from(length).unwrap_or(0));
        let size = (size[0], size[1] - CHIN);
        shape.paint_right(target, |b, h| {
            let at = (self.b.end - 2 - b, self.h.end - 2 - h);
            let is_glass = (0..size.0).contains(&at.0) && (0..size.1).contains(&at.1);
            is_glass.then(|| ink_of_the_screen(style, screen, self.content, at, size))
        });
        if is_on {
            let color = if matches!(screen, Screen::Smoking { .. }) {
                Material::Coral
            } else {
                Material::CodeGreen
            };
            shape.paint_right(target, |b, h| {
                let is_light = h == self.h.start && b == self.b.start + 3;
                is_light.then(|| color.base())
            });
        }
    }

    fn foot(&self, art: &mut Art) {
        let (case, b) = (self.case, self.middle);
        stand(art, |layer| {
            let plate = cuboid(-13..-2, b - 7..b + 7, TOP..TOP + 1);
            paint_round_box(
                layer,
                &plate,
                3,
                |_, _| case.shade(),
                |a, _, _| {
                    if a < -7 { case.shade() } else { case.base() }
                },
            );
            let column = cuboid(-10..-8, b - 2..b + 2, TOP + 1..TOP + 10);
            paint_sides(layer, &column, [case.light(), case.base(), case.shade()]);
        });
    }
}

/// The light of the screen on the desk, when it is dark. It goes over the desk and below the computer.
pub(super) fn screen_light_on_desk() -> Canvas {
    let mut light = sheet(TOP);
    let desk = cuboid(-4..14, -16..32, TOP..TOP);
    desk.paint_top(&mut light, |a, b| {
        let distance = (a + 4) * (a + 4) * 3 + (b - 6) * (b - 6);
        // Where two steps meet, the pixels are in turns.
        let distance = distance + if (a + b) % 2 == 0 { 0 } else { 60 };
        Some(match distance {
            ..200 => Material::ScreenLight.base(),
            200..380 => Material::ScreenLight.shade(),
            380..640 => Material::ScreenLight.deep(),
            640..920 => Material::ScreenLight.line(),
            _ => return None,
        })
    });
    light
}

/// A soft cloud that goes up from the top of the screen, thin where it starts.
pub(super) fn smoke(frame: u8) -> Canvas {
    // The middle and the radius of each puff, from the one at the back to the one before all of them.
    let puffs: [(i32, i32, i32); 8] = if frame == 0 {
        [
            (-9, -104, 6),
            (-20, -102, 7),
            (-4, -95, 5),
            (-25, -93, 5),
            (-14, -94, 9),
            (-15, -83, 6),
            (-19, -76, 5),
            (-16, -70, 4),
        ]
    } else {
        [
            (-23, -102, 6),
            (-12, -105, 7),
            (-26, -94, 5),
            (-7, -96, 5),
            (-17, -95, 9),
            (-13, -84, 6),
            (-11, -77, 5),
            (-15, -71, 4),
        ]
    };
    let is_in_the_puff = |(x, y): (i32, i32), (middle_x, middle_y, radius): (i32, i32, i32)| {
        let (dx, dy) = (x - middle_x, y - middle_y);
        dx * dx + dy * dy <= radius * radius + 1
    };
    let is_in = |at: (i32, i32)| puffs.iter().any(|puff| is_in_the_puff(at, *puff));
    let steel = Material::Steel;
    let mut smoke = sheet(100);
    for (x, y) in smoke.positions() {
        let Some(puff) = puffs.iter().rfind(|puff| is_in_the_puff((x, y), **puff)) else {
            // The line around it is as soft as its shadow.
            let is_beside_it = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                .into_iter()
                .any(is_in);
            if is_beside_it {
                smoke.set(x, y, Material::Charcoal.base());
            }
            continue;
        };
        // The light is of the whole cloud. With its own, each puff looks like a ball: it has only a fold below it.
        let ink = match () {
            () if !is_in((x + 2, y + 2)) => Material::Charcoal.light(),
            () if !is_in((x - 2, y - 2)) => steel.base(),
            () if !is_in_the_puff((x + 2, y + 3), *puff) => steel.deep(),
            () => steel.shade(),
        };
        smoke.set(x, y, ink);
    }
    smoke
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::pixel_art::palette::Tone;

    #[test]
    fn a_computer_that_fails_is_the_same_computer_with_smoke() {
        for style in OfficeStyle::ALL {
            let off = computer(style, Screen::Off, 0).image;
            for frame in 0..Screen::SMOKE_FRAMES {
                let failed = computer(style, Screen::Smoking { frame }, 0);
                let (failed, glass) = (failed.image, failed.glow.unwrap());
                let smoke = smoke(frame);
                for (x, y) in off.positions() {
                    if smoke.get(x, y).is_some() {
                        assert_eq!(failed.get(x, y), smoke.get(x, y), "smoke at {x}, {y}");
                        assert_eq!(glass.get(x, y), None, "light over the smoke at {x}, {y}");
                    } else {
                        let is_seen = failed.get(x, y).is_some();
                        assert_eq!(is_seen, off.get(x, y).is_some(), "{style:?}: {x}, {y}");
                    }
                }
            }
        }
    }

    /// The tower and the smoke are closer to who looks at it than the screen.
    #[test]
    fn no_light_of_the_computer_is_over_what_is_before_it() {
        for screen in [Screen::On, Screen::Lines { frame: 0 }] {
            let computer = computer(OfficeStyle::GamerStudio, screen, 0);
            let glow = computer.glow.unwrap();
            let mut art = Art::with_glow(glow.another(), glow.another());
            tower(&mut art, screen);
            let light_of_the_tower = art.glow.unwrap();
            for (x, y) in art.image.positions() {
                if art.image.get(x, y).is_some_and(Ink::is_solid) {
                    let light = glow.get(x, y);
                    assert_eq!(light, light_of_the_tower.get(x, y), "at {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn a_desk_goes_from_the_floor_to_where_the_hands_are() {
        for style in OfficeStyle::ALL {
            let desk = desk(style, 0).image;
            let is_there = |(x, y)| desk.get(x, y).is_some();
            // The closest corner of its legs, or of its closed side.
            let floor = on_screen(11, 43, 0);
            assert!(is_there(floor), "{style:?}: it is in the air");
            for (a, b) in [(-10, -10), (0, 0), (10, 40)] {
                let ink = desk.get(on_screen(a, b, TOP).0, on_screen(a, b, TOP).1);
                assert!(ink.is_some_and(|ink| ink.tone != Tone::Line), "{style:?}");
            }
            let far_corner = on_screen(TABLE.0.start, TABLE.1.start, TOP);
            let is_over_it = |(_, y): &(i32, i32)| *y < far_corner.1 - 1;
            assert!(
                !desk.positions().filter(is_over_it).any(is_there),
                "{style:?}"
            );
        }
    }

    /// With a gap, or with each puff alone, it is not smoke.
    #[test]
    fn the_smoke_is_one_cloud() {
        for frame in 0..Screen::SMOKE_FRAMES {
            let smoke = smoke(frame);
            let mut left: HashSet<_> = smoke
                .positions()
                .filter(|(x, y)| smoke.get(*x, *y).is_some())
                .collect();
            let mut found: Vec<_> = left.iter().next().copied().into_iter().collect();
            while let Some((x, y)) = found.pop() {
                if left.remove(&(x, y)) {
                    found.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
                }
            }
            assert!(left.is_empty(), "frame {frame}: {} are apart", left.len());
        }
    }

    /// The edges at the back, where something tall may be seen over them: only what lies flat is looked at, with its height.
    #[test]
    fn nothing_flat_on_the_desk_hangs_over_its_back_edges() {
        // The highest pixel of the top in that column: of its left edge at the back, or of its right one.
        let edge_at = |x: i32| {
            let b = TABLE.1.start.max(TABLE.0.start - x);
            on_screen(x + b, b, TOP).1
        };
        let drawn = |draw: &dyn Fn(&mut Art)| {
            let mut art = Art::with_glow(sheet(100), sheet(100));
            draw(&mut art);
            art.image
        };
        let mut things = vec![
            ("notes", drawn(&pad_of_notes)),
            ("tray", drawn(&tray_with_papers)),
            ("telephone", drawn(&phone)),
            ("mat", drawn(&|art| mat_with_a_border(art, Material::Cyan))),
        ];
        for style in OfficeStyle::ALL {
            let image = drawn(&|art| keyboard_and_mouse(art, style, 0));
            things.push(("keyboard and mouse", image));
        }
        for (name, image) in things {
            // With one height for the whole thing, the papers would hide a tray that hangs over the edge.
            let height_of = |ink: Ink| match (name, ink.material) {
                ("tray", Material::Paper) => 6,
                ("telephone", Material::Ebony) => 5,
                ("mat", _) => 0,
                _ => 2,
            };
            for (x, y) in image.positions() {
                // One more for the line around it.
                let is_over_it = |ink| y < edge_at(x) - height_of(ink) - 1;
                assert!(!image.get(x, y).is_some_and(is_over_it), "{name}: {x}, {y}");
            }
        }
    }

    #[test]
    fn nothing_on_the_desk_hangs_over_its_front_edges() {
        let (last_a, last_b) = (TABLE.0.end - 1, TABLE.1.end - 1);
        // The lowest pixel of the top in that column: of its right edge, or of its left one.
        let edge_at = |x: i32| on_screen(last_a.min(x + last_b), last_b.min(last_a - x), TOP).1;
        for style in OfficeStyle::ALL {
            for look in 0..2 {
                let computer = computer(style, Screen::On, look).image;
                for (x, y) in computer.positions() {
                    let is_seen = computer.get(x, y).is_some();
                    assert!(!is_seen || y <= edge_at(x), "{style:?} {look}: {x}, {y}");
                }
            }
        }
    }
}
