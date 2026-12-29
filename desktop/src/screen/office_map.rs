//! Where the office is inside of its space: how large a pixel of the art is, and the place of each name plate, of each
//! person and of the buttons that add one more.
//!
//! Everything here is in points of egui, from the upper left corner of the whole office, which may be larger than the
//! space and then scrolls. Nothing is drawn, so the tests look at the offices of every size.
//!
//! The plates are over the walls at the back, like signs on a roof: there is only sky there, so they cover no face, no
//! screen and no balloon. Each one has a column of its own on the screen, which goes from its plate down to its desk.
//! The columns never touch each other, and that is why no plate can be over another one, however high it gets.

use bevy_egui::egui::{Pos2, Rect, Vec2, pos2, vec2};
use botbullpen::orchestration::Role;

use crate::office_life::{GridPoint, GridRect, Scene, Station};
use crate::pixel_art::{FOUNDATION_HEIGHT, PAIR, TILE_HEIGHT, TILE_WIDTH, place_on_the_screen};

/// Around the whole office.
const MARGIN: f32 = 5.0;
/// Of the plate of a free room, which adds a person.
pub(super) const HEIGHT_OF_A_FREE_PLATE: f32 = 46.0;

/// Half of the width of a column, in pairs of pixels of the art. The desks of two reviewers are 64 pairs from each other,
/// and the ones of two implementers 80.
const HALF_COLUMN_OF_A_REVIEWER: i32 = 31;
const HALF_COLUMN_OF_A_ROOM: i32 = 38;
/// How far the middle of a column is from the farthest tile of its station, for the desk and who waits to be inside.
const MIDDLE_OF_A_REVIEWER: i32 = 8;
const MIDDLE_OF_A_ROOM: i32 = 16;
/// From the farthest tile of a station to below its chair.
const DEPTH_OF_A_COLUMN: i32 = 30;
/// The highest line of the walls at the back is this high over the tile `(0, 0)`, and comes down with half of the way to
/// each side.
const TOP_OF_THE_WALLS: i32 = 68;
/// The wall is that plain above its windows, so a plate can cover it.
const PLAIN_TOP_OF_A_WALL: i32 = 4;
/// How far the walls go out of the tiles.
const OUTSIDE: i32 = 4;

/// How large a pair of pixels of the art is. Every place and size of this file is counted in pairs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PixelSize {
    /// In pixels of the monitor. It is a whole number, or some pairs would be larger than others.
    pub(super) physical: u32,
    /// The same, in points of egui.
    pub(super) points: f32,
}

impl PixelSize {
    /// With less than this the columns would be too narrow for the texts of a plate.
    const LEAST_POINTS: f32 = 2.0;

    fn of(physical: u32, pixels_per_point: f32) -> Self {
        #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
        let points = physical as f32 / pixels_per_point;
        Self { physical, points }
    }

    /// Whether the camera sees the office as it is on the monitor. Or else each pixel of the art gets one pixel of the
    /// monitor and a half, or two and a half, and the office has to be enlarged.
    ///
    /// Smaller than a pair, there is nothing to enlarge: both pixels of a pair have the same color, and one pixel of the
    /// monitor shows it.
    pub(super) fn is_drawn_directly(self) -> bool {
        let pair = PAIR.unsigned_abs();
        self.physical < pair || self.physical.is_multiple_of(pair)
    }

    /// The least that the office may move, in points. Between two pixels of the monitor every line of the art would be
    /// blurred. An enlarged office moves by whole pairs: some pixels of the monitor have a part of two pixels of the art,
    /// and on another place of the grid they would change in each step.
    pub(super) fn step(self) -> f32 {
        if self.is_drawn_directly() {
            #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
            let pixels = self.physical as f32;
            self.points / pixels
        } else {
            self.points
        }
    }

    /// The first whole pixel of the monitor in that place, from the corner of the window.
    pub(super) fn first_pixel_of(self, place: Rect) -> Vec2 {
        #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
        let pixels_per_point = self.physical as f32 / self.points;
        (place.min.to_vec2() * pixels_per_point).floor()
    }

    /// The largest one with which the whole office is seen, or else the smallest one that can be read, and then the
    /// office scrolls. `size_with` tells how much space the office needs.
    pub(super) fn that_fits(
        space: Vec2,
        pixels_per_point: f32,
        size_with: impl Fn(Self) -> Vec2,
    ) -> Self {
        /// More than any monitor has space for.
        const MOST: u32 = 16;
        let all = (1..=MOST).map(|physical| Self::of(physical, pixels_per_point));
        let mut readable = all.skip_while(|pixel| pixel.points < Self::LEAST_POINTS - 0.001);
        let smallest = readable
            .next()
            .unwrap_or_else(|| Self::of(MOST, pixels_per_point));
        readable
            .take_while(|pixel| {
                let size = size_with(*pixel);
                size.x <= space.x && size.y <= space.y
            })
            .last()
            .unwrap_or(smallest)
    }
}

/// Where one person is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PersonPlace {
    pub(super) role: Role,
    pub(super) plate: Rect,
    /// The plate and the desk below it: what is clicked, and what has to be seen of somebody.
    pub(super) column: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct OfficeMap {
    pub(super) size: Vec2,
    /// The center of the tile `(0, 0)`, for the pictures.
    pub(super) origin: Pos2,
    /// The rooms of the team, in the order in which they work, whether somebody is there or not.
    pub(super) people: Vec<PersonPlace>,
    /// One on each side.
    pub(super) free_rooms: Vec<FreeRoom>,
}

/// The room of the next one who joins the team.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FreeRoom {
    /// The one that who gets the room will have.
    pub(super) role: Role,
    pub(super) button: Rect,
}

impl OfficeMap {
    /// `height_of_plate` is in points, because the letters do not grow with the art.
    pub(super) fn of(
        scene: &Scene,
        pixel: PixelSize,
        height_of_plate: impl Fn(Role) -> f32,
    ) -> Self {
        let points = pixel.points;
        // First from the tile (0, 0), and then moved so that nothing is before the corner.
        let people: Vec<PersonPlace> = scene
            .stations
            .iter()
            .filter(|station| station.occupancy.is_taken())
            .map(|station| person_place(station, points, height_of_plate(station.role)))
            .collect();
        let floor = scaled(floor_of(scene.bounds), points);
        // After it there may be one that is taken apart.
        let first_free = |is_of_the_side: fn(Role) -> bool| {
            let mut free = scene
                .stations
                .iter()
                .filter(|station| !station.occupancy.is_taken());
            free.find(|station| is_of_the_side(station.role))
        };
        let free_rooms: Vec<FreeRoom> = [
            first_free(|role| matches!(role, Role::Implementer(_))),
            first_free(|role| matches!(role, Role::Reviewer(_))),
        ]
        .into_iter()
        .flatten()
        .map(|station| FreeRoom {
            role: station.role,
            button: person_place(station, points, HEIGHT_OF_A_FREE_PLATE).plate,
        })
        .collect();

        let all = people
            .iter()
            .map(|person| person.column)
            .chain(free_rooms.iter().map(|room| room.button))
            .chain([floor])
            .fold(Rect::NOTHING, Rect::union)
            .expand(MARGIN);
        let to_the_corner = -all.min.to_vec2();
        Self {
            size: all.size(),
            origin: Pos2::ZERO + to_the_corner,
            people: people
                .into_iter()
                .map(|person| person.translate(to_the_corner))
                .collect(),
            free_rooms: free_rooms
                .into_iter()
                .map(|room| room.translate(to_the_corner))
                .collect(),
        }
    }

    /// The same, somewhere else.
    pub(super) fn translate(self, by: Vec2) -> Self {
        Self {
            size: self.size,
            origin: self.origin + by,
            people: self
                .people
                .into_iter()
                .map(|person| person.translate(by))
                .collect(),
            free_rooms: self
                .free_rooms
                .into_iter()
                .map(|room| room.translate(by))
                .collect(),
        }
    }

    /// How high the walls at the back are at that place across the screen.
    pub(super) fn top_of_the_wall(&self, x: f32, pixel: PixelSize) -> f32 {
        let highest = scaled_length(TOP_OF_THE_WALLS, pixel.points);
        self.origin.y - highest + (x - self.origin.x).abs() / 2.0
    }

    pub(super) fn place_of(&self, role: Role) -> Option<&PersonPlace> {
        self.people.iter().find(|person| person.role == role)
    }
}

impl FreeRoom {
    fn translate(self, by: Vec2) -> Self {
        Self {
            role: self.role,
            button: self.button.translate(by),
        }
    }
}

impl PersonPlace {
    fn translate(self, by: Vec2) -> Self {
        Self {
            role: self.role,
            plate: self.plate.translate(by),
            column: self.column.translate(by),
        }
    }
}

fn person_place(station: &Station, points: f32, height_of_plate: f32) -> PersonPlace {
    let GridRect { x, y, .. } = station.area;
    let (corner_x, corner_y) = place_on_the_screen(GridPoint {
        x: f64::from(x),
        y: f64::from(y),
    });
    let (from_the_corner_tile, half) = middle_and_half_of_a_column(station.role);
    let middle = corner_x + from_the_corner_tile;
    let (left, right) = (middle - half, middle + half);
    // Where the wall is the highest between the two.
    let from_the_corner = if left <= 0 && right >= 0 {
        0
    } else {
        left.abs().min(right.abs())
    };
    let bottom = from_the_corner / 2 - TOP_OF_THE_WALLS + PLAIN_TOP_OF_A_WALL;
    let below_the_plate = scaled([left, bottom, right, corner_y + DEPTH_OF_A_COLUMN], points);
    let plate = Rect::from_min_max(
        below_the_plate.min - vec2(0.0, height_of_plate),
        below_the_plate.right_top(),
    );
    PersonPlace {
        role: station.role,
        plate,
        column: plate.union(below_the_plate),
    }
}

fn middle_and_half_of_a_column(role: Role) -> (i32, i32) {
    if matches!(role, Role::Reviewer(_)) {
        (MIDDLE_OF_A_REVIEWER, HALF_COLUMN_OF_A_REVIEWER)
    } else {
        (MIDDLE_OF_A_ROOM, HALF_COLUMN_OF_A_ROOM)
    }
}

/// How far the floor and the walls go, from the tile `(0, 0)`, in pairs of pixels of the art: left, top, right and
/// bottom.
pub(super) fn floor_of(bounds: GridRect) -> [i32; 4] {
    let (right, front) = (bounds.right(), bounds.front());
    [
        -front * TILE_WIDTH / 2 - OUTSIDE,
        -TOP_OF_THE_WALLS,
        right * TILE_WIDTH / 2 + OUTSIDE,
        // The closest corner of the last tile, and the side of the building below it.
        (right + front - 1) * TILE_HEIGHT / 2 + FOUNDATION_HEIGHT,
    ]
}

fn scaled([left, top, right, bottom]: [i32; 4], points: f32) -> Rect {
    Rect::from_min_max(
        pos2(scaled_length(left, points), scaled_length(top, points)),
        pos2(scaled_length(right, points), scaled_length(bottom, points)),
    )
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a place in the office is far from the limits"
)]
fn scaled_length(length: i32, points: f32) -> f32 {
    length as f32 * points
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use jiff::civil::time;

    use super::*;
    use crate::office_life::{Moment, Occupancy, OfficeFacts, OfficeLife, Situation};
    use crate::office_style::OfficeStyle;
    use crate::pixel_art::{Picture, PlacedPicture, height_of_head, office_pictures};

    const HIGH_PLATE: f32 = 130.0;

    fn facts(implementers: usize, reviewers: usize, situation: Situation) -> OfficeFacts {
        OfficeFacts {
            orchestrator: situation,
            implementers: vec![situation; implementers],
            reviewers: vec![situation; reviewers],
            is_running: false,
            outcome: None,
            rejected_by: Vec::new(),
            may_be_corrected: false,
            has_less_movement: false,
            has_balloons: true,
        }
    }

    fn scene(facts: OfficeFacts) -> Scene {
        let moment = Moment {
            now: Instant::now(),
            time_of_day: time(12, 0, 0, 0),
            is_minimized: false,
            is_stopped_for_now: false,
        };
        OfficeLife::default().update(facts, &moment)
    }

    /// Up to what the settings can have in practice. They have no limit.
    fn teams() -> impl Iterator<Item = (usize, usize)> {
        (1..=12).flat_map(|implementers| (1..=12).map(move |reviewers| (implementers, reviewers)))
    }

    fn scales() -> [PixelSize; 4] {
        [(2, 1.0), (3, 1.25), (3, 1.5), (4, 1.0)]
            .map(|(physical, zoom)| PixelSize::of(physical, zoom))
    }

    #[expect(clippy::cast_precision_loss, reason = "it is a small number")]
    fn place_of_picture(map: &OfficeMap, placed: &PlacedPicture, points: f32) -> Rect {
        let image = placed.picture.paint(OfficeStyle::default()).unwrap();
        let (x, y) = image.corner_at(placed.at);
        let (width, height) = image.size();
        let corners = [x, y, x + width.cast_signed(), y + height.cast_signed()];
        scaled(corners, points / PAIR as f32).translate(map.origin.to_vec2())
    }

    #[test]
    fn no_plate_or_button_is_over_another_one() {
        for (implementers, reviewers) in teams() {
            let scene = scene(facts(implementers, reviewers, Situation::Waiting));
            for pixel in scales() {
                let map = OfficeMap::of(&scene, pixel, |_| HIGH_PLATE);
                assert_eq!(map.people.len(), 1 + implementers + reviewers);
                let buttons = map.free_rooms.iter().map(|room| room.button);
                let places = map.people.iter().map(|person| person.column);
                let all: Vec<Rect> = places.chain(buttons).collect();
                let whole = Rect::from_min_size(Pos2::ZERO, map.size);
                for (index, one) in all.iter().enumerate() {
                    assert!(whole.contains_rect(*one), "{one} is out of {whole}");
                    for other in &all[..index] {
                        assert!(
                            !one.intersects(*other),
                            "{implementers}+{reviewers}, {pixel:?}: {one} and {other}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn no_plate_covers_a_face_or_a_balloon() {
        use Situation::{
            Failed, Finished, NeedsYou, OutOfUsage, OutOfWeeklyUsage, Reading, Stopped, Waiting,
            Working,
        };
        for situation in [
            Waiting,
            Working,
            Reading,
            NeedsYou,
            Finished,
            Failed,
            Stopped,
            OutOfUsage,
            OutOfWeeklyUsage,
        ] {
            let scene = scene(facts(3, 3, situation));
            let pixel = PixelSize::of(2, 1.0);
            let map = OfficeMap::of(&scene, pixel, |_| HIGH_PLATE);
            let mut covered = Vec::new();
            for placed in office_pictures(&scene, OfficeStyle::default()) {
                if let Picture::Balloon(_) = placed.picture {
                    covered.push(place_of_picture(&map, &placed, pixel.points));
                }
            }
            for character in &scene.characters {
                let (x, y) = place_on_the_screen(character.at);
                let top = y - height_of_head(character.pose);
                let head = scaled([x - 10, top, x + 10, top + 20], pixel.points);
                covered.push(head.translate(map.origin.to_vec2()));
            }
            for person in &map.people {
                for place in &covered {
                    assert!(
                        !person.plate.intersects(*place),
                        "{situation:?}: {person:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_column_of_somebody_has_the_desk_and_who_waits() {
        for situation in [Situation::Waiting, Situation::Working] {
            let scene = scene(facts(4, 4, situation));
            let pixel = PixelSize::of(2, 1.0);
            let map = OfficeMap::of(&scene, pixel, |_| HIGH_PLATE);
            for character in &scene.characters {
                let (x, y) = place_on_the_screen(character.at);
                let place = scaled([x, y - 12, x, y - 12], pixel.points).min + map.origin.to_vec2();
                let person = map.place_of(character.role).unwrap();
                assert!(person.column.contains(place), "{character:?}, {person:?}");
                assert!(!character.pose.is_walking());
            }
        }
    }

    #[test]
    fn each_side_has_the_button_over_its_first_free_room() {
        for (implementers, reviewers) in teams() {
            let scene = scene(facts(implementers, reviewers, Situation::Waiting));
            let map = OfficeMap::of(&scene, PixelSize::of(2, 1.0), |_| HIGH_PLATE);
            let roles: Vec<Role> = map.free_rooms.iter().map(|room| room.role).collect();
            let next = [
                Role::Implementer(implementers + 1),
                Role::Reviewer(reviewers + 1),
            ];
            assert_eq!(roles, next);
        }
    }

    /// The person is still on the way out, and the room is of nobody.
    #[test]
    fn who_left_the_team_has_no_place() {
        let mut life = OfficeLife::default();
        let start = Instant::now();
        let mut frame = |facts, milliseconds| {
            life.update(
                facts,
                &Moment {
                    now: start + Duration::from_millis(milliseconds),
                    time_of_day: time(12, 0, 0, 0),
                    is_minimized: false,
                    is_stopped_for_now: false,
                },
            )
        };
        frame(facts(2, 1, Situation::Finished), 0);
        let scene = frame(facts(1, 1, Situation::Finished), 10);
        assert!(
            scene
                .characters
                .iter()
                .any(|who| who.role == Role::Implementer(2))
        );
        assert_eq!(scene.stations.len(), 6);
        let taken = scene.stations.iter().filter(|one| one.occupancy.is_taken());
        assert_eq!(taken.count(), 3);
        assert_eq!(scene.stations[2].occupancy, Occupancy::Free);
        let map = OfficeMap::of(&scene, PixelSize::of(2, 1.0), |_| HIGH_PLATE);
        assert_eq!(map.people.len(), 3);
        assert_eq!(map.place_of(Role::Implementer(2)), None);
        assert_eq!(map.free_rooms[0].role, Role::Implementer(2));
    }

    #[test]
    fn every_pixel_of_the_art_is_a_whole_number_of_pixels_of_the_monitor() {
        let size_with = |pixel: PixelSize| vec2(400.0, 300.0) * pixel.points;
        for (zoom, space, expected) in [
            (1.0, vec2(1024.0, 480.0), 2),
            (1.0, vec2(300.0, 200.0), 2),
            (1.0, vec2(1300.0, 950.0), 3),
            // At 125% and 150% of Windows.
            (1.25, vec2(1024.0, 480.0), 3),
            (1.5, vec2(1024.0, 480.0), 3),
            (1.75, vec2(1024.0, 480.0), 4),
            (2.0, vec2(1024.0, 480.0), 4),
            (2.0, vec2(1920.0, 1000.0), 6),
        ] {
            let pixel = PixelSize::that_fits(space, zoom, size_with);
            assert_eq!(pixel.physical, expected, "{zoom}, {space}");
            assert!(pixel.points >= PixelSize::LEAST_POINTS);
        }
    }
}
