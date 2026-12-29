//! What stands at the closer edges of the rooms: the low walls with their glass, the doors, and the entrance of the office.
//!
//! They have 64x32 pixels in each tile, as the floor. A long part is a single picture, which starts on its first tile.

use std::ops::Range;

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use super::shapes::{
    Art, add_box, canvas_for, cuboid, in_pixels, is_a_vein, length_of, paint_closer_side,
    paint_sides,
};
use super::shell::{RoomLook, colors_of, neon_of};
use super::signs::padlock;
use crate::office_life::Direction;
use crate::office_style::OfficeStyle;

/// Of what is before a room or between two of them: higher, it would hide the desk behind it.
const PARTITION_HEIGHT: i32 = 42;
const DOOR_HEIGHT: i32 = 48;
/// From the middle of a tile to its edge.
const EDGE: i32 = 16;
/// How long the post is where a low wall ends and nothing goes on.
const LENGTH_OF_A_POST: i32 = 4;

/// What is at the farther end of a low wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EndOfALowWall {
    /// A door, or another part of it.
    GoesOn,
    /// The wall on the other side of the room: between the two is seen how thick this one is.
    Corner,
    /// Nothing, so a post closes it.
    Post,
}

/// Over the edge between the last row of tiles and the next one, and that much to both sides.
fn over_the_edge(side: Direction, along: Range<i32>, thickness: i32, h: Range<i32>) -> IsoBox {
    let across = EDGE - thickness..EDGE + thickness;
    if side == Direction::SouthWest {
        cuboid(along, across, h)
    } else {
        cuboid(across, along, h)
    }
}

/// A low wall while it is drawn.
struct Partition {
    side: Direction,
    along: Range<i32>,
    is_at_a_corner: bool,
    wall: Canvas,
}

impl Partition {
    fn part(&self, thickness: i32, h: Range<i32>) -> IsoBox {
        over_the_edge(self.side, self.along.clone(), thickness, h)
    }

    /// `ink_of` gets how far it is from the start, and `h`.
    fn paint_face(&mut self, shape: &IsoBox, ink_of: impl Fn(i32, i32) -> Ink) {
        let start = self.along.start;
        paint_closer_side(self.side, shape, &mut self.wall, |along, h| {
            Some(ink_of(along - start, h))
        });
    }

    /// The top, with light on the edge that is closer to who looks at it, and the end where it is seen.
    fn paint_top_and_end(&mut self, shape: &IsoBox, material: Material) {
        let is_left = self.side == Direction::SouthWest;
        if self.is_at_a_corner && is_left {
            shape.paint_right(&mut self.wall, |_, _| Some(material.deep()));
        } else if self.is_at_a_corner {
            shape.paint_left(&mut self.wall, |_, _| Some(material.base()));
        }
        shape.paint_top(&mut self.wall, |a, b| {
            let (across, last) = if is_left {
                (b, shape.b.end - 1)
            } else {
                (a, shape.a.end - 1)
            };
            Some(if across == last {
                material.light()
            } else {
                material.base()
            })
        });
    }

    fn length(&self) -> i32 {
        self.along.end - self.along.start
    }
}

/// What is before a room or between two of them. The room is the one behind it, or at its left.
pub(super) fn partition(
    style: OfficeStyle,
    room: RoomLook,
    side: Direction,
    tiles: u8,
    end: EndOfALowWall,
) -> Art {
    let along = in_pixels(&length_of(tiles));
    let post = along.end..along.end + LENGTH_OF_A_POST;
    let whole = over_the_edge(side, along.start..post.end, 4, 0..PARTITION_HEIGHT + 3);
    let mut partition = Partition {
        side,
        along,
        is_at_a_corner: end == EndOfALowWall::Corner,
        wall: canvas_for(whole.a, whole.b, whole.h),
    };
    match style {
        OfficeStyle::Startup => wall_of_glass(&mut partition, colors_of(room).0),
        OfficeStyle::Corporate => glass_over_a_low_wall(&mut partition, room),
        OfficeStyle::GamerStudio => wall_with_a_tube(&mut partition),
    }
    if end == EndOfALowWall::Post {
        let height = match style {
            OfficeStyle::GamerStudio => HEIGHT_BELOW_THE_TUBE + 2,
            _ => PARTITION_HEIGHT + 2,
        };
        let post = over_the_edge(side, post, 3, 0..height);
        add_box(&mut partition.wall, &post, metal_of_the_door(style, false));
    }
    if style != OfficeStyle::GamerStudio {
        return partition.wall.into();
    }
    let light = light_of_the_tube(&partition, room);
    Art::with_glow(partition.wall, light)
}

/// Two stripes across a glass: a wide one, and a narrow one beside it.
fn is_a_reflection(from_start: i32, h: i32) -> bool {
    matches!((h - from_start * 2).rem_euclid(112), 0..10 | 14..17)
}

/// Glass in a dark frame, with a row of dots in the color of the room.
fn wall_of_glass(partition: &mut Partition, color: Material) {
    let metal = Material::Ebony;
    let glass = partition.part(2, 0..PARTITION_HEIGHT);
    let length = partition.length();
    partition.paint_top_and_end(&glass, metal);
    partition.paint_face(&glass, |from_start, h| {
        let has_a_bar = length - from_start > 12;
        match (from_start % 64, h) {
            (_, 41 | 1) => metal.light(),
            (_, 40) => metal.shade(),
            (_, 0) => metal.deep(),
            _ if from_start >= length - 2 => metal.shade(),
            (0, _) if has_a_bar => metal.light(),
            (1, _) if has_a_bar => metal.shade(),
            _ if is_a_dot(from_start, h) => color.base(),
            _ if is_a_reflection(from_start, h) => Material::Pane.light(),
            _ => Material::Pane.shade(),
        }
    });
}

/// Four pixels wide and high, without its corners.
fn is_a_dot(from_start: i32, h: i32) -> bool {
    let (across, up) = (from_start % 8 - 2, h - 20);
    let is_an_end = |place: i32| place == 0 || place == 3;
    (0..4).contains(&across) && (0..4).contains(&up) && !(is_an_end(across) && is_an_end(up))
}

/// Panels, and dark glass over them. The ones of the orchestrator are of wood.
fn glass_over_a_low_wall(partition: &mut Partition, room: RoomLook) {
    const LOW: i32 = 22;
    let metal = Material::Graphite;
    let length = partition.length();
    let is_fine = room == RoomLook::Orchestrator;
    let low = partition.part(4, 0..LOW);
    partition.paint_top_and_end(&low, metal);
    partition.paint_face(&low, |from_start, h| {
        let in_the_panel = from_start % 48;
        let panel = if is_fine {
            Material::Walnut
        } else {
            Material::Fog
        };
        match h {
            0 => metal.line(),
            1 | 20 => metal.shade(),
            21 => metal.light(),
            _ if in_the_panel == 47 => panel.deep(),
            _ if in_the_panel == 0 || h == 19 => panel.light(),
            _ if is_fine && is_a_vein(h, from_start) => panel.shade(),
            _ => panel.base(),
        }
    });
    let glass = partition.part(2, LOW..PARTITION_HEIGHT + 2);
    partition.paint_top_and_end(&glass, metal);
    partition.paint_face(&glass, |from_start, h| match (from_start % 48, h) {
        (_, 43) => metal.light(),
        (_, 42) => metal.shade(),
        _ if from_start >= length - 2 => metal.shade(),
        (46, _) => metal.light(),
        (47, _) => metal.shade(),
        _ if from_start < 2 => metal.base(),
        _ if is_a_reflection(from_start, h) => Material::Smoke.light(),
        _ => Material::Smoke.base(),
    });
}

const HEIGHT_BELOW_THE_TUBE: i32 = 26;

fn wall_with_a_tube(partition: &mut Partition) {
    let foam = Material::Foam;
    let low = partition.part(4, 0..HEIGHT_BELOW_THE_TUBE);
    partition.paint_top_and_end(&low, foam);
    partition.paint_face(&low, |from_start, h| {
        let in_the_panel = from_start % 32;
        let is_a_screw = matches!(in_the_panel, 4 | 27) && h == 19;
        match h {
            0 => foam.line(),
            1 | 2 => foam.deep(),
            25 => foam.light(),
            24 => foam.shade(),
            _ if in_the_panel == 31 => foam.line(),
            _ if in_the_panel == 0 || is_a_screw => foam.light(),
            _ => foam.base(),
        }
    });
    let rail = partition.part(2, HEIGHT_BELOW_THE_TUBE..HEIGHT_BELOW_THE_TUBE + 2);
    paint_sides(
        &mut partition.wall,
        &rail,
        [foam.light(), foam.base(), foam.shade()],
    );
}

/// The tube over a low wall, and its light on the wall.
fn light_of_the_tube(partition: &Partition, room: RoomLook) -> Canvas {
    let (tube, shine) = neon_of(room);
    let side = partition.side;
    let line = partition.part(2, HEIGHT_BELOW_THE_TUBE..HEIGHT_BELOW_THE_TUBE + 2);
    let mut light = partition.wall.another();
    line.paint_top(&mut light, |_, _| Some(tube.light()));
    paint_closer_side(side, &line, &mut light, |_, _| Some(tube.base()));
    let wall = partition.part(4, 10..HEIGHT_BELOW_THE_TUBE);
    paint_closer_side(side, &wall, &mut light, |along, h| {
        // The pixels of two steps that meet alternate.
        match h - (along + h).rem_euclid(2) * 2 {
            23.. => None,
            18.. => Some(shine.shade()),
            12.. => Some(shine.deep()),
            _ => Some(shine.line()),
        }
    });
    light
}

/// The open leaf of a door, inside of the room. It goes before who is on the tile.
pub(super) fn door_leaf(style: OfficeStyle, side: Direction, is_fine: bool) -> Canvas {
    // Hinged where the door starts, and open to the back.
    let (hinge, open) = (-14..-12, -8..14);
    let shape = if side == Direction::SouthWest {
        cuboid(hinge, open.clone(), 2..DOOR_HEIGHT)
    } else {
        cuboid(open.clone(), hinge, 2..DOOR_HEIGHT)
    };
    let mut leaf = canvas_for(shape.a.clone(), shape.b.clone(), shape.h.clone());
    let metal = metal_of_the_door(style, is_fine);
    paint_sides(
        &mut leaf,
        &shape,
        [metal.light(), metal.base(), metal.shade()],
    );
    // Its wide side is the one across the wall.
    let look = LeafOfADoor {
        style,
        is_fine,
        width: open.end - open.start,
    };
    let ink_of = |along, h| Some(look.ink_at(along - open.start, h));
    if side == Direction::SouthWest {
        shape.paint_right(&mut leaf, ink_of);
    } else {
        shape.paint_left(&mut leaf, ink_of);
    }
    leaf
}

fn metal_of_the_door(style: OfficeStyle, is_fine: bool) -> Material {
    match style {
        _ if is_fine => Material::Mustard,
        OfficeStyle::Startup => Material::Ebony,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Foam,
    }
}

/// `is_fine` is the one of the orchestrator: of wood, with a frame of gold.
struct LeafOfADoor {
    style: OfficeStyle,
    is_fine: bool,
    width: i32,
}

impl LeafOfADoor {
    fn ink_at(&self, along: i32, h: i32) -> Ink {
        let metal = metal_of_the_door(self.style, self.is_fine);
        // The plate at the lower end is where a foot pushes it.
        let from_frame = along
            .min(self.width - 1 - along)
            .min(h - 6)
            .min(DOOR_HEIGHT - 1 - h);
        let from_the_handle = self.width - 6 - along;
        match from_frame {
            ..=0 => metal.base(),
            1 => metal.shade(),
            _ if from_the_handle == 0 && (21..29).contains(&h) => Material::Steel.shade(),
            _ if from_the_handle == 1 && (21..29).contains(&h) => Material::Steel.light(),
            _ if self.is_fine => self.fine_panel(along, h),
            _ => match self.style {
                OfficeStyle::Startup if is_a_reflection(along, h) => Material::Pane.light(),
                OfficeStyle::Startup => Material::Pane.base(),
                OfficeStyle::Corporate if is_a_reflection(along, h) => Material::Smoke.light(),
                OfficeStyle::Corporate => Material::Smoke.base(),
                OfficeStyle::GamerStudio if h % 12 == 3 => Material::Foam.deep(),
                OfficeStyle::GamerStudio => Material::Foam.shade(),
            },
        }
    }

    /// Two raised panels, one over the other.
    fn fine_panel(&self, along: i32, h: i32) -> Ink {
        let panel = if self.style == OfficeStyle::GamerStudio {
            Material::Ebony
        } else {
            Material::Walnut
        };
        let up = if h < 27 { h - 10 } else { h - 30 };
        let from_the_light = (along - 4).min(13 - up);
        let from_the_shade = (self.width - 5 - along).min(up);
        match from_the_light.min(from_the_shade) {
            0 if from_the_light < from_the_shade => panel.light(),
            0 => panel.deep(),
            1.. if is_a_vein(along, h) => panel.shade(),
            _ => panel.base(),
        }
    }
}

/// The two posts of a door, and its closed leaf with a padlock. It goes where a partition would go.
pub(super) fn door_front(
    style: OfficeStyle,
    room: RoomLook,
    side: Direction,
    is_locked: bool,
) -> Art {
    let whole = over_the_edge(side, -18..18, 4, 0..DOOR_HEIGHT + 2);
    let mut front = canvas_for(whole.a, whole.b, whole.h);
    let is_fine = room == RoomLook::Orchestrator;
    let metal = metal_of_the_door(style, is_fine);
    let post = |along: Range<i32>, h| over_the_edge(side, along, 2, h);
    let [first, last] = match style {
        OfficeStyle::Startup => [-16..-14, 14..16],
        _ => [-18..-14, 14..18],
    };
    paint_post(&mut front, &post(first.clone(), 0..DOOR_HEIGHT + 2), metal);
    if is_locked {
        let leaf = post(-14..14, 2..DOOR_HEIGHT);
        leaf.paint_top(&mut front, |_, _| Some(metal.light()));
        let look = LeafOfADoor {
            style,
            is_fine,
            width: 28,
        };
        paint_closer_side(side, &leaf, &mut front, |along, h| {
            let ink = look.ink_at(along + 14, h);
            // Nobody sees through a closed door.
            Some(if ink.is_solid() { ink } else { metal.light() })
        });
    }
    paint_post(&mut front, &post(last.clone(), 0..DOOR_HEIGHT + 2), metal);
    if is_locked {
        let across = if side == Direction::SouthWest {
            -EDGE
        } else {
            EDGE
        };
        front.put(&padlock(&front, (across, -8)), false);
    }
    if style != OfficeStyle::GamerStudio {
        return front.into();
    }
    let mut light = front.another();
    let tube = neon_of(room).0;
    for along in [first, last] {
        paint_sides(
            &mut light,
            &post(along, DOOR_HEIGHT - 22..DOOR_HEIGHT + 2),
            [tube.light(), tube.base(), tube.shade()],
        );
    }
    Art::with_glow(front, light)
}

/// With light on the edge between its two sides, and a dark foot.
fn paint_post(canvas: &mut Canvas, shape: &IsoBox, metal: Material) {
    shape.paint(canvas, metal);
    let foot = shape.h.start;
    let closest = shape.a.end - 1;
    shape.paint_left(canvas, |a, h| {
        Some(match () {
            () if h == foot => metal.line(),
            () if a == closest => metal.base(),
            () => metal.shade(),
        })
    });
    shape.paint_right(canvas, |_, h| {
        Some(if h == foot {
            metal.line()
        } else {
            metal.deep()
        })
    });
}

/// Where people come in from the street: two tiles wide, on the side to the lower right. It goes on the first of them, and
/// nothing of it is out of the floor: the steps outside belong to the street.
pub(super) fn entrance(style: OfficeStyle) -> Art {
    let along = in_pixels(&length_of(2));
    let (start, end) = (along.start, along.end);
    let mut entrance = canvas_for(8..18, along, 0..DOOR_HEIGHT + 2);
    let metal = metal_of_the_door(style, false);
    let part = |along: Range<i32>, h| cuboid(12..16, along, h);
    // Sliding doors, always open: the glass stays at the two sides.
    for glass in [start + 4..start + 16, end - 16..end - 4] {
        let leaf = part(glass.clone(), 2..DOOR_HEIGHT - 4);
        leaf.paint_top(&mut entrance, |_, _| Some(metal.light()));
        let pane = match style {
            OfficeStyle::Startup => Material::Pane,
            _ => Material::Smoke,
        };
        leaf.paint_right(&mut entrance, |b, h| {
            let from_side = (b - glass.start).min(glass.end - 1 - b);
            let from_frame = from_side.min(h - 4).min(DOOR_HEIGHT - 5 - h);
            Some(match from_frame {
                ..=0 => metal.shade(),
                1 => metal.base(),
                _ if (h - b * 2).rem_euclid(44) < 9 => pane.light(),
                _ => pane.shade(),
            })
        });
    }
    let posts = [start..start + 4, end - 4..end];
    for post in posts.clone() {
        add_box(&mut entrance, &part(post, 0..DOOR_HEIGHT), metal);
    }
    if style != OfficeStyle::GamerStudio {
        return entrance.into();
    }
    let mut light = entrance.another();
    for (post, tube) in posts.into_iter().zip([Material::Magenta, Material::Cyan]) {
        paint_sides(
            &mut light,
            &part(post, 8..DOOR_HEIGHT),
            [tube.light(), tube.base(), tube.shade()],
        );
    }
    Art::with_glow(entrance, light)
}
