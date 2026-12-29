//! Somebody at a table with the back to who looks at the screen: the top of the table is over the knees, and its legs are
//! farther than the lap and the chair.
//!
//! The table is one picture, and it is drawn over who sits there. Then what the top does not cover is drawn again. Up to
//! where the top goes is a straight line on the screen, or one row for a small round table.

use super::{PAIR, PixelImage};
use crate::office_life::{Direction, Object, ObjectKind, Tile};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TableAhead {
    Meeting,
    /// The last tile of a meeting table. Its corner is cut, and more is seen there.
    EndOfMeeting,
    Round,
    Executive,
}

impl TableAhead {
    /// `None` for what is not a table, or is not on that tile.
    pub(super) fn on(tile: Tile, object: &Object) -> Option<Self> {
        let tiles = object.kind.tiles_from(object.tile);
        if !tiles.contains(tile) {
            return None;
        }
        match object.kind {
            ObjectKind::MeetingTable if tile.x == tiles.x + tiles.width - 1 => {
                Some(Self::EndOfMeeting)
            }
            ObjectKind::MeetingTable => Some(Self::Meeting),
            ObjectKind::RoundTable => Some(Self::Round),
            ObjectKind::ExecutiveDesk => Some(Self::Executive),
            _ => None,
        }
    }

    /// The last row of the top in that column, with the line around it. In pairs, from the middle of the tile of the chair.
    fn end_of_the_top(self, facing: Direction, column: i32) -> i32 {
        // The edge of the table goes down to the right, or to the left.
        let along = match facing {
            Direction::NorthEast | Direction::SouthWest => (column - 1).div_euclid(2),
            Direction::NorthWest | Direction::SouthEast => (-column).div_euclid(2),
        };
        // How far the edge is from the middle of the chair, and how high it is over the floor.
        match self {
            Self::Meeting => along - 2 - 12,
            Self::EndOfMeeting => match column {
                ..6 => along - 2 - 12,
                6..12 => -14,
                // The other edge goes up again.
                12.. => (12 - column).div_euclid(2) - 12,
            },
            Self::Executive => along - 8 - 12,
            Self::Round => -14,
        }
    }

    /// Only what is closer than the table, of somebody or of a chair that looks to there.
    pub(super) fn what_is_before(self, facing: Direction, mut image: PixelImage) -> PixelImage {
        let pixels_of_a_pair = PAIR / image.enlarged.cast_signed();
        let (left, top) = image.anchor;
        let width = image.width.max(1).cast_signed();
        let (pixels, _) = image.rgba.as_chunks_mut::<4>();
        for (index, pixel) in (0..).zip(pixels) {
            let column = (index % width - left).div_euclid(pixels_of_a_pair);
            let row = (index / width - top).div_euclid(pixels_of_a_pair);
            if row <= self.end_of_the_top(facing, column) {
                *pixel = [0; 4];
            }
        }
        image
    }
}
