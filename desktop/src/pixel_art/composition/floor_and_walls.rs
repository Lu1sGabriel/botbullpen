//! What is flat: the walls at the back with what hangs on them, the floors, the shadows and the light on them. Everything
//! that stands goes over it.

use super::super::drawing_order::{Footprint, Lighting, Standing, TILE};
use super::super::floor_lights::FloorLight;
use super::super::floors::{Carpet, Ground, LONGEST_PART};
use super::super::picture::{Picture, Thing};
use super::super::shell::RoomLook;
use super::{
    Composer, FULL_LIGHT, PlacedPicture, first_of, is_flat_on_a_wall, place_on_the_screen, room_of,
    size_of, small, thing_of, tiles_of,
};
use crate::office_life::{AreaKind, Direction, GridRect, Occupancy, Room, RoomKind, Scene, Tile};
use crate::office_style::OfficeStyle;

impl Composer<'_> {
    /// The walls that have the windows, and what hangs on them. The glass is empty: what is outside is really behind it.
    pub(super) fn back_walls(&mut self) {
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

    pub(super) fn floors(&mut self) {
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
                self.place_below_a_lamp(at, Picture::Carpet { carpet, size });
            }
        }
        for area in &scene.areas {
            let picture = Picture::Carpet {
                carpet: Carpet::OfEverybody(area.kind),
                size: size_of(area.tiles),
            };
            self.place_below_a_lamp(first_of(area.tiles), picture);
        }
        self.place_on(first_of(scene.entrance().tiles), Picture::Doormat);
        self.foundation();
    }

    /// A part of the floor of a room or of a place for everybody, which has a lamp of its own.
    fn place_below_a_lamp(&mut self, tile: Tile, picture: Picture) {
        let at = place_on_the_screen(tile.into());
        let is_on = self.scene.sky.is_dark && self.lighting_of(tile) == Lighting::OfTheHour;
        if !is_on {
            self.place_on(tile, picture);
        } else if self.seen.may_have(at) {
            self.place(picture, at, Lighting::BelowALamp);
        }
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
                match ground {
                    Ground::Room | Ground::Orchestrator => {
                        self.place_below_a_lamp(Tile { x, y }, picture);
                    }
                    Ground::Corridor | Ground::Common => self.place_on(Tile { x, y }, picture),
                }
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
        for wall in walls_at_the_back(self.scene) {
            let last = i32::from(wall.tiles) - 1;
            let (tile, side) = match wall.side {
                Direction::NorthWest => (
                    Tile {
                        y: wall.first.y + last,
                        ..wall.first
                    },
                    Direction::SouthWest,
                ),
                _ => (
                    Tile {
                        x: wall.first.x + last,
                        ..wall.first
                    },
                    Direction::SouthEast,
                ),
            };
            // Between two walls nothing of it is seen.
            if tile.x == last_x || tile.y == last_y {
                self.place_on(tile, Picture::FootOfAWall { side });
            }
        }
    }

    pub(super) fn highlights(&mut self) {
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
    pub(super) fn sun_on_the_floor(&mut self) {
        let light = self.colors.light_in_the_office();
        let opacity = ((light[1] - 0.86) / 0.14).clamp(0.0, 1.0);
        if opacity <= 0.0 {
            return;
        }
        for wall in walls_at_the_back(self.scene).filter(|wall| wall.has_window) {
            let at = place_on_the_screen(wall.first.into());
            if !self.seen.may_have(at) {
                continue;
            }
            let picture = Picture::SunOnTheFloor {
                wall: wall.side,
                tiles: wall.tiles,
            };
            let is_dim = self.lighting_of(wall.first) == Lighting::OfAnEmptyRoom;
            self.pictures.push(PlacedPicture {
                picture,
                at,
                light: FULL_LIGHT,
                opacity: if is_dim { opacity / 2.0 } else { opacity },
            });
        }
    }

    /// Each one ends at the walls of its room, and none goes over the edge of the building.
    pub(super) fn shadows(&mut self, things: &[Standing]) {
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
    pub(super) fn lights_on_the_floor(&mut self) {
        let scene = self.scene;
        let is_dark = scene.sky.is_dark;
        let is_games = self.style == OfficeStyle::GamerStudio;
        if !is_dark && !is_games {
            return;
        }
        let is_weaker = is_games && !is_dark;
        // The floor below already has their light: this one only tells where each lamp is, and a strong one would hide the
        // colors of the floor. The more the color of the lamp is another one, the sooner it does. The tubes of the studio of
        // games give the floor their own color, and less of it where the rug of the orchestrator is.
        let style = self.style;
        let opacity_of = |light: FloorLight| match (style, light) {
            (OfficeStyle::GamerStudio, FloorLight::Room(RoomLook::Orchestrator)) => 0.2,
            (_, FloorLight::Room(RoomLook::Orchestrator)) => 0.12,
            (OfficeStyle::GamerStudio, _) if is_weaker => 0.75,
            (OfficeStyle::GamerStudio, _) => 0.45,
            (OfficeStyle::Corporate, _) => 0.25,
            (OfficeStyle::Startup, _) => 0.15,
        };
        let mut place = |light, area: GridRect, center| {
            let picture = Picture::LightOnTheFloor {
                light,
                size: size_of(area),
                center,
                is_weaker,
            };
            let at = place_on_the_screen(first_of(area).into());
            if self.seen.may_have(at) {
                self.pictures.push(PlacedPicture {
                    picture,
                    at,
                    light: FULL_LIGHT,
                    opacity: opacity_of(light),
                });
            }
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

/// Where each part of a length starts, and how long it is.
fn parts(start: i32, end: i32, longest: i32) -> impl Iterator<Item = (i32, u8)> {
    let count = (end - start).max(0) / longest + 1;
    (0..count)
        .map(move |number| start + number * longest)
        .filter(move |from| *from < end)
        .map(move |from| (from, small((end - from).min(longest))))
}
