//! Everything that can be asked for, side by side.

use botbullpen::orchestration::Role;
use botbullpen_desktop::office_life::{Balloon, Direction, ObjectKind, Pose, RoomKind, Screen};
use botbullpen_desktop::office_style::OfficeStyle;
use botbullpen_desktop::pixel_art::{
    Carpet, EndOfALowWall, Ground, PartOfTheChair, PartOfThePerson, Picture, PixelImage, RoomLook,
    Thing, VARIED_PEOPLE, height_of_head, style_sample, varied_person,
};

use crate::stage::{FULL_LIGHT, Stage};

/// A desk is one tile from its chair: before the wall behind everything, or before who looks at the screen.
const FROM_CHAIR_TO_DESK: (i32, i32) = (16, 8);

fn put_image(stage: &mut Stage, image: &PixelImage, at: (i32, i32)) {
    stage.draw(image, at, FULL_LIGHT, 1.0);
}

/// The contact sheet of one style.
struct Sheet {
    stage: Stage,
    style: OfficeStyle,
}

impl Sheet {
    fn new(style: OfficeStyle, width: i32, height: i32) -> Self {
        Self {
            stage: Stage::of_the_art(width, height),
            style,
        }
    }

    fn put(&mut self, picture: Picture, at: (i32, i32)) {
        if let Some(image) = picture.paint(self.style) {
            put_image(&mut self.stage, &image, at);
        }
    }

    fn put_thing(&mut self, thing: Thing, at: (i32, i32)) {
        self.put(Picture::Thing(thing), at);
        self.put(Picture::LightOf(thing), at);
    }

    fn put_object(&mut self, kind: ObjectKind, look: u8, at: (i32, i32)) {
        self.put_thing(Thing::Object { kind, look }, at);
    }

    /// Three tiles on each side, with that place in the middle.
    fn put_floor(&mut self, (x, y): (i32, i32)) {
        let floor = Picture::Floor {
            ground: Ground::Room,
            size: (3, 3),
            phase: (0, 0),
        };
        self.put(floor, (x, y - 2 * FROM_CHAIR_TO_DESK.1));
    }

    /// The same around a chair, with the shadow of the desk and the one of the chair.
    fn put_floor_of_a_desk(&mut self, (x, y): (i32, i32)) {
        self.put_floor((x, y));
        let (right, down) = FROM_CHAIR_TO_DESK;
        for (depth, at) in [(24, (x - right, y - down)), (8, (x, y))] {
            let shadow = Picture::Shadow {
                a: (-7, 11),
                b: (-7, depth),
            };
            self.put(shadow, at);
        }
    }

    /// With the desk, the computer and the chair that this pose has in the office.
    fn put_pose(&mut self, role: Role, pose: Pose, frame: u8, (x, y): (i32, i32)) {
        let is_the_boss = role == Role::Orchestrator;
        let facing = match pose {
            Pose::Typing | Pose::Sleeping if is_the_boss => Direction::SouthEast,
            _ => pose.directions()[0],
        };
        let part = |part| Picture::Person {
            role,
            pose,
            facing,
            frame,
            part,
        };
        if pose.is_seated() {
            let screen = match pose {
                Pose::Typing => Screen::Lines { frame: frame * 3 },
                Pose::Reading | Pose::Resting => Screen::On,
                Pose::HoldingHead => Screen::Smoking { frame },
                _ => Screen::Off,
            };
            let (right, down) = FROM_CHAIR_TO_DESK;
            let kind = if is_the_boss {
                ObjectKind::Armchair { facing }
            } else {
                let desk = (x - right, y - down);
                self.put_object(ObjectKind::Desk, 0, desk);
                self.put_object(ObjectKind::Computer(screen), 0, desk);
                ObjectKind::Chair { facing, role }
            };
            let chair = |part| Picture::Chair { kind, part };
            for picture in [
                part(PartOfThePerson::BelowTheSeat),
                chair(PartOfTheChair::Below),
                part(PartOfThePerson::Body),
                chair(PartOfTheChair::Above),
            ] {
                self.put(picture, (x, y));
            }
            if is_the_boss {
                let desk = (x + right, y + down);
                self.put_object(ObjectKind::ExecutiveDesk, 0, desk);
                self.put_object(ObjectKind::Laptop(screen), 0, desk);
            }
        } else {
            self.put(part(PartOfThePerson::Body), (x, y));
        }
        let balloon = match pose {
            Pose::RaisingHand => Balloon::Exclamation,
            Pose::HoldingHead => Balloon::Cross,
            Pose::Sleeping => Balloon::Sleep,
            _ => return,
        };
        self.put(Picture::Balloon(balloon), (x, y - height_of_head(pose)));
    }
}

/// Without the furniture.
fn put_body(
    stage: &mut Stage,
    (role, pose, facing, frame): (Role, Pose, Direction, u8),
    at: (i32, i32),
) {
    let picture = Picture::Person {
        role,
        pose,
        facing,
        frame,
        part: PartOfThePerson::Body,
    };
    // They are the same in every style.
    if let Some(image) = picture.paint(OfficeStyle::default()) {
        put_image(stage, &image, at);
    }
}

/// Both frames of everybody who sits, to be seen very large: here the smallest cut between a body and its legs is seen.
pub fn seated(style: OfficeStyle) -> Stage {
    const CELL: (i32, i32) = (84, 84);
    let mut sheet = Sheet::new(style, CELL.0 * 4, CELL.1 * 3);
    let roles = [
        Role::Orchestrator,
        Role::Implementer(1),
        Role::Implementer(2),
        Role::Reviewer(1),
        Role::Implementer(3),
        Role::Reviewer(2),
    ];
    let seated = Pose::ALL.into_iter().filter(|pose| pose.is_seated());
    for ((index, pose), role) in (0..).zip(seated).zip(roles) {
        for frame in 0..2 {
            let column = index % 2 * 2 + i32::from(frame);
            let at = (column * CELL.0 + 52, index / 2 * CELL.1 + 66);
            sheet.put_pose(role, pose, frame, at);
        }
    }
    sheet.stage
}

/// Some people on each seat of the common area, in every direction that it has there.
pub fn on_a_break(style: OfficeStyle) -> Stage {
    const CELL: (i32, i32) = (64, 74);
    use Direction::{NorthEast, NorthWest, SouthEast, SouthWest};
    let mut sheet = Sheet::new(style, CELL.0 * 6 + 20, CELL.1 * 7);
    let chair = |facing| (ObjectKind::MeetingChair { facing, number: 0 }, facing);
    let seats = [
        chair(SouthEast),
        chair(SouthWest),
        chair(NorthWest),
        chair(NorthEast),
        (ObjectKind::Sofa { facing: SouthWest }, SouthWest),
        (ObjectKind::SoftSeat(0), SouthEast),
        (ObjectKind::SoftSeat(1), SouthWest),
    ];
    let people = [
        Role::Orchestrator,
        Role::Implementer(1),
        Role::Implementer(2),
        Role::Reviewer(1),
        Role::Reviewer(2),
        Role::Implementer(3),
    ];
    for (row, (kind, facing)) in (0..).zip(seats) {
        for (column, role) in (0..).zip(people) {
            let at = (column * CELL.0 + 32, row * CELL.1 + 56);
            let part = |part| Picture::Person {
                role,
                pose: Pose::Sitting,
                facing,
                frame: 0,
                part,
            };
            if matches!(kind, ObjectKind::MeetingChair { .. }) {
                let chair = |part| Picture::Chair { kind, part };
                for picture in [
                    part(PartOfThePerson::BelowTheSeat),
                    chair(PartOfTheChair::Below),
                    part(PartOfThePerson::Body),
                    chair(PartOfTheChair::Above),
                ] {
                    sheet.put(picture, at);
                }
            } else {
                sheet.put_object(kind, 0, at);
                sheet.put(part(PartOfThePerson::Body), at);
            }
        }
    }
    sheet.stage
}

/// Everybody of a large team from behind, in both frames of who types and asleep. There the seat, the arm of the chair and
/// the desk may hide a leg, and the clothes may have the color of the chair.
pub fn everybody_from_behind(style: OfficeStyle) -> Stage {
    const CELL: (i32, i32) = (76, 78);
    let mut sheet = Sheet::new(style, CELL.0 * 5, CELL.1 * 6);
    let team = std::iter::once(Role::Orchestrator)
        .chain((1..=5).map(Role::Implementer))
        .chain((1..=4).map(Role::Reviewer));
    for (index, role) in (0..).zip(team) {
        let shots = [(Pose::Typing, 0), (Pose::Typing, 1), (Pose::Sleeping, 0)];
        for (block, (pose, frame)) in (0..).zip(shots) {
            let (column, row) = (index % 5, index / 5 + block * 2);
            let at = (column * CELL.0 + 48, row * CELL.1 + 62);
            sheet.put_pose(role, pose, frame, at);
        }
    }
    sheet.stage
}

/// Both frames of each pose, and then the four of the ones who walk, in the four directions.
pub fn poses(style: OfficeStyle) -> Stage {
    let mut sheet = Sheet::new(style, 580, 495);
    let roles = [Role::Implementer(1), Role::Orchestrator, Role::Reviewer(1)];
    let still = Pose::ALL.into_iter().filter(|pose| pose.frames() == 2);
    for (index, pose) in (0..).zip(still) {
        let role = roles[usize::try_from(index % 3).unwrap_or_default()];
        for frame in 0..2 {
            let (column, row) = (index % 4, index / 4);
            let x = 54 + column * 144 + i32::from(frame) * 70;
            sheet.put_pose(role, pose, frame, (x, 74 + row * 92));
        }
    }
    let mut stage = sheet.stage;
    for (row, pose) in (0..).zip([Pose::Walking, Pose::WalkingWithSheet]) {
        for (group, facing) in (0..).zip(pose.directions()) {
            for frame in 0..4 {
                let x = 24 + group * 144 + i32::from(frame) * 34;
                let role = Role::Implementer(2 + row);
                let y = 340 + 66 * i32::try_from(row).unwrap_or(0);
                put_body(&mut stage, (role, pose, *facing, frame), (x, y));
            }
        }
    }
    for (index, facing) in (0..).zip(Pose::Standing.directions()) {
        for (group, role) in (0..).zip(roles) {
            put_body(
                &mut stage,
                (role, Pose::Standing, *facing, 0),
                (24 + index * 34 + group * 144, 480),
            );
        }
    }
    stage
}

/// Everybody who has a beard, with each of the faces.
pub fn beards() -> Stage {
    let mut stage = Stage::of_the_art(300, 210);
    let poses = [
        Pose::Standing,
        Pose::Celebrating,
        Pose::Reading,
        Pose::HoldingHead,
        Pose::Sleeping,
    ];
    let roles = [Role::Implementer(4), Role::Reviewer(2), Role::Reviewer(7)];
    for (row, role) in (0..).zip(roles) {
        for (column, pose) in (0..).zip(poses) {
            put_body(
                &mut stage,
                (role, pose, pose.directions()[0], 0),
                (30 + column * 56, 60 + row * 68),
            );
        }
    }
    stage
}

/// A team of 1 + 7 + 7, from the front and from behind.
pub fn people() -> Stage {
    let mut stage = Stage::of_the_art(290, 190);
    let mut row_of = |roles: Vec<Role>, y: i32| {
        for (index, role) in (0..).zip(roles) {
            for (offset, facing) in [(0, Direction::SouthEast), (90, Direction::NorthWest)] {
                put_body(
                    &mut stage,
                    (role, Pose::Standing, facing, 0),
                    (20 + index * 36, y + offset / 2),
                );
            }
        }
    };
    let implementers = std::iter::once(Role::Orchestrator).chain((1..=7).map(Role::Implementer));
    row_of(implementers.collect(), 46);
    row_of((1..=7).map(Role::Reviewer).collect(), 138);
    stage
}

/// The hair, the clothes and the accessories that no role has: from the front, from behind and on a chair.
pub fn varied_people(style: OfficeStyle) -> Stage {
    const CELL: (i32, i32) = (40, 66);
    let mut sheet = Sheet::new(style, CELL.0 * 12, CELL.1 * 3);
    for (index, number) in (0..).zip(0..VARIED_PEOPLE) {
        let at = |row: i32| (index * CELL.0 + 20, row * CELL.1 + 54);
        for (row, facing) in [(0, Direction::SouthEast), (1, Direction::NorthWest)] {
            let person = varied_person(number, Pose::Standing, facing, 0);
            put_image(&mut sheet.stage, &person.body, at(row));
        }
        let facing = Direction::SouthEast;
        let person = varied_person(number, Pose::Sitting, facing, 0);
        let kind = ObjectKind::MeetingChair { facing, number: 0 };
        let chair = |part| Picture::Chair { kind, part };
        put_image(&mut sheet.stage, &person.below_the_seat, at(2));
        sheet.put(chair(PartOfTheChair::Below), at(2));
        put_image(&mut sheet.stage, &person.body, at(2));
        sheet.put(chair(PartOfTheChair::Above), at(2));
    }
    sheet.stage
}

/// The desk in every state of its computer, then in use, and every seat: each one on the floor, where a leg that does not
/// reach it is seen.
pub fn work_places(style: OfficeStyle) -> Stage {
    const CELL: (i32, i32) = (88, 98);
    let mut sheet = Sheet::new(style, CELL.0 * 6, CELL.1 * 5);
    let place = |index: i32| (index % 6 * CELL.0 + 48, index / 6 * CELL.1 + 70);
    let states = [
        Screen::Off,
        Screen::On,
        Screen::Lines { frame: 0 },
        Screen::Lines { frame: 1 },
        Screen::Smoking { frame: 0 },
        Screen::Smoking { frame: 1 },
    ];
    let directions = [
        Direction::NorthWest,
        Direction::NorthEast,
        Direction::SouthEast,
        Direction::SouthWest,
    ];
    let role = Role::Implementer(1);
    let chair = ObjectKind::Chair {
        facing: Direction::NorthWest,
        role,
    };
    for ((index, screen), look) in (0..).zip(states).zip(0..) {
        let at = place(index);
        sheet.put_floor_of_a_desk(at);
        let desk = (at.0 - FROM_CHAIR_TO_DESK.0, at.1 - FROM_CHAIR_TO_DESK.1);
        sheet.put_object(ObjectKind::Desk, look, desk);
        sheet.put_object(ObjectKind::Computer(screen), look, desk);
        sheet.put_object(chair, 0, at);
    }
    let people = [
        (Role::Implementer(1), Pose::Typing, 0),
        (Role::Implementer(1), Pose::Typing, 1),
        (Role::Implementer(2), Pose::Reading, 0),
        (Role::Reviewer(1), Pose::HoldingHead, 0),
        (Role::Implementer(3), Pose::Sleeping, 0),
        (Role::Reviewer(2), Pose::Resting, 0),
    ];
    for (index, (role, pose, frame)) in (6..).zip(people) {
        let at = place(index);
        sheet.put_floor_of_a_desk(at);
        sheet.put_pose(role, pose, frame, at);
    }
    let mut seats: Vec<ObjectKind> = Vec::new();
    seats.extend(directions.map(|facing| ObjectKind::Chair { facing, role }));
    seats.extend((0..2).map(ObjectKind::SoftSeat));
    seats.extend(directions.map(|facing| ObjectKind::Armchair { facing }));
    let to_the_front = [Direction::SouthEast, Direction::SouthWest];
    seats.extend(to_the_front.map(|facing| ObjectKind::Sofa { facing }));
    let numbers = (0..3).cycle();
    seats.extend(
        numbers
            .zip(directions)
            .map(|(number, facing)| ObjectKind::MeetingChair { facing, number }),
    );
    for (index, kind) in (12..).zip(seats) {
        let at = place(index);
        sheet.put_floor(at);
        // As the office does it: a little more to the side that is away from the light.
        let (long, short) = (24, 11);
        let (a, b) = match kind {
            ObjectKind::Sofa {
                facing: Direction::SouthWest,
            } => (long + 3, short - 3),
            ObjectKind::Sofa { .. } => (short, long),
            _ => (short, short - 3),
        };
        let shadow = Picture::Shadow {
            a: (-7, a),
            b: (-7, b),
        };
        sheet.put(shadow, at);
        sheet.put_object(kind, 0, at);
    }
    sheet.stage
}

/// What everybody uses and what only the orchestrator has, each thing on the floor with its shadow: where something hangs
/// over its tiles, or does not reach the floor, is seen.
pub fn furniture(style: OfficeStyle) -> Stage {
    const CELL: (i32, i32) = (92, 96);
    const COLUMNS: i32 = 6;
    let mut sheet = Sheet::new(style, CELL.0 * COLUMNS, CELL.1 * 4);
    let (front, side) = (Direction::SouthEast, Direction::SouthWest);
    let long_to_the_right = (-16, -8);
    let long_to_the_left = (16, -8);
    let in_the_middle = (0, 0);
    // Where its farthest tile is, from the middle of the cell, and the part of the floor that it takes.
    let things = [
        (ObjectKind::Plant, in_the_middle, (6, 6)),
        (ObjectKind::Storage { facing: side }, in_the_middle, (6, 6)),
        (ObjectKind::Storage { facing: front }, in_the_middle, (6, 6)),
        (
            ObjectKind::StandingLight { is_on: false },
            in_the_middle,
            (6, 6),
        ),
        (
            ObjectKind::StandingLight { is_on: true },
            in_the_middle,
            (6, 6),
        ),
        (ObjectKind::WaterCooler, in_the_middle, (6, 6)),
        (ObjectKind::Kitchenette, long_to_the_right, (40, 6)),
        (ObjectKind::MeetingTable, long_to_the_right, (38, 9)),
        (ObjectKind::StandingBoard, long_to_the_right, (26, 5)),
        (ObjectKind::Planter, long_to_the_left, (5, 39)),
        (ObjectKind::LowTable, in_the_middle, (7, 7)),
        (ObjectKind::RoundTable, in_the_middle, (6, 6)),
        (ObjectKind::Curio { facing: side }, in_the_middle, (6, 6)),
        (ObjectKind::Curio { facing: front }, in_the_middle, (6, 6)),
        (ObjectKind::Credenza, long_to_the_left, (7, 23)),
        (ObjectKind::Keepsake, in_the_middle, (6, 6)),
        (ObjectKind::PieceOfHonour, (0, 30), (-7, -7)),
        (ObjectKind::ExecutiveDesk, long_to_the_left, (8, 22)),
    ];
    let place = |index: i32| (index % COLUMNS * CELL.0 + 46, index / COLUMNS * CELL.1 + 62);
    for (index, (kind, (across, down), (a, b))) in (0..).zip(things) {
        let (x, y) = place(index);
        let at = (x + across, y + down);
        sheet.put_floor((x, y));
        if a > 0 {
            let shadow = Picture::Shadow {
                a: (-6, a + 4),
                b: (-6, b + 1),
            };
            sheet.put(shadow, at);
        }
        sheet.put_object(kind, 0, at);
    }
    let boss = [
        (Pose::Typing, 0),
        (Pose::Reading, 0),
        (Pose::Resting, 0),
        (Pose::HoldingHead, 0),
        (Pose::HoldingHead, 1),
        (Pose::Sleeping, 0),
    ];
    for (index, (pose, frame)) in (18..).zip(boss) {
        let (x, y) = place(index);
        let rug = Picture::Carpet {
            carpet: Carpet::Room(RoomLook::Orchestrator),
            size: (4, 3),
        };
        sheet.put(rug, (x - 8, y - 20));
        sheet.put_pose(Role::Orchestrator, pose, frame, (x, y));
    }
    sheet.stage
}

pub fn balloons(style: OfficeStyle) -> Stage {
    let mut sheet = Sheet::new(style, 270, 34);
    for (index, kind) in (0..).zip(Balloon::ALL) {
        sheet.put(Picture::Balloon(kind), (12 + index * 24, 27));
    }
    sheet.stage
}

pub fn objects(style: OfficeStyle) -> Stage {
    let mut sheet = Sheet::new(style, 960, 660);
    let front = Direction::SouthEast;
    let side = Direction::SouthWest;
    let rows: [&[ObjectKind]; 3] = [
        &[
            ObjectKind::Plant,
            ObjectKind::Storage { facing: side },
            ObjectKind::Storage { facing: front },
            ObjectKind::StandingLight { is_on: false },
            ObjectKind::StandingLight { is_on: true },
            ObjectKind::WaterCooler,
            ObjectKind::SoftSeat(0),
            ObjectKind::SoftSeat(1),
            ObjectKind::LowTable,
            ObjectKind::RoundTable,
        ],
        &[
            ObjectKind::Kitchenette,
            ObjectKind::MeetingTable,
            ObjectKind::StandingBoard,
            ObjectKind::Sofa { facing: side },
            ObjectKind::Sofa { facing: front },
            ObjectKind::Planter,
            ObjectKind::GameTable,
        ],
        &[
            ObjectKind::Tree,
            ObjectKind::PhoneBooth { facing: side },
            ObjectKind::Curio { facing: side },
            ObjectKind::Curio { facing: front },
            ObjectKind::TaskBoard,
            ObjectKind::WallPiece(0),
            ObjectKind::WallPiece(1),
            ObjectKind::WallPiece(2),
            ObjectKind::PieceOfHonour,
            ObjectKind::ExecutiveDesk,
            ObjectKind::Keepsake,
        ],
    ];
    for ((y, step), kinds) in [(64, 64), (152, 96), (250, 84)].into_iter().zip(rows) {
        for (index, kind) in (0..).zip(kinds) {
            sheet.put_object(*kind, 0, (44 + index * step, y));
        }
    }
    screens_and_chairs(&mut sheet);
    doors_and_signs(&mut sheet);
    walls(&mut sheet);
    sheet.stage
}

fn screens_and_chairs(sheet: &mut Sheet) {
    let screens = [Screen::Off, Screen::On]
        .into_iter()
        .chain((0..Screen::LINES_FRAMES).map(|frame| Screen::Lines { frame }))
        .chain((0..Screen::SMOKE_FRAMES).map(|frame| Screen::Smoking { frame }));
    for ((index, screen), look) in (0..).zip(screens).zip((0..6).cycle()) {
        let at = (44 + index * 80, 340);
        sheet.put_object(ObjectKind::Desk, look, at);
        sheet.put_object(ObjectKind::Computer(screen), look, at);
    }
    let directions = [
        Direction::NorthWest,
        Direction::NorthEast,
        Direction::SouthEast,
        Direction::SouthWest,
    ];
    for (index, facing) in (0..).zip(directions) {
        let role = Role::Implementer(1);
        let chair = ObjectKind::Chair { facing, role };
        sheet.put_object(chair, 0, (34 + index * 40, 420));
        let armchair = ObjectKind::Armchair { facing };
        sheet.put_object(armchair, 0, (554 + index * 40, 420));
        for number in 0..2 {
            let chair = ObjectKind::MeetingChair { facing, number };
            let x = 214 + index * 40 + i32::from(number) * 170;
            sheet.put_object(chair, 0, (x, 420));
        }
    }
}

fn doors_and_signs(sheet: &mut Sheet) {
    for (index, (side, is_locked)) in (0..).zip([
        (Direction::SouthWest, false),
        (Direction::SouthWest, true),
        (Direction::SouthEast, false),
        (Direction::SouthEast, true),
    ]) {
        let at = (30 + index * 48, 480);
        if !is_locked {
            let is_fine = false;
            sheet.put(Picture::DoorLeaf { side, is_fine }, at);
        }
        let door = Thing::DoorFront {
            room: RoomKind::Review.into(),
            side,
            is_locked,
        };
        sheet.put_thing(door, at);
    }
    sheet.put_thing(Thing::Entrance, (250, 480));
    sheet.put(Picture::PadlockOfTheDesk, (300, 482));
    sheet.put(Picture::BuildingSite, (342, 476));
    for (index, kind) in (0..).zip(Balloon::ALL) {
        sheet.put(Picture::Balloon(kind), (384 + index * 28, 482));
    }
}

fn walls(sheet: &mut Sheet) {
    let rooms = [RoomLook::Orchestrator]
        .into_iter()
        .chain((1..=4).map(|number| RoomKind::Implementer(number).into()))
        .chain([RoomKind::Review.into()]);
    for (index, room) in (0..).zip(rooms) {
        let at = (60 + index * 112, 580);
        for (side, tiles, has_window) in [
            (Direction::NorthWest, 3, false),
            (Direction::NorthEast, 4, true),
        ] {
            let wall = Thing::BackWall {
                room,
                side,
                tiles,
                has_window,
            };
            sheet.put_thing(wall, at);
        }
        let low = Thing::Partition {
            room,
            side: Direction::SouthWest,
            tiles: 3,
            end: EndOfALowWall::Post,
        };
        sheet.put_thing(low, (at.0 - 10, at.1 + 50));
    }
}

/// Both frames of who types, side by side.
pub fn typing(style: OfficeStyle) -> Stage {
    let mut sheet = Sheet::new(style, 320, 76);
    let shots = [
        (Role::Implementer(1), 0),
        (Role::Implementer(1), 1),
        (Role::Implementer(2), 0),
        (Role::Implementer(2), 1),
    ];
    for (index, (role, frame)) in (0..).zip(shots) {
        sheet.put_pose(role, Pose::Typing, frame, (52 + 80 * index, 56));
    }
    sheet.stage
}

/// The pictures that the settings show.
pub fn samples() -> Stage {
    let samples = OfficeStyle::ALL.map(|style| {
        let sample = style_sample(style);
        let mut stage = Stage::new(sample.width.cast_signed(), sample.height.cast_signed());
        put_image(&mut stage, &sample, (0, 0));
        stage
    });
    Stage::side_by_side(Vec::from(samples), 3)
}
