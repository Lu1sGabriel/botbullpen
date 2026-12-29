//! The lamps that stand on the floor: a shade of cloth on three legs, a column with a plate, and a tube of light.

use super::canvas::Canvas;
use super::palette::{Material, Tone};
use super::shapes::{
    Art, add_outlined, canvas_for, cycle, is_in_the_round, light_across, paint_turned,
};
use crate::office_style::OfficeStyle;

/// `look` gives the tube its color.
pub(super) fn standing_light(style: OfficeStyle, is_on: bool, look: i32) -> Art {
    let mut lamp = canvas_for(-16..16, -16..16, 0..96);
    let mut light = lamp.another();
    match style {
        OfficeStyle::Startup => {
            three_legs(&mut lamp);
            shade_of_cloth(&mut lamp, &mut light);
        }
        OfficeStyle::Corporate => column_with_a_plate(&mut lamp, &mut light),
        // It is never off.
        OfficeStyle::GamerStudio => {
            tube(&mut lamp, &mut light, look);
            return Art::with_glow(lamp, light);
        }
    }
    Art {
        image: lamp,
        glow: is_on.then_some(light),
    }
}

/// They meet below the shade, in a joint of brass.
fn three_legs(lamp: &mut Canvas) {
    const JOINT: i32 = 46;
    let (wood, brass) = (Material::Birch, Material::Mustard);
    // The farthest one is first. Each foot is a place on the screen, and stands on the floor.
    for ((to_x, to_y), tones) in [
        ((3, -5), [Tone::Shade, Tone::Deep]),
        ((-13, 5), [Tone::Light, Tone::Base]),
        ((13, 6), [Tone::Base, Tone::Shade]),
    ] {
        add_outlined(lamp, |leg| {
            for y in -JOINT..=to_y {
                let x = to_x * (y + JOINT) / (to_y + JOINT);
                leg.fill(x - 1, y, 1, 1, wood.with(tones[0]));
                leg.fill(x, y, 2, 1, wood.with(tones[1]));
            }
            // Rubber, for the floor.
            leg.fill(to_x - 1, to_y - 1, 3, 2, Material::Ebony.base());
        });
    }
    add_outlined(lamp, |joint| {
        joint.fill(-1, -58, 2, 12, wood.shade());
        joint.fill(-2, -JOINT - 2, 5, 5, brass.base());
        joint.fill(-2, -JOINT - 2, 5, 1, brass.light());
        joint.fill(2, -JOINT - 1, 1, 4, brass.shade());
    });
}

/// Narrower at the top, with a seam at each end. Its light also comes out below it.
fn shade_of_cloth(lamp: &mut Canvas, light: &mut Canvas) {
    const HEIGHTS: std::ops::Range<i32> = 56..79;
    let half_at = |h: i32| 14 - (h - HEIGHTS.start) * 5 / 22;
    let is_seam = |h: i32| h == HEIGHTS.start + 2 || h == HEIGHTS.end - 3;
    let (cloth, glow) = (Material::Chalk, Material::Glow);
    add_outlined(lamp, |shade| {
        paint_turned(
            shade,
            (0, 0),
            HEIGHTS,
            half_at,
            |h, tone| {
                if is_seam(h) {
                    cloth.with(tone.darker())
                } else {
                    cloth.with(tone)
                }
            },
            |across, down| {
                let is_open = is_in_the_round((across, down), 6);
                if is_open { cloth.deep() } else { cloth.light() }
            },
        );
    });
    // A chain to turn it on.
    lamp.fill(6, -52, 1, 9, Material::Mustard.shade());
    lamp.fill(5, -43, 3, 2, Material::Mustard.base());
    paint_turned(
        light,
        (0, 0),
        HEIGHTS,
        half_at,
        |h, tone| {
            // The bulb is behind the middle of it.
            let is_far = !(HEIGHTS.start + 4..HEIGHTS.end - 6).contains(&h);
            match tone {
                _ if is_seam(h) => glow.shade(),
                Tone::Light | Tone::Base if !is_far => glow.light(),
                Tone::Deep => glow.shade(),
                _ => glow.base(),
            }
        },
        |across, down| {
            if is_in_the_round((across, down), 6) {
                Material::Paper.light()
            } else {
                glow.base()
            }
        },
    );
}

/// The plate sends the light to the ceiling.
fn column_with_a_plate(lamp: &mut Canvas, light: &mut Canvas) {
    const TOP: i32 = 90;
    let metal = Material::Graphite;
    add_outlined(lamp, |foot| {
        paint_turned(
            foot,
            (0, 0),
            0..4,
            |h| 11 - h / 2,
            |_, tone| metal.with(tone),
            |across, _| metal.with(light_across(across, 10)),
        );
    });
    add_outlined(lamp, |column| {
        column.fill(-2, -84, 4, 82, metal.base());
        column.fill(-1, -84, 1, 82, metal.light());
        column.fill(1, -84, 1, 82, metal.deep());
        // Where it is turned on.
        column.fill(-2, -44, 4, 5, Material::Steel.base());
        column.fill(-2, -44, 4, 1, Material::Steel.light());
    });
    add_outlined(lamp, |plate| {
        paint_turned(
            plate,
            (0, 0),
            TOP - 7..TOP,
            |h| 7 + (h - TOP + 7),
            |_, tone| metal.with(tone),
            |across, down| {
                if is_in_the_round((across, down), 11) {
                    metal.deep()
                } else {
                    metal.light()
                }
            },
        );
    });
    for (across, down) in light.positions() {
        let y = down + TOP - 1;
        if is_in_the_round((across, y), 8) {
            light.set(across, down, Material::Paper.light());
        } else if is_in_the_round((across, y), 11) {
            light.set(across, down, Material::CoolLight.light());
        }
    }
    // What is seen of the light over it.
    light.fill(-9, -TOP - 7, 18, 2, Material::CoolLight.deep());
}

fn tube(lamp: &mut Canvas, light: &mut Canvas, look: i32) {
    const ENDS: (i32, i32) = (5, 88);
    let (color, shine) = cycle(
        &[
            (Material::Magenta, Material::MagentaLight),
            (Material::Cyan, Material::CyanLight),
        ],
        look,
    );
    let (foam, metal) = (Material::Foam, Material::Steel);
    add_outlined(lamp, |foot| {
        paint_turned(
            foot,
            (0, 0),
            0..5,
            |h| 10 - h / 2,
            |h, tone| {
                if h == 1 {
                    foam.light()
                } else {
                    foam.with(tone)
                }
            },
            |across, _| foam.with(light_across(across, 9)),
        );
    });
    add_outlined(lamp, |tube| {
        tube.fill(-3, -ENDS.1, 6, ENDS.1 - ENDS.0 + 3, color.shade());
        for y in [-ENDS.1, -ENDS.0 - 2] {
            tube.fill(-3, y, 6, 4, metal.base());
            tube.fill(-3, y, 2, 4, metal.light());
            tube.fill(2, y, 1, 4, metal.shade());
        }
    });
    // Between the two ends of metal.
    let (top, height) = (-ENDS.1 + 4, ENDS.1 - ENDS.0 - 6);
    light.fill(-7, top + 2, 14, height - 4, shine.line());
    light.fill(-5, top, 10, height, shine.deep());
    light.fill(-3, top, 6, height, color.base());
    light.fill(-2, top, 2, height, color.light());
    light.fill(2, top, 1, height, color.shade());
}
