//! The houses and shops of the street. All of them have one floor, and none is higher than the walls of the office.

use super::voxels::{Face, from_the_middle, lit, only_what_gives_light, scatter, voxels};
use crate::office_life::Direction;
use crate::pixel_art::canvas::Canvas;
use crate::pixel_art::palette::{Ink, Material};

/// From the sidewalk to the highest point of a roof.
pub(super) const HIGHEST_ROOF: i32 = 59;
const WALL_HEIGHT: i32 = 47;
/// Somebody of the street is 41 pixels high.
const DOOR_HEIGHT: i32 = 43;
const HALF_DOOR: i32 = 10;
/// How far the awning of a shop goes out.
const AWNING: i32 = 10;
/// Of the pattern of windows: each one takes this, and is 16 wide.
const SPACE_OF_A_WINDOW: i32 = 24;
/// How many steps there are until every window that is used at night is lit.
pub(super) const LIT_STEPS: u8 = 6;
/// How many of ten windows are lit in a step.
const WINDOWS_OF_A_STEP: i32 = 1;

/// What is built on a plot. The size is the one of the plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct House {
    pub(super) number: i32,
    pub(super) faces: Direction,
    /// Along `a` and along `b`.
    pub(super) size: (i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Roof {
    Flat,
    /// Two sides of tiles, with the ridge along the street.
    Gable,
}

#[derive(Debug, Clone, Copy)]
struct Look {
    wall: Material,
    roof: Roof,
    /// The color of its awning. Without one it is a house.
    shop: Option<Material>,
}

const fn house(wall: Material) -> Look {
    Look {
        wall,
        roof: Roof::Gable,
        shop: None,
    }
}

const fn shop(wall: Material, awning: Material) -> Look {
    Look {
        wall,
        roof: Roof::Flat,
        shop: Some(awning),
    }
}

const LOOKS: [Look; 9] = [
    house(Material::Cream),
    shop(Material::Brick, Material::Pine),
    shop(Material::PaleBlue, Material::RoadYellow),
    house(Material::Rose),
    shop(Material::Cream, Material::CarBlue),
    house(Material::PaleBlue),
    shop(Material::Rose, Material::Pine),
    house(Material::Sage),
    house(Material::Brick),
];

/// Where a point of an outer wall is.
struct Spot {
    /// From the start of the wall, and how long the wall is.
    along: i32,
    long: i32,
    h: i32,
    face: Face,
}

impl House {
    fn look(&self) -> Look {
        let index = usize::try_from(self.number.rem_euclid(9)).unwrap_or(0);
        LOOKS[index]
    }

    /// Whether the wall of the front goes along `a`.
    fn is_along_a(&self) -> bool {
        matches!(self.faces, Direction::SouthWest | Direction::NorthEast)
    }

    fn is_front(&self, face: Face) -> bool {
        match face {
            Face::Left => self.faces == Direction::SouthWest,
            Face::Right => self.faces == Direction::SouthEast,
            Face::Top => false,
        }
    }

    pub(super) fn paint(&self) -> Canvas {
        let mut image = self.shape(0);
        image.outline();
        image
    }

    /// The windows that are lit in that step, from 0 to [`LIT_STEPS`].
    pub(super) fn paint_lights(&self, step: u8) -> Canvas {
        only_what_gives_light(&self.shape(step))
    }

    fn shape(&self, lit_step: u8) -> Canvas {
        let (size_a, size_b) = self.size;
        voxels(
            0..size_a + AWNING,
            0..size_b + AWNING,
            0..HIGHEST_ROOF,
            |a, b, h, face| {
                if a < size_a && b < size_b {
                    self.ink(a, b, h, face, lit_step)
                } else {
                    self.awning_ink(a, b, h)
                }
            },
        )
    }

    /// It goes down to the outside, with stripes.
    fn awning_ink(&self, a: i32, b: i32, h: i32) -> Option<Ink> {
        const HIGHEST: i32 = 39;
        let color = self.look().shop?;
        let (size_a, size_b) = self.size;
        let (out, along, long, face) = match self.faces {
            Direction::SouthWest => (b - size_b, a, size_a, Face::Top),
            Direction::SouthEast => (a - size_a, b, size_b, Face::Left),
            _ => return None,
        };
        let is_cloth = (0..2).contains(&(h - HIGHEST + out * 2 / 3));
        let is_edge = out == AWNING - 1 && (HIGHEST - 8..HIGHEST - 5).contains(&h);
        let is_part =
            (0..AWNING).contains(&out) && (3..long - 3).contains(&along) && (is_cloth || is_edge);
        is_part.then(|| {
            let is_colored = (along - 3) / 6 % 2 == 0;
            let material = if is_colored { color } else { Material::Plaster };
            lit(material.light(), face)
        })
    }

    fn ink(&self, a: i32, b: i32, h: i32, face: Face, lit_step: u8) -> Option<Ink> {
        const TRIM: Material = Material::Pavement;
        if h > WALL_HEIGHT {
            return self.roof_ink(a, b, h, face);
        }
        let look = self.look();
        let in_the_light = |ink: Ink| {
            if face == Face::Right {
                ink.darker()
            } else {
                ink
            }
        };
        if face == Face::Top {
            return Some(TRIM.base());
        }
        let (along, long) = if face == Face::Left {
            (a, self.size.0)
        } else {
            (b, self.size.1)
        };
        let spot = Spot {
            along,
            long,
            h,
            face,
        };
        if h < 3 {
            return Some(in_the_light(TRIM.shade()));
        }
        if h >= WALL_HEIGHT - 1 {
            return Some(in_the_light(TRIM.light()));
        }
        let front = self
            .is_front(face)
            .then(|| self.front_ink(&spot, lit_step))
            .flatten();
        let ink = front
            .or_else(|| self.window_ink(&spot, lit_step))
            .unwrap_or_else(|| {
                let is_joint = look.wall == Material::Brick
                    && h % 4 == 0
                    && scatter(along / 6, h / 4) % 4 == 0;
                if is_joint {
                    look.wall.shade()
                } else {
                    look.wall.base()
                }
            });
        Some(if ink.material == Material::Glow {
            ink
        } else {
            in_the_light(ink)
        })
    }

    /// The door in the middle, and the large windows of a shop beside it.
    fn front_ink(&self, spot: &Spot, lit_step: u8) -> Option<Ink> {
        let (h, along) = (spot.h, spot.along);
        let look = self.look();
        let frame = Material::Plaster.base();
        let from_the_door = (2 * along + 1 - spot.long).abs() / 2;
        let is_shop = look.shop.is_some();
        if from_the_door < HALF_DOOR && h < DOOR_HEIGHT {
            if from_the_door >= HALF_DOOR - 2 || h >= DOOR_HEIGHT - 2 {
                return Some(frame);
            }
            if is_shop {
                return Some(if from_the_door < 1 || h < 6 {
                    Material::Iron.light()
                } else {
                    glass(along + h, lit_step > 0)
                });
            }
            let is_handle = (19..22).contains(&h) && along == spot.long / 2 + 5;
            let is_panel = from_the_door == 4 && (7..29).contains(&h);
            return Some(if is_handle {
                Material::Mustard.light()
            } else if h > 31 {
                glass(along + h, lit_step > 1)
            } else if is_panel {
                Material::Walnut.shade()
            } else {
                Material::Walnut.base()
            });
        }
        if !is_shop {
            // A small lamp on each side of the door.
            let is_lamp = (13..15).contains(&from_the_door) && (28..33).contains(&h);
            return is_lamp.then(|| match h {
                32 => Material::Iron.base(),
                _ if lit_step > 0 => Material::Glow.light(),
                _ => Material::Plaster.base(),
            });
        }
        let is_window =
            (8..34).contains(&h) && from_the_door >= 12 && (5..spot.long - 5).contains(&along);
        if !is_window {
            return None;
        }
        let is_frame = h == 8
            || h == 33
            || from_the_door == 12
            || along == 5
            || along == spot.long - 6
            || (from_the_door - 12) % 16 == 0;
        if is_frame {
            return Some(frame);
        }
        // What is for sale: only shapes.
        let thing = along / 4;
        let is_thing = scatter(thing, self.number) % 5 < 3 && h < 12 + scatter(thing, 3) % 4;
        Some(if is_thing {
            match thing % 4 {
                0 => Material::Clay.base(),
                1 => Material::Mustard.base(),
                2 => Material::Sage.base(),
                _ => Material::Rose.base(),
            }
        } else {
            glass(along + h, lit_step > 0)
        })
    }

    /// As many windows as fit, all with the same distance, and none where the front has something else.
    fn window_ink(&self, spot: &Spot, lit_step: u8) -> Option<Ink> {
        const SILL: i32 = 15;
        const TOP: i32 = 36;
        let count = (spot.long - 6) / SPACE_OF_A_WINDOW;
        let start = (spot.long - count * SPACE_OF_A_WINDOW) / 2;
        let from_the_first = spot.along - start;
        let column = from_the_first.div_euclid(SPACE_OF_A_WINDOW);
        let across = from_the_first.rem_euclid(SPACE_OF_A_WINDOW) - 5;
        let middle = start + column * SPACE_OF_A_WINDOW + SPACE_OF_A_WINDOW / 2;
        let is_shop = self.look().shop.is_some();
        let is_taken = self.is_front(spot.face) && (is_shop || (middle - spot.long / 2).abs() < 28);
        if is_taken
            || !(0..count).contains(&column)
            || !(-1..15).contains(&across)
            || !(SILL..TOP).contains(&spot.h)
        {
            return None;
        }
        let frame = Material::Plaster.base();
        let up = spot.h - SILL;
        let is_inside = (0..14).contains(&across);
        if up < 2 {
            // Flowers before the windows of a house.
            let is_flower = !is_shop && is_inside && up == 1;
            return Some(match across % 3 {
                0 if is_flower => Material::Rose.light(),
                _ if is_flower => Material::Leaves.base(),
                _ => frame,
            });
        }
        let is_frame = matches!(across, 0 | 6 | 7 | 13) || spot.h >= TOP - 2;
        if !is_inside {
            return None;
        }
        if is_frame {
            return Some(frame);
        }
        let number = column + if spot.face == Face::Left { 0 } else { 100 };
        let turn = scatter(number + self.number * 13, self.number * 7 + 3) % 10;
        if turn < i32::from(lit_step) * WINDOWS_OF_A_STEP {
            return Some(if up < 6 {
                Material::Glow.shade()
            } else {
                Material::Glow.base()
            });
        }
        let has_curtains = scatter(number, self.number) % 3 == 0;
        Some(if has_curtains && !(3..11).contains(&across) {
            Material::Plaster.shade()
        } else {
            glass(across + up, false)
        })
    }

    fn roof_ink(&self, a: i32, b: i32, h: i32, face: Face) -> Option<Ink> {
        let (size_a, size_b) = self.size;
        let up = h - WALL_HEIGHT - 1;
        if self.look().roof == Roof::Flat {
            let is_edge = a < 3 || b < 3 || a >= size_a - 3 || b >= size_b - 3;
            if is_edge {
                return (up < 4).then(|| lit(Material::Pavement.light(), face));
            }
            // A machine to cool the shop.
            let is_machine = (size_a * 2 / 3..size_a * 2 / 3 + 12).contains(&a)
                && (size_b / 2..size_b / 2 + 9).contains(&b)
                && up < 8;
            return is_machine.then(|| {
                if face == Face::Left && (up + a) % 2 == 0 {
                    Material::Steel.deep()
                } else {
                    lit(Material::Steel.light(), face)
                }
            });
        }
        let (across, depth, along, long) = if self.is_along_a() {
            (b, size_b, a, size_a)
        } else {
            (a, size_a, b, size_b)
        };
        let from_the_edge = across.min(depth - 1 - across);
        let limit = from_the_edge / 3;
        if up > limit {
            return None;
        }
        let is_end = along == 0 || along == long - 1;
        if is_end && up < limit - 1 {
            let wall = self.look().wall;
            return Some(lit(wall.light(), face));
        }
        if from_the_edge >= depth / 2 - 1 {
            return Some(Material::RoofTile.light());
        }
        let is_row = from_the_edge % 6 == 0;
        let is_joint = from_the_middle(along).rem_euclid(5) == 4;
        let tile = Material::RoofTile;
        let is_far_side = across < depth / 2;
        Some(match (is_far_side, self.is_along_a()) {
            // The side that goes away is seen almost from its edge: only its rows.
            (true, _) if is_row => tile.base(),
            (true, _) => tile.light(),
            (false, true) if is_joint => tile.deep(),
            (false, true) if is_row => tile.shade(),
            (false, true) => tile.base(),
            (false, false) if is_joint || is_row => tile.deep(),
            (false, false) => tile.shade(),
        })
    }
}

/// With a glint across it by day.
fn glass(diagonal: i32, is_lit: bool) -> Ink {
    if is_lit {
        Material::Glow.base()
    } else if diagonal % 18 < 4 {
        Material::Panes.light()
    } else {
        Material::Panes.shade()
    }
}
