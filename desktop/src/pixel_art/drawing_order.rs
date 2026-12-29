//! What stands on the floor, and which of it is behind what.
//!
//! One number for the depth is not enough for something long: a table of three tiles is behind who is before its middle
//! and before who is behind its end. So each thing has the part of the floor that it takes, and two of them are compared by
//! the side on which one is of the other.

use super::picture::{PartOfTheChair, PartOfThePerson, Picture};
use super::table_ahead::TableAhead;
use crate::office_life::{Direction, ObjectKind, Tile};
use crate::office_style::OfficeStyle;

/// How many units of the boxes a tile has to each side.
pub(super) const TILE: i32 = 16;

/// A part of the floor, from one side to the other, in the units of the boxes and from the tile `(0, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Footprint {
    pub(super) a: (i32, i32),
    pub(super) b: (i32, i32),
}

impl Footprint {
    /// The same, from the middle of that tile.
    pub(super) fn on(tile: Tile, a: (i32, i32), b: (i32, i32)) -> Self {
        let (x, y) = (tile.x * TILE, tile.y * TILE);
        Self {
            a: (x + a.0, x + a.1),
            b: (y + b.0, y + b.1),
        }
    }

    /// Where the thing really is, which may be less than its tiles or a little more.
    pub(super) fn of(style: OfficeStyle, kind: ObjectKind, tile: Tile) -> Self {
        const WHOLE: (i32, i32) = (-7, 7);
        let on = |a, b| Self::on(tile, a, b);
        match kind {
            // The computer goes with its desk.
            ObjectKind::Desk | ObjectKind::Computer(_) | ObjectKind::Credenza => {
                on(WHOLE, (-7, 23))
            }
            ObjectKind::Kitchenette => on((-7, 40), (-6, 6)),
            ObjectKind::MeetingTable => on((-7, 38), (-8, 9)),
            ObjectKind::StandingBoard => on((-10, 26), (-4, 5)),
            ObjectKind::GameTable => on((-5, 37), (-5, 21)),
            ObjectKind::Planter => on((-4, 5), (-6, 39)),
            ObjectKind::Sofa { facing } => match facing {
                Direction::SouthWest | Direction::NorthEast => on((-7, 23), WHOLE),
                Direction::SouthEast | Direction::NorthWest => on(WHOLE, (-7, 23)),
            },
            ObjectKind::ExecutiveDesk | ObjectKind::Laptop(_) => on((-6, 8), (-7, 22)),
            ObjectKind::Chair { .. }
            | ObjectKind::Armchair { .. }
            | ObjectKind::MeetingChair { .. }
            | ObjectKind::LowTable
            | ObjectKind::Tree
            | ObjectKind::PhoneBooth { .. } => on(WHOLE, WHOLE),
            // The bicycle is long and thin.
            ObjectKind::Curio { facing } if style == OfficeStyle::Startup => match facing {
                Direction::SouthWest | Direction::NorthEast => on((-21, 9), (-5, -1)),
                Direction::SouthEast | Direction::NorthWest => on((-5, -1), (-21, 9)),
            },
            // They hang over everything that is below them.
            ObjectKind::Lamp { wall, .. } => match wall {
                Direction::NorthWest => on((-14, -10), (-16, 16)),
                _ => on((-16, 16), (-14, -10)),
            },
            _ => on((-6, 6), (-6, 6)),
        }
    }

    /// Whether this is on the farther side of the other one. Neither is when they are over each other.
    fn is_behind(self, other: Self) -> bool {
        let is_before = |one: (i32, i32), other: (i32, i32)| one.1 <= other.0;
        let (first, second) = (is_before(self.a, other.a), is_before(self.b, other.b));
        let (other_first, other_second) = (is_before(other.a, self.a), is_before(other.b, self.b));
        (first && !other_second) || (second && !other_first)
    }

    /// The farthest one of its tiles.
    pub(super) fn tile(self) -> Tile {
        Tile {
            x: (self.a.0 + TILE / 2).div_euclid(TILE),
            y: (self.b.0 + TILE / 2).div_euclid(TILE),
        }
    }

    fn distance(self) -> i32 {
        self.a.0 + self.a.1 + self.b.0 + self.b.1
    }
}

/// Which light a picture gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lighting {
    OfTheHour,
    /// The same, with the lamps off.
    OfAnEmptyRoom,
    /// The one of the hour, but weaker: who the user looks for is seen at night too.
    OnPeople,
    /// A floor with a lamp on over it: there is enough light to see its color.
    BelowALamp,
    /// It gives light.
    Full,
}

impl Lighting {
    /// Where nobody is, the lamps are off too. `of_the_room` is the one of the things there that give no light.
    pub(super) fn in_a_room(self, of_the_room: Self) -> Self {
        match self {
            Self::OfTheHour => of_the_room,
            Self::Full if of_the_room == Self::OfAnEmptyRoom => of_the_room,
            other => other,
        }
    }
}

/// Something that stands on the floor, with its pictures from the farthest to the closest one.
#[derive(Debug, Clone)]
pub(super) struct Standing {
    pub(super) footprint: Footprint,
    pub(super) at: (i32, i32),
    pub(super) pictures: Vec<(Picture, Lighting)>,
    pub(super) has_shadow: bool,
}

impl Standing {
    /// Somebody on a chair: the seat covers the legs of who has the back to the screen, and the back of the chair or its
    /// closer arm covers the body.
    pub(super) fn chair_with(
        kind: ObjectKind,
        person: impl Fn(PartOfThePerson) -> Picture,
        light: Option<Picture>,
    ) -> Vec<(Picture, Lighting)> {
        let chair = |part| (Picture::Chair { kind, part }, Lighting::OfTheHour);
        let person = |part| (person(part), Lighting::OnPeople);
        let mut pictures = vec![
            person(PartOfThePerson::BelowTheSeat),
            chair(PartOfTheChair::Below),
            person(PartOfThePerson::Body),
        ];
        pictures.extend(light.map(|light| (light, Lighting::Full)));
        pictures.push(chair(PartOfTheChair::Above));
        pictures
    }

    /// Somebody who sits with the back to the screen at a table, which is over the legs: they and the seat, for before it.
    pub(super) fn legs_on_the_chair(
        kind: ObjectKind,
        person: impl Fn(PartOfThePerson) -> Picture,
    ) -> Vec<(Picture, Lighting)> {
        let seat = Picture::Chair {
            kind,
            part: PartOfTheChair::Below,
        };
        vec![
            (person(PartOfThePerson::BelowTheSeat), Lighting::OnPeople),
            (seat, Lighting::OfTheHour),
            (person(PartOfThePerson::Body), Lighting::OnPeople),
        ]
    }

    /// For after the table: what its top does not cover, because its legs are farther than the lap, and the rest of the body.
    pub(super) fn chair_after_a_table(
        kind: ObjectKind,
        table: TableAhead,
        person: impl Fn(PartOfThePerson) -> Picture,
    ) -> Vec<(Picture, Lighting)> {
        let chair = |part| (Picture::Chair { kind, part }, Lighting::OfTheHour);
        let person = |part| (person(part), Lighting::OnPeople);
        vec![
            person(PartOfThePerson::BelowTheSeatBefore(table)),
            chair(PartOfTheChair::BelowBefore(table)),
            person(PartOfThePerson::BodyBefore(table)),
            person(PartOfThePerson::OverATable),
            chair(PartOfTheChair::Above),
        ]
    }
}

/// From the farthest one to the closest one. It takes the square of how many there are, which is some hundreds of
/// comparisons for a small team, and who draws keeps the result while nothing moves.
pub(super) fn from_back_to_front(things: Vec<Standing>) -> Vec<Standing> {
    let footprints: Vec<Footprint> = things.iter().map(|thing| thing.footprint).collect();
    // How many of the ones behind each thing are still not drawn.
    let mut waits: Vec<usize> = footprints
        .iter()
        .map(|one| {
            let behind = footprints.iter().filter(|other| other.is_behind(*one));
            behind.count()
        })
        .collect();
    let mut left: Vec<Option<Standing>> = things.into_iter().map(Some).collect();
    let mut ordered = Vec::with_capacity(left.len());
    // Three things that are each behind the next one have no right order, and then the farthest goes first. Equal ones keep
    // their order.
    while let Some(next) = (0..left.len())
        .filter(|index| left[*index].is_some())
        .min_by_key(|index| (waits[*index], footprints[*index].distance()))
    {
        ordered.extend(left[next].take());
        for (wait, other) in waits.iter_mut().zip(&footprints) {
            if footprints[next].is_behind(*other) {
                *wait = wait.saturating_sub(1);
            }
        }
    }
    ordered
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing(a: (i32, i32), b: (i32, i32), number: u8) -> Standing {
        Standing {
            footprint: Footprint { a, b },
            at: (0, 0),
            pictures: vec![(
                Picture::Foundation {
                    side: Direction::SouthEast,
                    tiles: number,
                },
                Lighting::Full,
            )],
            has_shadow: false,
        }
    }

    fn order_of(things: Vec<Standing>) -> Vec<u8> {
        from_back_to_front(things)
            .iter()
            .map(|thing| match thing.pictures[0].0 {
                Picture::Foundation { tiles, .. } => tiles,
                _ => 0,
            })
            .collect()
    }

    /// With one number for the depth, the one behind the far end is drawn over the table.
    #[test]
    fn a_long_table_is_between_who_is_on_each_side_of_it() {
        let table = || standing((-7, 38), (-8, 9), 2);
        let behind_its_end = || standing((28, 36), (-20, -12), 1);
        let before_its_start = || standing((-4, 4), (12, 20), 3);
        for things in [
            vec![table(), behind_its_end(), before_its_start()],
            vec![before_its_start(), behind_its_end(), table()],
        ] {
            assert_eq!(order_of(things), [1, 2, 3]);
        }
    }

    #[test]
    fn things_in_the_same_place_keep_their_order() {
        let chair = standing((-7, 7), (-7, 7), 1);
        let who_gets_up = standing((-4, 4), (-4, 4), 2);
        assert_eq!(order_of(vec![chair, who_gets_up]), [1, 2]);
    }

    #[test]
    fn nothing_is_lost_when_no_order_is_right() {
        // Each one is behind the next, like the corners of a folded box.
        let things = vec![
            standing((0, 30), (0, 10), 1),
            standing((20, 30), (-30, 0), 2),
            standing((-10, 20), (-40, -20), 3),
        ];
        let mut all = order_of(things);
        all.sort_unstable();
        assert_eq!(all, [1, 2, 3]);
    }
}
