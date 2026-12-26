//! Which pictures a [`Scene`] needs, where each one goes and in which order.
//!
//! These are the rules of the drawing, as a list that who draws only has to follow: the window puts it in the sprites
//! of Bevy, and the example `art_sheet` in a file. Nothing is painted here, so it can run in every frame.

use botbullpen::orchestration::Role;

use super::sky_view::{SKY_WIDTH, SKYLINE_WIDTH, STARS_SIZE};
use super::{
    BackWallPart, Ground, PixelImage, SkyColors, TILE_HEIGHT, TILE_WIDTH, TILES_OF_THE_BOARDS,
    TILES_OF_THE_CITY, back_wall, balloon, building_site, city_behind_window, cloud, door,
    floor_edge, floor_tile, height_of_head, highlighted_floor, lamp_light_on_floor,
    lamp_light_on_wall, low_wall, low_wall_corner, moon, object, padlock_of_the_desk, person,
    place_of_cloud, place_of_light, rug, rug_tile, screen_light_on_desk, screen_light_on_person,
    sky_gradient, skyline, stars, sun, wall_corner,
};
use crate::office_life::{
    Balloon, Direction, GridPoint, GridRect, ObjectKind, Pose, Room, RoomKind, Scene, Screen, Sky,
    SkyLight, Tile, Window,
};

/// One image of the art, by what it shows. Two equal ones have the same pixels, so it is painted once and kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Picture {
    Sky {
        height: u32,
        colors: SkyColors,
    },
    Stars,
    Sun,
    Moon,
    Cloud {
        number: usize,
        colors: SkyColors,
    },
    Skyline(SkyColors),
    CityBehindWindow {
        side: Direction,
        number: i32,
        colors: SkyColors,
    },
    BackWall {
        room: RoomKind,
        side: Direction,
        part: BackWallPart,
    },
    WallCorner,
    Floor {
        ground: Ground,
        tile: Tile,
    },
    FloorEdge(Direction),
    Rug(RoomKind),
    /// One tile of the part of somebody who needs the user.
    HighlightedFloor {
        /// Whether that part ends at each side of the tile, as [`highlighted_floor`] gets it.
        borders: [bool; 4],
    },
    LampLightOnFloor,
    LampLightOnWall {
        part: BackWallPart,
        from_lamp: i32,
    },
    Object(ObjectKind),
    /// What gives light in that object.
    LightOf(ObjectKind),
    ScreenLightOnDesk,
    PadlockOfTheDesk,
    BuildingSite,
    Person {
        role: Role,
        pose: Pose,
        facing: Direction,
        frame: u8,
    },
    ScreenLightOnPerson {
        role: Role,
        frame: u8,
    },
    /// The open leaf. A locked door has none.
    DoorLeaf(Direction),
    DoorFront {
        side: Direction,
        is_locked: bool,
    },
    LowWall {
        room: RoomKind,
        side: Direction,
    },
    LowWallCorner(RoomKind),
    Balloon(Balloon),
}

impl Picture {
    /// Paints it, which takes some tenths of a millisecond. `None` when there is nothing to see.
    #[must_use]
    pub fn paint(self) -> Option<PixelImage> {
        Some(match self {
            Self::Sky { height, colors } => sky_gradient(height, colors),
            Self::Stars => stars(),
            Self::Sun => sun(),
            Self::Moon => moon(),
            Self::Cloud { number, colors } => cloud(number, colors),
            Self::Skyline(colors) => skyline(colors),
            Self::CityBehindWindow {
                side,
                number,
                colors,
            } => city_behind_window(side, number, colors),
            Self::BackWall { room, side, part } => back_wall(room, side, part),
            Self::WallCorner => wall_corner(),
            Self::Floor { ground, tile } => floor_tile(ground, tile),
            Self::FloorEdge(side) => floor_edge(side),
            Self::Rug(room) => rug(room),
            Self::HighlightedFloor { borders } => highlighted_floor(borders),
            Self::LampLightOnFloor => lamp_light_on_floor(),
            Self::LampLightOnWall { part, from_lamp } => lamp_light_on_wall(part, from_lamp),
            Self::Object(kind) => object(kind).image,
            Self::LightOf(kind) => return object(kind).glow,
            Self::ScreenLightOnDesk => screen_light_on_desk(),
            Self::PadlockOfTheDesk => padlock_of_the_desk(),
            Self::BuildingSite => building_site(),
            Self::Person {
                role,
                pose,
                facing,
                frame,
            } => person(role, pose, facing, frame),
            Self::ScreenLightOnPerson { role, frame } => screen_light_on_person(role, frame),
            Self::DoorLeaf(side) => return door(side, false).behind,
            Self::DoorFront { side, is_locked } => door(side, is_locked).front,
            Self::LowWall { room, side } => low_wall(room, side),
            Self::LowWallCorner(room) => low_wall_corner(room),
            Self::Balloon(kind) => balloon(kind),
        })
    }

    /// The colors of the hour that it already has. When the hour changes, this picture is not needed anymore.
    #[must_use]
    pub fn sky_colors(self) -> Option<SkyColors> {
        match self {
            Self::Sky { colors, .. }
            | Self::Cloud { colors, .. }
            | Self::Skyline(colors)
            | Self::CityBehindWindow { colors, .. } => Some(colors),
            _ => None,
        }
    }
}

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

/// The whole office, from what is behind to what is in front. The positions are from the center of the tile `(0, 0)`.
#[must_use]
pub fn office_pictures(scene: &Scene) -> Vec<PlacedPicture> {
    let colors = SkyColors::of(&scene.sky);
    let mut composer = Composer {
        scene,
        colors,
        light: colors.light_in_the_office(),
        pictures: Vec::new(),
    };
    composer.back_walls();
    composer.floors();
    composer.highlights();
    composer.lamp_light();
    composer.what_stands();
    composer.balloons();
    composer.pictures
}

struct Composer<'a> {
    scene: &'a Scene,
    colors: SkyColors,
    /// The one of the hour.
    light: [f32; 3],
    pictures: Vec<PlacedPicture>,
}

/// Something that stands on the floor, and can be behind something else.
struct Standing {
    /// Twice the distance from the farthest tile, for the walls to be between two tiles.
    depth: i32,
    /// Of things at the same depth.
    layer: Layer,
    at: (i32, i32),
    picture: Picture,
    /// Over it, without the colors of the hour.
    lights: [Option<Picture>; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    Furniture,
    Person,
    BackOfTheChair,
}

impl Standing {
    fn on(tile: Tile, picture: Picture) -> Self {
        Self {
            depth: 2 * (tile.x + tile.y),
            layer: Layer::Furniture,
            at: place_on_the_screen(tile.into()),
            picture,
            lights: [None; 2],
        }
    }

    /// Between its tile and the next one.
    fn on_the_edge(tile: Tile, picture: Picture) -> Self {
        let on_the_tile = Self::on(tile, picture);
        Self {
            depth: on_the_tile.depth + 1,
            ..on_the_tile
        }
    }

    /// A desk is on two tiles, and it and what is on it count from the closest one.
    fn on_the_desk(tile: Tile, picture: Picture) -> Self {
        let on_the_tile = Self::on(tile, picture);
        Self {
            depth: on_the_tile.depth + 2,
            ..on_the_tile
        }
    }
}

impl Composer<'_> {
    fn place(&mut self, picture: Picture, tile: Tile) {
        self.pictures.push(PlacedPicture {
            picture,
            at: place_on_the_screen(tile.into()),
            light: self.light,
            opacity: 1.0,
        });
    }

    fn place_light(&mut self, picture: Picture, at: (i32, i32)) {
        self.pictures.push(PlacedPicture {
            picture,
            at,
            light: FULL_LIGHT,
            opacity: 1.0,
        });
    }

    /// The city, and the walls that have the windows.
    fn back_walls(&mut self) {
        let scene = self.scene;
        for window in &scene.windows {
            for tile in tiles_of(window.tiles) {
                let picture = Picture::CityBehindWindow {
                    side: window.side,
                    // One of the two is always 0.
                    number: (tile.x + tile.y) % TILES_OF_THE_CITY,
                    colors: self.colors,
                };
                self.place_light(picture, place_on_the_screen(tile.into()));
            }
        }
        for room in &scene.rooms {
            let Some(walls) = room.walls else { continue };
            for tile in tiles_of(walls) {
                for (side, is_at_the_back) in [
                    (Direction::NorthWest, tile.x == 0),
                    (Direction::NorthEast, tile.y == 0),
                ] {
                    if is_at_the_back {
                        let picture = Picture::BackWall {
                            room: room.kind,
                            side,
                            part: self.part_of_wall(tile, side),
                        };
                        self.place(picture, tile);
                    }
                }
            }
            if walls.x == 0 && walls.y == 0 {
                self.place(Picture::WallCorner, Tile { x: 0, y: 0 });
            }
        }
    }

    fn part_of_wall(&self, tile: Tile, side: Direction) -> BackWallPart {
        let is_here = |window: &&Window| window.side == side && window.tiles.contains(tile);
        self.scene
            .windows
            .iter()
            .find(is_here)
            .map_or(BackWallPart::Plain, |window| {
                let tiles = window.tiles;
                BackWallPart::Window {
                    is_first: tile.x == tiles.x && tile.y == tiles.y,
                    is_last: tile.x == tiles.right() - 1 && tile.y == tiles.front() - 1,
                }
            })
    }

    fn floors(&mut self) {
        let scene = self.scene;
        let corridor = scene.corridor.iter().map(|arm| (Ground::Corridor, *arm));
        let rooms = scene.rooms.iter().map(|room| (Ground::Room, room.floor));
        for (ground, rect) in corridor.chain(rooms) {
            for tile in tiles_of(rect) {
                self.place(floor(ground, tile), tile);
                for side in [Direction::SouthWest, Direction::SouthEast] {
                    if !has_floor(scene, before(tile, side)) {
                        self.place(Picture::FloorEdge(side), tile);
                    }
                }
            }
        }
        for station in &scene.stations {
            if let Some(kind) = kind_of_room(scene, station.area) {
                self.place(Picture::Rug(kind), rug_tile(kind, station.area));
            }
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
                let picture = Picture::HighlightedFloor { borders };
                self.place_light(picture, place_on_the_screen(tile.into()));
            }
        }
    }

    fn lamp_light(&mut self) {
        let scene = self.scene;
        for object in &scene.objects {
            if object.kind != (ObjectKind::Lamp { is_on: true }) {
                continue;
            }
            let Tile { x, y } = object.tile;
            let at = place_on_the_screen(object.tile.into());
            self.place_light(Picture::LampLightOnFloor, at);
            if x != 0 {
                continue;
            }
            for from_lamp in -2..=1 {
                let tile = Tile {
                    x,
                    y: y + from_lamp,
                };
                let part = self.part_of_wall(tile, Direction::NorthWest);
                let picture = Picture::LampLightOnWall { part, from_lamp };
                self.place_light(picture, place_on_the_screen(tile.into()));
            }
        }
    }

    fn what_stands(&mut self) {
        let mut things: Vec<Standing> = self.furniture().collect();
        things.extend(self.padlocks_and_boxes());
        things.extend(self.people());
        for room in &self.scene.rooms {
            things.extend(front_of_the_room(self.scene, room));
        }
        // Things that are equal keep their order.
        things.sort_by_key(|thing| (thing.depth, thing.layer));
        for thing in things {
            self.pictures.push(PlacedPicture {
                picture: thing.picture,
                at: thing.at,
                light: self.light,
                opacity: 1.0,
            });
            for light in thing.lights.into_iter().flatten() {
                self.place_light(light, thing.at);
            }
        }
    }

    fn furniture(&self) -> impl Iterator<Item = Standing> {
        let is_dark = self.scene.sky.is_dark;
        self.scene.objects.iter().map(move |object| {
            let picture = Picture::Object(object.kind);
            let is_on_two_tiles = matches!(object.kind, ObjectKind::Desk | ObjectKind::Computer(_));
            let mut standing = if is_on_two_tiles {
                Standing::on_the_desk(object.tile, picture)
            } else {
                Standing::on(object.tile, picture)
            };
            if object.kind.is_in_front_of_the_person() {
                standing.layer = Layer::BackOfTheChair;
            }
            standing.lights[0] = gives_light(object.kind).then_some(Picture::LightOf(object.kind));
            let is_screen_on =
                matches!(object.kind, ObjectKind::Computer(screen) if screen != Screen::Off);
            standing.lights[1] = (is_screen_on && is_dark).then_some(Picture::ScreenLightOnDesk);
            standing
        })
    }

    fn padlocks_and_boxes(&self) -> Vec<Standing> {
        let scene = self.scene;
        let mut things = Vec::new();
        for station in &scene.stations {
            let area = station.area;
            let is_shared = kind_of_room(scene, area) == Some(RoomKind::Review);
            if station.is_locked && is_shared {
                let desk = Tile {
                    x: area.x,
                    y: area.y + 1,
                };
                things.push(Standing::on_the_desk(desk, Picture::PadlockOfTheDesk));
            }
            let is_built = scene
                .characters
                .iter()
                .any(|character| character.role == station.role);
            let middle = Tile {
                // A low wall is before the last tile of a reviewer.
                x: area.x + if is_shared { 2 } else { 3 },
                y: area.y + 2,
            };
            // The floor comes last when a room is taken apart, and goes first.
            if !is_built && has_floor(scene, middle) {
                things.push(Standing::on(middle, Picture::BuildingSite));
            }
        }
        things
    }

    fn people(&self) -> impl Iterator<Item = Standing> {
        let is_dark = self.scene.sky.is_dark;
        self.scene.characters.iter().map(move |character| {
            let role = character.role;
            let is_lit = is_dark && character.pose == Pose::Typing;
            let light = Picture::ScreenLightOnPerson {
                role,
                frame: character.frame,
            };
            Standing {
                depth: rounded((character.at.x + character.at.y) * 2.0),
                layer: Layer::Person,
                at: place_on_the_screen(character.at),
                picture: Picture::Person {
                    role,
                    pose: character.pose,
                    facing: character.facing,
                    frame: character.frame,
                },
                lights: [is_lit.then_some(light), None],
            }
        })
    }

    fn balloons(&mut self) {
        let scene = self.scene;
        for character in &scene.characters {
            if let Some(kind) = character.balloon {
                let (x, y) = place_on_the_screen(character.at);
                let at = (x, y - height_of_head(character.pose));
                self.place_light(Picture::Balloon(kind), at);
            }
        }
    }
}

/// The low walls and the door.
fn front_of_the_room(scene: &Scene, room: &Room) -> Vec<Standing> {
    let mut things = Vec::new();
    let Some(walls) = room.walls else {
        return things;
    };
    let (last_x, last_y) = (walls.right() - 1, walls.front() - 1);
    let left = (walls.x..=last_x).map(|x| (Tile { x, y: last_y }, Direction::SouthWest));
    let right = (walls.y..=last_y).map(|y| (Tile { x: last_x, y }, Direction::SouthEast));
    for (tile, side) in left.chain(right) {
        if room.door.inside == tile && room.door.side == side {
            let is_locked = room.door.is_locked;
            if !is_locked {
                let mut leaf = Standing::on(tile, Picture::DoorLeaf(side));
                // Before who is on that tile.
                leaf.depth -= 1;
                things.push(leaf);
            }
            let front = Picture::DoorFront { side, is_locked };
            things.push(Standing::on_the_edge(tile, front));
        } else {
            // The painted side is the one that the room before it sees.
            let painted = kind_of_tile(scene, before(tile, side)).unwrap_or(room.kind);
            let wall = Picture::LowWall {
                room: painted,
                side,
            };
            things.push(Standing::on_the_edge(tile, wall));
        }
    }
    let corner = Tile {
        x: last_x,
        y: last_y,
    };
    let picture = Picture::LowWallCorner(room.kind);
    things.push(Standing::on_the_edge(corner, picture));
    things
}

/// The same as [`object`] tells, without painting it.
fn gives_light(kind: ObjectKind) -> bool {
    match kind {
        ObjectKind::Lamp { is_on } => is_on,
        ObjectKind::Computer(screen) => screen != Screen::Off,
        _ => false,
    }
}

/// The boards repeat, so tiles that are far from each other have the same picture.
fn floor(ground: Ground, Tile { x, y }: Tile) -> Picture {
    let tile = match ground {
        Ground::Room => Tile {
            x: x.rem_euclid(TILES_OF_THE_BOARDS.0),
            y: y.rem_euclid(TILES_OF_THE_BOARDS.1),
        },
        // Only two tones, like a board of chess.
        Ground::Corridor => Tile {
            x: (x + y).rem_euclid(2),
            y: 0,
        },
    };
    Picture::Floor { ground, tile }
}

/// The next tile on one of the two sides that face who looks at the screen.
fn before(Tile { x, y }: Tile, side: Direction) -> Tile {
    match side {
        Direction::SouthWest => Tile { x, y: y + 1 },
        _ => Tile { x: x + 1, y },
    }
}

fn has_floor(scene: &Scene, tile: Tile) -> bool {
    scene.corridor.iter().any(|arm| arm.contains(tile)) || kind_of_tile(scene, tile).is_some()
}

fn kind_of_room(scene: &Scene, area: GridRect) -> Option<RoomKind> {
    let first = Tile {
        x: area.x,
        y: area.y,
    };
    kind_of_tile(scene, first)
}

fn kind_of_tile(scene: &Scene, tile: Tile) -> Option<RoomKind> {
    scene
        .rooms
        .iter()
        .find(|room| room.floor.contains(tile))
        .map(|room| room.kind)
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
    use std::time::Instant;

    use jiff::civil::{Time, time};

    use super::*;
    use crate::office_life::{Moment, OfficeFacts, OfficeLife, Situation};
    use crate::office_state::OutcomeKind;

    const NOON: Time = time(12, 0, 0, 0);
    const NIGHT: Time = time(22, 0, 0, 0);
    const REVIEWER: Role = Role::Reviewer(1);

    fn team(implementers: usize, reviewers: usize) -> OfficeFacts {
        OfficeFacts {
            orchestrator: Situation::Waiting,
            implementers: vec![Situation::Waiting; implementers],
            reviewers: vec![Situation::Waiting; reviewers],
            is_running: true,
            outcome: None,
            rejected_by: None,
            has_less_movement: false,
            has_balloons: true,
        }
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
        office_pictures(&scene(facts, time_of_day))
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

    fn is_person(picture: Picture, of: Role) -> bool {
        matches!(picture, Picture::Person { role, .. } if role == of)
    }

    #[test]
    fn who_sits_is_between_the_desk_and_the_back_of_the_chair() {
        let mut facts = team(1, 1);
        facts.reviewers = vec![Situation::Working];
        let pictures = pictures(&facts, NOON);
        let person = position(&pictures, |placed| is_person(placed.picture, REVIEWER));
        // The first reviewer.
        let desk = is_at(Tile { x: 0, y: 5 });
        let desk = position(&pictures, |placed| {
            placed.picture == Picture::Object(ObjectKind::Desk) && desk(placed)
        });
        let chair = is_at(Tile { x: 1, y: 5 });
        let chair = position(&pictures, |placed| {
            matches!(placed.picture, Picture::Object(ObjectKind::Chair { .. })) && chair(placed)
        });
        assert!(desk < person && person < chair, "{desk} {person} {chair}");
    }

    #[test]
    fn what_is_on_the_desk_is_over_it() {
        for time in [NOON, NIGHT] {
            let pictures = pictures(&team(2, 2), time);
            for y in [5, 9] {
                let on = |tile: Tile, is_it: fn(ObjectKind) -> bool| {
                    let is_here = is_at(tile);
                    position(&pictures, |placed| {
                        matches!(placed.picture, Picture::Object(kind) if is_it(kind))
                            && is_here(placed)
                    })
                };
                let desk = on(Tile { x: 0, y }, |kind| kind == ObjectKind::Desk);
                let computer = on(Tile { x: 0, y }, |kind| {
                    matches!(kind, ObjectKind::Computer(_))
                });
                let lamp = on(Tile { x: 0, y: y + 1 }, |kind| {
                    matches!(kind, ObjectKind::Lamp { .. })
                });
                assert!(desk < computer && desk < lamp, "{desk} {computer} {lamp}");
            }
        }
    }

    /// The composition does not paint, so it has a rule of its own for it.
    #[test]
    fn the_light_of_an_object_is_the_one_that_it_has() {
        let screens = [
            Screen::Off,
            Screen::On,
            Screen::Lines { frame: 0 },
            Screen::Smoking { frame: 0 },
        ];
        let others = [
            ObjectKind::Desk,
            ObjectKind::Lamp { is_on: false },
            ObjectKind::Lamp { is_on: true },
            ObjectKind::Plant,
        ];
        for kind in screens.map(ObjectKind::Computer).into_iter().chain(others) {
            assert_eq!(gives_light(kind), object(kind).glow.is_some(), "{kind:?}");
        }
    }

    #[test]
    fn the_low_wall_covers_the_room_behind_it_and_not_the_one_before_it() {
        let pictures = pictures(&team(1, 1), NOON);
        // Between the orchestrator and the reviewer, whose decoration is right before the wall.
        let wall = is_at(Tile { x: 0, y: 3 });
        let wall = position(&pictures, |placed| {
            matches!(placed.picture, Picture::LowWall { .. }) && wall(placed)
        });
        let desk_behind = is_at(Tile { x: 0, y: 1 });
        let desk_behind = position(&pictures, |placed| {
            placed.picture == Picture::Object(ObjectKind::Desk) && desk_behind(placed)
        });
        let decoration = is_at(Tile { x: 0, y: 4 });
        let decoration = position(&pictures, |placed| {
            matches!(placed.picture, Picture::Object(_)) && decoration(placed)
        });
        assert!(desk_behind < wall && wall < decoration);
        // The painted side is the one that the reviewer sees.
        assert_eq!(
            pictures[wall].picture,
            Picture::LowWall {
                room: RoomKind::Review,
                side: Direction::SouthWest,
            }
        );
    }

    #[test]
    fn walls_and_floors_come_first_and_the_balloons_last() {
        let mut facts = team(3, 3);
        facts.implementers[1] = Situation::NeedsYou;
        facts.reviewers[2] = Situation::Failed;
        let pictures = pictures(&facts, NIGHT);
        let stage_of = |picture| match picture {
            Picture::CityBehindWindow { .. } => 0,
            Picture::BackWall { .. } | Picture::WallCorner => 1,
            Picture::Floor { .. } | Picture::FloorEdge(_) => 2,
            Picture::Rug(_) => 3,
            Picture::HighlightedFloor { .. } => 4,
            Picture::LampLightOnFloor | Picture::LampLightOnWall { .. } => 5,
            Picture::Balloon(_) => 7,
            _ => 6,
        };
        let stages: Vec<i32> = pictures
            .iter()
            .map(|placed| stage_of(placed.picture))
            .collect();
        assert!(stages.is_sorted(), "{stages:?}");
        for stage in 0..=7 {
            assert!(stages.contains(&stage), "nothing of {stage}");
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
        for (time, is_dark) in [(NOON, false), (NIGHT, true)] {
            let pictures = pictures(&facts, time);
            let has = |picture| pictures.iter().any(|placed| placed.picture == picture);
            assert_eq!(has(Picture::LampLightOnFloor), is_dark);
            assert_eq!(has(Picture::ScreenLightOnDesk), is_dark);
            assert_eq!(
                pictures
                    .iter()
                    .any(|placed| matches!(placed.picture, Picture::ScreenLightOnPerson { .. })),
                is_dark
            );
            for placed in pictures {
                let gives_light = matches!(
                    placed.picture,
                    Picture::CityBehindWindow { .. }
                        | Picture::LightOf(_)
                        | Picture::HighlightedFloor { .. }
                        | Picture::LampLightOnFloor
                        | Picture::LampLightOnWall { .. }
                        | Picture::ScreenLightOnDesk
                        | Picture::ScreenLightOnPerson { .. }
                        | Picture::Balloon(_)
                );
                assert_eq!(placed.light == FULL_LIGHT, gives_light || !is_dark);
            }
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
        let doors = |picture| matches!(picture, Picture::DoorFront { is_locked, .. } if is_locked);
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
        let leaves = |picture| matches!(picture, Picture::DoorLeaf(_));
        assert_eq!(count(&facts, leaves), 2);
    }

    #[test]
    fn there_are_boxes_while_a_room_is_built() {
        let mut life = OfficeLife::default();
        let start = Instant::now();
        let mut frame = |facts: &OfficeFacts, milliseconds| {
            let moment = Moment {
                now: start + std::time::Duration::from_millis(milliseconds),
                time_of_day: NOON,
                is_minimized: false,
            };
            office_pictures(&life.update(facts.clone(), &moment))
                .iter()
                .any(|placed| placed.picture == Picture::BuildingSite)
        };
        let mut facts = team(1, 1);
        facts.is_running = false;
        assert!(!frame(&facts, 0));
        facts.implementers.push(Situation::Waiting);
        frame(&facts, 100);
        assert!(frame(&facts, 700));
        assert!(!frame(&facts, 60_000));
    }

    /// The same image for each one of them, so that a large office does not need more memory than a small one.
    #[test]
    fn a_larger_office_repeats_its_floor_and_its_city() {
        let kinds = |implementers, reviewers| {
            let pictures = pictures(&team(implementers, reviewers), NOON);
            let mut kinds: Vec<Picture> = pictures
                .iter()
                .map(|placed| placed.picture)
                .filter(|picture| {
                    matches!(
                        picture,
                        Picture::Floor { .. } | Picture::CityBehindWindow { .. }
                    )
                })
                .collect();
            let count = kinds.len();
            kinds.sort_by_key(|kind| format!("{kind:?}"));
            kinds.dedup();
            (count, kinds.len())
        };
        let (large, _) = kinds(12, 12);
        let (larger, images) = kinds(24, 24);
        assert!(larger > large + 100);
        assert_eq!(images, kinds(12, 12).1);
    }

    #[test]
    fn every_picture_of_every_state_can_be_painted() {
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
        for time in [NOON, NIGHT] {
            for placed in pictures(&facts, time) {
                assert!(placed.picture.paint().is_some(), "{placed:?}");
            }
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
                        let image = placed.picture.paint().unwrap();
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
