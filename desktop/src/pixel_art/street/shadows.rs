//! The shadows on the ground. All of them go to the same side, because the light comes from the left.

use super::arrangement::{Shadow, Thing, on_the_sidewalk};
use super::vehicles::ground_of;
use crate::office_life::{BuildingOutline, Direction, StreetArea, ViewOfTheStreet};
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::Material;

/// The light comes from the left, so a shadow goes to the right of what stands on the ground.
fn is_in_the_shadow(ground: StreetArea, reach: i32, a: i32, b: i32) -> bool {
    (0..=reach).any(|out| {
        (ground.a.0..ground.a.1).contains(&(a - out))
            && (ground.b.0..ground.b.1).contains(&(b - out / 3))
    })
}

/// For what moves: its shadow goes with it, where the picture is still empty.
pub(super) fn with_shadow(mut canvas: Canvas, to: Direction, size: (i32, i32)) -> Canvas {
    const REACH: i32 = 6;
    let ground = ground_of((0, 0), to, size);
    for (x, y) in canvas.positions() {
        if canvas.get(x, y).is_none() {
            let (a, b) = step_at(x, y);
            if is_in_the_shadow(ground, REACH, a, b) {
                canvas.set(x, y, Material::Shadow.shade());
            }
        }
    }
    canvas
}

/// The step whose upper side is on that pixel, for the ground that has its step `(0, 0)` there.
fn step_at(x: i32, y: i32) -> (i32, i32) {
    (y + (x + 1).div_euclid(2), y + (-x).div_euclid(2))
}

/// Which pixels are in a shadow, row by row.
struct ShadowMap {
    view: ViewOfTheStreet,
    is_dark: Vec<bool>,
}

impl ShadowMap {
    /// Where two shadows meet it is not darker.
    fn darken(&mut self, area: StreetArea, is_shadow: impl Fn(i32, i32) -> bool) {
        let ViewOfTheStreet {
            left,
            top,
            right,
            bottom,
        } = self.view;
        for (a, b) in (area.a.0..area.a.1).flat_map(|a| (area.b.0..area.b.1).map(move |b| (a, b))) {
            // Every pixel shows one of these steps, and the other half of them has the same places.
            if (a + b) % 2 != 0 || !is_shadow(a, b) {
                continue;
            }
            let (x, y) = on_the_sidewalk((a, b));
            for x in [x - 1, x] {
                if (left..right).contains(&x) && (top..bottom).contains(&y) {
                    let index = (y - top) * (right - left) + x - left;
                    if let Ok(index) = usize::try_from(index) {
                        self.is_dark[index] = true;
                    }
                }
            }
        }
    }
}

pub(super) fn shadows_in(
    view: ViewOfTheStreet,
    building: BuildingOutline,
    things: &[Thing],
) -> Vec<bool> {
    let area = (view.right - view.left) * (view.bottom - view.top);
    let mut map = ShadowMap {
        view,
        is_dark: vec![false; usize::try_from(area).unwrap_or(0)],
    };
    let of_a_box = |ground: StreetArea, reach: i32| StreetArea {
        a: (ground.a.0, ground.a.1 + reach),
        b: (ground.b.0, ground.b.1 + reach / 3 + 1),
    };
    for thing in things {
        let ground = thing.ground;
        match thing.shadow {
            Shadow::None => {}
            Shadow::Box(reach) => map.darken(of_a_box(ground, reach), |a, b| {
                is_in_the_shadow(ground, reach, a, b)
            }),
            Shadow::Round(radius) => {
                let middle = (thing.at.0 + radius / 2, thing.at.1 + radius / 6);
                map.darken(StreetArea::around(middle, radius, radius), |a, b| {
                    (a - middle.0).pow(2) + (b - middle.1).pow(2) <= radius.pow(2)
                });
            }
        }
    }
    // At the right side the building ends with the corridor. After it the yard is open to the sun.
    let side = StreetArea {
        a: (building.right - 1, building.right),
        b: (0, building.entrance.1),
    };
    map.darken(of_a_box(side, 7), |a, b| {
        a >= building.right && is_in_the_shadow(side, 7, a, b)
    });
    map.is_dark
}
