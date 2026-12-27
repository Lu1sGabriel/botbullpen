//! The desks and the computers. Both are around the farthest tile of the desk, and the screen looks to the chair.

use std::ops::Range;

use super::canvas::Canvas;
use super::palette::{Ink, Material};
use super::shapes::{Art, add_box, add_grid, canvas, cuboid, cycle, on_screen, paint_sides};
use crate::office_life::Screen;
use crate::office_style::OfficeStyle;

/// How high the top of every desk is.
pub(super) const DESK_HEIGHT: i32 = 15;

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
    let mut desk = canvas();
    let leg = |desk: &mut Canvas, a: i32, b: i32| {
        cuboid(a..a + 1, b..b + 1, 0..DESK_HEIGHT - 2).paint(desk, metal);
    };
    for b in [-6, 21] {
        leg(&mut desk, -6, b);
        cuboid(-6..6, b..b + 1, 0..1).paint_top(&mut desk, |_, _| Some(metal.base()));
        leg(&mut desk, 5, b);
    }
    let mut drawers = desk.another();
    let shape = cuboid(-5..4, 10..20, 1..11);
    let color = cycle(&[Material::Lime, Material::Tangerine, Material::Aqua], look);
    shape.paint(&mut drawers, Material::Chalk);
    shape.paint_left(&mut drawers, |_, _| Some(Material::Chalk.shade()));
    shape.paint_right(&mut drawers, |b, h| {
        let is_handle = (h == 3 || h == 8) && (13..17).contains(&b);
        Some(match h {
            5 => color.deep(),
            _ if is_handle => metal.base(),
            _ => color.shade(),
        })
    });
    drawers.outline();
    desk.put(&drawers, false);
    // This leg is before the drawers.
    leg(&mut desk, 5, 21);
    let mut top = desk.another();
    let shape = cuboid(-7..7, -8..24, DESK_HEIGHT - 2..DESK_HEIGHT);
    let wood = Material::Birch;
    paint_sides(
        &mut top,
        &shape,
        [Material::Chalk.base(), wood.base(), wood.shade()],
    );
    top.outline();
    desk.put(&top, false);
    desk
}

/// Dark wood over a closed side, with drawers.
fn corporate_desk() -> Canvas {
    let mut desk = canvas();
    let body = cuboid(-6..6, -7..23, 0..DESK_HEIGHT - 2);
    let (metal, panel) = (Material::Graphite, Material::Fog);
    body.paint_right(&mut desk, |b, h| {
        Some(match b {
            -7 | -6 => metal.base(),
            -5..=9 if h == 0 => metal.line(),
            -5..=9 => metal.deep(),
            10 | 22 => panel.deep(),
            _ if h % 4 == 0 => panel.deep(),
            14..19 if h % 4 == 2 => metal.base(),
            _ => panel.shade(),
        })
    });
    body.paint_left(&mut desk, |a, h| {
        Some(if h == 0 || a == -6 || a == 5 {
            panel.shade()
        } else {
            panel.base()
        })
    });
    let wood = Material::Espresso;
    let top = cuboid(-7..7, -8..24, DESK_HEIGHT - 2..DESK_HEIGHT);
    paint_sides(&mut desk, &top, [wood.base(), wood.shade(), wood.deep()]);
    top.paint_top(&mut desk, |a, b| (a == 6 || b == 23).then(|| wood.light()));
    desk.outline();
    desk
}

/// Thick and dark, with a line of light around it.
fn gamer_desk(look: i32) -> Art {
    let mut desk = canvas();
    for b in [-6, 20] {
        for (a, h) in [(-6..6, 0..2), (-2..1, 2..DESK_HEIGHT - 3)] {
            cuboid(a, b..b + 2, h).paint(&mut desk, Material::Ebony);
        }
    }
    desk.outline();
    let mut top = desk.another();
    let shape = cuboid(-7..8, -8..24, DESK_HEIGHT - 3..DESK_HEIGHT);
    let foam = Material::Foam;
    paint_sides(&mut top, &shape, [foam.base(), foam.shade(), foam.deep()]);
    shape.paint_top(&mut top, |a, b| (a == 7 || b == 23).then(|| foam.light()));
    top.outline();
    desk.put(&top, false);
    let mut light = desk.another();
    let color = light_of_the_desk(look);
    let is_line = |h: i32| (h == DESK_HEIGHT - 2).then(|| color.base());
    shape.paint_right(&mut light, |_, h| is_line(h));
    shape.paint_left(&mut light, |_, h| is_line(h));
    Art::with_glow(desk, light)
}

fn light_of_the_desk(look: i32) -> Material {
    cycle(&[Material::Magenta, Material::Cyan], look)
}

/// The computer, and what else is on the desk.
pub(super) fn computer(style: OfficeStyle, screen: Screen, look: i32) -> Art {
    let mut art = Art::with_glow(canvas(), canvas());
    match style {
        OfficeStyle::Startup => startup_computer(&mut art, screen, look),
        OfficeStyle::Corporate => corporate_computer(&mut art, screen),
        OfficeStyle::GamerStudio => gamer_computer(&mut art, screen, look),
    }
    art.image.outline();
    if let Screen::Smoking { frame } = screen {
        let smoke = smoke(frame);
        for (x, y) in smoke.positions() {
            if let Some(ink) = smoke.get(x, y) {
                art.image.set(x, y, ink);
            }
        }
        if let Some(light) = &mut art.glow {
            light.cut_out(&smoke);
        }
    }
    let has_light = |light: &Canvas| light.positions().any(|(x, y)| light.get(x, y).is_some());
    art.glow = art.glow.filter(has_light);
    art
}

/// Two screens on their feet, and a plant or a mug.
fn startup_computer(art: &mut Art, screen: Screen, look: i32) {
    for (b, content) in [(0, Content::Main), (16, Content::Page)] {
        foot(&mut art.image, b, Material::Steel);
        let panel = Panel {
            b: b - 8..b + 7,
            h: DESK_HEIGHT + 4..DESK_HEIGHT + 16,
            case: Material::Steel,
            content,
        };
        panel.paint(art, OfficeStyle::Startup, screen);
    }
    let desk = &mut art.image;
    keyboard(desk, 1..6, -5..8, Material::Steel, Material::Paper.light());
    let (x, y) = on_screen(3, 20, DESK_HEIGHT);
    let color = Material::Tangerine;
    if look % 2 == 0 {
        let pot = ["g.g.g", "ggggg", ".ggg.", "ttttt", "ttttt", ".ttt."];
        add_grid(desk, &pot, (x - 2, y - 5), |letter| {
            Some(if letter == 'g' {
                Material::Foliage.base()
            } else {
                color.base()
            })
        });
    } else {
        let mug = ["cccc.", "ccccc", "cccc.", "cccc."];
        add_grid(desk, &mug, (x - 2, y - 3), |_| Some(color.base()));
    }
}

/// One large screen, paper, and a phone.
fn corporate_computer(art: &mut Art, screen: Screen) {
    foot(&mut art.image, 3, Material::Ebony);
    let panel = Panel {
        b: -8..14,
        h: DESK_HEIGHT + 4..DESK_HEIGHT + 19,
        case: Material::Ebony,
        content: Content::Main,
    };
    panel.paint(art, OfficeStyle::Corporate, screen);
    let desk = &mut art.image;
    let key = Material::Graphite.light();
    keyboard(desk, 1..6, -5..8, Material::Ebony, key);
    let on_the_desk = |up: Range<i32>| DESK_HEIGHT + up.start..DESK_HEIGHT + up.end;
    add_box(
        desk,
        &cuboid(-5..3, 16..23, on_the_desk(0..1)),
        Material::Graphite,
    );
    add_box(
        desk,
        &cuboid(-4..2, 17..22, on_the_desk(1..3)),
        Material::Paper,
    );
    add_box(
        desk,
        &cuboid(3..6, 15..22, on_the_desk(0..1)),
        Material::Fog,
    );
    let handset = cuboid(4..5, 16..21, on_the_desk(2..2));
    handset.paint_top(desk, |_, _| Some(Material::Ebony.base()));
}

/// A wide screen, a mat with a border of light, and a tower with two lit fans.
fn gamer_computer(art: &mut Art, screen: Screen, look: i32) {
    let color = light_of_the_desk(look);
    let mat = cuboid(-1..7, -7..15, DESK_HEIGHT..DESK_HEIGHT);
    mat.paint_top(&mut art.image, |a, b| {
        let is_border = a == -1 || a == 6 || b == -7 || b == 14;
        Some(if is_border {
            color.shade()
        } else {
            Material::Night.deep()
        })
    });
    foot(&mut art.image, 3, Material::Ebony);
    let panel = Panel {
        b: -11..16,
        h: DESK_HEIGHT + 4..DESK_HEIGHT + 17,
        case: Material::Foam,
        content: Content::Main,
    };
    panel.paint(art, OfficeStyle::GamerStudio, screen);
    keyboard(&mut art.image, 1..5, -4..9, Material::Foam, color.light());

    // At the end of the desk.
    let shape = cuboid(-6..4, 17..23, DESK_HEIGHT..DESK_HEIGHT + 15);
    let mut tower = art.image.another();
    shape.paint(&mut tower, Material::Foam);
    tower.outline();
    shape.paint_left(&mut tower, |a, h| {
        let is_frame = a == -6 || a == 3 || h == DESK_HEIGHT || h == DESK_HEIGHT + 14;
        Some(if is_frame {
            Material::Foam.base()
        } else {
            Material::Night.deep()
        })
    });
    art.image.put(&tower, false);
    let Some(light) = &mut art.glow else { return };
    if screen == Screen::Off {
        return;
    }
    let mut fan = |low: i32, color: Material| {
        shape.paint_left(light, |a, h| {
            match FAN
                .get(usize::try_from(h - low).ok()?)?
                .get(usize::try_from(a + 4).ok()?)?
            {
                b'r' => Some(color.base()),
                b'w' => Some(color.light()),
                _ => None,
            }
        });
    };
    fan(DESK_HEIGHT + 1, Material::Cyan);
    fan(DESK_HEIGHT + 8, Material::Magenta);
}

const FAN: [&[u8; 6]; 6] = [
    b".rrrr.", b"r....r", b"r.ww.r", b"r.ww.r", b"r....r", b".rrrr.",
];

fn foot(desk: &mut Canvas, b: i32, metal: Material) {
    let low = DESK_HEIGHT..DESK_HEIGHT + 1;
    cuboid(-6..-1, b - 3..b + 3, low).paint(desk, metal);
    let column = DESK_HEIGHT + 1..DESK_HEIGHT + 5;
    cuboid(-5..-4, b - 1..b + 1, column).paint(desk, metal);
}

fn keyboard(desk: &mut Canvas, a: Range<i32>, b: Range<i32>, case: Material, key: Ink) {
    let shape = cuboid(a, b.clone(), DESK_HEIGHT..DESK_HEIGHT + 1);
    shape.paint(desk, case);
    shape.paint_top(desk, |along, across| {
        let is_key = along.rem_euclid(2) == 0 && across > b.start && across < b.end - 1;
        Some(if is_key { key } else { case.shade() })
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    Main,
    /// The page that is being made, on the second screen.
    Page,
}

/// A flat screen that looks to the chair.
struct Panel {
    b: Range<i32>,
    h: Range<i32>,
    case: Material,
    content: Content,
}

impl Panel {
    fn paint(&self, art: &mut Art, style: OfficeStyle, screen: Screen) {
        let shape = cuboid(-5..-3, self.b.clone(), self.h.clone());
        let mut case = art.image.another();
        paint_sides(
            &mut case,
            &shape,
            [self.case.light(), self.case.shade(), self.case.base()],
        );
        case.outline();
        art.image.put(&case, false);
        // One pixel of the case stays around it.
        let (width, height) = (self.b.len() - 2, self.h.len() - 2);
        let [width, height] = [width, height].map(|size| i32::try_from(size).unwrap_or(0));
        let target = match &mut art.glow {
            Some(light) if screen != Screen::Off => light,
            _ => &mut art.image,
        };
        shape.paint_right(target, |b, h| {
            let (column, row) = (self.b.end - 2 - b, self.h.end - 2 - h);
            let is_glass = (0..width).contains(&column) && (0..height).contains(&row);
            is_glass.then(|| match (screen, self.content) {
                (Screen::Off, _) => turned_off(column, row),
                (Screen::Smoking { .. }, _) => broken(column, row),
                (Screen::On, _) => at_rest(style, (column, row), (width, height)),
                (Screen::Lines { .. }, Content::Page) => page(column, row, width),
                (Screen::Lines { frame }, Content::Main) => {
                    code(column, row, width, i32::from(frame))
                }
            })
        });
    }
}

fn turned_off(column: i32, row: i32) -> Ink {
    if (column + row).rem_euclid(24) < 3 {
        Material::Night.shade()
    } else {
        Material::Night.deep()
    }
}

fn broken(column: i32, row: i32) -> Ink {
    if (column + row * 3) % 13 < 2 || row == 6 {
        Material::Coral.base()
    } else {
        Material::Night.deep()
    }
}

/// What is on the screen of who does not type.
fn at_rest(style: OfficeStyle, (column, row): (i32, i32), (width, height): (i32, i32)) -> Ink {
    match style {
        // A window over a blue wall.
        OfficeStyle::Startup => {
            let is_window = (3..width - 5).contains(&column);
            match row {
                _ if row == height - 1 => Material::Ocean.deep(),
                2 if is_window => Material::Paper.shade(),
                3..=6 if is_window => Material::Paper.light(),
                _ => Material::Ocean.base(),
            }
        }
        // A sheet of numbers.
        OfficeStyle::Corporate => {
            let (cell, line) = (column / 5, row / 3);
            match (row, column) {
                (0..=1, _) => Material::Mint.shade(),
                _ if column % 5 == 0 || row % 3 == 1 => Material::Fog.shade(),
                (_, 1..=4) => Material::Fog.base(),
                _ if (cell * 3 + line * 2) % 5 == 0 && column % 5 < 4 => Material::Ocean.light(),
                _ => Material::Paper.base(),
            }
        }
        // Hills of light under a sun.
        OfficeStyle::GamerStudio => {
            let is_hill =
                |middle: i32, high: i32| row >= height - high + (column - middle).abs() / 2;
            let from_the_sun = (column - width * 2 / 3).pow(2) + (row - 5).pow(2);
            match () {
                () if is_hill(5, 5) => Material::Cyan.shade(),
                () if is_hill(width - 4, 4) => Material::Cyan.deep(),
                () if from_the_sun < 12 => Material::Magenta.base(),
                () => Material::Night.base(),
            }
        }
    }
}

/// Lines of code that go up.
fn code(column: i32, row: i32, width: i32, frame: i32) -> Ink {
    const LINES: [(i32, i32, Material); 6] = [
        (1, 8, Material::CodePink),
        (3, 14, Material::CodeGreen),
        (3, 10, Material::Glow),
        (5, 17, Material::CodeGreen),
        (3, 12, Material::CodePink),
        (1, 9, Material::CodeGreen),
    ];
    let line = row / 2 + frame;
    let (start, end, color) = cycle(&LINES, line);
    let is_text = row % 2 == 1
        && (start..end.min(width - 1)).contains(&column)
        && (column * 7 + line * 5) % 11 > 1;
    if is_text {
        color.base()
    } else {
        Material::Night.base()
    }
}

fn page(column: i32, row: i32, width: i32) -> Ink {
    let is_line = (row == 3 || row == 5) && column >= 7 && column < width - 2
        || row == 7 && column >= 2 && column < width - 3;
    match (row, column) {
        (0..=1, _) => Material::Mint.base(),
        (3..=5, 2..=5) => Material::Coral.base(),
        _ if is_line => Material::Fog.shade(),
        _ => Material::Paper.base(),
    }
}

/// The light of the screen on the desk, when it is dark. It goes over the computer.
pub(super) fn screen_light_on_desk() -> Canvas {
    let mut light = canvas();
    let desk = cuboid(-2..7, -8..16, DESK_HEIGHT..DESK_HEIGHT);
    desk.paint_top(&mut light, |a, b| {
        let distance = (a + 2) * (a + 2) * 3 + (b - 3) * (b - 3);
        Some(match distance {
            0..=70 => Material::ScreenLight.shade(),
            71..=170 => Material::ScreenLight.deep(),
            _ => return None,
        })
    });
    light
}

/// Round clouds that go up from the top of the screen.
pub(super) fn smoke(frame: u8) -> Canvas {
    let mut smoke = canvas();
    let clouds: [(i32, i32, i32); 4] = if frame == 0 {
        [(-10, -36, 4), (-5, -42, 5), (-11, -49, 4), (-4, -53, 2)]
    } else {
        [(-7, -36, 4), (-12, -43, 4), (-5, -48, 5), (-11, -54, 3)]
    };
    for (x, y, radius) in clouds {
        let mut cloud = canvas();
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx * dx + dy * dy <= radius * radius + 1 {
                    cloud.set(x + dx, y + dy, Material::Charcoal.light());
                }
            }
        }
        // A smaller and brighter one inside, on the side of the light.
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if (dx + 1) * (dx + 1) + (dy + 1) * (dy + 1) <= (radius - 1) * (radius - 1) {
                    cloud.set(x + dx, y + dy, Material::Steel.shade());
                }
            }
        }
        // Each one has its own line. The computer already has one.
        cloud.outline();
        smoke.put(&cloud, false);
    }
    smoke
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
