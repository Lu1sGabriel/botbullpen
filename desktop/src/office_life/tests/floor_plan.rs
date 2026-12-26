//! The rooms never touch what is not theirs, and every path is on free floor.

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

#[test]
fn the_plan_of_the_smallest_team() {
    let plan = [
        "oOwOOooIwIo",
        "dhvOOOdhvII",
        "dOOOOOdIIII",
        "OOOODOIIIDI",
        "oRwR.......",
        "dhvD.......",
        "dRRR..",
        "RRRR..",
    ];

    assert_eq!(plan_in_text(&scene_of(1, 1)), plan.join("\n"));
}

#[test]
fn every_role_has_a_place_of_its_own() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);

        assert_eq!(scene.stations.len(), 1 + implementers + reviewers);
        assert_eq!(scene.rooms.len(), 2 + implementers);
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
                let arms = scene
                    .corridor
                    .iter()
                    .filter(|arm| arm.contains(tile))
                    .count();
                assert_eq!(stations, rooms, "a station is a part of a room: {tile:?}");
                assert!(rooms + arms <= 1, "two floors at {tile:?}");
            }
        }
    }
}

#[test]
fn furniture_is_inside_of_its_room_and_never_over_another_one() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        let mut taken = std::collections::HashSet::new();
        for object in &scene.objects {
            // They are on the desk.
            if matches!(
                object.kind,
                ObjectKind::Computer(_) | ObjectKind::Lamp { .. }
            ) {
                continue;
            }
            for tile in tiles_of(object) {
                assert!(floor_of(&scene, tile).is_some_and(|floor| floor < scene.rooms.len()));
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
            assert!(large.stations.contains(station));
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

/// What is on one of these tiles is drawn over who stands behind it.
#[test]
fn nothing_is_right_in_front_of_who_stands_or_sits() {
    for (implementers, reviewers) in teams() {
        let scene = scene_of(implementers, reviewers);
        for station in &scene.stations {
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
    let decorations = scene.objects.iter().filter(|object| {
        matches!(
            object.kind,
            ObjectKind::Bookshelf
                | ObjectKind::Plant
                | ObjectKind::Board
                | ObjectKind::CoffeeMachine
        )
    });
    let all: Vec<_> = decorations.collect();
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
        for part in floors.chain(scene.corridor) {
            assert!(part.width >= 0 && part.depth >= 0, "{part:?}");
            assert!(part.right() <= scene.bounds.right(), "{part:?}");
            assert!(part.front() <= scene.bounds.front(), "{part:?}");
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
