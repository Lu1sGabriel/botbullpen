//! What stands at the edges of the rooms: the low walls, the doors, the way in from the street, and the signs of a locked or
//! unfinished part.

use super::super::drawing_order::{Footprint, Lighting, Standing, TILE};
use super::super::partitions_and_doors::EndOfALowWall;
use super::super::picture::{Picture, Thing};
use super::super::shell::RoomLook;
use super::{first_of, pictures_of, place_on_the_screen, room_of, small};
use crate::office_life::{Direction, GridRect, Occupancy, Room, RoomKind, Scene, Station, Tile};

/// The low walls and the door, on the two sides that face who looks at the screen.
pub(super) fn front_of_the_room(room: &Room) -> Vec<Standing> {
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
                // The wall on the lower right goes up to the corner, and closes it.
                let is_the_corner = side == Direction::SouthEast && end == line.end;
                let what_follows = if is_the_corner {
                    EndOfALowWall::Corner
                } else {
                    EndOfALowWall::GoesOn
                };
                things.push(line.partition(look, start, end, what_follows));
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
            things.push(line.partition(look, line.start, line.end, EndOfALowWall::Post));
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

    fn partition(
        &self,
        room: RoomLook,
        start: i32,
        end: i32,
        what_follows: EndOfALowWall,
    ) -> Standing {
        let thing = Thing::Partition {
            room,
            side: self.side,
            tiles: small(end - start),
            end: what_follows,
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

pub(super) fn entrance(scene: &Scene) -> Standing {
    let tiles = scene.entrance().tiles;
    let first = first_of(tiles);
    Standing {
        footprint: Footprint::on(first, (6, 8), (-TILE / 2, tiles.depth * TILE - TILE / 2)),
        at: place_on_the_screen(first.into()),
        pictures: pictures_of(Thing::Entrance),
        has_shadow: false,
    }
}

pub(super) fn padlocks_and_boxes(scene: &Scene) -> Vec<Standing> {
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
