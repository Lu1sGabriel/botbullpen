//! Somebody at a table with the back to who looks at the screen: the top of the table is over the knees, and its legs are
//! farther than the lap and the chair.
//!
//! The table is one picture, and it is drawn over who sits there. Then what the top does not cover is drawn again. Each
//! table says where its top ends.

use super::PixelImage;
use super::executive_furniture::end_of_the_executive_desk;
use super::shapes::on_screen;
use super::tables::{end_of_the_long_table, end_of_the_round_table};
use crate::office_life::{Direction, Object, ObjectKind, Tile};

/// How many pixels of the art a tile has along each one of its sides.
const TILE: i32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TableAhead {
    top: Top,
    /// Which one of the tiles of the table is before the chair, from its farthest one.
    tile: (i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Top {
    Long,
    Round,
    Executive,
}

impl TableAhead {
    /// `None` for what is not a table, or is not on that tile.
    pub(super) fn on(tile: Tile, object: &Object) -> Option<Self> {
        let top = match object.kind {
            ObjectKind::MeetingTable => Top::Long,
            ObjectKind::RoundTable => Top::Round,
            ObjectKind::ExecutiveDesk => Top::Executive,
            _ => return None,
        };
        let is_there = object.kind.tiles_from(object.tile).contains(tile);
        is_there.then_some(Self {
            top,
            tile: (tile.x - object.tile.x, tile.y - object.tile.y),
        })
    }

    /// Only what is closer than the table, of somebody or of a chair that looks to there.
    pub(super) fn what_is_before(self, facing: Direction, mut image: PixelImage) -> PixelImage {
        let end_of_the_top = match self.top {
            Top::Long => end_of_the_long_table,
            Top::Round => end_of_the_round_table,
            Top::Executive => end_of_the_executive_desk,
        };
        let (a, b) = match facing {
            Direction::NorthWest => (self.tile.0 + 1, self.tile.1),
            Direction::NorthEast => (self.tile.0, self.tile.1 + 1),
            Direction::SouthEast => (self.tile.0 - 1, self.tile.1),
            Direction::SouthWest => (self.tile.0, self.tile.1 - 1),
        };
        let chair = on_screen(a * TILE, b * TILE, 0);
        let (left, top) = image.anchor;
        let width = image.width.max(1).cast_signed();
        let (pixels, _) = image.rgba.as_chunks_mut::<4>();
        for (index, pixel) in (0..).zip(pixels) {
            let (x, y) = (index % width - left, index / width - top);
            if chair.1 + y <= end_of_the_top(chair.0 + x) {
                *pixel = [0; 4];
            }
        }
        image
    }
}
