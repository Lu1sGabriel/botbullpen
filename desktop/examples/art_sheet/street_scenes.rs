//! The office in its street, and everybody who may pass, together: in the program there are never so many.

use botbullpen_desktop::office_life::{
    Passer, PasserKind, Scene, StreetPlan, Way, building_outline,
};
use botbullpen_desktop::office_style::OfficeStyle;
use jiff::civil::time;

use crate::scene_painter::paint_with;
use crate::scenes::Office;
use crate::stage::Stage;

fn scene_at(implementers: usize, reviewers: usize, hour: i8) -> Scene {
    Office::new(implementers, reviewers, time(hour, 0, 0, 0)).scene()
}

pub fn small_office(hour: i8) -> Stage {
    let scene = scene_at(1, 2, hour);
    let plan = StreetPlan::around(building_outline(&scene));
    let passers = vec![
        passer(PasserKind::Car(0), &plan.lanes[0], -40),
        passer(PasserKind::WalkerWithADog(1), &plan.walkways[6], 90),
    ];
    paint_with(
        &scene,
        OfficeStyle::default(),
        (960, 500),
        (460, 130),
        passers,
    )
}

pub fn large_office(style: OfficeStyle) -> Stage {
    let scene = scene_at(5, 4, 9);
    paint_with(&scene, style, (1920, 1000), (900, 200), Vec::new())
}

/// The corner, where both roads are seen.
pub fn everybody(hour: i8) -> Stage {
    let scene = scene_at(1, 1, hour);
    let plan = StreetPlan::around(building_outline(&scene));
    let mut passers = Vec::new();
    let mut row = |kinds: Vec<PasserKind>, way: &Way, first: i32, step: i32| {
        for (index, kind) in (0..).zip(kinds) {
            passers.push(Passer {
                frame: u8::try_from(index % 4).unwrap_or(0),
                ..passer(kind, way, first + index * step)
            });
        }
    };
    let walkers = |from: usize| (from..from + 5).map(PasserKind::Walker).collect();
    row(walkers(0), &plan.walkways[0], -220, 44);
    row(walkers(5), &plan.walkways[6], -20, 44);
    row(walkers(0), &plan.walkways[3], -20, 44);
    row(walkers(5), &plan.walkways[5], -220, 44);
    let cars = |from: usize| (from..from + 3).map(PasserKind::Car).collect::<Vec<_>>();
    row(cars(0), &plan.lanes[0], -250, 80);
    row(cars(3), &plan.lanes[1], 0, 80);
    row(
        vec![PasserKind::Bus, PasserKind::Cyclist(0)],
        &plan.lanes[2],
        -160,
        110,
    );
    row(
        vec![
            PasserKind::Cyclist(3),
            PasserKind::Car(6),
            PasserKind::Cyclist(6),
        ],
        &plan.lanes[3],
        -10,
        70,
    );
    passers.push(passer(PasserKind::WalkerWithADog(2), &plan.walkways[5], 20));
    passers.push(passer(PasserKind::Cyclist(5), &plan.lanes[0], 200));
    paint_with(
        &scene,
        OfficeStyle::default(),
        (720, 470),
        (330, 110),
        passers,
    )
}

fn passer(kind: PasserKind, way: &Way, steps: i32) -> Passer {
    Passer {
        kind,
        heading: way.heading,
        at: way.at(steps),
        frame: 1,
    }
}
