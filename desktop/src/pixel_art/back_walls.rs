//! The high walls behind everything, with their windows. What hangs on them is in `wall_decorations.rs`.
//!
//! They have 64x32 pixels in each tile, as the floor. A long wall is a single picture, which starts on its first tile. It is
//! found by its look and its length, so rooms of the same kind have the same one.

use std::ops::Range;

use super::canvas::Canvas;
use super::palette::{Ink, Material};
use super::shapes::{Art, canvas_for, cuboid, cycle, in_pixels, is_a_vein, length_of};
use super::shell::{RoomLook, colors_of, neon_of, scattered};
use crate::office_life::Direction;
use crate::office_style::OfficeStyle;

const HEIGHT: i32 = 112;
/// Behind the first tile, and that thick.
pub(super) const ACROSS: Range<i32> = -24..-16;
/// The tube of light of the studio of games, along the top.
const TUBE: Range<i32> = 104..108;

/// How high the windows start and end.
fn opening(style: OfficeStyle) -> Range<i32> {
    match style {
        OfficeStyle::Startup | OfficeStyle::Corporate => 28..96,
        OfficeStyle::GamerStudio => 34..88,
    }
}

/// Where the glass is along a wall of that length, in pixels from its start. The first tile of a room never has any, and there
/// the wall is free for something that hangs on it.
pub(super) fn glass(style: OfficeStyle, side: Direction, length: i32) -> Range<i32> {
    match (style, side) {
        (OfficeStyle::Startup, Direction::NorthEast) => 56..length - 10,
        (OfficeStyle::Corporate, Direction::NorthEast) => 36..length - 2,
        (OfficeStyle::GamerStudio, Direction::NorthEast) => 52..length - 40,
        (OfficeStyle::Startup, _) => 32..length - 8,
        (OfficeStyle::Corporate, _) => 32..length - 2,
        (OfficeStyle::GamerStudio, _) => 36..length - 20,
    }
}

/// The wall of a room or of a part of it. It goes on its first tile.
pub(super) fn back_wall(
    style: OfficeStyle,
    room: RoomLook,
    side: Direction,
    tiles: u8,
    has_window: bool,
) -> Art {
    let whole = in_pixels(&length_of(tiles));
    let start = whole.start;
    let glass = has_window.then(|| glass(style, side, whole.end - start));
    let is_left = side == Direction::NorthWest;
    let (a, b) = if is_left {
        (ACROSS, whole)
    } else {
        (whole, ACROSS)
    };
    let mut wall = canvas_for(a.clone(), b.clone(), 0..HEIGHT);
    let shape = cuboid(a, b, 0..HEIGHT);
    let cap = cap_of_the_wall(style);
    shape.paint_top(&mut wall, |a, b| {
        Some(ink_of_the_cap(cap, if is_left { a } else { b }))
    });
    let look = Wall { style, room, glass };
    if is_left {
        shape.paint_right(&mut wall, |b, h| look.ink_at(b - start, h).map(Ink::darker));
        shape.paint_left(&mut wall, |_, h| Some(ink_of_the_end(cap, h)));
    } else {
        shape.paint_left(&mut wall, |a, h| look.ink_at(a - start, h));
        shape.paint_right(&mut wall, |_, h| Some(ink_of_the_end(cap, h).darker()));
    }
    if style != OfficeStyle::GamerStudio {
        return wall.into();
    }
    let mut light = wall.another();
    if is_left {
        shape.paint_right(&mut light, |b, h| look.light_at(b - start, h));
    } else {
        shape.paint_left(&mut light, |a, h| look.light_at(a - start, h));
    }
    Art::with_glow(wall, light)
}

/// Where the two walls meet.
pub(super) fn wall_corner(style: OfficeStyle) -> Canvas {
    let mut corner = canvas_for(ACROSS, ACROSS, 0..HEIGHT);
    let cap = cap_of_the_wall(style);
    let shape = cuboid(ACROSS, ACROSS, 0..HEIGHT);
    shape.paint_top(&mut corner, |a, b| Some(ink_of_the_cap(cap, a.min(b))));
    corner
}

fn cap_of_the_wall(style: OfficeStyle) -> Material {
    match style {
        OfficeStyle::Startup => Material::Concrete,
        OfficeStyle::Corporate => Material::Graphite,
        OfficeStyle::GamerStudio => Material::Abyss,
    }
}

/// The top of a wall, from its outer side to the room.
fn ink_of_the_cap(cap: Material, across: i32) -> Ink {
    match across - ACROSS.start {
        0 => cap.line(),
        1 | 2 => cap.base(),
        _ => cap.light(),
    }
}

/// How thick the wall is, seen where no other one goes on.
fn ink_of_the_end(cap: Material, h: i32) -> Ink {
    match h {
        0 => cap.line(),
        _ if h >= HEIGHT - 2 => cap.light(),
        _ => cap.base(),
    }
}

/// What is seen of a wall from the room.
struct Wall {
    style: OfficeStyle,
    room: RoomLook,
    glass: Option<Range<i32>>,
}

impl Wall {
    /// Where that place is in the window, from its left end.
    fn in_the_window(&self, along: i32, h: i32) -> Option<InTheWindow> {
        let glass = self.glass.as_ref()?;
        let opening = opening(self.style);
        (glass.contains(&along) && opening.contains(&h)).then(|| InTheWindow {
            along: along - glass.start,
            length: glass.end - glass.start,
            up: h - opening.start,
            height: opening.end - opening.start,
        })
    }

    /// `None` where the city is seen.
    fn ink_at(&self, along: i32, h: i32) -> Option<Ink> {
        if let Some(place) = self.in_the_window(along, h) {
            return match self.style {
                OfficeStyle::Startup => window_with_bars(place),
                OfficeStyle::Corporate => window_with_blinds(place),
                OfficeStyle::GamerStudio => window_in_a_frame(place),
            };
        }
        let glass = self.glass.as_ref();
        let color = colors_of(self.room).0;
        Some(match (self.style, self.room) {
            (OfficeStyle::Startup, RoomLook::Orchestrator) => boards_below_a_color(along, h),
            (OfficeStyle::Corporate, RoomLook::Orchestrator) => panels_of_wood(along, h),
            (OfficeStyle::GamerStudio, RoomLook::Orchestrator) => dark_wall_with_gold(along, h),
            (OfficeStyle::Startup, _) => white_wall(color, glass, along, h),
            (OfficeStyle::Corporate, _) => wall_of_panels(color, glass, along, h),
            (OfficeStyle::GamerStudio, _) => wall_with_foam(glass, along, h),
        })
    }

    /// The tube along the top, and what it does to the wall below it: weaker and weaker. The pixels of two steps that meet
    /// alternate.
    fn light_at(&self, along: i32, h: i32) -> Option<Ink> {
        const STEPS: [i32; 3] = [96, 86, 72];
        if self.in_the_window(along, h).is_some() {
            return None;
        }
        let (tube, shine) = neon_of(self.room);
        if TUBE.contains(&h) {
            let is_the_edge = h == TUBE.start || h == TUBE.end - 1;
            let ink = if is_the_edge {
                tube.base()
            } else {
                tube.light()
            };
            return (!is_a_clip(along)).then_some(ink);
        }
        let is_even = (along + h) % 2 == 0;
        let step = STEPS
            .into_iter()
            .position(|end| h >= if is_even { end - 2 } else { end + 1 })?;
        let inks = [shine.shade(), shine.deep(), shine.line()];
        (h < TUBE.start).then(|| cycle(&inks, i32::try_from(step).unwrap_or_default()))
    }
}

/// It holds the tube on the wall.
fn is_a_clip(along: i32) -> bool {
    (30..33).contains(&(along % 64))
}

/// White, with one part in the color of the room.
fn white_wall(color: Material, glass: Option<&Range<i32>>, along: i32, h: i32) -> Ink {
    let sill = opening(OfficeStyle::Startup).start;
    let end_of_the_color = glass.map_or(0, |glass| glass.start - 8);
    let is_over_the_sill =
        glass.is_some_and(|glass| (glass.start - 2..glass.end + 2).contains(&along));
    match h {
        0 => Material::Concrete.line(),
        1..=3 => Material::Concrete.deep(),
        4 => Material::Concrete.light(),
        // Below the top.
        _ if h == HEIGHT - 1 => Material::Chalk.deep(),
        _ if along < end_of_the_color - 1 => color.base(),
        _ if along == end_of_the_color - 1 => color.shade(),
        _ if is_over_the_sill && h == sill - 1 => Material::Chalk.light(),
        _ if is_over_the_sill && (sill - 4..sill).contains(&h) => Material::Chalk.shade(),
        _ if is_over_the_sill && h == sill - 5 => Material::Chalk.deep(),
        _ => Material::Chalk.base(),
    }
}

/// Of the orchestrator: wood up to the windows, a thin line of gold, and small marks on the color.
fn boards_below_a_color(along: i32, h: i32) -> Ink {
    let wood = Material::Walnut;
    match (h, along % 10) {
        (0, _) => wood.line(),
        (1..=3 | 23, _) => wood.deep(),
        (4 | 27, _) | (..23, 0) => wood.light(),
        (28, _) => Material::Mustard.shade(),
        (29, _) => Material::Mustard.base(),
        (..23, 9) => wood.line(),
        (..23, 8) => wood.shade(),
        (..23, across) if is_a_vein(across, h + along * 5) => wood.shade(),
        (..=26, _) => wood.base(),
        _ if h == HEIGHT - 1 => Material::Plum.deep(),
        _ if is_a_small_mark(along, h) => Material::Plum.light(),
        _ => Material::Plum.base(),
    }
}

/// Of a wallpaper: a point with four around it, and the ones of each row between two of the row below.
fn is_a_small_mark(along: i32, h: i32) -> bool {
    let (row, up) = (h / 16, h % 16 - 8);
    let across = (along + row % 2 * 10) % 20 - 10;
    across.abs() + up.abs() <= 1
}

/// Light panels with a rail, and a line in the color of the room.
fn wall_of_panels(color: Material, glass: Option<&Range<i32>>, along: i32, h: i32) -> Ink {
    let has_line = glass.is_none_or(|glass| {
        if along < glass.start {
            glass.start > 34
        } else {
            along - glass.end > 6
        }
    });
    let in_the_panel = along % 40;
    match h {
        0 => Material::Graphite.line(),
        1..=3 => Material::Graphite.deep(),
        4 => Material::Graphite.light(),
        _ if h == HEIGHT - 1 => Material::Graphite.deep(),
        104.. => Material::Graphite.base(),
        102..=103 => Material::Graphite.light(),
        100..=101 => Material::Graphite.shade(),
        61 => Material::Fog.light(),
        59..=60 => Material::Fog.base(),
        58 => Material::Fog.deep(),
        48 if has_line => color.light(),
        45..=47 if has_line => color.base(),
        44 if has_line => color.shade(),
        _ if in_the_panel == 39 => Material::Fog.deep(),
        _ if in_the_panel == 0 => Material::Fog.light(),
        _ => Material::Fog.base(),
    }
}

/// Of the orchestrator: two rows of raised panels, with lines of gold over them.
fn panels_of_wood(along: i32, h: i32) -> Ink {
    let (wood, gold) = (Material::Walnut, Material::Mustard);
    let across = along % 40;
    let (up, height) = if h < 50 { (h - 7, 40) } else { (h - 55, 42) };
    // How far it is from the sides of its panel. The light comes from the upper left.
    let from_the_light = (across - 4).min(height - 1 - up);
    let from_the_shade = (35 - across).min(up);
    let field = |light: Ink, dark: Ink| {
        // Few of them: the wall is behind what matters.
        if across % 6 == 1 && is_a_vein(across, h + along / 40 * 19) {
            dark
        } else {
            light
        }
    };
    match h {
        0 => wood.line(),
        1..=3 => wood.deep(),
        4 => wood.light(),
        51 | 101 => gold.base(),
        50 | 100 => gold.deep(),
        _ if h == HEIGHT - 1 => wood.line(),
        102.. => field(wood.deep(), wood.shade()),
        _ => match from_the_light.min(from_the_shade) {
            ..0 => field(wood.shade(), wood.deep()),
            0 => wood.deep(),
            1 | 2 if from_the_light < from_the_shade => wood.light(),
            1 | 2 => wood.shade(),
            _ => field(wood.base(), wood.shade()),
        },
    }
}

/// Dark, with foam against the noise: small pyramids, with the light from the upper left.
fn wall_with_foam(glass: Option<&Range<i32>>, along: i32, h: i32) -> Ink {
    const PYRAMID: i32 = 18;
    let (foam, wall) = (Material::Foam, Material::Abyss);
    let has_foam = along % 120 > 3
        && glass.is_none_or(|glass| {
            (along < glass.start - 6 && glass.start < 52) || along >= glass.end + 6
        });
    match h {
        0 => foam.line(),
        1..=3 => foam.deep(),
        4 => foam.light(),
        // The rail of the tube.
        _ if h == TUBE.start - 1 || h == TUBE.end => foam.deep(),
        _ if TUBE.contains(&h) => foam.shade(),
        _ if h > TUBE.end => foam.shade(),
        40..=93 if has_foam => {
            let (across, up) = ((along - 4) % PYRAMID, (h - 40) % PYRAMID);
            if across == PYRAMID - 1 || up == PYRAMID - 1 {
                return foam.line();
            }
            let (across, up) = (across - 8, up - 8);
            match () {
                () if across.abs() <= 1 && (0..=1).contains(&up) => Material::Abyss.light(),
                () if up > across.abs() => foam.light(),
                () if -up > across.abs() => foam.deep(),
                () if across < 0 => foam.base(),
                () => foam.shade(),
            }
        }
        _ if along % 40 == 39 => wall.deep(),
        _ if scattered(along, h) < 4 => wall.shade(),
        _ => wall.base(),
    }
}

/// Of the orchestrator.
fn dark_wall_with_gold(along: i32, h: i32) -> Ink {
    let (color, gold) = (Material::Plum, Material::Mustard);
    match h {
        0 => color.line(),
        1..=3 => color.deep(),
        4 => color.base(),
        _ if h == TUBE.start - 1 || h == TUBE.end => color.line(),
        _ if TUBE.contains(&h) || h > TUBE.end => color.deep(),
        31 | 95 => gold.base(),
        30 | 94 => gold.deep(),
        _ if along % 40 == 39 => color.deep(),
        _ if along % 40 == 0 => color.base(),
        // Light enough for dark hair to be seen before it.
        _ => color.shade(),
    }
}

/// One pixel of a window, from its lower left corner.
#[derive(Clone, Copy)]
struct InTheWindow {
    along: i32,
    length: i32,
    up: i32,
    height: i32,
}

impl InTheWindow {
    /// How far the closest side of the frame is.
    fn distance_from_the_frame(self) -> i32 {
        self.along
            .min(self.length - 1 - self.along)
            .min(self.up)
            .min(self.height - 1 - self.up)
    }

    /// As many panes as there is place for, each one about that wide: how wide they really are.
    fn width_of_a_pane(self, about: i32) -> i32 {
        self.length / (self.length / about).max(1)
    }

    /// The city is behind the glass, so only thin reflections are drawn: a wide one with a narrow one beside it.
    fn reflection(self, pane: i32) -> Option<Ink> {
        let number = self.along / pane;
        match (self.up - self.along * 2 + number * 34).rem_euclid(92) {
            0..7 => Some(Material::Glass.shade()),
            11..14 => Some(Material::Glass.deep()),
            _ => None,
        }
    }
}

/// Thin bars of dark metal, as in an old factory.
fn window_with_bars(place: InTheWindow) -> Option<Ink> {
    let metal = Material::Ebony;
    let pane = place.width_of_a_pane(34);
    // Where the bar between two panes is, and the one across the upper part.
    let in_the_pane = place.along % pane;
    let has_a_bar = in_the_pane < 2 && place.along < place.length - 8;
    let from_the_bar = place.up - (place.height - 20);
    match place.distance_from_the_frame() {
        0 => return Some(metal.deep()),
        1 => return Some(metal.light()),
        _ if from_the_bar == 1 => return Some(metal.light()),
        _ if from_the_bar == 0 => return Some(metal.shade()),
        _ if has_a_bar && in_the_pane == 0 => return Some(metal.light()),
        _ if has_a_bar => return Some(metal.shade()),
        _ => {}
    }
    place.reflection(pane)
}

/// Up to the ceiling, with blinds, each one as somebody left it.
fn window_with_blinds(place: InTheWindow) -> Option<Ink> {
    const SLAT: i32 = 5;
    let metal = Material::Graphite;
    let pane = place.width_of_a_pane(40);
    let in_the_pane = place.along % pane;
    match in_the_pane {
        _ if place.up == 0 => return Some(metal.shade()),
        _ if place.up == 1 || place.along == place.length - 2 => return Some(metal.light()),
        0 => return Some(metal.shade()),
        1 => return Some(metal.base()),
        2 => return Some(metal.light()),
        3 => return Some(metal.deep()),
        _ if place.along >= place.length - 4 => return Some(metal.shade()),
        _ => {}
    }
    let blind = cycle(
        &[14, 14, 29, 14, 19],
        place.along / pane * 3 + place.length / 2,
    );
    let from_the_end = place.up - (place.height - blind);
    let is_a_cord = in_the_pane == 9 || in_the_pane == pane - 7;
    match from_the_end {
        ..0 => place.reflection(pane),
        0 => Some(Material::Fog.deep()),
        1 => Some(Material::Fog.base()),
        _ if from_the_end % SLAT == 1 => Some(Material::Fog.deep()),
        _ if is_a_cord => Some(Material::Fog.shade()),
        _ if from_the_end % SLAT == 0 => Some(Material::Chalk.light()),
        _ => Some(Material::Fog.light()),
    }
}

/// Wide and low, in a thick frame.
fn window_in_a_frame(place: InTheWindow) -> Option<Ink> {
    let frame = Material::Foam;
    let is_a_bar = place.along % 48 < 2 && place.along > 4 && place.along < place.length - 8;
    match place.distance_from_the_frame() {
        0 => Some(frame.line()),
        // Lit where it looks up.
        3 if place.up == 3 => Some(frame.light()),
        1..=3 => Some(frame.base()),
        4 if place.up > 4 => Some(frame.shade()),
        _ if is_a_bar && place.along % 48 == 0 => Some(frame.light()),
        _ if is_a_bar => Some(frame.shade()),
        _ => place.reflection(48),
    }
}
