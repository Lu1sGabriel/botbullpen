//! The room that is put together beside the last one, and the one that nobody needs anymore.

use std::time::Duration;

use super::rhythm::PIECE_TIME;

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

    pub(super) fn is_among(self, pieces: u32) -> bool {
        (self as u32) < pieces
    }
}

/// A room without any is ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RoomWork {
    Building { since: Duration },
    TakingApart { since: Duration },
}

impl RoomWork {
    pub(super) fn has_ended(self, clock: Duration) -> bool {
        let (Self::Building { since } | Self::TakingApart { since }) = self;
        since + PIECE_TIME * Piece::COUNT <= clock
    }

    /// How many pieces of the room can be seen.
    pub(super) fn pieces(self, clock: Duration) -> u32 {
        let changed = |since: Duration| {
            let pieces = clock.saturating_sub(since).as_nanos() / PIECE_TIME.as_nanos();
            u32::try_from(pieces).unwrap_or(u32::MAX).saturating_add(1)
        };
        match self {
            Self::Building { since } => changed(since).min(Piece::COUNT),
            Self::TakingApart { since } => Piece::COUNT.saturating_sub(changed(since)),
        }
    }
}
