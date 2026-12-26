//! Everything that can be asked for, side by side.

use botbullpen::orchestration::Role;
use botbullpen_desktop::office_life::{Balloon, Direction, ObjectKind, Pose, RoomKind, Screen};
use botbullpen_desktop::pixel_art::{
    BackWallPart, PixelImage, back_wall, balloon, building_site, door, height_of_head, low_wall,
    object, padlock_of_the_desk, person, rug,
};

use crate::stage::{FULL_LIGHT, Stage};

/// The chair is one tile before the desk.
const FROM_DESK_TO_CHAIR: (i32, i32) = (16, 8);

fn put(stage: &mut Stage, image: &PixelImage, at: (i32, i32)) {
    stage.draw(image, at, FULL_LIGHT, 1.0);
}

fn put_object(stage: &mut Stage, kind: ObjectKind, at: (i32, i32)) {
    let picture = object(kind);
    put(stage, &picture.image, at);
    if let Some(glow) = &picture.glow {
        put(stage, glow, at);
    }
}

/// With the desk, the computer and the chair that this pose has in the office.
fn put_pose(stage: &mut Stage, role: Role, pose: Pose, frame: u8, (x, y): (i32, i32)) {
    let facing = pose.directions()[0];
    let image = person(role, pose, facing, frame);
    let screen = match pose {
        Pose::Typing => Some(Screen::Lines { frame: frame * 3 }),
        Pose::Reading | Pose::Resting => Some(Screen::On),
        Pose::HoldingHead => Some(Screen::Smoking { frame }),
        Pose::Sitting | Pose::Sleeping => Some(Screen::Off),
        _ => None,
    };
    let Some(screen) = screen else {
        put(stage, &image, (x, y));
        put_balloon(stage, pose, (x, y));
        return;
    };
    let desk = (x - FROM_DESK_TO_CHAIR.0, y - FROM_DESK_TO_CHAIR.1);
    let chair = ObjectKind::Chair { facing };
    put_object(stage, ObjectKind::Desk, desk);
    if !chair.is_in_front_of_the_person() {
        put_object(stage, chair, (x, y));
    }
    put_object(stage, ObjectKind::Computer(screen), desk);
    put(stage, &image, (x, y));
    if chair.is_in_front_of_the_person() {
        put_object(stage, chair, (x, y));
    }
    put_balloon(stage, pose, (x, y));
}

fn put_balloon(stage: &mut Stage, pose: Pose, (x, y): (i32, i32)) {
    let kind = match pose {
        Pose::RaisingHand => Balloon::Exclamation,
        Pose::HoldingHead => Balloon::Cross,
        Pose::Sleeping => Balloon::Sleep,
        _ => return,
    };
    put(stage, &balloon(kind), (x, y - height_of_head(pose)));
}

/// Both frames of each pose, and then the four of the ones who walk, in the four directions.
pub fn poses() -> Stage {
    let mut stage = Stage::new(580, 495);
    let roles = [Role::Implementer(1), Role::Orchestrator, Role::Reviewer(1)];
    let still = Pose::ALL.into_iter().filter(|pose| pose.frames() == 2);
    for (index, pose) in (0..).zip(still) {
        let role = roles[usize::try_from(index % 3).unwrap_or_default()];
        for frame in 0..2 {
            let (column, row) = (index % 4, index / 4);
            let x = 54 + column * 144 + i32::from(frame) * 70;
            put_pose(&mut stage, role, pose, frame, (x, 74 + row * 92));
        }
    }
    for (row, pose) in (0..).zip([Pose::Walking, Pose::WalkingWithSheet]) {
        for (group, facing) in (0..).zip(pose.directions()) {
            for frame in 0..4 {
                let x = 24 + group * 144 + i32::from(frame) * 34;
                let role = Role::Implementer(2 + row);
                let image = person(role, pose, *facing, frame);
                put(
                    &mut stage,
                    &image,
                    (x, 340 + 66 * i32::try_from(row).unwrap_or(0)),
                );
            }
        }
    }
    for (index, facing) in (0..).zip(Pose::Standing.directions()) {
        for (group, role) in (0..).zip(roles) {
            let image = person(role, Pose::Standing, *facing, 0);
            put(&mut stage, &image, (24 + index * 34 + group * 144, 480));
        }
    }
    stage
}

/// Everybody who has a beard, with each of the faces.
pub fn beards() -> Stage {
    let mut stage = Stage::new(300, 210);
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
            let image = person(role, pose, pose.directions()[0], 0);
            put(&mut stage, &image, (30 + column * 56, 60 + row * 68));
        }
    }
    stage
}

/// A team of 1 + 7 + 7, from the front and from behind.
pub fn people() -> Stage {
    let mut stage = Stage::new(290, 190);
    let mut row_of = |roles: Vec<Role>, y: i32| {
        for (index, role) in (0..).zip(roles) {
            for (offset, facing) in [(0, Direction::SouthEast), (90, Direction::NorthWest)] {
                let x = 20 + index * 36;
                let image = person(role, Pose::Standing, facing, 0);
                if offset == 0 || y > 0 {
                    put(&mut stage, &image, (x, y + offset / 2));
                }
            }
        }
    };
    let implementers = std::iter::once(Role::Orchestrator).chain((1..=7).map(Role::Implementer));
    row_of(implementers.collect(), 46);
    row_of((1..=7).map(Role::Reviewer).collect(), 138);
    stage
}

pub fn balloons() -> Stage {
    let mut stage = Stage::new(270, 34);
    for (index, kind) in (0..).zip(Balloon::ALL) {
        put(&mut stage, &balloon(kind), (12 + index * 24, 27));
    }
    stage
}

pub fn objects() -> Stage {
    let mut stage = Stage::new(560, 420);
    let kinds = [
        ObjectKind::Desk,
        ObjectKind::Chair {
            facing: Direction::NorthWest,
        },
        ObjectKind::Chair {
            facing: Direction::SouthEast,
        },
        ObjectKind::Lamp { is_on: false },
        ObjectKind::Lamp { is_on: true },
        ObjectKind::Plant,
        ObjectKind::Bookshelf,
        ObjectKind::Board,
        ObjectKind::CoffeeMachine,
    ];
    for (index, kind) in (0..).zip(kinds) {
        put_object(&mut stage, kind, (44 + index * 60, 66));
    }
    let screens = [Screen::Off, Screen::On]
        .into_iter()
        .chain((0..Screen::LINES_FRAMES).map(|frame| Screen::Lines { frame }))
        .chain((0..Screen::SMOKE_FRAMES).map(|frame| Screen::Smoking { frame }));
    for (index, screen) in (0..).zip(screens) {
        let at = (44 + index * 66, 160);
        put_object(&mut stage, ObjectKind::Desk, at);
        put_object(&mut stage, ObjectKind::Computer(screen), at);
    }
    let doors = [
        (Direction::SouthWest, false),
        (Direction::SouthWest, true),
        (Direction::SouthEast, false),
        (Direction::SouthEast, true),
    ];
    for (index, (side, is_locked)) in (0..).zip(doors) {
        let picture = door(side, is_locked);
        let at = (30 + index * 48, 230);
        if let Some(leaf) = &picture.behind {
            put(&mut stage, leaf, at);
        }
        put(&mut stage, &picture.front, at);
    }
    put(&mut stage, &padlock_of_the_desk(), (220, 232));
    put(&mut stage, &building_site(), (262, 226));
    for (index, kind) in (0..).zip(Balloon::ALL) {
        put(&mut stage, &balloon(kind), (304 + index * 23, 232));
    }
    let rooms = [
        RoomKind::Orchestrator,
        RoomKind::Implementer(1),
        RoomKind::Implementer(2),
        RoomKind::Implementer(3),
        RoomKind::Implementer(4),
        RoomKind::Review,
    ];
    for (index, room) in (0..).zip(rooms) {
        let x = 34 + index * 92;
        let window = BackWallPart::Window {
            is_first: true,
            is_last: true,
        };
        put(
            &mut stage,
            &back_wall(room, Direction::NorthWest, window),
            (x, 330),
        );
        put(
            &mut stage,
            &back_wall(room, Direction::NorthEast, BackWallPart::Plain),
            (x, 330),
        );
        put(
            &mut stage,
            &low_wall(room, Direction::SouthWest),
            (x + 28, 346),
        );
        put(&mut stage, &rug(room), (x + 4, 372));
    }
    stage
}

/// Both frames of who types, side by side.
pub fn typing() -> Stage {
    let mut stage = Stage::new(320, 76);
    let shots = [
        (Role::Implementer(1), 0),
        (Role::Implementer(1), 1),
        (Role::Implementer(2), 0),
        (Role::Implementer(2), 1),
    ];
    for (index, (role, frame)) in (0..).zip(shots) {
        put_pose(&mut stage, role, Pose::Typing, frame, (52 + 80 * index, 56));
    }
    stage
}
