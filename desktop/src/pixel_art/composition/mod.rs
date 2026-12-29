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

pub(super) use furniture_and_people::whole_person;
pub use sky::sky_pictures;

use super::drawing_order::{Lighting, Standing, from_back_to_front};
use super::people::height_of_head;
use super::picture::{Picture, Thing};
use super::sky_view::SkyColors;
use super::{TILE_HEIGHT, TILE_WIDTH};
use crate::office_life::{
    GridPoint, GridRect, Object, ObjectKind, Occupancy, Room, Scene, SeenPart, Tile,
};
use crate::office_style::OfficeStyle;

/// A picture in its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedPicture {
    pub picture: Picture,
    /// Where its anchor goes, in pairs of pixels of the art.
    pub at: (i32, i32),
    /// Multiplies its colors: the hour in the office. What gives light keeps its own.
    pub light: [f32; 3],
    /// From 0 to 1.
    pub opacity: f32,
}

const FULL_LIGHT: [f32; 3] = [1.0; 3];

/// What is left of the light of the hour in a room where nobody is.
const IN_AN_EMPTY_ROOM: f32 = 0.72;

impl SeenPart {
    const EVERYTHING: Self = Self {
        left: i32::MIN,
        top: i32::MIN,
        right: i32::MAX,
        bottom: i32::MAX,
    };

    /// With what is close to it: to scroll a little does not change it.
    pub(super) fn in_steps_of(self, step: i32) -> Self {
        let before = |place: i32| place.div_euclid(step) * step;
        Self {
            left: before(self.left),
            top: before(self.top),
            right: before(self.right).saturating_add(step),
            bottom: before(self.bottom).saturating_add(step),
        }
    }

    /// Whether something of the office may be seen when its anchor is there.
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

/// How far the user scrolls before the list is made again.
const STEP_OF_THE_LIST: i32 = 64;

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
        let seen = seen.in_steps_of(STEP_OF_THE_LIST);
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
        // The words are drawn by the screen, over the pictures.
        spoken: _,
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
            Lighting::OnPeople => light_on_people(self.light),
            Lighting::BelowALamp => light_below_a_lamp(self.style, self.light),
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
        let at = place_on_the_screen(tile.into());
        if self.seen.may_have(at) {
            let of_the_room = self.lighting_of(tile);
            for (picture, lighting) in pictures_of(thing) {
                self.place(picture, at, lighting.in_a_room(of_the_room));
            }
        }
    }

    fn place_all(&mut self, things: Vec<Standing>) {
        for thing in things {
            let of_the_room = self.lighting_of(tile_at(thing.at));
            for (picture, lighting) in thing.pictures {
                self.place(picture, thing.at, lighting.in_a_room(of_the_room));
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

/// Less than the one around them, for everybody to be easy to see.
pub(super) fn light_on_people(light: [f32; 3]) -> [f32; 3] {
    light.map(|part| part * 0.45 + 0.55)
}

/// What a lamp of that style adds on the floor. It multiplies the colors of the floor, and so they stay what they are: a pale
/// layer over them would make all of them the same grey. By day it changes nothing.
fn light_below_a_lamp(style: OfficeStyle, light: [f32; 3]) -> [f32; 3] {
    let lamp = match style {
        OfficeStyle::Startup => [1.0, 0.93, 0.84],
        OfficeStyle::Corporate => [0.94, 0.97, 1.0],
        // The tubes on the walls are weaker than a lamp.
        OfficeStyle::GamerStudio => [0.92, 0.86, 0.96],
    };
    let mut parts = light.into_iter().zip(lamp);
    [(); 3].map(|()| parts.next().map_or(1.0, |(hour, lamp)| hour.max(lamp)))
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

/// Where a point of the floor is on the screen, in pairs of pixels of the art from the center of the tile `(0, 0)`.
#[must_use]
pub fn place_on_the_screen(GridPoint { x, y }: GridPoint) -> (i32, i32) {
    let across = (x - y) * f64::from(TILE_WIDTH / 2);
    let down = (x + y) * f64::from(TILE_HEIGHT / 2);
    (rounded(across), rounded(down))
}

/// The one that has its middle there, or the closest one. A lamp of the ceiling hangs beside its own tile, so the part of the
/// floor that it takes does not tell in which room it is.
fn tile_at((across, down): (i32, i32)) -> Tile {
    let closest = |twice: i32| (twice + TILE_WIDTH / 2).div_euclid(TILE_WIDTH);
    Tile {
        x: closest(2 * down + across),
        y: closest(2 * down - across),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a place in the picture is far from the limits"
)]
fn rounded(value: f64) -> i32 {
    value.round() as i32
}
