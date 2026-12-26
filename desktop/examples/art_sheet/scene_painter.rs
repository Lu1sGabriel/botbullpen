//! Draws a whole [`Scene`]: which pictures it needs, where they go and in which order.

use botbullpen_desktop::office_life::{
    Direction, GridRect, ObjectKind, Pose, Room, RoomKind, Scene, Sky, SkyLight, Tile, Window,
};
use botbullpen_desktop::pixel_art::{
    BackWallPart, Ground, SkyColors, back_wall, balloon, building_site, city_behind_window, cloud,
    door, floor_edge, floor_tile, height_of_head, lamp_light_on_floor, lamp_light_on_wall,
    low_wall, low_wall_corner, moon, object, padlock_of_the_desk, person, place_of_cloud,
    place_of_light, rug, rug_tile, screen_light_on_desk, screen_light_on_person, sky_gradient,
    skyline, stars, sun, wall_corner,
};
use botbullpen_desktop::pixel_art::{PixelImage, TILE_HEIGHT, TILE_WIDTH};

use crate::stage::{FULL_LIGHT, Stage};

/// How much sky is over the walls.
const ROOM_OVER_THE_WALLS: i32 = 40;
const HEIGHT_OF_THE_WALLS: i32 = 60;

pub fn paint(scene: &Scene, (width, height): (i32, i32)) -> Stage {
    let mut painter = Painter {
        stage: Stage::new(width, height),
        origin: origin_of(scene, width),
        colors: SkyColors::of(&scene.sky),
        scene,
    };
    painter.sky();
    painter.back_walls();
    painter.floors();
    painter.lamp_light();
    painter.what_stands();
    painter.balloons();
    painter.stage
}

/// The office is in the middle of the picture.
fn origin_of(scene: &Scene, width: i32) -> (i32, i32) {
    let GridRect {
        width: tiles_along_x,
        depth: tiles_along_y,
        ..
    } = scene.bounds;
    let x = (width - (tiles_along_x - tiles_along_y) * TILE_WIDTH / 2) / 2;
    (x, ROOM_OVER_THE_WALLS + HEIGHT_OF_THE_WALLS)
}

struct Painter<'a> {
    stage: Stage,
    /// Where the center of the tile (0, 0) is.
    origin: (i32, i32),
    colors: SkyColors,
    scene: &'a Scene,
}

/// Something that stands on the floor, and can be behind something else.
struct Standing {
    /// Twice the distance from the farthest tile, for the walls to be between two tiles.
    depth: i32,
    /// Of things at the same depth.
    layer: Layer,
    at: (i32, i32),
    image: PixelImage,
    /// Without the colors of the hour.
    lights: Vec<PixelImage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    Furniture,
    Person,
    BackOfTheChair,
}

impl Painter<'_> {
    fn center_of(&self, Tile { x, y }: Tile) -> (i32, i32) {
        (
            self.origin.0 + (x - y) * TILE_WIDTH / 2,
            self.origin.1 + (x + y) * TILE_HEIGHT / 2,
        )
    }

    fn draw(&mut self, image: &PixelImage, tile: Tile) {
        let light = self.colors.light_in_the_office();
        self.stage.draw(image, self.center_of(tile), light);
    }

    fn draw_light(&mut self, image: &PixelImage, tile: Tile) {
        self.stage.draw(image, self.center_of(tile), FULL_LIGHT);
    }

    fn sky(&mut self) {
        let Sky {
            light,
            light_at,
            clouds,
            ..
        } = self.scene.sky;
        let size = (
            self.stage.width.unsigned_abs(),
            self.stage.height.unsigned_abs(),
        );
        self.stage
            .repeat(&sky_gradient(size.1, self.colors), 0, 1.0);
        self.stage
            .repeat(&stars(), 0, self.colors.opacity_of_stars());
        let image = match light {
            SkyLight::Sun => sun(),
            SkyLight::Moon => moon(),
        };
        let at = place_of_light(light_at, size.0, size.1);
        self.stage.draw(&image, at, FULL_LIGHT);
        for (number, at) in clouds.into_iter().enumerate() {
            let at = place_of_cloud(at, size.0, size.1);
            self.stage.draw(&cloud(number, self.colors), at, FULL_LIGHT);
        }
        let lower_edge = self.stage.height;
        self.stage.repeat_row(&skyline(self.colors), lower_edge);
    }

    /// The city, and the walls that have the windows.
    fn back_walls(&mut self) {
        for window in &self.scene.windows {
            for (tile, number) in tiles_along(window.tiles) {
                let city = city_behind_window(window.side, number, self.colors);
                self.draw_light(&city, tile);
            }
        }
        for room in &self.scene.rooms {
            let Some(walls) = room.walls else { continue };
            for tile in tiles_of(walls) {
                for side in [Direction::NorthWest, Direction::NorthEast] {
                    if is_at_the_back(tile, side) {
                        let part = self.part_of_wall(tile, side);
                        self.draw(&back_wall(room.kind, side, part), tile);
                    }
                }
            }
            if walls.x == 0 && walls.y == 0 {
                self.draw(&wall_corner(), Tile { x: 0, y: 0 });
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
        let mut floors: Vec<(Ground, GridRect)> = self
            .scene
            .corridor
            .iter()
            .map(|arm| (Ground::Corridor, *arm))
            .collect();
        floors.extend(
            self.scene
                .rooms
                .iter()
                .map(|room| (Ground::Room, room.floor)),
        );
        let is_floor = |x: i32, y: i32| floors.iter().any(|(_, rect)| rect.contains(Tile { x, y }));
        for (ground, rect) in &floors {
            for tile in tiles_of(*rect) {
                self.draw(&floor_tile(*ground, tile), tile);
                if !is_floor(tile.x, tile.y + 1) {
                    self.draw(&floor_edge(Direction::SouthWest), tile);
                }
                if !is_floor(tile.x + 1, tile.y) {
                    self.draw(&floor_edge(Direction::SouthEast), tile);
                }
            }
        }
        for station in &self.scene.stations {
            let kind = kind_of_room(self.scene, station.area);
            if let Some(kind) = kind {
                self.draw(&rug(kind), rug_tile(kind, station.area));
            }
        }
    }

    fn lamp_light(&mut self) {
        for object in &self.scene.objects {
            if object.kind != (ObjectKind::Lamp { is_on: true }) {
                continue;
            }
            let Tile { x, y } = object.tile;
            self.draw_light(&lamp_light_on_floor(), object.tile);
            if x == 0 {
                for from_lamp in -2..=1 {
                    let tile = Tile {
                        x,
                        y: y + from_lamp,
                    };
                    let part = self.part_of_wall(tile, Direction::NorthWest);
                    self.draw_light(&lamp_light_on_wall(part, from_lamp), tile);
                }
            }
        }
    }

    fn what_stands(&mut self) {
        let mut things = self.furniture();
        things.extend(self.people());
        for room in &self.scene.rooms {
            self.front_of_the_room(room, &mut things);
        }
        // Things that are equal keep their order.
        things.sort_by_key(|thing| (thing.depth, thing.layer));
        let light = self.colors.light_in_the_office();
        for thing in things {
            self.stage.draw(&thing.image, thing.at, light);
            for image in &thing.lights {
                self.stage.draw(image, thing.at, FULL_LIGHT);
            }
        }
    }

    fn standing(&self, image: PixelImage, tile: Tile, layer: Layer) -> Standing {
        Standing {
            depth: 2 * (tile.x + tile.y),
            layer,
            at: self.center_of(tile),
            image,
            lights: Vec::new(),
        }
    }

    fn is_dark(&self) -> bool {
        self.scene.sky.is_dark
    }

    fn furniture(&self) -> Vec<Standing> {
        let mut things = Vec::new();
        for thing in &self.scene.objects {
            let picture = object(thing.kind);
            let layer = if thing.kind.is_in_front_of_the_person() {
                Layer::BackOfTheChair
            } else {
                Layer::Furniture
            };
            let mut standing = self.standing(picture.image, thing.tile, layer);
            standing.lights.extend(picture.glow);
            // A desk is on two tiles, and it and what is on it count from the closest one.
            if matches!(thing.kind, ObjectKind::Desk | ObjectKind::Computer(_)) {
                standing.depth += 2;
            }
            if let ObjectKind::Computer(_) = thing.kind
                && standing.lights.len() == 1
                && self.is_dark()
            {
                standing.lights.push(screen_light_on_desk());
            }
            things.push(standing);
        }
        for station in &self.scene.stations {
            let is_shared = kind_of_room(self.scene, station.area) == Some(RoomKind::Review);
            let desk = Tile {
                x: station.area.x,
                y: station.area.y + 1,
            };
            if station.is_locked && is_shared {
                let mut padlock = self.standing(padlock_of_the_desk(), desk, Layer::Furniture);
                padlock.depth += 2;
                things.push(padlock);
            }
            let is_built = self
                .scene
                .characters
                .iter()
                .any(|character| character.role == station.role);
            let middle = Tile {
                // A low wall is before the last tile of a reviewer.
                x: station.area.x + if is_shared { 2 } else { 3 },
                y: station.area.y + 2,
            };
            // The floor comes last when a room is taken apart, and goes first.
            let has_floor = kind_of_tile(self.scene, middle).is_some();
            if !is_built && has_floor {
                things.push(self.standing(building_site(), middle, Layer::Furniture));
            }
        }
        things
    }

    fn people(&self) -> Vec<Standing> {
        self.scene
            .characters
            .iter()
            .map(|character| {
                let image = person(
                    character.role,
                    character.pose,
                    character.facing,
                    character.frame,
                );
                let lights = if self.is_dark() && character.pose == Pose::Typing {
                    vec![screen_light_on_person(character.role, character.frame)]
                } else {
                    Vec::new()
                };
                Standing {
                    depth: rounded((character.at.x + character.at.y) * 2.0),
                    layer: Layer::Person,
                    at: self.place_of(character.at.x, character.at.y),
                    image,
                    lights,
                }
            })
            .collect()
    }

    /// Of a point that may be between two tiles.
    fn place_of(&self, x: f64, y: f64) -> (i32, i32) {
        let across = (x - y) * f64::from(TILE_WIDTH / 2);
        let down = (x + y) * f64::from(TILE_HEIGHT / 2);
        (
            self.origin.0 + rounded(across),
            self.origin.1 + rounded(down),
        )
    }

    /// The low walls and the door.
    fn front_of_the_room(&self, room: &Room, things: &mut Vec<Standing>) {
        let Some(walls) = room.walls else { return };
        let (last_x, last_y) = (walls.right() - 1, walls.front() - 1);
        let sides = (walls.x..=last_x)
            .map(|x| (Tile { x, y: last_y }, Direction::SouthWest))
            .chain((walls.y..=last_y).map(|y| (Tile { x: last_x, y }, Direction::SouthEast)));
        for (tile, side) in sides {
            // The painted side is the one of the room before it.
            let before = match side {
                Direction::SouthWest => Tile {
                    y: tile.y + 1,
                    ..tile
                },
                _ => Tile {
                    x: tile.x + 1,
                    ..tile
                },
            };
            let kind = self
                .scene
                .rooms
                .iter()
                .find(|other| other.floor.contains(before))
                .map_or(room.kind, |other| other.kind);
            if room.door.inside == tile && room.door.side == side {
                let picture = door(side, room.door.is_locked);
                if let Some(leaf) = picture.behind {
                    let mut leaf = self.standing(leaf, tile, Layer::Furniture);
                    leaf.depth -= 1;
                    things.push(leaf);
                }
                things.push(self.on_the_edge(picture.front, tile));
            } else {
                things.push(self.on_the_edge(low_wall(kind, side), tile));
            }
        }
        let corner = Tile {
            x: last_x,
            y: last_y,
        };
        things.push(self.on_the_edge(low_wall_corner(room.kind), corner));
    }

    fn on_the_edge(&self, image: PixelImage, tile: Tile) -> Standing {
        let mut standing = self.standing(image, tile, Layer::Furniture);
        standing.depth += 1;
        standing
    }

    fn balloons(&mut self) {
        for character in &self.scene.characters {
            if let Some(kind) = character.balloon {
                let (x, y) = self.place_of(character.at.x, character.at.y);
                let at = (x, y - height_of_head(character.pose));
                self.stage.draw(&balloon(kind), at, FULL_LIGHT);
            }
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a place in the picture is far from the limits"
)]
fn rounded(value: f64) -> i32 {
    value.round() as i32
}

fn is_at_the_back(tile: Tile, side: Direction) -> bool {
    match side {
        Direction::NorthWest => tile.x == 0,
        _ => tile.y == 0,
    }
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

/// Each tile of a window, with its number along the wall.
fn tiles_along(rect: GridRect) -> impl Iterator<Item = (Tile, i32)> {
    tiles_of(rect).map(|tile| (tile, tile.x + tile.y))
}
