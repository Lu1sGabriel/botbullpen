//! What to draw in one frame. This is the contract with who draws: everything is in tiles, and nothing here
//! knows about images or pixels.

use std::sync::Arc;
use std::time::Duration;

use botbullpen::orchestration::Role;

use super::activity::{Activity, Errand};
use super::facts::Situation;
use super::floor_plan::{
    Direction, END_OF_THE_CORNER, GridPoint, GridRect, Place, RoomKind, Tile, Window, corridor,
    place_of,
};
use super::look::{Habit, Look, Pose, balloon_of, screen_of};
use super::sky::Sky;
use super::words::Words;

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// Everything that is drawn is inside of it.
    pub bounds: GridRect,
    /// The floor of the two arms of the corridor.
    pub corridor: [GridRect; 2],
    pub rooms: Vec<Room>,
    /// One for each role of the team, in the order in which they work, and also for who is leaving.
    pub stations: Vec<Station>,
    pub windows: Vec<Window>,
    /// Of two things on the same tile, the last one is on top. For a chair and the person on it, see
    /// [`ObjectKind::is_in_front_of_the_person`].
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Object {
    pub kind: ObjectKind,
    pub tile: Tile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    /// The only one with two tiles: its own and the next one along `y`. Its front is to the
    /// [`SouthEast`](Direction::SouthEast), where the chair is.
    Desk,
    Chair {
        facing: Direction,
    },
    /// On the desk, with the screen to the chair.
    Computer(Screen),
    /// On the desk.
    Lamp {
        is_on: bool,
    },
    Plant,
    Bookshelf,
    Board,
    CoffeeMachine,
}

impl ObjectKind {
    /// Which one is drawn last when a person is on the same tile, which only happens on a chair. The back of a chair
    /// that faces away from the screen is in front of who sits on it, and of any other one it is behind.
    #[must_use]
    pub fn is_in_front_of_the_person(self) -> bool {
        matches!(
            self,
            Self::Chair {
                facing: Direction::NorthWest | Direction::NorthEast
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Screen {
    Off,
    /// Without any movement.
    On,
    /// Lines of code that change: the agent works.
    Lines {
        frame: u8,
    },
    Smoking {
        frame: u8,
    },
}

impl Screen {
    pub const LINES_FRAMES: u8 = 4;
    pub const SMOKE_FRAMES: u8 = 2;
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
                let at = place_of(*to).visitor.into();
                (at, Direction::NorthWest, Pose::WalkingWithSheet, 0)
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
        let chair = ObjectKind::Chair {
            facing: if is_seated {
                look.facing
            } else {
                Direction::NorthWest
            },
        };
        let lamp_tile = place.desk.next_to(Direction::SouthWest);
        let screen = screen_of(self.shown_situation(), clock);
        let furniture = [
            (Piece::Desk, ObjectKind::Desk, place.desk),
            (Piece::Chair, chair, place.chair),
            (Piece::Computer, ObjectKind::Computer(screen), place.desk),
            (Piece::Lamp, ObjectKind::Lamp { is_on: is_dark }, lamp_tile),
        ];
        let decorations = decorations_of(self.role)
            .into_iter()
            .zip(place.decorations)
            .filter_map(|(kind, tile)| Some((Piece::Decorations, kind, tile?)));
        let pieces = self.pieces(clock);
        furniture
            .into_iter()
            .chain(decorations)
            .filter(|(piece, ..)| piece.is_among(pieces))
            .map(|(_, kind, tile)| Object { kind, tile })
            .collect()
    }
}

/// What makes each room different. A reviewer only has a place for the first one. The last one of a room is beside the
/// first one of the next, also when the sets start again, so these two are never the same.
fn decorations_of(role: Role) -> [ObjectKind; 2] {
    use ObjectKind::{Board, Bookshelf, CoffeeMachine, Plant};
    let (sets, number) = match role {
        Role::Orchestrator => return [Board, Plant],
        Role::Implementer(number) => (
            [
                [Bookshelf, Plant],
                [CoffeeMachine, Board],
                [Plant, CoffeeMachine],
            ],
            number,
        ),
        Role::Reviewer(number) => (
            [[CoffeeMachine, Plant], [Bookshelf, Plant], [Plant, Board]],
            number,
        ),
    };
    sets[number.saturating_sub(1) % sets.len()]
}

/// Puts everything together. `clock` is the one of the animations. The caller, who knows it, tells when the next
/// frame is.
pub(super) fn draw(occupants: &[Occupant], clock: Duration, sky: Sky) -> Scene {
    let mut rooms: Vec<Room> = Vec::new();
    let mut stations = Vec::new();
    let mut windows = Vec::new();
    let mut objects = Vec::new();
    let mut characters = Vec::new();
    for occupant in occupants {
        let place = place_of(occupant.role);
        let pieces = occupant.pieces(clock);
        if Piece::Floor.is_among(pieces) {
            let walls = Piece::Walls.is_among(pieces).then_some(place.area);
            add_to_room(&mut rooms, &place, walls, occupant.is_locked());
        }
        if Piece::Walls.is_among(pieces) {
            windows.push(place.window);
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
    let end_of = |edge: fn(GridRect) -> i32| {
        stations
            .iter()
            .map(|station: &Station| edge(station.area))
            // Without reviewers, the rooms end before the corridor does.
            .fold(END_OF_THE_CORNER, i32::max)
    };
    let (width, depth) = (end_of(GridRect::right), end_of(GridRect::front));
    Scene {
        bounds: GridRect {
            x: 0,
            y: 0,
            width,
            depth,
        },
        corridor: corridor(width, depth),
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
