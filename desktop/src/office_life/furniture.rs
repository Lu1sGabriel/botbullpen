//! The things that stand in the office or hang on its walls: which tiles they take, and to which side they look.
//!
//! What a thing looks like is not here: an office of another style has another arcade, in the same place and turned to the
//! same side.

use botbullpen::orchestration::Role;

use super::floor_plan::{Direction, GridRect, Tile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Object {
    pub kind: ObjectKind,
    /// The farthest one, when it takes more than one.
    pub tile: Tile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    Desk,
    /// The one of a desk. Whoever works there may have chosen its color.
    Chair {
        facing: Direction,
        role: Role,
    },
    /// The one of the orchestrator, with a higher back.
    Armchair {
        facing: Direction,
    },
    /// Between the chair of the orchestrator and who comes to talk.
    ExecutiveDesk,
    /// The computer of the orchestrator, on that desk: low, for nothing to be before the face of who sits there.
    Laptop(Screen),
    /// A low cabinet along the left wall of the orchestrator.
    Credenza,
    /// Something on the floor of the orchestrator, to smile about.
    Keepsake,
    /// On the right wall of the orchestrator, in a frame.
    PieceOfHonour,
    /// On the desk, with the screen to the chair.
    Computer(Screen),
    /// It hangs from an arm on that wall, over everything.
    Lamp {
        is_on: bool,
        wall: Direction,
    },
    /// On the left wall of the orchestrator.
    TaskBoard,
    /// Something on the right wall. The number tells which one.
    WallPiece(u8),
    Plant,
    /// Shelves, or drawers.
    Storage {
        facing: Direction,
    },
    StandingLight {
        is_on: bool,
    },
    WaterCooler,
    /// A counter with a coffee machine.
    Kitchenette,
    MeetingTable,
    MeetingChair {
        facing: Direction,
        number: u8,
    },
    StandingBoard,
    Sofa {
        facing: Direction,
    },
    SoftSeat(u8),
    /// A low one, for the sofa. Of a studio of games it is a machine for two.
    LowTable,
    /// Low plants in a line.
    Planter,
    /// For two or four who stand around it: tennis, billiards or another one.
    GameTable,
    /// For a cup of coffee, with a chair on each side.
    RoundTable,
    /// In a pot, higher than everybody.
    Tree,
    /// To talk without disturbing anybody.
    PhoneBooth {
        facing: Direction,
    },
    /// What only an office of that style has: a bicycle, a printer or an arcade.
    Curio {
        facing: Direction,
    },
}

impl ObjectKind {
    /// Where a person has to be to use it. `None` is something that is the same from every side.
    ///
    /// The tile there is always free and can be reached, except of a desk and of a chair, which look to each other. What
    /// is on a wall looks into the room.
    #[must_use]
    pub fn front(self) -> Option<Direction> {
        match self {
            Self::Desk | Self::Computer(_) | Self::TaskBoard | Self::Credenza => {
                Some(Direction::SouthEast)
            }
            Self::WallPiece(_)
            | Self::PieceOfHonour
            | Self::WaterCooler
            | Self::Kitchenette
            | Self::StandingBoard => Some(Direction::SouthWest),
            Self::LowTable | Self::ExecutiveDesk | Self::Laptop(_) => Some(Direction::NorthWest),
            Self::Chair { facing, .. }
            | Self::Armchair { facing }
            | Self::Storage { facing }
            | Self::MeetingChair { facing, .. }
            | Self::Sofa { facing }
            | Self::PhoneBooth { facing }
            | Self::Curio { facing } => Some(facing),
            Self::Lamp { .. }
            | Self::Plant
            | Self::StandingLight { .. }
            | Self::MeetingTable
            | Self::SoftSeat(_)
            | Self::GameTable
            | Self::RoundTable
            | Self::Tree
            | Self::Keepsake
            | Self::Planter => None,
        }
    }

    /// Whether it hangs on a wall, and so its tile is still free.
    #[must_use]
    pub fn is_on_a_wall(self) -> bool {
        matches!(
            self,
            Self::Lamp { .. } | Self::TaskBoard | Self::WallPiece(_) | Self::PieceOfHonour
        )
    }

    /// The tiles that it takes when its farthest one is that one.
    #[must_use]
    pub fn tiles_from(self, Tile { x, y }: Tile) -> GridRect {
        let (width, depth) = match self {
            Self::Desk
            | Self::Computer(_)
            | Self::ExecutiveDesk
            | Self::Laptop(_)
            | Self::Credenza => (1, 2),
            Self::Kitchenette | Self::MeetingTable => (3, 1),
            Self::StandingBoard => (2, 1),
            Self::Sofa { facing } => match facing {
                Direction::SouthWest | Direction::NorthEast => (2, 1),
                Direction::SouthEast | Direction::NorthWest => (1, 2),
            },
            Self::GameTable => (3, 2),
            Self::Planter => (1, 3),
            _ => (1, 1),
        };
        GridRect { x, y, width, depth }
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
