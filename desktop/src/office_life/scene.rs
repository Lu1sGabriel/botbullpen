//! What to draw in one frame. This is the contract with who draws: everything is in tiles, and nothing here
//! knows about images or pixels.

use std::sync::Arc;
use std::time::Duration;

use botbullpen::orchestration::Role;

use super::activity::{Activity, Errand};
use super::break_spots::Pastime;
use super::common_area::{
    Area, LEAST_DEPTH, LEAST_WIDTH, areas, floor_of_the_common_area, furniture,
};
use super::facts::Situation;
use super::floor_plan::{
    CORRIDOR_WIDTH, Direction, GridPoint, GridRect, Place, ROOM_DEPTH, RoomKind, Tile, Window,
    corridor, place_of,
};
use super::furniture::{Object, ObjectKind, Screen};
use super::look::{Habit, Look, Pose, balloon_of, screen_of};
use super::rhythm::{GOODBYE_TIME, REST_BEAT};
use super::room_work::{Piece, RoomWork};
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
    pub rooms: Vec<Room>,
    /// One for each role of the team, in the order in which they work, and after the last one of each side the one that is
    /// free. While a room is taken apart it is here too.
    pub stations: Vec<Station>,
    pub windows: Vec<Window>,
    /// Of two things on the same tile, the last one is on top. Who sits is between the parts of the chair.
    pub objects: Vec<Object>,
    /// Only who is in the office, also somebody who left the team and is still on the way out.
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
    pub occupancy: Occupancy,
}

impl Station {
    /// Whether somebody who is there is in this part of the office.
    #[must_use]
    pub fn has(&self, at: GridPoint) -> bool {
        self.area.contains(at.tile())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occupancy {
    /// The light is on: somebody is here, or is somewhere else in the office.
    InUse,
    /// Of somebody who is not in the office. It has a name plate, and can be clicked.
    Empty,
    /// Of nobody yet.
    Free,
    /// Of nobody, and it is built or taken apart. One that still waits for that, because somebody is leaving, is free.
    BuildingSite,
}

impl Occupancy {
    /// Whether a role of the team has it.
    #[must_use]
    pub fn is_taken(self) -> bool {
        matches!(self, Self::InUse | Self::Empty)
    }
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

/// One room, or one part of the review room, in one frame, before it becomes things to draw.
pub(super) struct RoomNow<'a> {
    /// Who has it, or will have it.
    pub(super) role: Role,
    /// `None` when the team does not have this role.
    pub(super) situation: Option<Situation>,
    /// `None` when that person is not in the office.
    pub(super) activity: Option<&'a Activity>,
    pub(super) work: Option<RoomWork>,
    pub(super) habit: Habit,
    pub(super) is_celebrating: bool,
}

impl RoomNow<'_> {
    /// The facts do not tell anymore how somebody who left the team ended the last run, so they look like who waits.
    fn shown_situation(&self) -> Situation {
        self.situation.unwrap_or(Situation::Waiting)
    }

    fn is_locked(&self) -> bool {
        self.situation == Some(Situation::OutOfWeeklyUsage)
    }

    fn pieces(&self, clock: Duration) -> u32 {
        self.work.map_or(Piece::COUNT, |work| work.pieces(clock))
    }

    fn look(&self, place: &Place) -> Look {
        Look::of(
            self.shown_situation(),
            place,
            self.habit,
            self.is_celebrating,
        )
    }

    /// Who comes in turns the light on, and who leaves turns it off. A role that left the team has no room, even while that
    /// person is still there.
    fn occupancy(&self, place: &Place, who: Option<&Character>, clock: Duration) -> Occupancy {
        let has_begun = |work: RoomWork| !work.has_not_begun(clock);
        let is_here = who.is_some_and(|who| {
            let is_on_the_way = matches!(
                self.activity,
                Some(Activity::Walking {
                    errand: Errand::Enter { .. } | Errand::Leave,
                    ..
                })
            );
            !is_on_the_way || place.area.contains(who.at.tile())
        });
        match self.situation {
            Some(_) if is_here => Occupancy::InUse,
            Some(_) => Occupancy::Empty,
            None if self.work.is_some_and(has_begun) => Occupancy::BuildingSite,
            None => Occupancy::Free,
        }
    }

    fn character(&self, place: &Place, clock: Duration) -> Option<Character> {
        let at_the_desk = || {
            let Look { pose, at, facing } = self.look(place);
            (at.into(), facing, pose, pose.frame_at(clock))
        };
        let (at, facing, pose, frame) = match self.activity? {
            Activity::AtTheDesk => at_the_desk(),
            Activity::Walking { errand, walk } if !walk.has_started(clock) => match errand {
                // Still outside.
                Errand::Enter { .. } => return None,
                Errand::Leave if walk.has_started(clock + GOODBYE_TIME) => {
                    let pose = Pose::SayingGoodbye;
                    let (at, _) = walk.position(clock);
                    (at, Direction::SouthEast, pose, pose.frame_at(clock))
                }
                _ => at_the_desk(),
            },
            Activity::Walking { errand, walk } => {
                let pose = match errand {
                    Errand::Deliver { .. } => Pose::WalkingWithSheet,
                    Errand::Enter { .. }
                    | Errand::Return { .. }
                    | Errand::TakeABreak { .. }
                    | Errand::Leave => Pose::Walking,
                };
                let (at, facing) = walk.position(clock);
                (at, facing, pose, pose.frame_at(clock))
            }
            Activity::HandingOver { to, .. } => {
                let there = place_of(*to);
                let at = there.visitor.into();
                (at, there.visitor_faces, Pose::WalkingWithSheet, 0)
            }
            Activity::OnABreak { spot, since, .. } => {
                let (pose, facing) = match spot.pastime {
                    Pastime::Sit => (Pose::Sitting, spot.facing),
                    Pastime::Look => (Pose::Standing, spot.facing),
                    // First the machine, and then a turn with the mug in the hand.
                    Pastime::Coffee if clock < *since + REST_BEAT => (Pose::Standing, spot.facing),
                    Pastime::Coffee => (Pose::DrinkingCoffee, Direction::SouthEast),
                };
                (spot.at.into(), facing, pose, pose.frame_at(clock))
            }
        };
        Some(Character {
            role: self.role,
            at,
            facing,
            pose,
            frame,
            // It is a sign of the own place: on the way out nobody carries it along.
            balloon: self
                .situation
                .filter(|_| pose == self.look(place).pose && place.area.contains(at.tile()))
                .and_then(balloon_of),
        })
    }

    fn objects(
        &self,
        place: &Place,
        who: Option<&Character>,
        clock: Duration,
        is_dark: bool,
    ) -> Vec<Object> {
        let is_in_use = self.occupancy(place, who, clock) == Occupancy::InUse;
        let facing = who
            .filter(|who| who.pose.is_seated() && who.at == place.chair.into())
            .map_or(place.desk_is_to_the, |who| who.facing);
        let screen = if is_in_use {
            screen_of(self.shown_situation(), clock)
        } else {
            Screen::Off
        };
        let is_lit = is_dark && is_in_use;
        let lamp = ObjectKind::Lamp {
            is_on: is_lit,
            wall: place.window.side,
        };
        let (cabinet, chair, computer, its_desk) = if self.role == Role::Orchestrator {
            (
                ObjectKind::Credenza,
                ObjectKind::Armchair { facing },
                ObjectKind::Laptop(screen),
                place.chair.next_to(Direction::SouthEast),
            )
        } else {
            (
                ObjectKind::Desk,
                ObjectKind::Chair {
                    facing,
                    role: self.role,
                },
                ObjectKind::Computer(screen),
                place.desk,
            )
        };
        let furniture = [
            (Piece::Desk, cabinet, place.desk),
            (Piece::Chair, chair, place.chair),
            (Piece::Computer, computer, its_desk),
            (Piece::Lamp, lamp, place.lamp),
        ];
        let decorations = decorations_of(self.role, place, is_lit)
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
fn decorations_of(role: Role, place: &Place, is_lit: bool) -> Vec<Object> {
    let facing = match place.window.side {
        Direction::NorthWest => Direction::SouthEast,
        _ => Direction::SouthWest,
    };
    let light = ObjectKind::StandingLight { is_on: is_lit };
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
pub(super) fn draw(all: &[RoomNow], clock: Duration, sky: Sky) -> Scene {
    let mut rooms: Vec<Room> = Vec::new();
    let mut stations = Vec::new();
    let mut windows = Vec::new();
    let mut objects = Vec::new();
    let mut characters = Vec::new();
    // The floor of everybody grows with the one of a new room, and its furniture comes with the last thing of it.
    let (mut built_width, mut built_depth) = (LEAST_WIDTH, LEAST_DEPTH);
    let (mut ready_width, mut ready_depth) = (LEAST_WIDTH, LEAST_DEPTH);
    for room in all {
        let place = place_of(room.role);
        let pieces = room.pieces(clock);
        if Piece::Floor.is_among(pieces) {
            let walls = Piece::Walls.is_among(pieces).then_some(place.area);
            // Nobody uses a free room, so it says nothing about the door that it shares.
            let is_a_free_part = room.situation.is_none() && place.room == RoomKind::Review;
            let is_locked = is_a_free_part || room.is_locked();
            add_to_room(&mut rooms, &place, walls, is_locked);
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
        let who = room.character(&place, clock);
        stations.push(Station {
            role: room.role,
            area: place.area,
            is_highlighted: room.situation == Some(Situation::NeedsYou),
            is_locked: room.is_locked(),
            occupancy: room.occupancy(&place, who.as_ref(), clock),
        });
        objects.extend(room.objects(&place, who.as_ref(), clock, sky.is_dark));
        characters.extend(who);
    }
    let areas_of_all = || stations.iter().map(|station: &Station| station.area);
    let width = areas_of_all()
        .map(GridRect::right)
        .fold(LEAST_WIDTH, i32::max);
    let depth = areas_of_all()
        .map(GridRect::front)
        .fold(LEAST_DEPTH, i32::max);
    let ready_part = floor_of_the_common_area(ready_width, ready_depth);
    objects.extend(furniture(ready_part, sky.is_dark));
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
