//! Which pictures a [`Scene`] needs, where each one goes and in which order.
//!
//! These are the rules of the drawing, as a list that who draws only has to follow: the window puts it on squares
//! of Bevy, and the example `art_sheet` in a file. Nothing is painted here.

mod floor_and_walls;
mod furniture_and_people;
mod low_walls;
mod sky;
#[cfg(test)]
mod tests;

pub use sky::sky_pictures;

use super::drawing_order::{Lighting, Standing, from_back_to_front};
use super::people::height_of_head;
use super::picture::{Picture, Thing};
use super::shell::FOUNDATION_HEIGHT;
use super::sky_view::SkyColors;
use super::{TILE_HEIGHT, TILE_WIDTH};
use crate::office_life::{
    Entrance, GridPoint, GridRect, Object, ObjectKind, Occupancy, Room, Scene, Tile,
};
use crate::office_style::OfficeStyle;

/// A picture in its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedPicture {
    pub picture: Picture,
    /// Where its anchor goes, in pixels of the art.
    pub at: (i32, i32),
    /// Multiplies its colors: the hour in the office. What gives light keeps its own.
    pub light: [f32; 3],
    /// From 0 to 1.
    pub opacity: f32,
}

const FULL_LIGHT: [f32; 3] = [1.0; 3];

/// What is left of the light of the hour in a room where nobody is.
const IN_AN_EMPTY_ROOM: f32 = 0.72;

/// The part of the office that is on the screen, in pixels of the art from the center of the tile `(0, 0)`. A picture that
/// ends before it is not in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeenPart {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl SeenPart {
    const EVERYTHING: Self = Self {
        left: i32::MIN,
        top: i32::MIN,
        right: i32::MAX,
        bottom: i32::MAX,
    };

    /// With what is close to it, in large steps: to scroll a little does not change the list.
    #[must_use]
    pub fn around((left, top): (i32, i32), (right, bottom): (i32, i32)) -> Self {
        const STEP: i32 = 64;
        Self {
            left: left.div_euclid(STEP) * STEP,
            top: top.div_euclid(STEP) * STEP,
            right: (right.div_euclid(STEP) + 1) * STEP,
            bottom: (bottom.div_euclid(STEP) + 1) * STEP,
        }
    }

    /// Whether something may be seen when its anchor is there.
    fn may_have(self, (x, y): (i32, i32)) -> bool {
        // How far the largest picture goes from its anchor to each side.
        x >= self.left.saturating_sub(REACH.right)
            && x <= self.right.saturating_add(REACH.left)
            && y >= self.top.saturating_sub(REACH.down)
            && y <= self.bottom.saturating_add(REACH.up)
    }
}

struct Reach {
    left: i32,
    up: i32,
    right: i32,
    down: i32,
}

/// Of the longest floor to the sides and down, and of the walls at the back up. A test looks at every picture.
const REACH: Reach = Reach {
    left: 144,
    up: 160,
    right: 144,
    down: 144,
};

/// What who draws the street has to know of the building, in tiles of the floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Building {
    /// With every room, also one that is still not there: the street never has to move while it is built. Nothing of the
    /// building is before the closer edges of these tiles, and the walls at the back are right behind them.
    pub outline: GridRect,
    /// The part that already has a floor. The rest is where somebody builds.
    pub built: GridRect,
    /// The way in from the sidewalk. It is at the edge of what is built, and nothing is before it.
    pub entrance: Entrance,
    /// How many pixels of the art the floor is over the ground outside.
    pub foundation_height: i32,
}

#[must_use]
pub fn building(scene: &Scene) -> Building {
    Building {
        outline: scene.bounds,
        built: scene.built,
        entrance: scene.entrance(),
        foundation_height: FOUNDATION_HEIGHT,
    }
}

/// The pictures of the last scene, made again only when something of the office is different: the sun may move for hours
/// without that.
#[derive(Debug, Default)]
pub struct OfficeDrawing {
    of: Option<(Scene, OfficeStyle, SeenPart)>,
    pictures: Vec<PlacedPicture>,
}

impl OfficeDrawing {
    pub fn follow(
        &mut self,
        scene: &Scene,
        style: OfficeStyle,
        seen: SeenPart,
    ) -> &[PlacedPicture] {
        let is_the_same = self.of.as_ref().is_some_and(|(last, its_style, its_part)| {
            *its_style == style && *its_part == seen && looks_the_same(last, scene)
        });
        if !is_the_same {
            self.pictures = pictures_in(seen, scene, style);
            self.of = Some((scene.clone(), style, seen));
        }
        &self.pictures
    }
}

/// Every part of a scene is named here, for a new one to have to be too.
fn looks_the_same(one: &Scene, other: &Scene) -> bool {
    let Scene {
        bounds,
        built,
        corridor,
        common_area,
        areas,
        rooms,
        stations,
        windows,
        objects,
        characters,
        sky,
        next_frame: _,
    } = one;
    *bounds == other.bounds
        && *built == other.built
        && *corridor == other.corridor
        && *common_area == other.common_area
        && *areas == other.areas
        && *rooms == other.rooms
        && *stations == other.stations
        && *windows == other.windows
        && *objects == other.objects
        && *characters == other.characters
        && sky.is_dark == other.sky.is_dark
        && SkyColors::of(sky) == SkyColors::of(&other.sky)
}

/// The whole office, from what is behind to what is in front. The positions are from the center of the tile `(0, 0)`.
///
/// It is the same while the scene and the style are the same, so who draws keeps it.
#[must_use]
pub fn office_pictures(scene: &Scene, style: OfficeStyle) -> Vec<PlacedPicture> {
    pictures_in(SeenPart::EVERYTHING, scene, style)
}

/// Only what may be seen in that part. A very large office costs the same as what is on the screen.
fn pictures_in(seen: SeenPart, scene: &Scene, style: OfficeStyle) -> Vec<PlacedPicture> {
    let colors = SkyColors::of(&scene.sky);
    let mut composer = Composer {
        scene,
        style,
        seen,
        colors,
        light: light_of(style, colors),
        pictures: Vec::new(),
    };
    composer.back_walls();
    composer.floors();
    composer.highlights();
    composer.sun_on_the_floor();
    let things = composer.what_stands();
    composer.shadows(&things);
    composer.lights_on_the_floor();
    composer.place_all(from_back_to_front(things));
    composer.balloons();
    composer.pictures
}

/// The lamps of each style have a color of their own, and the darker it is the more of it is seen.
fn light_of(style: OfficeStyle, colors: SkyColors) -> [f32; 3] {
    /// How much less red there is at night.
    const DARKEST: f32 = 0.26;
    let at_night = match style {
        OfficeStyle::Startup => [1.0, 1.11, 1.23],
        OfficeStyle::Corporate => [0.92, 1.15, 1.37],
        OfficeStyle::GamerStudio => [1.1, 1.21, 1.53],
    };
    let light = colors.light_in_the_office();
    let darkness = ((1.0 - light[0]) / DARKEST).clamp(0.0, 1.0);
    let mut parts = light.into_iter().zip(at_night);
    [(); 3].map(|()| {
        parts.next().map_or(1.0, |(part, strongest)| {
            (part * (1.0 + (strongest - 1.0) * darkness)).min(1.0)
        })
    })
}

struct Composer<'a> {
    scene: &'a Scene,
    style: OfficeStyle,
    seen: SeenPart,
    colors: SkyColors,
    /// The one of the hour.
    light: [f32; 3],
    pictures: Vec<PlacedPicture>,
}

impl Composer<'_> {
    fn place(&mut self, picture: Picture, at: (i32, i32), lighting: Lighting) {
        let light = match lighting {
            Lighting::OfTheHour => self.light,
            Lighting::OfAnEmptyRoom => self.light.map(|part| part * IN_AN_EMPTY_ROOM),
            Lighting::OnPeople => self.light.map(|part| part * 0.45 + 0.55),
            Lighting::Full => FULL_LIGHT,
        };
        self.pictures.push(PlacedPicture {
            picture,
            at,
            light,
            opacity: 1.0,
        });
    }

    fn place_on(&mut self, tile: Tile, picture: Picture) {
        let at = place_on_the_screen(tile.into());
        if self.seen.may_have(at) {
            self.place(picture, at, self.lighting_of(tile));
        }
    }

    fn lighting_of(&self, tile: Tile) -> Lighting {
        let is_dim =
            self.scene.stations.iter().any(|station| {
                station.occupancy != Occupancy::InUse && station.area.contains(tile)
            });
        if is_dim {
            Lighting::OfAnEmptyRoom
        } else {
            Lighting::OfTheHour
        }
    }

    fn place_light(&mut self, tile: Tile, picture: Picture) {
        let at = place_on_the_screen(tile.into());
        if self.seen.may_have(at) {
            self.place(picture, at, Lighting::Full);
        }
    }

    fn place_thing(&mut self, tile: Tile, thing: Thing) {
        self.place_on(tile, Picture::Thing(thing));
        self.place_light(tile, Picture::LightOf(thing));
    }

    fn place_all(&mut self, things: Vec<Standing>) {
        for thing in things {
            let of_the_hour = self.lighting_of(thing.footprint.tile());
            for (picture, lighting) in thing.pictures {
                let lighting = match lighting {
                    Lighting::OfTheHour => of_the_hour,
                    other => other,
                };
                self.place(picture, thing.at, lighting);
            }
        }
    }

    fn balloons(&mut self) {
        let scene = self.scene;
        for character in &scene.characters {
            if let Some(kind) = character.balloon {
                let (x, y) = place_on_the_screen(character.at);
                let at = (x, y - height_of_head(character.pose));
                if self.seen.may_have(at) {
                    self.place(Picture::Balloon(kind), at, Lighting::Full);
                }
            }
        }
    }
}

fn pictures_of(thing: Thing) -> Vec<(Picture, Lighting)> {
    vec![
        (Picture::Thing(thing), Lighting::OfTheHour),
        (Picture::LightOf(thing), Lighting::Full),
    ]
}

/// Two desks side by side are a little different, and always the same ones.
fn thing_of(object: &Object) -> Thing {
    /// As many as every list of looks can divide.
    const LOOKS: i32 = 6;
    let has_looks = matches!(
        object.kind,
        ObjectKind::Desk | ObjectKind::Computer(_) | ObjectKind::StandingLight { .. }
    );
    let Tile { x, y } = object.tile;
    let look = if has_looks {
        small(((x + 4) / 5 + y / 4) % LOOKS)
    } else {
        0
    };
    Thing::Object {
        kind: object.kind,
        look,
    }
}

/// The lamps are not: they are over what is below them.
fn is_flat_on_a_wall(kind: ObjectKind) -> bool {
    matches!(
        kind,
        ObjectKind::TaskBoard | ObjectKind::WallPiece(_) | ObjectKind::PieceOfHonour
    )
}

fn room_of(scene: &Scene, area: GridRect) -> Option<&Room> {
    let first = first_of(area);
    scene.rooms.iter().find(|room| room.floor.contains(first))
}

fn first_of(rect: GridRect) -> Tile {
    Tile {
        x: rect.x,
        y: rect.y,
    }
}

fn size_of(rect: GridRect) -> (u8, u8) {
    (small(rect.width), small(rect.depth))
}

/// Of a part of the office, which has some tiles.
fn small(length: i32) -> u8 {
    u8::try_from(length).unwrap_or(u8::MAX)
}

fn tiles_of(rect: GridRect) -> impl Iterator<Item = Tile> {
    (rect.y..rect.front()).flat_map(move |y| (rect.x..rect.right()).map(move |x| Tile { x, y }))
}

/// Where a point of the floor is on the screen, in pixels of the art from the center of the tile `(0, 0)`.
#[must_use]
pub fn place_on_the_screen(GridPoint { x, y }: GridPoint) -> (i32, i32) {
    let across = (x - y) * f64::from(TILE_WIDTH / 2);
    let down = (x + y) * f64::from(TILE_HEIGHT / 2);
    (rounded(across), rounded(down))
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a place in the picture is far from the limits"
)]
fn rounded(value: f64) -> i32 {
    value.round() as i32
}
