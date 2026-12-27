//! The rooms never touch what is not theirs, and every path is on free floor.

use std::collections::HashSet;

use super::super::floor_plan::{Place, Route, place_of};
use super::*;

/// The settings have no limit for the size of a team. The spec asks for a scene with up to 10 roles, and the last
/// one here is far beyond it.
fn teams() -> impl Iterator<Item = (usize, usize)> {
    (1..=8)
        .flat_map(|implementers| {
            (1..=9 - implementers).map(move |reviewers| (implementers, reviewers))
        })
        .chain([(12, 12)])
}

fn scene_of(implementers: usize, reviewers: usize) -> Scene {
    TestOffice::new(waiting_team(implementers, reviewers)).draw()
}

/// With the free room of each side.
#[test]
fn the_plan_of_the_smallest_team() {
    let plan = [
        "OOOwOoIIwIoIIwIo",
        "ohdhOsdhvIIdhvII",
        "oOdhOodIIIIdIIII",
        "OOvODOIIIDIIIIDI",
        "oRwR............",
        "dhvD............",
        "dRRR...oooo....o",
        "RRRR........oo.o",
        "oRwR............",
        "dhvR...hhh.sss.o",
        "dRRR...ttt.....o",
        "RRRR...h.h...oso",
    ];

    assert_eq!(plan_in_text(&scene_of(1, 1)), plan.join("\n"));
}

/// Three cells to the side and three to the front, each one different from the ones beside it.
#[test]
fn the_plan_of_a_larger_team_has_no_empty_middle() {
    let plan = [
        "OOOwOoIIwIoIIwIoIIwIo",
        "ohdhOsdhvIIdhvIIdhvII",
        "oOdhOodIIIIdIIIIdIIII",
        "OOvODOIIIDIIIIDIIIIDI",
        "oRwR.................",
        "dhvD.................",
        "dRRR...oooo....o.....",
        "RRRR........oo.o.ooo.",
        "oRwR.................",
        "dhvR...hhh.sss.o.ggg.",
        "dRRR...ttt.....o.ggg.",
        "RRRR...h.h...osoo...s",
        "oRwR.............oo..",
        "dhvR....ooohth.s.....",
        "dRRR.............h.h.",
        "RRRR...sos...hthh.h..",
        "oRwR.................",
        "dhvR..o..a..o.bb.hhh.",
        "dRRR..o..........ttt.",
        "RRRR..o.s.shth...h.h.",
    ];

    assert_eq!(plan_in_text(&scene_of(2, 3)), plan.join("\n"));
}

/// Or the furniture of everybody would grow with the square of the team.
#[test]
fn far_from_the_corridor_of_a_very_large_office_the_floor_is_free() {
    let count = |size| scene_of(size, size).objects.len();
    assert!(
        count(100) < count(50) * 21 / 10,
        "{} {}",
        count(100),
        count(50)
    );

    let scene = scene_of(50, 50);
    let last = scene.common_area;
    let far = Tile {
        x: last.right() - 1,
        y: last.front() - 1,
    };
    assert!(!scene.objects.iter().any(|object| {
        (far.x - object.tile.x).abs() < 20 && (far.y - object.tile.y).abs() < 20
    }));
    // And everybody still has some of it close to the own door.
    let is_close =
        |area: &GridRect, tile: Tile| (area.x - tile.x).abs() + (area.y - tile.y).abs() < 20;
    for station in &scene.stations {
        let is_there = |part: &Area| {
            is_close(
                &station.area,
                Tile {
                    x: part.tiles.x,
                    y: part.tiles.y,
                },
            )
        };
        assert!(scene.areas.iter().any(is_there), "{station:?}");
    }
}

#[test]
fn every_role_has_a_place_of_its_own() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);

        // And a free one on each side.
        assert_eq!(scene.stations.len(), 3 + implementers + reviewers);
        assert_eq!(scene.rooms.len(), 3 + implementers);
        for y in 0..scene.bounds.front() {
            for x in 0..scene.bounds.right() {
                let tile = Tile { x, y };
                let stations = scene
                    .stations
                    .iter()
                    .filter(|station| station.area.contains(tile))
                    .count();
                let rooms = scene
                    .rooms
                    .iter()
                    .filter(|room| room.floor.contains(tile))
                    .count();
                let floors = scene.corridor.into_iter().chain([scene.common_area]);
                let of_everybody = floors.filter(|floor| floor.contains(tile)).count();
                assert_eq!(stations, rooms, "a station is a part of a room: {tile:?}");
                assert_eq!(rooms + of_everybody, 1, "one floor at {tile:?}");
            }
        }
    }
}

#[test]
fn furniture_is_inside_of_its_room_and_never_over_another_one() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        let mut taken = HashSet::new();
        for object in &scene.objects {
            let is_on_the_desk =
                matches!(object.kind, ObjectKind::Computer(_) | ObjectKind::Laptop(_));
            if is_on_the_desk || object.kind.is_on_a_wall() {
                continue;
            }
            let floor = floor_of(&scene, object.tile);
            assert!(floor.is_some(), "{object:?} is out of the office");
            for tile in tiles_of(object) {
                assert_eq!(floor_of(&scene, tile), floor, "{object:?} is in a wall");
                assert!(taken.insert(tile), "two objects at {tile:?}");
            }
        }
    }
}

#[test]
fn each_window_is_in_a_wall_at_the_back() {
    for window in scene_of(3, 3).windows {
        match window.side {
            Direction::NorthEast => assert_eq!((window.tiles.y, window.tiles.depth), (0, 1)),
            Direction::NorthWest => assert_eq!((window.tiles.x, window.tiles.width), (0, 1)),
            side => panic!("no wall there: {side:?}"),
        }
    }
}

#[test]
fn a_new_role_moves_nobody() {
    let small = scene_of(2, 2);
    for large in [scene_of(3, 2), scene_of(2, 3)] {
        for station in &small.stations {
            let same = |other: &&Station| other.role == station.role;
            let other = large.stations.iter().find(same).unwrap();
            assert_eq!(other.area, station.area);
        }
    }
}

#[test]
fn every_path_goes_through_doors_and_over_free_floor() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        for from in &scene.stations {
            for to in scene.stations.iter().filter(|to| to.role != from.role) {
                let (own, other) = (place_of(from.role), place_of(to.role));
                let route = Route::between((&own, own.chair), (&other, other.visitor));
                assert_eq!(route.after(0.0).0, own.chair.into());
                assert_eq!(
                    route.after(f64::from(route.length())).0,
                    other.visitor.into()
                );
                assert_free(&scene, &route, &format!("{} to {}", from.role, to.role));
            }
        }
    }
}

/// What is on one of these tiles is drawn over who stands behind it. Only the orchestrator has something there, the low
/// desk for the visitors and their chairs, and a test of the art looks at what is still seen.
#[test]
fn nothing_is_right_in_front_of_who_stands_or_sits() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        let others = scene
            .stations
            .iter()
            .filter(|station| station.role != Role::Orchestrator);
        for station in others {
            let own = place_of(station.role);
            for Tile { x, y } in [own.chair, own.by_the_window, own.visitor] {
                let in_front = [(x + 1, y), (x, y + 1), (x + 1, y + 1)];
                for (x, y) in in_front {
                    let tile = Tile { x, y };
                    let hides = has_furniture(&scene, tile);
                    assert!(!hides, "{} is behind {tile:?}", station.role);
                }
            }
        }
    }
}

/// The screen and the lamp are on the desk, higher than the floor, so who stands before it covers them.
#[test]
fn who_waits_covers_no_desk_and_is_not_cut_by_a_low_wall() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        for station in &scene.stations {
            let Place {
                desk,
                by_the_window: Tile { x, y },
                area,
                ..
            } = place_of(station.role);
            for part in [desk, desk.next_to(Direction::SouthWest)] {
                let is_before =
                    (part.x..=part.x + 1).contains(&x) && (part.y..=part.y + 1).contains(&y);
                assert!(!is_before, "{} covers the desk", station.role);
            }
            assert!(
                x < area.right() - 1 && y < area.front() - 1,
                "{} is behind a low wall",
                station.role
            );
        }
    }
}

/// Two shelves together look like a single piece that goes through the wall.
#[test]
fn the_same_decoration_is_never_on_both_sides_of_a_wall() {
    let scene = scene_of(12, 12);
    let all: Vec<_> = scene
        .objects
        .iter()
        .filter(|object| {
            matches!(
                object.kind,
                ObjectKind::Storage { .. } | ObjectKind::Plant | ObjectKind::StandingLight { .. }
            ) && floor_of(&scene, object.tile).is_some_and(|floor| floor < scene.rooms.len())
        })
        .collect();
    for one in &all {
        for side in [Direction::SouthEast, Direction::SouthWest] {
            let next = one.tile.next_to(side);
            let is_equal = |other: &&&Object| other.tile == next && other.kind == one.kind;
            assert!(!all.iter().any(|other| is_equal(&other)), "at {next:?}");
        }
    }
}

#[test]
fn no_messenger_walks_over_who_waits() {
    let scene = scene_of(4, 4);
    let waiting: Vec<GridPoint> = scene
        .stations
        .iter()
        .map(|station| place_of(station.role).by_the_window.into())
        .collect();
    for from in &scene.stations {
        for to in &scene.stations {
            let (own, other) = (place_of(from.role), place_of(to.role));
            let route = Route::between((&own, own.chair), (&other, other.visitor));
            for steps in 0..=route.length() {
                let (point, _) = route.after(f64::from(steps));
                let is_over =
                    |place: &GridPoint| (place.x - point.x).abs() + (place.y - point.y).abs() < 0.5;
                assert!(!waiting.iter().any(is_over), "{} to {}", from.role, to.role);
            }
        }
    }
}

/// A settings file edited by hand can have it, although no run starts with such a team.
#[test]
fn a_team_without_anybody_has_no_negative_size() {
    for (implementers, reviewers) in [(0, 0), (0, 2), (2, 0)] {
        let scene = scene_of(implementers, reviewers);
        let floors = scene.rooms.iter().map(|room| room.floor);
        for part in floors.chain(scene.corridor).chain([scene.common_area]) {
            assert!(part.width >= 0 && part.depth >= 0, "{part:?}");
            assert!(part.right() <= scene.bounds.right(), "{part:?}");
            assert!(part.front() <= scene.bounds.front(), "{part:?}");
        }
    }
}

/// The tiles from which a person uses it.
fn tiles_in_front_of(object: &Object, front: Direction) -> Vec<Tile> {
    let own = tiles_of(object);
    own.iter()
        .map(|tile| tile.next_to(front))
        .filter(|tile| !own.contains(tile))
        .collect()
}

/// Where somebody who comes in from the street can go, through the doors and between the furniture.
fn tiles_that_can_be_reached(scene: &Scene) -> HashSet<Tile> {
    let entrance = scene.entrance().tiles;
    let mut reached = HashSet::new();
    let mut next = vec![Tile {
        x: entrance.x,
        y: entrance.y,
    }];
    while let Some(tile) = next.pop() {
        if has_furniture(scene, tile) || !reached.insert(tile) {
            continue;
        }
        let sides = [
            Direction::NorthWest,
            Direction::NorthEast,
            Direction::SouthEast,
            Direction::SouthWest,
        ];
        next.extend(
            sides
                .map(|side| tile.next_to(side))
                .into_iter()
                .filter(|other| is_open_between(scene, tile, *other)),
        );
    }
    reached
}

/// A table is lower than a plant: right behind one, it would seem to stand on the leaves.
#[test]
fn no_small_table_seems_to_stand_on_a_plant() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        let is_table = |kind| matches!(kind, ObjectKind::LowTable | ObjectKind::RoundTable);
        for table in scene.objects.iter().filter(|object| is_table(object.kind)) {
            let Tile { x, y } = table.tile;
            for step in 1..=2 {
                let before = Tile {
                    x: x + step,
                    y: y + step,
                };
                let has_plant = scene
                    .objects
                    .iter()
                    .any(|object| object.kind == ObjectKind::Plant && object.tile == before);
                assert!(!has_plant, "{implementers} and {reviewers}: {table:?}");
            }
        }
    }
}

/// An arcade with its screen to the outer edge, a shelf that opens to a wall: the user sees at once that nobody can use it.
#[test]
fn everything_with_a_front_looks_to_where_somebody_can_stand() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        let reached = tiles_that_can_be_reached(&scene);
        for object in &scene.objects {
            let Some(front) = object.kind.front() else {
                continue;
            };
            let before = tiles_in_front_of(object, front);
            let is_before = |other: &&Object, is_it: fn(ObjectKind) -> bool| {
                is_it(other.kind) && tiles_of(other).iter().any(|tile| before.contains(tile))
            };
            let looks_to = |is_it: fn(ObjectKind) -> bool| {
                scene.objects.iter().any(|other| is_before(&other, is_it))
            };
            let is_right = match object.kind {
                ObjectKind::Desk | ObjectKind::Computer(_) => looks_to(|kind| {
                    matches!(kind, ObjectKind::Chair { .. } | ObjectKind::Armchair { .. })
                }),
                ObjectKind::ExecutiveDesk | ObjectKind::Laptop(_) => {
                    looks_to(|kind| matches!(kind, ObjectKind::Armchair { .. }))
                }
                ObjectKind::MeetingChair { facing, .. } => {
                    looks_to(|kind| {
                        matches!(
                            kind,
                            ObjectKind::MeetingTable
                                | ObjectKind::RoundTable
                                | ObjectKind::ExecutiveDesk
                        )
                    }) || looks_to_a_board(&scene, object.tile, facing)
                }
                // It turns with who sits on it.
                ObjectKind::Chair { .. } | ObjectKind::Armchair { .. } => {
                    reached.contains(&object.tile)
                }
                _ if object.kind.is_on_a_wall() => is_on_a_wall_at_the_back(object, front),
                _ => before.iter().all(|tile| reached.contains(tile)),
            };
            assert!(
                is_right,
                "{implementers} and {reviewers}: {object:?} looks to {front:?}"
            );
        }
    }
}

/// Also from the second row.
fn looks_to_a_board(scene: &Scene, from: Tile, facing: Direction) -> bool {
    let ahead = std::iter::successors(Some(from), |tile| Some(tile.next_to(facing)));
    // The board is as wide as the first and the second chair, and a chair at its side looks to it too.
    ahead.take(4).any(|tile| {
        (tile.x - 1..=tile.x).any(|x| {
            scene.objects.iter().any(|object| {
                object.kind == ObjectKind::StandingBoard
                    && tiles_of(object).contains(&Tile { x, y: tile.y })
            })
        })
    })
}

/// And so its front is the room.
fn is_on_a_wall_at_the_back(object: &Object, front: Direction) -> bool {
    match front {
        Direction::SouthEast => object.tile.x == 0,
        Direction::SouthWest => object.tile.y == 0,
        _ => false,
    }
}

/// Every seat, and every desk from where a messenger or the user would go to it.
#[test]
fn every_seat_can_be_reached_from_the_street() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        let reached = tiles_that_can_be_reached(&scene);
        for station in &scene.stations {
            assert!(reached.contains(&place_of(station.role).chair));
        }
        for object in &scene.objects {
            let is_a_seat = matches!(
                object.kind,
                ObjectKind::MeetingChair { .. } | ObjectKind::Sofa { .. } | ObjectKind::SoftSeat(_)
            );
            let sides = [
                Direction::NorthWest,
                Direction::NorthEast,
                Direction::SouthEast,
                Direction::SouthWest,
            ];
            let can_sit = sides
                .iter()
                .any(|side| reached.contains(&object.tile.next_to(*side)));
            assert!(!is_a_seat || can_sit, "{object:?}");
        }
    }
}

/// Who builds the street puts the sidewalk there.
#[test]
fn the_entrance_is_at_the_outer_edge_and_leads_to_the_corridor() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        let Entrance { tiles, side } = scene.entrance();
        assert_eq!(side, Direction::SouthEast);
        assert_eq!(tiles.right(), scene.bounds.right());
        for y in tiles.y..tiles.front() {
            let tile = Tile { x: tiles.x, y };
            assert!(scene.corridor.iter().any(|arm| arm.contains(tile)));
            assert!(!has_furniture(&scene, tile));
        }
    }
}

#[test]
fn every_way_out_is_free() {
    let scene = scene_of(3, 3);
    for station in &scene.stations {
        let own = place_of(station.role);
        for start in [own.chair, own.by_the_window] {
            let route = Route::to_the_corridor(&own, start);
            assert_free(&scene, &route, &station.role.to_string());
        }
    }
}

fn assert_free(scene: &Scene, route: &Route, name: &str) {
    let tiles: Vec<Tile> = (0..=route.length())
        .map(|steps| {
            let (point, _) = route.after(f64::from(steps));
            Tile {
                x: whole(point.x),
                y: whole(point.y),
            }
        })
        .collect();
    for pair in tiles.windows(2) {
        let distance = pair[0].x.abs_diff(pair[1].x) + pair[0].y.abs_diff(pair[1].y);
        assert_eq!(distance, 1, "{name} jumps: {pair:?}");
        assert!(
            is_open_between(scene, pair[0], pair[1]),
            "{name} crosses a wall: {pair:?}"
        );
    }
    for tile in tiles {
        assert!(!has_furniture(scene, tile), "{name} hits {tile:?}");
    }
}
