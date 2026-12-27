//! What to draw in one frame. This is the contract with who draws: everything is in tiles, and nothing here
//! knows about images or pixels.

use std::sync::Arc;
use std::time::Duration;

use botbullpen::orchestration::Role;

use super::activity::{Activity, Errand};
use super::common_area::{
    Area, LEAST_DEPTH, LEAST_WIDTH, areas, floor_of_the_common_area, furniture, hall,
};
use super::facts::Situation;
use super::floor_plan::{
    CORRIDOR_WIDTH, Direction, GridPoint, GridRect, Place, ROOM_DEPTH, RoomKind, Tile, Window,
    corridor, place_of,
};
use super::furniture::{Object, ObjectKind};
use super::look::{Habit, Look, Pose, balloon_of, screen_of};
use super::sky::Sky;
use super::words::Words;

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// The whole building, also with the rooms that are still not there: everything that is drawn is inside of it.
    pub bounds: GridRect,
    /// The part of it that already has a floor. It is smaller only while a room is built or taken apart.
    pub built: GridRect,
    /// The floor of the two arms of the corridor.
    pub corridor: [GridRect; 2],
    /// The floor of everybody, in the corner of the corridor.
    pub common_area: GridRect,
    /// What each part of that floor is for.
    pub areas: Vec<Area>,
    /// The floor before a review room that is shorter than the office. It is open to the corridor, and its left side is
    /// a wall at the back.
    pub hall: Option<GridRect>,
    pub rooms: Vec<Room>,
    /// One for each role of the team, in the order in which they work, and also for who is leaving.
    pub stations: Vec<Station>,
    pub windows: Vec<Window>,
    /// Of two things on the same tile, the last one is on top. Who sits is between the parts of the chair.
    pub objects: Vec<Object>,
    /// One for each role of the team, except while its room is built, and also who is leaving.
    pub characters: Vec<Character>,
    /// The balloons with words. Who has one has no drawn one.
    pub spoken: Vec<Spoken>,
    pub sky: Sky,
    /// How long the scene stays like this if nothing else happens: never less than a
    /// [`FRAME`](super::FRAME). `None` while nobody can see the window.
    pub next_frame: Option<Duration>,
}

impl Scene {
    /// Where people come in from the street: the end of the corridor that passes before the implementers.
    #[must_use]
    pub fn entrance(&self) -> Entrance {
        Entrance {
            tiles: GridRect {
                x: self.built.right() - 1,
                y: ROOM_DEPTH,
                width: 1,
                depth: CORRIDOR_WIDTH,
            },
            side: Direction::SouthEast,
        }
    }
}

/// An opening in the outer side of the building.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entrance {
    /// The ones inside, beside it.
    pub tiles: GridRect,
    /// On which side of these tiles it is.
    pub side: Direction,
}

/// The walls are on the edges of the floor, not on tiles, and only the door opens them.
///
/// Only a wall with a [`Window`] may be tall: it is at the back, and nothing is behind it. Every other one, between
/// two rooms or between a room and the corridor, has to be low, because it is in front of something: above about
/// 24 pixels, with tiles of 32 x 16, it hides the desk behind it.
/// The left side of the orchestrator is the only one at the back without a window, and it hides nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub kind: RoomKind,
    pub floor: GridRect,
    /// The part of the floor that already has walls around it. While a room is built it may be none, and the
    /// review room may have a new part without them.
    pub walls: Option<GridRect>,
    pub door: Door,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Door {
    /// The tile of the room beside it.
    pub inside: Tile,
    /// On which edge of this tile the door is.
    pub side: Direction,
    /// Closed, with a padlock: nobody in this room can work until the weekly limit renews. Any other door is
    /// open.
    pub is_locked: bool,
}

/// The part of the office that belongs to a role, for the click, the focus and the name plate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Station {
    pub role: Role,
    pub area: GridRect,
    /// The role waits for an answer of the user.
    pub is_highlighted: bool,
    /// The weekly limit was reached. In the review room the others may still work, so the padlock of a reviewer
    /// is on the desk, and the door only has one when every reviewer is like this.
    pub is_locked: bool,
    /// Somebody who left the team: it cannot be clicked, and it has no name plate.
    pub is_leaving: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Character {
    pub role: Role,
    pub at: GridPoint,
    pub facing: Direction,
    pub pose: Pose,
    /// From 0 to [`Pose::frames`], without the last.
    pub frame: u8,
    pub balloon: Option<Balloon>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Balloon {
    /// `!`
    Exclamation,
    /// `x`
    Cross,
    /// `z z z`
    Sleep,
    /// From here on they are invented, and that is why none has a word. This one is still small and empty: it appears, or
    /// leaves.
    Opening,
    /// Thinks about what somebody else said.
    Dots,
    ThumbsUp,
    /// The sheet was taken.
    Sheet,
    Coffee,
    MusicNote,
    Laugh,
    Idea,
}

impl Balloon {
    pub const ALL: [Self; 11] = [
        Self::Exclamation,
        Self::Cross,
        Self::Sleep,
        Self::Opening,
        Self::Dots,
        Self::ThumbsUp,
        Self::Sheet,
        Self::Coffee,
        Self::MusicNote,
        Self::Laugh,
        Self::Idea,
    ];
}

/// Somebody with words over the head.
#[derive(Debug, Clone, PartialEq)]
pub struct Spoken {
    pub role: Role,
    pub words: Arc<Words>,
    /// They are beside the desk of this one, who may answer with a drawn balloon.
    pub beside: Option<Role>,
    /// It appears or leaves, and there is no space for the words.
    pub is_small: bool,
}

/// The pieces of a room, in the order in which they appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Piece {
    Floor,
    Walls,
    Desk,
    Chair,
    Computer,
    Lamp,
    Decorations,
}

impl Piece {
    pub(super) const COUNT: u32 = Self::Decorations as u32 + 1;

    fn is_among(self, pieces: u32) -> bool {
        (self as u32) < pieces
    }
}

/// One role in one frame, before it becomes things to draw.
pub(super) struct Occupant<'a> {
    pub(super) role: Role,
    /// `None` is somebody who left the team.
    pub(super) situation: Option<Situation>,
    pub(super) activity: Option<&'a Activity>,
    pub(super) habit: Habit,
    pub(super) is_celebrating: bool,
}

impl Occupant<'_> {
    /// The facts do not tell anymore how somebody who left ended the last run, so they look like who waits.
    fn shown_situation(&self) -> Situation {
        self.situation.unwrap_or(Situation::Waiting)
    }

    fn is_locked(&self) -> bool {
        self.situation == Some(Situation::OutOfWeeklyUsage)
    }

    fn pieces(&self, clock: Duration) -> u32 {
        self.activity
            .map_or(Piece::COUNT, |activity| activity.pieces(clock))
    }

    fn look(&self, place: &Place) -> Look {
        Look::of(
            self.shown_situation(),
            place,
            self.habit,
            self.is_celebrating,
        )
    }

    fn character(&self, place: &Place, clock: Duration) -> Option<Character> {
        let (at, facing, pose, frame) = match self.activity {
            Some(Activity::Building { .. } | Activity::TakingApart { .. }) => return None,
            Some(Activity::Walking { errand, walk }) => {
                let pose = match errand {
                    Errand::Deliver { .. } => Pose::WalkingWithSheet,
                    Errand::Enter | Errand::Return { .. } | Errand::Leave => Pose::Walking,
                };
                let (at, facing) = walk.position(clock);
                (at, facing, pose, pose.frame_at(clock))
            }
            Some(Activity::HandingOver { to, .. }) => {
                let there = place_of(*to);
                let at = there.visitor.into();
                (at, there.visitor_faces, Pose::WalkingWithSheet, 0)
            }
            None => {
                let Look { pose, at, facing } = self.look(place);
                (at.into(), facing, pose, pose.frame_at(clock))
            }
        };
        Some(Character {
            role: self.role,
            at,
            facing,
            pose,
            frame,
            balloon: self.situation.and_then(balloon_of),
        })
    }

    fn objects(&self, place: &Place, clock: Duration, is_dark: bool) -> Vec<Object> {
        let look = self.look(place);
        let is_seated = self.activity.is_none() && look.at == place.chair;
        let facing = if is_seated {
            look.facing
        } else {
            Direction::NorthWest
        };
        let chair = if self.role == Role::Orchestrator {
            ObjectKind::Armchair { facing }
        } else {
            ObjectKind::Chair { facing }
        };
        let screen = screen_of(self.shown_situation(), clock);
        let lamp = ObjectKind::Lamp {
            is_on: is_dark,
            wall: place.window.side,
        };
        let furniture = [
            (Piece::Desk, ObjectKind::Desk, place.desk),
            (Piece::Chair, chair, place.chair),
            (Piece::Computer, ObjectKind::Computer(screen), place.desk),
            (Piece::Lamp, lamp, place.lamp),
        ];
        let decorations = decorations_of(self.role, place, is_dark)
            .into_iter()
            .map(|Object { kind, tile }| (Piece::Decorations, kind, tile));
        let pieces = self.pieces(clock);
        furniture
            .into_iter()
            .chain(decorations)
            .filter(|(piece, ..)| piece.is_among(pieces))
            .map(|(_, kind, tile)| Object { kind, tile })
            .collect()
    }
}

/// What makes each room different: something in its corner, and something on its wall. Two rooms side by side never have
/// the same.
fn decorations_of(role: Role, place: &Place, is_dark: bool) -> Vec<Object> {
    let facing = match place.window.side {
        Direction::NorthWest => Direction::SouthEast,
        _ => Direction::SouthWest,
    };
    let light = ObjectKind::StandingLight { is_on: is_dark };
    let storage = ObjectKind::Storage { facing };
    let (in_the_corner, number) = match role {
        Role::Orchestrator => return decorations_of_the_orchestrator(place),
        Role::Implementer(number) => (one_of([storage, light, ObjectKind::Plant], number), number),
        Role::Reviewer(number) => (one_of([storage, ObjectKind::Plant, light], number), number),
    };
    let mut decorations = vec![Object {
        kind: in_the_corner,
        tile: place.corner,
    }];
    if place.room != RoomKind::Review {
        let beside_the_window = Tile {
            x: place.area.x,
            y: place.area.y,
        };
        decorations.push(Object {
            kind: ObjectKind::WallPiece(one_of([0, 1, 2], number + 1)),
            tile: beside_the_window,
        });
    }
    decorations
}

/// The room where the others bring their work, known at first sight. A list, to receive one more thing easily.
fn decorations_of_the_orchestrator(place: &Place) -> Vec<Object> {
    let Tile { x, y } = place.chair;
    let visitor = |number| ObjectKind::MeetingChair {
        facing: Direction::NorthWest,
        number,
    };
    let on = |kind, x, y| Object {
        kind,
        tile: Tile { x, y },
    };
    vec![
        on(ObjectKind::TaskBoard, place.desk.x, place.desk.y),
        on(ObjectKind::PieceOfHonour, place.area.x, place.area.y),
        on(ObjectKind::Plant, place.corner.x, place.corner.y),
        // Something low, and nobody can stand here: the computer of the next room would be before the face.
        on(ObjectKind::SoftSeat(0), place.corner.x, y),
        on(ObjectKind::ExecutiveDesk, x + 1, y),
        on(visitor(0), x + 2, y),
        on(visitor(0), x + 2, y + 1),
        on(ObjectKind::Keepsake, place.corner.x, y + 1),
    ]
}

/// The number counts from 1, and after the last one they start again.
fn one_of<T: Copy, const COUNT: usize>(things: [T; COUNT], number: usize) -> T {
    things[number.saturating_sub(1) % COUNT]
}

/// Puts everything together. `clock` is the one of the animations. The caller, who knows it, tells when the next
/// frame is.
pub(super) fn draw(occupants: &[Occupant], clock: Duration, sky: Sky) -> Scene {
    let mut rooms: Vec<Room> = Vec::new();
    let mut stations = Vec::new();
    let mut windows = Vec::new();
    let mut objects = Vec::new();
    let mut characters = Vec::new();
    // The floor of everybody grows with the one of a new room, and its furniture comes with the last thing of it.
    let (mut built_width, mut built_depth) = (LEAST_WIDTH, LEAST_DEPTH);
    let (mut ready_width, mut ready_depth) = (LEAST_WIDTH, LEAST_DEPTH);
    for occupant in occupants {
        let place = place_of(occupant.role);
        let pieces = occupant.pieces(clock);
        if Piece::Floor.is_among(pieces) {
            let walls = Piece::Walls.is_among(pieces).then_some(place.area);
            add_to_room(&mut rooms, &place, walls, occupant.is_locked());
            built_width = built_width.max(place.area.right());
            built_depth = built_depth.max(place.area.front());
        }
        if Piece::Walls.is_among(pieces) {
            windows.push(place.window);
        }
        if pieces >= Piece::COUNT {
            ready_width = ready_width.max(place.area.right());
            ready_depth = ready_depth.max(place.area.front());
        }
        stations.push(Station {
            role: occupant.role,
            area: place.area,
            is_highlighted: occupant.situation == Some(Situation::NeedsYou),
            is_locked: occupant.is_locked(),
            is_leaving: occupant.situation.is_none(),
        });
        objects.extend(occupant.objects(&place, clock, sky.is_dark));
        characters.extend(occupant.character(&place, clock));
    }
    let end_of_the_reviewers = stations
        .iter()
        .filter(|station| matches!(station.role, Role::Reviewer(_)))
        .map(|station| station.area.front())
        .fold(ROOM_DEPTH, i32::max);
    let width = stations
        .iter()
        .map(|station: &Station| station.area.right())
        .fold(LEAST_WIDTH, i32::max);
    let depth = end_of_the_reviewers.max(LEAST_DEPTH);
    let hall = hall(end_of_the_reviewers, built_depth);
    let ready_part = floor_of_the_common_area(ready_width, ready_depth);
    if let Some(hall) = hall {
        windows.push(window_of_the_hall(hall));
    }
    objects.extend(furniture(ready_part, hall, sky.is_dark));
    Scene {
        bounds: GridRect {
            x: 0,
            y: 0,
            width,
            depth,
        },
        built: GridRect {
            x: 0,
            y: 0,
            width: built_width,
            depth: built_depth,
        },
        corridor: corridor(built_width, built_depth),
        common_area: floor_of_the_common_area(built_width, built_depth),
        areas: areas(ready_part),
        hall,
        rooms,
        stations,
        windows,
        objects,
        characters,
        spoken: Vec::new(),
        sky,
        next_frame: None,
    }
}

fn window_of_the_hall(hall: GridRect) -> Window {
    Window {
        tiles: GridRect {
            y: hall.y + 1,
            width: 1,
            depth: hall.depth - 1,
            ..hall
        },
        side: Direction::NorthWest,
    }
}

/// The reviewers share a room, which has the parts of all of them. Any other room is always a new one, so nothing
/// is searched for it.
fn add_to_room(rooms: &mut Vec<Room>, place: &Place, walls: Option<GridRect>, is_locked: bool) {
    let is_shared = place.room == RoomKind::Review;
    if is_shared
        // It is one of the last ones.
        && let Some(room) = rooms.iter_mut().rfind(|room| room.kind == RoomKind::Review)
    {
        room.floor = both(room.floor, place.area);
        room.walls = match (room.walls, walls) {
            (Some(one), Some(other)) => Some(both(one, other)),
            (one, other) => one.or(other),
        };
        room.door.is_locked &= is_locked;
        return;
    }
    rooms.push(Room {
        kind: place.room,
        floor: place.area,
        walls,
        door: Door {
            inside: place.doorway.inside,
            side: place.doorway.side,
            is_locked,
        },
    });
}

/// The smallest rectangle with both.
fn both(one: GridRect, other: GridRect) -> GridRect {
    let (x, y) = (one.x.min(other.x), one.y.min(other.y));
    GridRect {
        x,
        y,
        width: one.right().max(other.right()) - x,
        depth: one.front().max(other.front()) - y,
    }
}
