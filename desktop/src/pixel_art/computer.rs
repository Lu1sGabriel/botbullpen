//! The computer on a desk: the screen at the back, looking to the chair, and the keyboard before it.

use super::canvas::Canvas;
use super::furniture::{DESK_HEIGHT, canvas};
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use crate::office_life::Screen;

/// It is not in the middle of its tile, so that who sits before it covers less of it.
const MIDDLE: i32 = 3;
const SCREEN_WIDTH: i32 = 20;
const SCREEN_HEIGHT: i32 = 13;

/// The computer, and what gives light on it.
pub(super) fn computer(screen: Screen) -> (Canvas, Option<Canvas>) {
    let mut computer = canvas();
    let case = Material::Plastic;
    let on_desk = |a, half_width: i32, bottom, top| IsoBox {
        a,
        b: MIDDLE - half_width..MIDDLE + half_width,
        h: DESK_HEIGHT + bottom..DESK_HEIGHT + top,
    };
    on_desk(-5..-1, 4, 0, 1).paint(&mut computer, case);
    on_desk(-4..-2, 1, 1, 4).paint(&mut computer, case);
    let panel = on_desk(-6..-3, SCREEN_WIDTH / 2 + 1, 3, SCREEN_HEIGHT + 6);
    panel.paint_top(&mut computer, |_, _| Some(case.light()));
    panel.paint_left(&mut computer, |_, _| Some(case.base()));
    panel.paint_right(&mut computer, |_, _| Some(case.base()));
    let mut glass = computer.another();
    panel.paint_right(&mut glass, |b, h| {
        // From the left of who looks at it, and from the top.
        let column = MIDDLE + SCREEN_WIDTH / 2 - 1 - b;
        let row = panel.h.end - 2 - h;
        let is_glass = (0..SCREEN_WIDTH).contains(&column) && (0..SCREEN_HEIGHT).contains(&row);
        is_glass.then(|| pixel_of_screen(screen, column, row))
    });
    let keyboard = on_desk(1..6, 7, 0, 1);
    keyboard.paint(&mut computer, case);
    keyboard.paint_top(&mut computer, |a, b| {
        let is_key = a % 2 == 0 && b > keyboard.b.start && b < keyboard.b.end - 1;
        Some(if is_key {
            Material::Linen.light()
        } else {
            case.shade()
        })
    });
    computer.outline();
    if let Screen::Smoking { frame } = screen {
        let smoke = smoke(frame);
        computer.put(&smoke, false);
        // Or the light of the screen would cut it.
        glass.cut_out(&smoke);
    }
    if screen == Screen::Off {
        computer.put(&glass, false);
        return (computer, None);
    }
    (computer, Some(glass))
}

fn pixel_of_screen(screen: Screen, column: i32, row: i32) -> Ink {
    let dark = Material::Night;
    match screen {
        // Only a reflection.
        Screen::Off if (column + row).rem_euclid(24) < 3 => dark.shade(),
        Screen::Off => dark.deep(),
        Screen::On => desktop_pixel(column, row),
        Screen::Lines { frame } => {
            code_pixel(i32::from(frame), column, row).unwrap_or_else(|| dark.base())
        }
        Screen::Smoking { frame } => {
            // Broken lines on the glass.
            let is_broken = (column + row * 3 + i32::from(frame) * 4) % 13 < 2 || row == 6;
            if is_broken {
                Material::Coral.base()
            } else {
                dark.deep()
            }
        }
    }
}

/// Nothing happens: a window over a blue ground.
fn desktop_pixel(column: i32, row: i32) -> Ink {
    let ground = Material::Ocean;
    match row {
        11.. if column < 3 => Material::Mustard.base(),
        11.. => ground.deep(),
        3 if (4..15).contains(&column) => Material::Paper.shade(),
        4..=8 if (4..15).contains(&column) => Material::Paper.light(),
        _ => ground.base(),
    }
}

/// Where each line of the code starts, where it ends, and its color.
const CODE: [(i32, i32, Material); 6] = [
    (1, 9, Material::CodePink),
    (3, 15, Material::CodeGreen),
    (3, 11, Material::Glow),
    (5, 18, Material::CodeGreen),
    (3, 13, Material::CodeGreen),
    (3, 0, Material::CodePink),
];

/// The last line grows while somebody types, with the cursor at its end.
fn code_pixel(frame: i32, column: i32, row: i32) -> Option<Ink> {
    if row % 2 == 0 {
        return None;
    }
    let line = row / 2;
    let (start, end, material) = CODE.get(usize::try_from(line).ok()?).copied()?;
    let is_last = line == 5;
    let end = if is_last { start + 2 + 4 * frame } else { end };
    if is_last && (end..end + 2).contains(&column) {
        return Some(Material::Paper.light());
    }
    // Some gaps, for the words.
    let is_word = (column * 7 + line * 5) % 11 > 1;
    ((start..end).contains(&column) && is_word).then(|| material.base())
}

/// Round clouds that go up from the top of the screen.
fn smoke(frame: u8) -> Canvas {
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
        let (off, _) = computer(Screen::Off);
        for frame in 0..Screen::SMOKE_FRAMES {
            let (failed, glass) = computer(Screen::Smoking { frame });
            let (smoke, glass) = (smoke(frame), glass.unwrap());
            for (x, y) in off.positions() {
                if smoke.get(x, y).is_some() {
                    assert_eq!(failed.get(x, y), smoke.get(x, y), "smoke at {x}, {y}");
                    assert_eq!(
                        glass.get(x, y),
                        None,
                        "the light cuts the smoke at {x}, {y}"
                    );
                } else {
                    let is_seen = failed.get(x, y).is_some();
                    assert_eq!(is_seen, off.get(x, y).is_some(), "{x}, {y}");
                }
            }
        }
    }
}
