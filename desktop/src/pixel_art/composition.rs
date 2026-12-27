//! Which pictures a [`Scene`] needs, where each one goes and in which order.
//!
//! These are the rules of the drawing, as a list that who draws only has to follow: the window puts it in the sprites
//! of Bevy, and the example `art_sheet` in a file. Nothing is painted here.

use super::drawing_order::{Footprint, Lighting, Standing, TILE, from_back_to_front};
use super::floor_lights::FloorLight;
use super::people::height_of_head;
use super::picture::{PartOfThePerson, Picture, Thing};
use super::shell::{Carpet, FOUNDATION_HEIGHT, Ground, LONGEST_PART, RoomLook};
use super::sky_view::{
    SKY_WIDTH, SKYLINE_WIDTH, STARS_SIZE, SkyColors, place_of_cloud, place_of_light,
};
use super::{TILE_HEIGHT, TILE_WIDTH};
use crate::office_life::{
    AreaKind, Character, Direction, Entrance, GridPoint, GridRect, Object, ObjectKind, Occupancy,
    Pose, Room, RoomKind, Scene, Screen, Sky, SkyLight, Station, Tile,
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

/// Everything behind the office, for a sky of that size in pixels of the art. The positions are from its upper left
/// corner. It never moves with the office.
#[must_use]
pub fn sky_pictures(sky: &Sky, (width, height): (u32, u32)) -> Vec<PlacedPicture> {
    let colors = SkyColors::of(sky);
    let mut pictures = Vec::new();
    let mut place = |picture, at, opacity| {
        pictures.push(PlacedPicture {
            picture,
            at,
            light: FULL_LIGHT,
            opacity,
        });
    };
    for x in starts(width, SKY_WIDTH) {
        place(Picture::Sky { height, colors }, (x, 0), 1.0);
    }
    let opacity_of_stars = colors.opacity_of_stars();
    if opacity_of_stars > 0.0 {
        for y in starts(height, STARS_SIZE.1) {
            for x in starts(width, STARS_SIZE.0) {
                place(Picture::Stars, (x, y), opacity_of_stars);
            }
        }
    }
    let light = match sky.light {
        SkyLight::Sun => Picture::Sun,
        SkyLight::Moon => Picture::Moon,
    };
    place(light, place_of_light(sky.light_at, width, height), 1.0);
    for (number, at) in sky.clouds.into_iter().enumerate() {
        let picture = Picture::Cloud { number, colors };
        place(picture, place_of_cloud(at, width, height), 1.0);
    }
    for x in starts(width, SKYLINE_WIDTH) {
        place(Picture::Skyline(colors), (x, height.cast_signed()), 1.0);
    }
    pictures
}

/// Where each copy of an image starts, side by side, until they fill that length.
fn starts(length: u32, of_one: u32) -> impl Iterator<Item = i32> {
    (0..length).step_by(of_one as usize).map(u32::cast_signed)
}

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
    of: Option<(Scene, OfficeStyle)>,
    pictures: Vec<PlacedPicture>,
}

impl OfficeDrawing {
    pub fn follow(&mut self, scene: &Scene, style: OfficeStyle) -> &[PlacedPicture] {
        let is_the_same = self
            .of
            .as_ref()
            .is_some_and(|(last, its_style)| *its_style == style && looks_the_same(last, scene));
        if !is_the_same {
            self.pictures = office_pictures(scene, style);
            self.of = Some((scene.clone(), style));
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
    let colors = SkyColors::of(&scene.sky);
    let mut composer = Composer {
        scene,
        style,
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
        self.place(picture, at, self.lighting_of(tile));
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
        self.place(picture, place_on_the_screen(tile.into()), Lighting::Full);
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

    /// The walls that have the windows, and what hangs on them. The glass is empty: what is outside is really behind it.
    fn back_walls(&mut self) {
        let scene = self.scene;
        for wall in walls_at_the_back(scene) {
            let thing = Thing::BackWall {
                room: wall.room,
                side: wall.side,
                tiles: wall.tiles,
                has_window: wall.has_window,
            };
            self.place_thing(wall.first, thing);
        }
        let has_the_corner = |room: &Room| room.walls.is_some() && room.floor.contains(FARTHEST);
        if scene.rooms.iter().any(has_the_corner) {
            self.place_on(FARTHEST, Picture::WallCorner);
        }
        for object in &scene.objects {
            if is_flat_on_a_wall(object.kind) {
                self.place_thing(object.tile, thing_of(object));
            }
        }
    }

    fn floors(&mut self) {
        let scene = self.scene;
        let of_everybody = scene.corridor.map(|arm| (Ground::Corridor, arm));
        let common = [(Ground::Common, scene.common_area)];
        let stations = scene.stations.iter().filter_map(|station| {
            let area = station.area;
            if let Some(room) = room_of(scene, area) {
                let ground = match room.kind {
                    RoomKind::Orchestrator => Ground::Orchestrator,
                    _ => Ground::Room,
                };
                return Some((ground, area));
            }
            // The building has no holes, but what is still outside of it is only ground.
            let last = Tile {
                x: area.right() - 1,
                y: area.front() - 1,
            };
            let is_inside = scene.built.contains(last);
            is_inside.then_some((Ground::Corridor, area))
        });
        for (ground, rect) in of_everybody.into_iter().chain(common).chain(stations) {
            self.floor(ground, rect);
        }
        for station in &scene.stations {
            if let Some(room) = room_of(scene, station.area) {
                let carpet = Carpet::Room(room.kind.into());
                // The one of the orchestrator is a rug below the desk, with the chairs of both sides on it.
                let (from_the_left, size) = match room.kind {
                    RoomKind::Orchestrator => (1, (4, 3)),
                    _ => (0, (3, 2)),
                };
                let at = Tile {
                    x: station.area.x + from_the_left,
                    y: station.area.y + 1,
                };
                self.place_on(at, Picture::Carpet { carpet, size });
            }
        }
        for area in &scene.areas {
            let picture = Picture::Carpet {
                carpet: Carpet::OfEverybody(area.kind),
                size: size_of(area.tiles),
            };
            self.place_on(first_of(area.tiles), picture);
        }
        self.place_on(first_of(scene.entrance().tiles), Picture::Doormat);
        self.foundation();
    }

    /// In parts, so that a larger office repeats the images of a small one.
    fn floor(&mut self, ground: Ground, rect: GridRect) {
        for (y, depth) in parts(rect.y, rect.front(), LONGEST_PART) {
            for (x, width) in parts(rect.x, rect.right(), LONGEST_PART) {
                let picture = Picture::Floor {
                    ground,
                    size: (width, depth),
                    phase: (
                        small(x.rem_euclid(LONGEST_PART)),
                        small(y.rem_euclid(LONGEST_PART)),
                    ),
                };
                self.place_on(Tile { x, y }, picture);
            }
        }
    }

    fn foundation(&mut self) {
        let bounds = self.scene.built;
        let (last_x, last_y) = (bounds.right() - 1, bounds.front() - 1);
        for (x, tiles) in parts(bounds.x, bounds.right(), LONGEST_PART) {
            let side = Direction::SouthWest;
            self.place_on(Tile { x, y: last_y }, Picture::Foundation { side, tiles });
        }
        for (y, tiles) in parts(bounds.y, bounds.front(), LONGEST_PART) {
            let side = Direction::SouthEast;
            self.place_on(Tile { x: last_x, y }, Picture::Foundation { side, tiles });
        }
    }

    fn highlights(&mut self) {
        let scene = self.scene;
        for station in scene.stations.iter().filter(|one| one.is_highlighted) {
            let area = station.area;
            for tile in tiles_of(area) {
                let borders = [
                    tile.x == area.x,
                    tile.y == area.y,
                    tile.x == area.right() - 1,
                    tile.y == area.front() - 1,
                ];
                self.place_light(tile, Picture::HighlightedFloor { borders });
            }
        }
    }

    /// The lower the sun is, the less of it comes in.
    fn sun_on_the_floor(&mut self) {
        let light = self.colors.light_in_the_office();
        let opacity = ((light[1] - 0.86) / 0.14).clamp(0.0, 1.0);
        if opacity <= 0.0 {
            return;
        }
        for wall in walls_at_the_back(self.scene).filter(|wall| wall.has_window) {
            let picture = Picture::SunOnTheFloor {
                wall: wall.side,
                tiles: wall.tiles,
            };
            let is_dim = self.lighting_of(wall.first) == Lighting::OfAnEmptyRoom;
            self.pictures.push(PlacedPicture {
                picture,
                at: place_on_the_screen(wall.first.into()),
                light: FULL_LIGHT,
                opacity: if is_dim { opacity / 2.0 } else { opacity },
            });
        }
    }

    /// Each one ends at the walls of its room, and none goes over the edge of the building.
    fn shadows(&mut self, things: &[Standing]) {
        let bounds = self.scene.built;
        let edge = |tile: i32| tile * TILE - TILE / 2;
        for thing in things.iter().filter(|thing| thing.has_shadow) {
            let Footprint { a, b } = thing.footprint;
            // From the middle of its tile, for two equal things to have the same shadow.
            let tile = thing.footprint.tile();
            let (x, y) = (tile.x * TILE, tile.y * TILE);
            let picture = Picture::Shadow {
                a: (a.0 - x, (a.1 + 4).min(edge(bounds.right())) - x),
                b: (b.0 - y, (b.1 + 1).min(edge(bounds.front())) - y),
            };
            self.place_light(tile, picture);
        }
    }

    /// The tubes of a studio of games are on while somebody is there. The lamps of the others are seen when it is dark.
    fn lights_on_the_floor(&mut self) {
        let scene = self.scene;
        let is_dark = scene.sky.is_dark;
        let is_games = self.style == OfficeStyle::GamerStudio;
        if !is_dark && !is_games {
            return;
        }
        let is_weaker = is_games && !is_dark;
        let mut place = |light, area: GridRect, center| {
            let picture = Picture::LightOnTheFloor {
                light,
                size: size_of(area),
                center,
                is_weaker,
            };
            self.place_light(first_of(area), picture);
        };
        for station in &scene.stations {
            let is_lit = station.occupancy == Occupancy::InUse;
            let Some(room) = room_of(scene, station.area).filter(|_| is_lit) else {
                continue;
            };
            let center = if room.kind == RoomKind::Review {
                (10, 25)
            } else {
                (35, 17)
            };
            place(FloorLight::Room(room.kind.into()), station.area, center);
        }
        for part in &scene.areas {
            // It goes on over the floor around its cell, up to the walls.
            let cell = part.tiles;
            let (x, y) = (cell.x - 2, (cell.y - 3).max(scene.corridor[0].y));
            let area = GridRect {
                x,
                y,
                width: (cell.right() + 2).min(scene.built.right()) - x,
                depth: (cell.front() + 2).min(scene.built.front()) - y,
            };
            let center = ((cell.x + 2 - x) * TILE, (cell.y + 2 - y) * TILE);
            // Two colors in turns, whatever each part is for.
            let light = match part.kind {
                AreaKind::Meeting | AreaKind::Games | AreaKind::Cafe | AreaKind::Garden => {
                    FloorLight::Table
                }
                AreaKind::Lounge | AreaKind::Library | AreaKind::Talk | AreaKind::Booths => {
                    FloorLight::Rest
                }
            };
            place(light, area, center);
        }
    }

    fn what_stands(&self) -> Vec<Standing> {
        let scene = self.scene;
        let mut things: Vec<Standing> = Vec::new();
        for room in &scene.rooms {
            things.extend(front_of_the_room(room));
        }
        things.push(entrance(scene));
        things.extend(self.furniture());
        let at_a_table = scene
            .characters
            .iter()
            .filter_map(|who| legs_below_a_table(scene, self.style, who));
        things.extend(at_a_table);
        things.extend(padlocks_and_boxes(scene));
        // The others are on their chairs.
        let on_foot = scene
            .characters
            .iter()
            .filter(|character| !has_a_chair(scene, character));
        things.extend(on_foot.map(who_is_on_foot));
        things
    }

    fn furniture(&self) -> impl Iterator<Item = Standing> {
        let scene = self.scene;
        let is_dark = scene.sky.is_dark;
        scene.objects.iter().filter_map(move |object| {
            let pictures = match object.kind {
                // It is with the desk.
                ObjectKind::Computer(_) | ObjectKind::Laptop(_) => return None,
                kind if is_flat_on_a_wall(kind) => return None,
                ObjectKind::Desk | ObjectKind::ExecutiveDesk => {
                    desk_with_the_computer(scene, object)
                }
                kind if is_a_chair(kind) => {
                    let who = scene
                        .characters
                        .iter()
                        .find(|character| is_on_the_chair(character, object));
                    match who {
                        Some(who) => {
                            let is_lit = is_dark && who.pose == Pose::Typing;
                            let light = Picture::ScreenLightOnPerson {
                                role: who.role,
                                facing: who.facing,
                                frame: who.frame,
                            };
                            let person = |part| person(who, part);
                            if table_of(scene, who).is_some() {
                                Standing::chair_after_a_table(kind, person)
                            } else {
                                Standing::chair_with(kind, person, is_lit.then_some(light))
                            }
                        }
                        None => pictures_of(thing_of(object)),
                    }
                }
                // Nothing of them is before who sits there.
                ObjectKind::Sofa { .. } | ObjectKind::SoftSeat(_) => {
                    let mut pictures = pictures_of(thing_of(object));
                    let who = scene
                        .characters
                        .iter()
                        .find(|character| is_on_the_chair(character, object));
                    pictures.extend(
                        who.map(|who| (person(who, PartOfThePerson::Body), Lighting::OnPeople)),
                    );
                    pictures
                }
                _ => pictures_of(thing_of(object)),
            };
            Some(Standing {
                footprint: Footprint::of(self.style, object.kind, object.tile),
                at: place_on_the_screen(object.tile.into()),
                pictures,
                has_shadow: !object.kind.is_on_a_wall(),
            })
        })
    }

    fn balloons(&mut self) {
        let scene = self.scene;
        for character in &scene.characters {
            if let Some(kind) = character.balloon {
                let (x, y) = place_on_the_screen(character.at);
                let at = (x, y - height_of_head(character.pose));
                self.place(Picture::Balloon(kind), at, Lighting::Full);
            }
        }
    }
}

const FARTHEST: Tile = Tile { x: 0, y: 0 };

/// One of the walls behind everything, along the side of a room or of the part of a reviewer.
struct WallAtTheBack {
    room: RoomLook,
    side: Direction,
    first: Tile,
    tiles: u8,
    has_window: bool,
}

fn walls_at_the_back(scene: &Scene) -> impl Iterator<Item = WallAtTheBack> {
    let rooms = scene.stations.iter().flat_map(|station| {
        let area = station.area;
        let first = first_of(area);
        let room = room_of(scene, area)
            .filter(|room| room.walls.is_some_and(|walls| walls.contains(first)));
        [
            (Direction::NorthWest, area.x == 0, area.depth),
            (Direction::NorthEast, area.y == 0, area.width),
        ]
        .into_iter()
        .filter_map(move |(side, is_at_the_back, length)| {
            let room = room.filter(|_| is_at_the_back)?;
            Some((RoomLook::from(room.kind), side, first, length))
        })
    });
    rooms.map(|(room, side, first, length)| {
        let along = match side {
            Direction::NorthWest => GridRect {
                x: 0,
                y: first.y,
                width: 1,
                depth: length,
            },
            _ => GridRect {
                x: first.x,
                y: 0,
                width: length,
                depth: 1,
            },
        };
        let has_window = scene
            .windows
            .iter()
            .any(|window| window.side == side && along.contains(first_of(window.tiles)));
        WallAtTheBack {
            room,
            side,
            first,
            tiles: small(length),
            has_window,
        }
    })
}

/// The low walls and the door, on the two sides that face who looks at the screen.
fn front_of_the_room(room: &Room) -> Vec<Standing> {
    let mut things = Vec::new();
    let Some(walls) = room.walls else {
        return things;
    };
    let look = RoomLook::from(room.kind);
    let is_review = room.kind == RoomKind::Review;
    let door = room.door;
    for side in [Direction::SouthWest, Direction::SouthEast] {
        let line = Line::on(side, walls);
        let the_door = (door.side == side).then_some(match side {
            Direction::SouthWest => door.inside.x,
            _ => door.inside.y,
        });
        let before_the_door = the_door.map_or(line.end, |door| door.min(line.end));
        let after_the_door = the_door.map_or(line.end, |door| (door + 1).min(line.end));
        // The posts of the parts of two reviewers are where the wall between them ends.
        let longest = if is_review { 4 } else { line.end - line.start };
        for (from, to) in [(line.start, before_the_door), (after_the_door, line.end)] {
            let mut start = from;
            while start < to {
                let end = (line.start + ((start - line.start) / longest + 1) * longest).min(to);
                things.push(line.partition(look, start, end));
                start = end;
            }
        }
        if the_door.is_some_and(|door| door < line.end) {
            things.extend(line.door(look, door.inside, door.is_locked));
        }
    }
    // Between two reviewers, only beside the desks: the free lane goes on to the end.
    for y in (walls.y + 4..walls.front()).step_by(4) {
        let beside_the_desks = GridRect {
            width: 2,
            depth: y - walls.y,
            ..walls
        };
        if is_review {
            let line = Line::on(Direction::SouthWest, beside_the_desks);
            things.push(line.partition(look, line.start, line.end));
        }
    }
    things
}

/// One of the closer sides of some tiles.
struct Line {
    side: Direction,
    /// The other number of the tiles beside it.
    across: i32,
    start: i32,
    end: i32,
}

impl Line {
    fn on(side: Direction, rect: GridRect) -> Self {
        let (across, start, end) = match side {
            Direction::SouthWest => (rect.front() - 1, rect.x, rect.right()),
            _ => (rect.right() - 1, rect.y, rect.front()),
        };
        Self {
            side,
            across,
            start,
            end,
        }
    }

    fn tile(&self, along: i32) -> Tile {
        match self.side {
            Direction::SouthWest => Tile {
                x: along,
                y: self.across,
            },
            _ => Tile {
                x: self.across,
                y: along,
            },
        }
    }

    /// Something along the edge of the tile, or something else beside it.
    fn standing(
        &self,
        first: Tile,
        along: (i32, i32),
        across: (i32, i32),
        pictures: Vec<(Picture, Lighting)>,
    ) -> Standing {
        let footprint = match self.side {
            Direction::SouthWest => Footprint::on(first, along, across),
            _ => Footprint::on(first, across, along),
        };
        Standing {
            footprint,
            at: place_on_the_screen(first.into()),
            pictures,
            has_shadow: false,
        }
    }

    fn partition(&self, room: RoomLook, start: i32, end: i32) -> Standing {
        let thing = Thing::Partition {
            room,
            side: self.side,
            tiles: small(end - start),
        };
        let last = (end - start) * TILE - TILE / 2;
        self.standing(
            self.tile(start),
            (-TILE / 2 + 1, last - 1),
            EDGE,
            pictures_of(thing),
        )
    }

    fn door(&self, room: RoomLook, inside: Tile, is_locked: bool) -> Vec<Standing> {
        let side = self.side;
        let mut door = Vec::new();
        if !is_locked {
            let is_fine = room == RoomLook::Orchestrator;
            let leaf = vec![(Picture::DoorLeaf { side, is_fine }, Lighting::OfTheHour)];
            door.push(self.standing(inside, (-8, -6), (-4, 7), leaf));
        }
        let front = Thing::DoorFront {
            room,
            side,
            is_locked,
        };
        door.push(self.standing(inside, (-6, 6), EDGE, pictures_of(front)));
        door
    }
}

/// A wall is between its tile and the next one.
const EDGE: (i32, i32) = (TILE / 2 - 1, TILE / 2 + 1);

fn entrance(scene: &Scene) -> Standing {
    let tiles = scene.entrance().tiles;
    let first = first_of(tiles);
    Standing {
        footprint: Footprint::on(first, (6, 8), (-TILE / 2, tiles.depth * TILE - TILE / 2)),
        at: place_on_the_screen(first.into()),
        pictures: pictures_of(Thing::Entrance),
        has_shadow: false,
    }
}

fn padlocks_and_boxes(scene: &Scene) -> Vec<Standing> {
    let mut things = Vec::new();
    for station in &scene.stations {
        let area = station.area;
        let is_shared = room_of(scene, area).is_some_and(|room| room.kind == RoomKind::Review);
        let mut stand = |tile: Tile, a, b, picture| {
            things.push(Standing {
                footprint: Footprint::on(tile, a, b),
                at: place_on_the_screen(tile.into()),
                pictures: vec![(picture, Lighting::OfTheHour)],
                has_shadow: false,
            });
        };
        if station.is_locked && is_shared {
            // It hangs from the edge of the desk, which is the one before it in the list.
            let desk = desk_of(station);
            stand(desk, (6, 7), (20, 24), Picture::PadlockOfTheDesk);
        }
        let middle = Tile {
            // A low wall is before the last tile of a reviewer.
            x: area.x + if is_shared { 2 } else { 3 },
            y: area.y + 2,
        };
        // The floor of the room comes last when it is taken apart, and goes first.
        if station.occupancy == Occupancy::BuildingSite && room_of(scene, area).is_some() {
            stand(middle, (-7, 7), (-7, 7), Picture::BuildingSite);
        }
    }
    things
}

fn desk_of(station: &Station) -> Tile {
    Tile {
        x: station.area.x,
        y: station.area.y + 1,
    }
}

/// What is on the desk is always over it, so the two are one thing.
fn desk_with_the_computer(scene: &Scene, desk: &Object) -> Vec<(Picture, Lighting)> {
    let mut pictures = pictures_of(thing_of(desk));
    let computer = scene.objects.iter().find(|object| {
        let is_a_computer = matches!(object.kind, ObjectKind::Computer(_) | ObjectKind::Laptop(_));
        is_a_computer && object.tile == desk.tile
    });
    if let Some(computer) = computer {
        // The light of the laptop goes to the other side.
        let lights_the_desk = matches!(
            computer.kind,
            ObjectKind::Computer(screen) if screen != Screen::Off
        );
        if lights_the_desk && scene.sky.is_dark {
            pictures.push((Picture::ScreenLightOnDesk, Lighting::Full));
        }
        pictures.extend(pictures_of(thing_of(computer)));
    }
    pictures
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

fn is_a_chair(kind: ObjectKind) -> bool {
    matches!(
        kind,
        ObjectKind::Chair { .. } | ObjectKind::Armchair { .. } | ObjectKind::MeetingChair { .. }
    )
}

fn is_on_the_chair(character: &Character, chair: &Object) -> bool {
    character.pose.is_seated() && character.at == chair.tile.into()
}

/// The table before somebody who sits with the back to the screen. Before anybody else it is closer than the whole person.
fn table_of<'a>(scene: &'a Scene, who: &Character) -> Option<&'a Object> {
    let has_the_back = matches!(who.facing, Direction::NorthWest | Direction::NorthEast);
    if !has_the_back || !who.pose.is_seated() {
        return None;
    }
    let ahead = who.at.tile().next_to(who.facing);
    scene.objects.iter().find(|object| {
        let is_a_table = matches!(
            object.kind,
            ObjectKind::MeetingTable | ObjectKind::RoundTable | ObjectKind::ExecutiveDesk
        );
        is_a_table && object.kind.tiles_from(object.tile).contains(ahead)
    })
}

/// The chair is closer than the table, and the legs of who sits there are below it. So they go before the table, right after
/// what is on its other side.
fn legs_below_a_table(scene: &Scene, style: OfficeStyle, who: &Character) -> Option<Standing> {
    let table = table_of(scene, who)?;
    let chair = scene
        .objects
        .iter()
        .find(|object| is_a_chair(object.kind) && is_on_the_chair(who, object))?;
    let Footprint { a, b } = Footprint::of(style, table.kind, table.tile);
    Some(Standing {
        footprint: Footprint {
            a: (a.0, a.0),
            b: (b.0, b.0),
        },
        at: place_on_the_screen(who.at),
        pictures: Standing::legs_on_the_chair(chair.kind, |part| person(who, part)),
        has_shadow: false,
    })
}

fn has_a_chair(scene: &Scene, character: &Character) -> bool {
    scene.objects.iter().any(|object| {
        let is_a_seat = is_a_chair(object.kind)
            || matches!(
                object.kind,
                ObjectKind::Sofa { .. } | ObjectKind::SoftSeat(_)
            );
        is_a_seat && is_on_the_chair(character, object)
    })
}

fn person(who: &Character, part: PartOfThePerson) -> Picture {
    Picture::Person {
        role: who.role,
        pose: who.pose,
        facing: who.facing,
        frame: who.frame,
        part,
    }
}

fn who_is_on_foot(who: &Character) -> Standing {
    let tile = GridPoint {
        x: who.at.x * f64::from(TILE),
        y: who.at.y * f64::from(TILE),
    };
    let around = |place: f64| (rounded(place) - 4, rounded(place) + 4);
    Standing {
        footprint: Footprint {
            a: around(tile.x),
            b: around(tile.y),
        },
        at: place_on_the_screen(who.at),
        pictures: vec![(person(who, PartOfThePerson::Body), Lighting::OnPeople)],
        has_shadow: false,
    }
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

/// Where each part of a length starts, and how long it is.
fn parts(start: i32, end: i32, longest: i32) -> impl Iterator<Item = (i32, u8)> {
    let count = (end - start).max(0) / longest + 1;
    (0..count)
        .map(move |number| start + number * longest)
        .filter(move |from| *from < end)
        .map(move |from| (from, small((end - from).min(longest))))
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

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::time::{Duration, Instant};

    use botbullpen::orchestration::Role;
    use jiff::civil::{Time, time};

    use super::*;
    use crate::office_life::{Moment, OfficeFacts, OfficeLife, Situation};
    use crate::office_state::OutcomeKind;
    use crate::pixel_art::{PartOfTheChair, PixelImage};

    const NOON: Time = time(12, 0, 0, 0);
    const NIGHT: Time = time(22, 0, 0, 0);
    const REVIEWER: Role = Role::Reviewer(1);
    const STYLE: OfficeStyle = OfficeStyle::Startup;

    fn team(implementers: usize, reviewers: usize) -> OfficeFacts {
        OfficeFacts {
            orchestrator: Situation::Waiting,
            implementers: vec![Situation::Waiting; implementers],
            reviewers: vec![Situation::Waiting; reviewers],
            is_running: true,
            outcome: None,
            rejected_by: Vec::new(),
            has_less_movement: false,
        }
    }

    /// The least one, some in the middle, and the ones that are the longest to each side.
    fn teams() -> [OfficeFacts; 6] {
        [(1, 1), (2, 3), (5, 4), (4, 5), (1, 8), (8, 1)]
            .map(|(implementers, reviewers)| team(implementers, reviewers))
    }

    fn scene(facts: &OfficeFacts, time_of_day: Time) -> Scene {
        let moment = Moment {
            now: Instant::now(),
            time_of_day,
            is_minimized: false,
        };
        OfficeLife::default().update(facts.clone(), &moment)
    }

    fn pictures(facts: &OfficeFacts, time_of_day: Time) -> Vec<PlacedPicture> {
        office_pictures(&scene(facts, time_of_day), STYLE)
    }

    /// Where the first one is in the list.
    fn position(pictures: &[PlacedPicture], is_it: impl Fn(&PlacedPicture) -> bool) -> usize {
        pictures
            .iter()
            .position(is_it)
            .expect("the picture is in the list")
    }

    fn is_at(tile: Tile) -> impl Fn(&PlacedPicture) -> bool {
        let at = place_on_the_screen(tile.into());
        move |placed| placed.at == at
    }

    fn object_of(picture: Picture) -> Option<ObjectKind> {
        match picture {
            Picture::Thing(Thing::Object { kind, .. }) => Some(kind),
            _ => None,
        }
    }

    /// The images of one style, each one painted once.
    struct Painted {
        style: OfficeStyle,
        images: HashMap<Picture, Option<PixelImage>>,
    }

    impl Painted {
        fn new(style: OfficeStyle) -> Self {
            Self {
                style,
                images: HashMap::new(),
            }
        }

        fn get(&mut self, picture: Picture) -> Option<&PixelImage> {
            let style = self.style;
            self.images
                .entry(picture)
                .or_insert_with(|| picture.paint(style))
                .as_ref()
        }

        /// Whether that pixel of the office is covered by the picture. What lets the light through does not count.
        fn is_covered_by(&mut self, placed: &PlacedPicture, (x, y): (i32, i32)) -> bool {
            self.get(placed.picture)
                .is_some_and(|image| is_solid(image, (x - placed.at.0, y - placed.at.1)))
        }
    }

    /// From its anchor.
    fn is_solid(image: &PixelImage, (x, y): (i32, i32)) -> bool {
        let (column, row) = (x + image.anchor.0, y + image.anchor.1);
        let (width, height) = (image.width.cast_signed(), image.height.cast_signed());
        if !(0..width).contains(&column) || !(0..height).contains(&row) {
            return false;
        }
        let index = usize::try_from((row * width + column) * 4 + 3).unwrap();
        image.rgba[index] > 200
    }

    #[test]
    fn who_sits_is_between_the_two_parts_of_the_chair_and_before_the_desk() {
        let mut facts = team(1, 1);
        facts.reviewers = vec![Situation::Working];
        let pictures = pictures(&facts, NOON);
        let part_of_person = |wanted| {
            position(
                &pictures,
                |placed| matches!(placed.picture, Picture::Person { role, part, .. } if role == REVIEWER && part == wanted),
            )
        };
        let part_of_chair = |wanted| {
            let is_here = is_at(Tile { x: 1, y: 5 });
            position(&pictures, |placed| {
                matches!(placed.picture, Picture::Chair { part, .. } if part == wanted)
                    && is_here(placed)
            })
        };
        let desk = is_at(Tile { x: 0, y: 5 });
        let order = [
            position(&pictures, |placed| {
                object_of(placed.picture) == Some(ObjectKind::Desk) && desk(placed)
            }),
            part_of_person(PartOfThePerson::BelowTheSeat),
            part_of_chair(PartOfTheChair::Below),
            part_of_person(PartOfThePerson::Body),
            part_of_chair(PartOfTheChair::Above),
        ];
        assert!(order.is_sorted(), "{order:?}");
    }

    #[test]
    fn what_is_on_the_desk_is_over_it() {
        for time in [NOON, NIGHT] {
            let pictures = pictures(&team(2, 2), time);
            for y in [5, 9] {
                let is_here = is_at(Tile { x: 0, y });
                let on = |is_it: fn(ObjectKind) -> bool| {
                    position(&pictures, |placed| {
                        object_of(placed.picture).is_some_and(is_it) && is_here(placed)
                    })
                };
                let desk = on(|kind| kind == ObjectKind::Desk);
                let computer = on(|kind| matches!(kind, ObjectKind::Computer(_)));
                assert!(desk < computer, "{desk} {computer}");
            }
        }
    }

    #[test]
    fn the_low_wall_covers_the_room_behind_it_and_not_the_one_before_it() {
        let scene = scene(&team(1, 1), NOON);
        let pictures = office_pictures(&scene, STYLE);
        // Between the orchestrator and the reviewer.
        let wall = is_at(Tile { x: 0, y: 3 });
        let wall = position(&pictures, |placed| {
            matches!(placed.picture, Picture::Thing(Thing::Partition { .. })) && wall(placed)
        });
        let desk = |y| {
            let is_here = is_at(Tile { x: 0, y });
            position(&pictures, |placed| {
                let kind = object_of(placed.picture);
                matches!(kind, Some(ObjectKind::Desk | ObjectKind::Credenza)) && is_here(placed)
            })
        };
        assert!(desk(1) < wall && wall < desk(5));
    }

    #[test]
    fn walls_and_floors_come_first_and_the_balloons_last() {
        let mut facts = team(3, 3);
        facts.implementers[1] = Situation::NeedsYou;
        facts.reviewers[2] = Situation::Failed;
        let stage_of = |picture| match picture {
            Picture::Thing(
                Thing::BackWall { .. }
                | Thing::Object {
                    kind:
                        ObjectKind::TaskBoard | ObjectKind::WallPiece(_) | ObjectKind::PieceOfHonour,
                    ..
                },
            )
            | Picture::LightOf(
                Thing::BackWall { .. }
                | Thing::Object {
                    kind:
                        ObjectKind::TaskBoard | ObjectKind::WallPiece(_) | ObjectKind::PieceOfHonour,
                    ..
                },
            )
            | Picture::WallCorner => 0,
            Picture::Floor { .. } => 1,
            Picture::Carpet { .. } | Picture::Doormat => 2,
            Picture::Foundation { .. } => 3,
            Picture::HighlightedFloor { .. } => 4,
            Picture::SunOnTheFloor { .. } => 5,
            Picture::Shadow { .. } => 6,
            Picture::LightOnTheFloor { .. } => 7,
            Picture::Balloon(_) => 9,
            _ => 8,
        };
        for style in OfficeStyle::ALL {
            let mut seen = HashSet::new();
            for time in [NOON, NIGHT] {
                let pictures = office_pictures(&scene(&facts, time), style);
                let stages: Vec<i32> = pictures
                    .iter()
                    .map(|placed| stage_of(placed.picture))
                    .collect();
                assert!(stages.is_sorted(), "{stages:?}");
                seen.extend(stages);
            }
            assert_eq!(seen.len(), 10, "{style:?}: something is never drawn");
        }
    }

    #[test]
    fn only_the_part_of_who_needs_the_user_is_highlighted() {
        let highlighted = |facts: &OfficeFacts| -> Vec<(i32, i32)> {
            pictures(facts, NOON)
                .iter()
                .filter(|placed| matches!(placed.picture, Picture::HighlightedFloor { .. }))
                .map(|placed| placed.at)
                .collect()
        };
        assert_eq!(highlighted(&team(2, 2)), []);

        let mut facts = team(2, 2);
        facts.reviewers[1] = Situation::NeedsYou;
        let tiles: Vec<(i32, i32)> = (8..12)
            .flat_map(|y| (0..4).map(move |x| place_on_the_screen(Tile { x, y }.into())))
            .collect();
        assert_eq!(highlighted(&facts), tiles);
    }

    #[test]
    fn at_night_only_what_gives_light_keeps_its_colors() {
        let mut facts = team(1, 1);
        facts.orchestrator = Situation::Working;
        facts.implementers = vec![Situation::Failed];
        for style in OfficeStyle::ALL {
            for (time, is_dark) in [(NOON, false), (NIGHT, true)] {
                let pictures = office_pictures(&scene(&facts, time), style);
                let has = |is_it: fn(Picture) -> bool| {
                    pictures.iter().any(|placed| is_it(placed.picture))
                };
                assert_eq!(
                    has(|picture| picture == Picture::ScreenLightOnDesk),
                    is_dark
                );
                assert_eq!(
                    has(|picture| matches!(picture, Picture::ScreenLightOnPerson { .. })),
                    is_dark
                );
                assert_eq!(
                    has(|picture| matches!(picture, Picture::SunOnTheFloor { .. })),
                    !is_dark
                );
                // The tubes of a studio of games are always on.
                assert_eq!(
                    has(|picture| matches!(picture, Picture::LightOnTheFloor { .. })),
                    is_dark || style == OfficeStyle::GamerStudio
                );
                for placed in pictures {
                    let keeps_its_colors = matches!(
                        placed.picture,
                        Picture::LightOf(_)
                            | Picture::HighlightedFloor { .. }
                            | Picture::LightOnTheFloor { .. }
                            | Picture::Shadow { .. }
                            | Picture::ScreenLightOnDesk
                            | Picture::ScreenLightOnPerson { .. }
                            | Picture::Balloon(_)
                    );
                    // The free rooms have no light on.
                    let by_day = [FULL_LIGHT, FULL_LIGHT.map(|part| part * IN_AN_EMPTY_ROOM)];
                    if keeps_its_colors {
                        assert_eq!(placed.light, FULL_LIGHT);
                    } else if is_dark {
                        assert_ne!(placed.light, FULL_LIGHT);
                    } else {
                        assert!(by_day.contains(&placed.light), "{placed:?}");
                    }
                }
            }
        }
    }

    /// By day too: that is how the user tells a room that is ready from one where somebody works.
    #[test]
    fn a_room_with_nobody_has_less_light() {
        let light_of_the_chair = |facts: &OfficeFacts, time| {
            let pictures = pictures(facts, time);
            let is_the_chair = is_at(Tile { x: 7, y: 1 });
            let chair = position(&pictures, |placed| {
                let is_a_chair = matches!(placed.picture, Picture::Chair { .. })
                    || matches!(object_of(placed.picture), Some(ObjectKind::Chair { .. }));
                is_a_chair && is_the_chair(placed)
            });
            pictures[chair].light
        };
        let nobody = team(1, 1);
        let mut somebody = team(1, 1);
        somebody.implementers = vec![Situation::Reading];
        for time in [NOON, NIGHT] {
            let full = light_of_the_chair(&somebody, time);
            let less = light_of_the_chair(&nobody, time);
            assert_eq!(less, full.map(|part| part * IN_AN_EMPTY_ROOM));
            assert!(less[0] < full[0] && less[0] > full[0] / 2.0);
        }
    }

    #[test]
    fn who_waits_for_the_week_has_a_padlock_on_the_door_or_on_the_desk() {
        let count = |facts: &OfficeFacts, is_it: fn(Picture) -> bool| {
            pictures(facts, NOON)
                .iter()
                .filter(|placed| is_it(placed.picture))
                .count()
        };
        let doors = |picture| {
            matches!(
                picture,
                Picture::Thing(Thing::DoorFront {
                    is_locked: true,
                    ..
                })
            )
        };
        let desks = |picture| picture == Picture::PadlockOfTheDesk;
        let mut facts = team(2, 2);
        facts.implementers[1] = Situation::OutOfWeeklyUsage;
        assert_eq!((count(&facts, doors), count(&facts, desks)), (1, 0));
        // The other reviewer still works, so the door stays open.
        facts.reviewers[0] = Situation::OutOfWeeklyUsage;
        assert_eq!((count(&facts, doors), count(&facts, desks)), (1, 1));
        facts.reviewers[1] = Situation::OutOfWeeklyUsage;
        assert_eq!((count(&facts, doors), count(&facts, desks)), (2, 2));
        // Only an open door has a leaf inside of the room.
        let leaves = |picture| matches!(picture, Picture::DoorLeaf { .. });
        // The ones of the orchestrator, of the first implementer and of the free room.
        assert_eq!(count(&facts, leaves), 3);
    }

    /// The scenes from when somebody is added to the least team until the room is ready, and until it is gone again.
    fn scenes_of_a_new_room() -> Vec<Scene> {
        let mut life = OfficeLife::default();
        let start = Instant::now();
        let mut facts = team(2, 3);
        facts.is_running = false;
        let mut scenes = Vec::new();
        for step in 0..160 {
            match step {
                1 => facts.implementers.push(Situation::Waiting),
                40 => facts.reviewers.push(Situation::Waiting),
                80 => drop(facts.implementers.pop()),
                120 => drop(facts.reviewers.pop()),
                _ => {}
            }
            let moment = Moment {
                now: start + Duration::from_millis(step * 200),
                time_of_day: NOON,
                is_minimized: false,
            };
            scenes.push(life.update(facts.clone(), &moment));
        }
        scenes
    }

    #[test]
    fn there_are_boxes_while_a_room_is_built_and_the_street_knows_its_size() {
        let scenes = scenes_of_a_new_room();
        let has_boxes = |scene: &Scene| {
            office_pictures(scene, STYLE)
                .iter()
                .any(|placed| placed.picture == Picture::BuildingSite)
        };
        assert!(!has_boxes(&scenes[0]) && !has_boxes(&scenes[39]));
        assert!(scenes[1..39].iter().any(has_boxes));
        // The whole building from the first frame, and never less than what has a floor.
        for scene in &scenes[1..80] {
            assert_eq!(building(scene).outline.width, 26);
        }
        assert_eq!(building(&scenes[0]).built.width, 21);
        // The floor is the first piece of a room.
        assert_eq!(building(&scenes[1]).built.width, 26);
        for scene in &scenes {
            let Building { outline, built, .. } = building(scene);
            assert!(outline.right() >= built.right() && outline.front() >= built.front());
        }
    }

    /// With the free room of each side. The report of this front has the same numbers.
    #[test]
    fn the_street_gets_the_outline_and_the_entrance_of_every_team() {
        for (facts, width, depth) in [
            (team(1, 1), 16, 12),
            (team(1, 3), 16, 20),
            (team(2, 1), 21, 12),
            (team(5, 4), 36, 24),
        ] {
            let building = building(&scene(&facts, NOON));
            let outline = GridRect {
                x: 0,
                y: 0,
                width,
                depth,
            };
            assert_eq!(building.outline, outline);
            assert_eq!(building.built, outline);
            assert_eq!(building.foundation_height, 5);
            let tiles = GridRect {
                x: width - 1,
                y: 4,
                width: 1,
                depth: 2,
            };
            let side = Direction::SouthEast;
            assert_eq!(building.entrance, Entrance { tiles, side });
        }
    }

    /// The street is drawn right beside it.
    #[test]
    fn nothing_of_the_building_is_before_its_closer_edges() {
        for style in OfficeStyle::ALL {
            let mut painted = Painted::new(style);
            for facts in teams() {
                let scene = scene(&facts, NIGHT);
                let outline = building(&scene).outline;
                for placed in office_pictures(&scene, style) {
                    let Some(image) = painted.get(placed.picture) else {
                        continue;
                    };
                    let left = placed.at.0 - image.anchor.0;
                    let top = placed.at.1 - image.anchor.1;
                    for (index, pixel) in (0..).zip(image.rgba.as_chunks::<4>().0) {
                        let width = image.width.cast_signed();
                        let (x, y) = (left + index % width, top + index / width);
                        // The lower corner of the floor, and the two edges that go up from it.
                        let corner = (outline.width - outline.depth) * TILE_WIDTH / 2;
                        let lowest = (outline.width + outline.depth - 1) * TILE_HEIGHT / 2;
                        let edge = lowest - (x - corner).abs() / 2 + FOUNDATION_HEIGHT;
                        assert!(
                            pixel[3] == 0 || y <= edge + 1,
                            "{style:?}: {:?} at {x}, {y}",
                            placed.picture
                        );
                    }
                }
            }
        }
    }

    /// Also while a room is built: an empty tile would show the street through the building.
    #[test]
    fn the_floor_has_no_holes() {
        for style in OfficeStyle::ALL {
            let mut painted = Painted::new(style);
            let scenes = scenes_of_a_new_room();
            let some = scenes.iter().step_by(7).chain(&scenes[1..4]);
            let of_teams = teams().map(|facts| scene(&facts, NOON));
            for scene in some.chain(&of_teams) {
                let floors: Vec<_> = office_pictures(scene, style)
                    .into_iter()
                    .filter(|placed| matches!(placed.picture, Picture::Floor { .. }))
                    .collect();
                for tile in tiles_of(scene.built) {
                    let (x, y) = place_on_the_screen(tile.into());
                    // The middle of the tile and close to its corners.
                    for (dx, dy) in [(0, 0), (0, -7), (0, 6), (-14, 0), (13, 0), (-7, 3), (6, -4)] {
                        let at = (x + dx, y + dy);
                        let is_there = floors.iter().any(|one| painted.is_covered_by(one, at));
                        assert!(is_there, "{style:?}: a hole at {tile:?}, {dx}, {dy}");
                    }
                }
            }
        }
    }

    /// Where somebody stands, sits or walks: the corridor, the rooms up to their doors and the hall. Nobody goes to the
    /// last tiles before the wall of the next room, where its computer is.
    fn places_of_people(scene: &Scene) -> Vec<Tile> {
        let has_furniture = |tile: Tile| {
            scene.objects.iter().any(|object| {
                !object.kind.is_on_a_wall() && object.kind.tiles_from(object.tile).contains(tile)
            })
        };
        let is_beside_a_computer = |tile: Tile| {
            let next = Tile {
                x: tile.x + 1,
                y: tile.y,
            };
            scene.objects.iter().any(|object| {
                matches!(object.kind, ObjectKind::Computer(_))
                    && object.kind.tiles_from(object.tile).contains(next)
            })
        };
        scene
            .corridor
            .into_iter()
            .chain(scene.stations.iter().map(|station| station.area))
            .flat_map(tiles_of)
            .filter(|tile| !has_furniture(*tile) && !is_beside_a_computer(*tile))
            .collect()
    }

    /// The user looks for who is there, so furniture may cover the legs, and of the head only a sixth: a leaf beside the
    /// hair.
    fn assert_the_head_is_seen(painted: &mut Painted, scene: &Scene, who: &Character) {
        const HEIGHT_OF_A_HEAD: i32 = 20;
        let style = painted.style;
        let pictures = office_pictures(scene, style);
        let index = position(&pictures, |placed| {
            matches!(
                placed.picture,
                Picture::Person {
                    role,
                    part: PartOfThePerson::Body,
                    ..
                } if role == who.role
            )
        });
        let (x, y) = pictures[index].at;
        let top = y - height_of_head(who.pose);
        let head: Vec<_> = (top..top + HEIGHT_OF_A_HEAD)
            .flat_map(|y| (x - 8..x + 8).map(move |x| (x, y)))
            .filter(|at| painted.is_covered_by(&pictures[index], *at))
            .collect();
        let near: Vec<_> = pictures[index + 1..]
            .iter()
            .filter(|placed| (placed.at.0 - x).abs() < 160 && (placed.at.1 - y).abs() < 160)
            .filter(|placed| !matches!(placed.picture, Picture::Balloon(_)))
            .collect();
        let covers: Vec<_> = head
            .iter()
            .filter_map(|at| {
                let cover = near
                    .iter()
                    .find(|placed| painted.is_covered_by(placed, *at))?;
                Some(cover.picture)
            })
            .collect();
        assert!(
            covers.len() * 6 <= head.len(),
            "{style:?}: {} of {} pixels of {who:?} are behind {:?}",
            covers.len(),
            head.len(),
            covers.first()
        );
    }

    #[test]
    fn no_furniture_hides_the_head_of_somebody() {
        for style in OfficeStyle::ALL {
            let mut painted = Painted::new(style);
            for facts in teams() {
                let mut scene = scene(&facts, NOON);
                let mut who = scene.characters[0];
                who.pose = Pose::Standing;
                who.facing = Direction::SouthEast;
                who.balloon = None;
                for tile in places_of_people(&scene) {
                    who.at = tile.into();
                    scene.characters = vec![who];
                    assert_the_head_is_seen(&mut painted, &scene, &who);
                }
            }
        }
    }

    /// Everybody who has a break in some hours of a long run.
    #[test]
    fn who_has_a_break_is_seen_at_every_place_for_it() {
        let mut facts = team(5, 5);
        facts.orchestrator = Situation::Finished;
        facts.implementers = vec![Situation::Finished; 5];
        facts.reviewers = vec![Situation::Finished; 5];
        let mut life = OfficeLife::default();
        let start = Instant::now();
        let mut places = std::collections::HashSet::new();
        let mut painted = OfficeStyle::ALL.map(Painted::new);
        for step in 0..3_000 {
            let moment = Moment {
                now: start + Duration::from_secs(step * 7),
                time_of_day: NOON,
                is_minimized: false,
            };
            let scene = life.update(facts.clone(), &moment);
            for who in &scene.characters {
                let is_on_a_break =
                    !who.pose.is_walking() && scene.common_area.contains(who.at.tile());
                if is_on_a_break && places.insert((who.at.tile(), who.pose, who.facing)) {
                    for painted in &mut painted {
                        assert_the_head_is_seen(painted, &scene, who);
                    }
                }
            }
        }
        assert!(places.len() > 25, "{}", places.len());
    }

    /// Somebody on every seat of the common area that has a table before it, from both sides of the table. The legs of who
    /// has the back to the screen are the closest thing to it, and still they are below the wood.
    #[test]
    fn a_table_is_over_the_legs_of_everybody_who_sits_at_it() {
        for style in OfficeStyle::ALL {
            let mut painted = Painted::new(style);
            let mut scene = scene(&team(3, 3), NOON);
            let who = scene.characters[0];
            let at_a_table: Vec<(Character, Object)> = scene
                .objects
                .iter()
                .filter_map(|chair| {
                    let ObjectKind::MeetingChair { facing, .. } = chair.kind else {
                        return None;
                    };
                    let ahead = chair.tile.next_to(facing);
                    let is_the_table = |object: &&Object| {
                        let is_a_table = matches!(
                            object.kind,
                            ObjectKind::MeetingTable | ObjectKind::RoundTable
                        );
                        is_a_table && object.kind.tiles_from(object.tile).contains(ahead)
                    };
                    let table = scene.objects.iter().find(is_the_table)?;
                    let who = Character {
                        at: chair.tile.into(),
                        facing,
                        pose: Pose::Sitting,
                        balloon: None,
                        ..who
                    };
                    Some((who, *table))
                })
                .collect();
            let from_behind =
                |who: &Character| matches!(who.facing, Direction::NorthWest | Direction::NorthEast);
            assert!(at_a_table.iter().any(|(who, _)| from_behind(who)));
            for (who, table) in at_a_table {
                scene.characters = vec![who];
                let pictures = office_pictures(&scene, style);
                let the_table = position(&pictures, |placed| {
                    object_of(placed.picture) == Some(table.kind) && is_at(table.tile)(placed)
                });
                let legs = pictures.iter().rposition(|placed| {
                    let part = match placed.picture {
                        Picture::Person { part, .. } => part,
                        _ => return false,
                    };
                    part != PartOfThePerson::OverATable
                });
                assert!(legs.unwrap() < the_table, "{style:?} {who:?}: legs over it");
                assert_the_head_is_seen(&mut painted, &scene, &who);
                if !from_behind(&who) {
                    continue;
                }
                // And what comes back over it has no trousers and no shoes.
                let over = pictures
                    .iter()
                    .position(|placed| {
                        matches!(
                            placed.picture,
                            Picture::Person {
                                part: PartOfThePerson::OverATable,
                                ..
                            }
                        )
                    })
                    .expect("the body is over the table");
                assert!(over > the_table);
                let (x, y) = pictures[over].at;
                let below_the_hands =
                    (y - 6..y + 12).flat_map(|y| (x - 30..x + 30).map(move |x| (x, y)));
                for at in below_the_hands {
                    assert!(
                        !painted.is_covered_by(&pictures[over], at),
                        "{style:?} {at:?}"
                    );
                }
            }
        }
    }

    /// Between two rows of chairs the feet need the tile before them.
    #[test]
    fn nobody_puts_the_feet_through_another_chair() {
        let scene = scene(&team(7, 7), NOON);
        let is_a_seat = |tile: Tile| {
            scene
                .objects
                .iter()
                .any(|object| is_a_chair(object.kind) && object.tile == tile)
        };
        for chair in &scene.objects {
            if let ObjectKind::MeetingChair { facing, .. } = chair.kind {
                assert!(!is_a_seat(chair.tile.next_to(facing)), "{chair:?}");
            }
        }
    }

    /// The low desk before the orchestrator may cover only what is below the hips.
    #[test]
    fn the_desk_for_visitors_leaves_the_orchestrator_in_sight() {
        for style in OfficeStyle::ALL {
            let mut painted = Painted::new(style);
            for situation in [
                Situation::Working,
                Situation::Reading,
                Situation::Finished,
                Situation::Failed,
                Situation::Stopped,
                Situation::OutOfUsage,
            ] {
                let mut facts = team(1, 1);
                facts.orchestrator = situation;
                let pictures = office_pictures(&scene(&facts, NOON), style);
                let body = position(&pictures, |placed| {
                    matches!(
                        placed.picture,
                        Picture::Person {
                            role: Role::Orchestrator,
                            part: PartOfThePerson::Body,
                            ..
                        }
                    )
                });
                let after: Vec<_> = pictures[body + 1..]
                    .iter()
                    .filter(|placed| {
                        !matches!(placed.picture, Picture::Chair { .. } | Picture::Balloon(_))
                    })
                    .collect();
                let (x, y) = pictures[body].at;
                for at in (y - 50..y - 12).flat_map(|y| (x - 24..x + 24).map(move |x| (x, y))) {
                    if painted.is_covered_by(&pictures[body], at) {
                        let cover = after.iter().find(|one| painted.is_covered_by(one, at));
                        assert!(cover.is_none(), "{style:?} {situation:?} {at:?}: {cover:?}");
                    }
                }
            }
        }
    }

    /// The same image for each one of them, so that a large office does not need more memory than a small one.
    #[test]
    fn a_larger_office_repeats_its_images() {
        let kinds = |implementers, reviewers| {
            let pictures = pictures(&team(implementers, reviewers), NOON);
            let floors = pictures.iter().map(|placed| placed.picture);
            let floors = floors.filter(|picture| {
                matches!(
                    picture,
                    Picture::Floor { .. }
                        | Picture::Foundation { .. }
                        | Picture::Carpet { .. }
                        | Picture::Shadow { .. }
                )
            });
            let floors: Vec<Picture> = floors.collect();
            let different: HashSet<Picture> = floors.iter().copied().collect();
            (floors.len(), different.len())
        };
        let (large, images) = kinds(12, 12);
        let (larger, images_of_larger) = kinds(24, 24);
        assert!(larger > large + 100);
        // A few parts end at another tile.
        assert!(
            images_of_larger <= images + 12,
            "{images} and {images_of_larger}"
        );
    }

    #[test]
    fn every_picture_of_every_state_is_in_every_style() {
        use Situation::{
            Failed, Finished, NeedsYou, OutOfUsage, OutOfWeeklyUsage, Reading, Stopped, Waiting,
            Working,
        };
        let mut facts = team(5, 4);
        facts.orchestrator = Reading;
        facts.implementers = vec![Working, NeedsYou, Failed, Stopped, Finished];
        facts.reviewers = vec![OutOfUsage, OutOfWeeklyUsage, Waiting, Finished];
        facts.is_running = false;
        facts.outcome = Some(OutcomeKind::Approved);
        for style in OfficeStyle::ALL {
            let mut painted = Painted::new(style);
            for time in [NOON, NIGHT] {
                for placed in office_pictures(&scene(&facts, time), style) {
                    let may_be_empty = match placed.picture {
                        // Most things give no light, and not every style has every carpet. Nothing of a chair is there
                        // from that side, or nobody has the legs there.
                        Picture::LightOf(_)
                        | Picture::Carpet { .. }
                        | Picture::Chair {
                            part: PartOfTheChair::Above,
                            ..
                        }
                        | Picture::Person {
                            part: PartOfThePerson::BelowTheSeat,
                            ..
                        } => true,
                        Picture::Thing(Thing::Object {
                            kind: ObjectKind::Lamp { .. },
                            ..
                        }) => style == OfficeStyle::GamerStudio,
                        _ => false,
                    };
                    // A tube of light has nothing else.
                    let is_seen = match placed.picture {
                        Picture::Thing(thing) => {
                            painted.get(placed.picture).is_some()
                                || painted.get(Picture::LightOf(thing)).is_some()
                        }
                        picture => painted.get(picture).is_some(),
                    };
                    assert!(may_be_empty || is_seen, "{style:?}: {placed:?}");
                }
            }
        }
    }

    #[test]
    fn the_drawing_is_made_again_only_when_something_of_it_changes() {
        let mut drawing = OfficeDrawing::default();
        let mut facts = team(2, 2);
        let first = scene(&facts, NOON);
        drawing.follow(&first, STYLE);
        let place_of = |drawing: &OfficeDrawing| drawing.pictures.as_ptr();
        let before = place_of(&drawing);
        // The sun moved a little.
        let later = scene(&facts, time(12, 20, 0, 0));
        assert_ne!(later.sky, first.sky);
        assert_eq!(
            drawing.follow(&later, STYLE),
            office_pictures(&later, STYLE)
        );
        assert_eq!(place_of(&drawing), before, "it was made again for nothing");

        for style in OfficeStyle::ALL {
            assert_eq!(
                drawing.follow(&later, style),
                office_pictures(&later, style)
            );
        }
        facts.implementers[0] = Situation::Working;
        for hour in [NOON, time(18, 0, 0, 0), NIGHT] {
            let scene = scene(&facts, hour);
            assert_eq!(
                drawing.follow(&scene, STYLE),
                office_pictures(&scene, STYLE)
            );
        }
    }

    #[test]
    fn the_sky_fills_its_space_without_stretching_anything() {
        for (hour, light) in [(NOON, Picture::Sun), (NIGHT, Picture::Moon)] {
            for (width, height) in [(1, 1), (512, 250), (1921, 1080)] {
                let pictures = sky_pictures(&Sky::at(hour), (width, height));
                let is_there = |picture| pictures.iter().any(|placed| placed.picture == picture);
                assert!(is_there(light));
                let row = |is_it: fn(Picture) -> bool| {
                    let mut end = 0;
                    for placed in pictures.iter().filter(|placed| is_it(placed.picture)) {
                        let image = placed.picture.paint(STYLE).unwrap();
                        assert_eq!(placed.at.0 - image.anchor.0, end, "a hole or an overlap");
                        end += image.width.cast_signed();
                    }
                    assert!(end >= width.cast_signed());
                };
                row(|picture| matches!(picture, Picture::Sky { .. }));
                row(|picture| matches!(picture, Picture::Skyline(_)));
                // The sun and the moon go behind the city.
                let light = position(&pictures, |placed| placed.picture == light);
                let city = position(&pictures, |placed| {
                    matches!(placed.picture, Picture::Skyline(_))
                });
                assert!(light < city);
            }
        }
    }

    #[test]
    fn there_are_stars_only_at_night() {
        let stars = |hour| {
            sky_pictures(&Sky::at(hour), (400, 300))
                .iter()
                .filter(|placed| placed.picture == Picture::Stars)
                .count()
        };
        assert_eq!(stars(NOON), 0);
        // Three to the side and two below each other cover it.
        assert_eq!(stars(NIGHT), 6);
    }
}
