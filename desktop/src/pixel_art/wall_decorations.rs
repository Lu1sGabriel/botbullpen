//! What hangs on the walls at the back: the board with the work of the team, shelves, pictures, figures of light, and the
//! lamps.
//!
//! They have 64x32 pixels in each tile, as the walls.

use std::ops::Range;

use super::canvas::Canvas;
use super::isometric::IsoBox;
use super::palette::{Ink, Material};
use super::plants::plant_on_a_shelf;
use super::shapes::{
    Art, add_box, add_outlined, at, canvas_for, cuboid, is_in_the_round, on_screen, paint_sides,
    paint_turned,
};
use crate::office_life::Direction;
use crate::office_style::OfficeStyle;

/// Where the walls end and the room starts.
const WALL: i32 = -16;
/// The shadow of what hangs falls that far to the right and down.
const SHADOW: (i32, i32) = (2, 3);

/// Something flat in a frame, on one of the two walls.
struct Framed {
    side: Direction,
    along: Range<i32>,
    h: Range<i32>,
}

impl Framed {
    const FRAME: i32 = 2;

    fn canvas(&self) -> Canvas {
        let shape = self.shape();
        canvas_for(shape.a, shape.b, shape.h.start - SHADOW.1..shape.h.end)
    }

    fn shape(&self) -> IsoBox {
        let across = WALL - 2..WALL + 2;
        if self.side == Direction::NorthWest {
            cuboid(across, self.along.clone(), self.h.clone())
        } else {
            cuboid(self.along.clone(), across, self.h.clone())
        }
    }

    /// The side to the room. `ink_of` gets how far a place is from the left end of the picture, for who looks at it, and
    /// from its upper one. The frame is outside of the picture, and so before 0.
    fn paint_face(&self, canvas: &mut Canvas, ink_of: impl Fn(i32, i32) -> Option<Ink>) {
        let shape = self.shape();
        let row_at = |h: i32| self.h.end - 1 - h - Self::FRAME;
        if self.side == Direction::NorthWest {
            let last = self.along.end - 1;
            shape.paint_right(canvas, |b, h| ink_of(last - b - Self::FRAME, row_at(h)));
        } else {
            let first = self.along.start;
            shape.paint_left(canvas, |a, h| ink_of(a - first - Self::FRAME, row_at(h)));
        }
    }

    /// Of the picture, inside of the frame.
    fn size(&self) -> (i32, i32) {
        let inside = |range: &Range<i32>| range.end - range.start - 2 * Self::FRAME;
        (inside(&self.along), inside(&self.h))
    }

    /// With its shadow on the wall. `ink_of` gets the column from the left and the row from the top.
    fn paint(&self, wall: &mut Canvas, frame: Material, ink_of: impl Fn(i32, i32) -> Ink) {
        shadow_on_the_wall(wall, self.side, &self.along, &self.h);
        let (width, height) = self.size();
        add_outlined(wall, |layer| {
            let inks = [frame.light(), frame.shade(), frame.shade()];
            paint_sides(layer, &self.shape(), inks);
            self.paint_face(layer, |x, y| {
                let is_inside = (0..width).contains(&x) && (0..height).contains(&y);
                Some(match () {
                    () if is_inside => ink_of(x, y),
                    // Lit on the upper and on the left side.
                    () if y == -Self::FRAME || x == -Self::FRAME => frame.light(),
                    () if y == height + 1 || x == width + 1 => frame.deep(),
                    () => frame.base(),
                })
            });
        });
    }
}

/// Of something flat that takes that part of a wall.
fn shadow_on_the_wall(wall: &mut Canvas, side: Direction, along: &Range<i32>, h: &Range<i32>) {
    let h = h.start - SHADOW.1..h.end - SHADOW.1;
    let ink = Material::Shadow.base();
    // To the right for who looks at it, which on the left wall is where the numbers go down.
    if side == Direction::NorthWest {
        let along = along.start - SHADOW.0..along.end - SHADOW.0;
        cuboid(WALL - 1..WALL, along, h).paint_right(wall, |_, _| Some(ink));
    } else {
        let along = along.start + SHADOW.0..along.end + SHADOW.0;
        cuboid(along, WALL - 1..WALL, h).paint_left(wall, |_, _| Some(ink));
    }
}

/// Over the desk of the orchestrator, on the left wall: the work of the team. It goes on the tile of the desk.
pub(super) fn task_board(style: OfficeStyle) -> Art {
    let (along, h) = match style {
        OfficeStyle::Startup => (-12..64, 66..104),
        OfficeStyle::Corporate => (2..58, 68..98),
        OfficeStyle::GamerStudio => (0..58, 62..96),
    };
    let board = Framed {
        side: Direction::NorthWest,
        along,
        h,
    };
    let mut wall = board.canvas();
    match style {
        OfficeStyle::Startup => {
            board.paint(&mut wall, Material::Steel, notes_of_the_team);
            wall.into()
        }
        OfficeStyle::Corporate => {
            board.paint(&mut wall, Material::Graphite, numbers_of_the_year);
            wall.into()
        }
        OfficeStyle::GamerStudio => {
            board.paint(&mut wall, Material::Foam, |x, _| {
                if matches!(x, 17 | 35) {
                    Material::Night.base()
                } else {
                    Material::Night.deep()
                }
            });
            let mut light = wall.another();
            board.paint_face(&mut light, lit_cards);
            Art::with_glow(wall, light)
        }
    }
}

/// White, with notes of paper, the drawing of a box and a list.
fn notes_of_the_team(x: i32, y: i32) -> Ink {
    const NOTES: [(i32, i32, Material); 9] = [
        (4, 6, Material::Mustard),
        (14, 8, Material::CodePink),
        (24, 5, Material::Mint),
        (4, 17, Material::Mint),
        (15, 19, Material::Mustard),
        (47, 4, Material::Tangerine),
        (58, 6, Material::Mustard),
        (48, 16, Material::CodePink),
        (59, 18, Material::Ocean),
    ];
    let white = Material::Paper;
    for (left, top, color) in NOTES {
        let (x, y) = (x - left, y - top);
        if (0..8).contains(&x) && (0..8).contains(&y) {
            return match (x, y) {
                // One corner of the paper is no longer flat.
                (7, 7) => white.deep(),
                (6, 7) | (7, 6) => color.shade(),
                (_, 0) => color.light(),
                (1..=5, 3) | (1..=4, 5) => color.deep(),
                _ => color.base(),
            };
        }
        if (1..9).contains(&x) && y == 8 {
            return white.shade();
        }
    }
    match (x, y) {
        // The box, and what goes into it.
        (31 | 42, 13..=22) | (31..=42, 13 | 22) => Material::Ocean.shade(),
        (34..=39, 16) | (34..=37, 18) => Material::Ocean.light(),
        // An arrow to the box, and what was written with a pen.
        (36, 6..=10)
        | (35..=37, 9)
        | (4..=12 | 15..=25 | 28..=33, 30)
        | (47..=57 | 60..=65, 29) => Material::Coral.base(),
        (4..=18, 2) | (47..=60, 1) => Material::Charcoal.light(),
        // The board shines.
        _ if (x + y).rem_euclid(48) < 3 => white.light(),
        _ => white.base(),
    }
}

/// Bars that grow, the last one in another color.
fn numbers_of_the_year(x: i32, y: i32) -> Ink {
    const BARS: [i32; 6] = [5, 7, 8, 11, 14, 18];
    let from_floor = 23 - y;
    let (bar, in_the_bar) = ((x - 5).div_euclid(8), (x - 5).rem_euclid(8));
    let height = at(&BARS, bar).filter(|_| in_the_bar < 5).unwrap_or(0);
    let (color, lit) = if bar == 5 {
        (Material::Tangerine.base(), Material::Tangerine.light())
    } else {
        (Material::Navy.light(), Material::Slate.base())
    };
    match () {
        () if from_floor == 0 && x >= 2 => Material::Graphite.light(),
        () if x == 2 && y > 2 => Material::Fog.deep(),
        () if (1..=height).contains(&from_floor) && in_the_bar == 0 => lit,
        () if (1..=height).contains(&from_floor) => color,
        () if matches!(from_floor, 6 | 12 | 18) && x > 2 => Material::Fog.light(),
        () if y == 1 && (5..20).contains(&x) => Material::Graphite.light(),
        () => Material::Paper.base(),
    }
}

/// Three columns of them: what waits, what is being done, and what is ready.
fn lit_cards(x: i32, y: i32) -> Option<Ink> {
    const COLUMNS: [Material; 3] = [Material::Magenta, Material::Cyan, Material::CodeGreen];
    const CARDS: [(i32, i32, Material); 7] = [
        (3, 5, Material::Magenta),
        (3, 13, Material::Glow),
        (3, 21, Material::Magenta),
        (21, 5, Material::Cyan),
        (21, 13, Material::Glow),
        (39, 5, Material::CodeGreen),
        (39, 13, Material::CodeGreen),
    ];
    if y == 1 {
        // The names of the columns.
        let color = at(&COLUMNS, x.div_euclid(18))?;
        return (3..11).contains(&x.rem_euclid(18)).then(|| color.shade());
    }
    let (left, top, color) = CARDS
        .into_iter()
        .find(|(left, top, _)| (*left..left + 12).contains(&x) && (*top..top + 6).contains(&y))?;
    match (x - left, y - top) {
        // Its corners, and what is written on it.
        (0 | 11, 0 | 5) | (2..=8, 3) => None,
        (_, 0) => Some(color.light()),
        (_, 5) => Some(color.shade()),
        _ => Some(color.base()),
    }
}

/// Something on the right wall, on the first tile of a room.
pub(super) fn wall_piece(style: OfficeStyle, number: u8) -> Art {
    match (style, number % 3) {
        (OfficeStyle::Startup, number) => shelves(number % 2 == 0).into(),
        (OfficeStyle::Corporate, 0) => clock().into(),
        (OfficeStyle::Corporate, 1) => painting().into(),
        (OfficeStyle::Corporate, _) => calendar().into(),
        (OfficeStyle::GamerStudio, number) => figure_of_light(number),
    }
}

/// Where a book starts, how wide and high it is, and its color.
type Book = (i32, i32, i32, Material);

/// Two shelves with books and plants.
fn shelves(has_books_below: bool) -> Canvas {
    const BOOKS: [Book; 5] = [
        (-12, 4, 14, Material::Coral),
        (-8, 3, 18, Material::Chalk),
        (-5, 4, 16, Material::Ocean),
        (-1, 3, 12, Material::Mustard),
        (2, 3, 15, Material::Lagoon),
    ];
    const OTHERS: [Book; 3] = [
        (7, 4, 14, Material::Chalk),
        (11, 4, 16, Material::Berry),
        (15, 3, 12, Material::Chalk),
    ];
    let mut wall = canvas_for(-16..24, -20..0, 40..106);
    for (h, has_books) in [(48, has_books_below), (76, !has_books_below)] {
        let along = -14..20;
        shadow_on_the_wall(&mut wall, Direction::NorthEast, &along, &(h - 4..h + 4));
        for a in [-9, 14] {
            let bracket = cuboid(a..a + 2, WALL..-9, h - 4..h);
            bracket.paint(&mut wall, Material::Ebony);
        }
        let shelf = cuboid(along, WALL..-6, h..h + 4);
        add_box(&mut wall, &shelf, Material::Birch);
        let (books, plant): (&[Book], i32) = if has_books {
            (&BOOKS, 13)
        } else {
            (&OTHERS, -5)
        };
        for book in books {
            add_book(&mut wall, *book, h + 4);
        }
        let (x, y) = on_screen(plant, -10, h + 4);
        plant_on_a_shelf(&mut wall, (x, y + 2));
    }
    wall
}

/// It stands on that height, with its back to the room.
fn add_book(shelf: &mut Canvas, (a, width, height, color): Book, h: i32) {
    let shape = cuboid(a..a + width, -14..-8, h..h + height);
    add_outlined(shelf, |layer| {
        // The paper is seen from above, between the two covers.
        shape.paint_top(layer, |x, _| {
            Some(if x == a || x == a + width - 1 {
                color.light()
            } else {
                Material::Paper.shade()
            })
        });
        shape.paint_left(layer, |x, up| {
            let up = up - h;
            Some(match () {
                () if up == 3 || up == height - 4 => color.light(),
                () if x == a => color.base(),
                () => color.shade(),
            })
        });
        shape.paint_right(layer, |_, _| Some(color.deep()));
    });
}

fn clock() -> Canvas {
    const MIDDLE: i32 = 80;
    let around = cuboid(-14..18, WALL - 1..WALL, MIDDLE - 18..MIDDLE + 16);
    let mut wall = canvas_for(around.a.clone(), around.b.clone(), around.h.clone());
    // Doubled, for the middle to be between two pixels.
    let from_middle = |a: i32, h: i32| (2 * a - 1, 2 * (h - MIDDLE) + 1);
    let is_round = |(x, y): (i32, i32)| x * x + y * y < 790;
    around.paint_left(&mut wall, |a, h| {
        is_round(from_middle(a - SHADOW.0, h + SHADOW.1)).then(|| Material::Shadow.base())
    });
    add_outlined(&mut wall, |layer| {
        around.paint_left(layer, |a, h| {
            let place = from_middle(a, h);
            is_round(place).then(|| face_of_the_clock(place))
        });
    });
    wall
}

/// Three o'clock. The place is doubled, from the middle.
fn face_of_the_clock((x, y): (i32, i32)) -> Ink {
    let rim = Material::Graphite;
    let is_a_mark = |along: i32, across: i32| (17..=20).contains(&along.abs()) && across.abs() <= 1;
    match x * x + y * y {
        600.. if y > x => rim.light(),
        600.. => rim.shade(),
        480.. => rim.base(),
        400.. => Material::Paper.shade(),
        ..10 => Material::Ebony.base(),
        _ if x.abs() <= 1 && (0..15).contains(&y) => Material::Ebony.shade(),
        _ if y.abs() <= 1 && (0..11).contains(&x) => Material::Coral.base(),
        _ if is_a_mark(x, y) || is_a_mark(y, x) => rim.shade(),
        _ => Material::Paper.base(),
    }
}

fn on_the_right_wall() -> Framed {
    Framed {
        side: Direction::NorthEast,
        along: -12..16,
        h: 62..92,
    }
}

/// Hills, in the colors of the furniture, with free paper around them.
fn painting() -> Canvas {
    const PAPER: i32 = 2;
    let place = on_the_right_wall();
    let (width, height) = place.size();
    let mut wall = place.canvas();
    place.paint(&mut wall, Material::Graphite, |x, y| {
        let from_edge = x.min(y).min(width - 1 - x).min(height - 1 - y);
        if from_edge < PAPER {
            return Material::Paper.base();
        }
        let up = height - 1 - PAPER - y;
        let near = 5 + (x - 7).abs() / 2;
        let far = 15 - (x - 15).abs();
        let from_the_sun = (x - 8).pow(2) + (up - 17).pow(2);
        match () {
            () if up == near => Material::Navy.light(),
            () if up < near => Material::Navy.base(),
            () if up == far => Material::Slate.light(),
            () if up < far && x < 15 => Material::Slate.base(),
            () if up < far => Material::Slate.shade(),
            () if from_the_sun < 9 => Material::Glow.shade(),
            () if from_the_sun < 20 => Material::Blush.light(),
            () => Material::Blush.base(),
        }
    });
    wall
}

/// A month: its name over the days, the ones with something to do, and today.
fn calendar() -> Canvas {
    const DAY: i32 = 4;
    /// Of the part with the name.
    const NAME: i32 = 6;
    let place = on_the_right_wall();
    let mut wall = place.canvas();
    place.paint(&mut wall, Material::Steel, |x, y| {
        if y < NAME {
            return match (x, y) {
                // It hangs from two rings.
                (6 | 17, 0..=2) => Material::Ebony.base(),
                (_, 0) => Material::Coral.light(),
                (8..=15, 3) => Material::Paper.light(),
                (_, 5) => Material::Coral.shade(),
                _ => Material::Coral.base(),
            };
        }
        let y = y - NAME;
        let (column, row) = (x / DAY, y / DAY);
        let is_line = x % DAY == DAY - 1 || y % DAY == DAY - 1;
        match () {
            () if is_line => Material::Fog.shade(),
            () if (column, row) == (3, 2) => Material::Coral.base(),
            () if (column + row * 5) % 7 == 3 => Material::Ocean.base(),
            () => Material::Paper.base(),
        }
    });
    wall
}

/// The corners of a line, from the middle of the figure.
type Line = &'static [(i32, i32)];

/// A planet with a ring, a bolt or a heart.
fn figure_of_light(number: u8) -> Art {
    const RING: Line = &[
        (-19, 4),
        (-18, 0),
        (-12, -4),
        (-4, -6),
        (4, -6),
        (12, -4),
        (18, 0),
        (19, 4),
    ];
    const BOLT: Line = &[
        (3, 22),
        (-10, 0),
        (-2, 0),
        (-6, -22),
        (10, 5),
        (2, 5),
        (10, 22),
        (3, 22),
    ];
    const HEART: Line = &[
        (0, -16),
        (-14, -1),
        (-15, 5),
        (-13, 10),
        (-9, 12),
        (-4, 11),
        (0, 7),
        (4, 11),
        (9, 12),
        (13, 10),
        (15, 5),
        (14, -1),
        (0, -16),
    ];
    let (line, tube, shine) = match number {
        0 => (RING, Material::Cyan, Material::CyanLight),
        1 => (BOLT, Material::Glow, Material::Halo),
        _ => (HEART, Material::Magenta, Material::MagentaLight),
    };
    let is_planet = number == 0;
    let around = cuboid(-20..34, WALL - 1..WALL, 38..98);
    let wall = canvas_for(around.a.clone(), around.b.clone(), around.h.clone());
    let mut light = wall.another();
    around.paint_left(&mut light, |a, h| {
        let place = (a - 6, h - 68);
        let of_the_line = light_of_a_tube(distance_to_the_line(line, place), tube, shine);
        let is_on_the_line = of_the_line.is_some_and(Ink::is_solid);
        if is_planet && !is_on_the_line {
            light_of_the_planet(place).or(of_the_line)
        } else {
            of_the_line
        }
    });
    Art::with_glow(wall, light)
}

/// Round, with a weak light inside. It is open where the ring goes over it.
fn light_of_the_planet((x, y): (i32, i32)) -> Option<Ink> {
    let shine = Material::MagentaLight;
    let from_the_ring = y - (x * x / 40 - 6);
    let square = x * x + y * y;
    match square {
        ..220 if from_the_ring.abs() <= 3 => None,
        145..=184 => Some(Material::Magenta.base()),
        120..=215 => Some(shine.base()),
        ..290 => Some(shine.deep()),
        _ => None,
    }
}

/// Glass with light in it, and what shines on the wall around it. The distance is squared and four times as large.
fn light_of_a_tube(distance: i32, tube: Material, shine: Material) -> Option<Ink> {
    match distance {
        ..=1 => Some(tube.light()),
        2..=5 => Some(tube.base()),
        6..=20 => Some(shine.base()),
        21..=60 => Some(shine.deep()),
        _ => None,
    }
}

/// How far a place is from the closest part of a line, squared and four times as large, to stay in whole numbers.
fn distance_to_the_line(line: Line, (x, y): (i32, i32)) -> i32 {
    let square = |across: i32, up: i32| across * across + up * up;
    line.windows(2)
        .filter_map(|ends| {
            let [from, to] = ends else {
                return None;
            };
            let (across, up) = (to.0 - from.0, to.1 - from.1);
            let length = square(across, up).max(1);
            // How much of the way from one end to the other the closest point is.
            let way = ((x - from.0) * across + (y - from.1) * up).clamp(0, length);
            let from_it = |place: i32, start: i32, change: i32| {
                2 * (place - start) - (2 * change * way + length / 2).div_euclid(length)
            };
            Some(square(from_it(x, from.0, across), from_it(y, from.1, up)))
        })
        .min()
        .unwrap_or(i32::MAX)
}

/// It hangs from an arm of the wall. The studio of games has its tubes, and needs none.
pub(super) fn lamp(style: OfficeStyle, wall: Direction, is_on: bool) -> Option<Art> {
    let (image, light) = match style {
        OfficeStyle::Startup => dome(),
        OfficeStyle::Corporate => panel_of_light(),
        OfficeStyle::GamerStudio => return None,
    };
    // This one is on all day, as in any office.
    let is_on = is_on || style == OfficeStyle::Corporate;
    let turned = |picture: Canvas| {
        if wall == Direction::NorthWest {
            picture.mirrored()
        } else {
            picture
        }
    };
    Some(Art {
        image: turned(image),
        glow: is_on.then(|| turned(light)),
    })
}

/// How high the arms that hold the lamps are.
const ARMS: i32 = 116;

/// From the wall into the room, two pixels high.
fn arm(lamp: &mut Canvas, a: i32, end: i32, metal: Material) {
    for b in WALL..end {
        let (x, y) = on_screen(a, b, ARMS);
        lamp.set(x, y, metal.light());
        lamp.set(x, y + 1, metal.shade());
    }
}

/// Large enough for a lamp on one wall, and for the same one turned to the other.
fn canvas_of_a_lamp() -> Canvas {
    canvas_for(-40..40, -40..40, 80..ARMS + 4)
}

fn dome() -> (Canvas, Canvas) {
    /// How far the side is from the middle, from the lowest row to the highest.
    const HALVES: [i32; 8] = [12, 12, 11, 11, 10, 8, 6, 4];
    const LOWEST: i32 = 94;
    const HIGHEST: i32 = LOWEST + 8;
    /// How far the light is seen below the metal.
    const LIGHT: i32 = 3;
    let metal = Material::Ebony;
    let mut lamp = canvas_of_a_lamp();
    arm(&mut lamp, 0, 8, metal);
    let (x, y) = on_screen(0, 7, 0);
    for (column, ink) in [(x, metal.base()), (x + 1, metal.deep())] {
        lamp.fill(column, y - ARMS, 1, ARMS - HIGHEST, ink);
    }
    add_outlined(&mut lamp, |layer| {
        paint_turned(
            layer,
            (x + 1, y),
            LOWEST..HIGHEST,
            |h| at(&HALVES, h - LOWEST).unwrap_or(0),
            |h, tone| {
                if h == LOWEST {
                    metal.light()
                } else {
                    metal.with(tone)
                }
            },
            |_, _| metal.light(),
        );
    });
    let mut light = lamp.another();
    let half = HALVES[0] - 1;
    for down in -half..=half {
        for across in (-half..half).filter(|across| is_in_the_round((*across, down), half)) {
            let place = (x + 1 + across, y - LOWEST + down + LIGHT);
            if lamp.get(place.0, place.1).is_some() {
                continue;
            }
            let ink = if across.abs() < half / 2 {
                Material::Glow.light()
            } else {
                Material::Glow.base()
            };
            light.set(place.0, place.1, ink);
        }
    }
    (lamp, light)
}

/// Flat, on two arms. It begins after what hangs on the wall beside it.
fn panel_of_light() -> (Canvas, Canvas) {
    let metal = Material::Fog;
    let mut lamp = canvas_of_a_lamp();
    for a in [-8, 24] {
        arm(&mut lamp, a, -5, Material::Graphite);
    }
    let panel = cuboid(-18..36, -6..10, ARMS - 2..ARMS + 2);
    add_outlined(&mut lamp, |layer| {
        paint_sides(layer, &panel, [metal.base(), metal.light(), metal.base()]);
        panel.paint_top(layer, |a, b| {
            let from_edge = (a - panel.a.start)
                .min(panel.a.end - 1 - a)
                .min(b - panel.b.start)
                .min(panel.b.end - 1 - b);
            Some(match from_edge {
                0 => metal.light(),
                // The seam of the lid.
                3 => metal.shade(),
                _ => metal.base(),
            })
        });
    });
    let mut light = lamp.another();
    let lit = cuboid(panel.a, panel.b, panel.h.start..panel.h.end - 1);
    lit.paint_left(&mut light, |_, _| Some(Material::Paper.light()));
    lit.paint_right(&mut light, |_, _| Some(Material::Mist.light()));
    (lamp, light)
}
