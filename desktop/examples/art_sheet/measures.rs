//! What the art of one style costs: how long it takes to make, and how much memory it holds. Only a release build tells it.

use std::collections::HashSet;
use std::hint::black_box;
use std::time::Instant;

use botbullpen::orchestration::Role;
use botbullpen_desktop::office_life::{
    Balloon, Direction, FRAME, Moment, OfficeFacts, OfficeLife, Pose, Scene, SeenPart, Situation,
    Sky,
};
use botbullpen_desktop::office_style::OfficeStyle;
use botbullpen_desktop::pixel_art::{
    PartOfThePerson, Picture, PixelImage, SkyColors, StreetComposer, office_pictures,
};
use jiff::civil::{Time, time};

use crate::scene_painter::quiet_street_of;
use crate::scenes::scene_of;

const TIMES: u32 = 20;
/// Of a large screen at twice the size of the art.
const HEIGHT_OF_THE_SKY: u32 = 720;
const NOON: Time = time(12, 0, 0, 0);
const NIGHT: Time = time(22, 0, 0, 0);

pub fn print() {
    if cfg!(debug_assertions) {
        println!("this is not a release build, so the times mean nothing");
    }
    let sky = of_the_sky(&Sky::at(time(17, 50, 0, 0)));
    for style in OfficeStyle::ALL {
        println!("{style:?}");
        measure("  people of a team of 1+1+1", &of_people(1, 1), style);
        measure("  people of a team of 1+5+4", &of_people(5, 4), style);
        for (implementers, reviewers) in [(1, 1), (5, 4)] {
            let office = of_the_office(style, implementers, reviewers);
            let name = format!("  the office of 1+{implementers}+{reviewers}, by day and at night");
            measure(&name, &office, style);
        }
        let mut all = of_people(5, 4);
        all.extend(of_the_office(style, 5, 4));
        all.extend(&sky);
        measure("  everything, for 1+5+4", &all, style);
    }
    measure("the sky of one hour", &sky, OfficeStyle::default());
    for (implementers, reviewers) in [(1, 1), (3, 3), (5, 4), (10, 10), (25, 25), (50, 50)] {
        order(implementers, reviewers);
        life(implementers, reviewers);
        street(implementers, reviewers);
    }
}

fn measure(name: &str, pictures: &HashSet<Picture>, style: OfficeStyle) {
    let make = || -> Vec<PixelImage> {
        let images = pictures.iter().filter_map(|picture| picture.paint(style));
        images.collect()
    };
    let images = make();
    let start = Instant::now();
    for _ in 0..TIMES {
        black_box(make());
    }
    let milliseconds = start.elapsed().as_secs_f64() * 1000.0 / f64::from(TIMES);
    let kibibytes = images.iter().map(|image| image.rgba.len()).sum::<usize>() / 1024;
    println!(
        "{name}: {} images, {milliseconds:.2} ms, {kibibytes} KiB",
        images.len()
    );
}

/// How long the list of what to draw takes. The window keeps it while nothing changes.
fn order(implementers: usize, reviewers: usize) {
    let scene = scene_with(implementers, reviewers, Situation::Working, NIGHT);
    let make = || office_pictures(&scene, OfficeStyle::GamerStudio);
    let count = make().len();
    let start = Instant::now();
    for _ in 0..TIMES {
        black_box(make());
    }
    let milliseconds = start.elapsed().as_secs_f64() * 1000.0 / f64::from(TIMES);
    println!("the list for 1+{implementers}+{reviewers}: {count} pictures, {milliseconds:.3} ms");
}

/// How long the life of the office takes in one frame of a run, where everybody waits, works or has a break. The longest one
/// is when the breaks begin.
fn life(implementers: usize, reviewers: usize) {
    const FRAMES: u32 = 12 * 120;
    let facts = OfficeFacts {
        orchestrator: Situation::Working,
        implementers: vec![Situation::Finished; implementers],
        reviewers: vec![Situation::Finished; reviewers],
        is_running: true,
        outcome: None,
        rejected_by: Vec::new(),
        may_be_corrected: false,
        has_less_movement: false,
        has_balloons: true,
    };
    let mut life = OfficeLife::default();
    let first = Instant::now();
    let (mut all, mut longest) = (0.0, 0.0_f64);
    for frame in 0..FRAMES {
        let moment = Moment {
            now: first + FRAME * frame,
            time_of_day: NIGHT,
            is_minimized: false,
            is_stopped_for_now: false,
        };
        let start = Instant::now();
        black_box(life.update(facts.clone(), &moment));
        let milliseconds = start.elapsed().as_secs_f64() * 1000.0;
        all += milliseconds;
        longest = longest.max(milliseconds);
    }
    let usual = all / f64::from(FRAMES);
    println!(
        "the life of 1+{implementers}+{reviewers}: {usual:.3} ms, and {longest:.1} ms in the longest frame"
    );
}

/// What a frame pays when the building changes: who stands where is found again, and the ground is painted again.
fn street(implementers: usize, reviewers: usize) {
    /// Of a window of 1920x1080 with two pixels for each one of the art.
    const VIEW: SeenPart = SeenPart {
        left: -480,
        top: -120,
        right: 480,
        bottom: 420,
    };
    let scene = scene_with(implementers, reviewers, Situation::Working, NOON);
    let street = quiet_street_of(&scene);
    let average = |work: &dyn Fn()| {
        let start = Instant::now();
        for _ in 0..TIMES {
            work();
        }
        start.elapsed().as_secs_f64() * 1000.0 / f64::from(TIMES)
    };
    let list = || StreetComposer::default().pictures(&street, &scene.sky, &scene.characters, VIEW);
    let pictures = list();
    let of_the_building = average(&|| {
        black_box(list());
    });
    // Each one of them once, as the window does.
    let ground: HashSet<Picture> = pictures
        .behind_the_office
        .iter()
        .map(|placed| placed.picture)
        .filter(|picture| matches!(picture, Picture::Street(street) if street.is_ground()))
        .collect();
    let of_the_ground = average(&|| {
        for picture in &ground {
            black_box(picture.paint(OfficeStyle::default()));
        }
    });
    println!(
        "the street of a new building, 1+{implementers}+{reviewers}: {of_the_building:.2} ms for the places, \
         {of_the_ground:.2} ms for {} pieces of the ground",
        ground.len()
    );
}

fn of_people(implementers: usize, reviewers: usize) -> HashSet<Picture> {
    let team = std::iter::once(Role::Orchestrator)
        .chain((1..=implementers).map(Role::Implementer))
        .chain((1..=reviewers).map(Role::Reviewer));
    let mut pictures = HashSet::new();
    for role in team {
        for pose in Pose::ALL {
            for facing in pose.directions() {
                for frame in 0..pose.frames() {
                    let parts = [PartOfThePerson::BelowTheSeat, PartOfThePerson::Body];
                    pictures.extend(parts.map(|part| Picture::Person {
                        role,
                        pose,
                        facing: *facing,
                        frame,
                        part,
                    }));
                }
            }
        }
        let lights = 0..Pose::Typing.frames();
        pictures.extend(lights.map(|frame| Picture::ScreenLightOnPerson {
            role,
            facing: Direction::NorthWest,
            frame,
        }));
    }
    pictures
}

/// Everything that is not a person, in all the states.
fn of_the_office(style: OfficeStyle, implementers: usize, reviewers: usize) -> HashSet<Picture> {
    use Situation::{Failed, NeedsYou, OutOfUsage, OutOfWeeklyUsage, Waiting, Working};
    let mut pictures = HashSet::from(Balloon::ALL.map(Picture::Balloon));
    for situation in [
        Waiting,
        Working,
        NeedsYou,
        Failed,
        OutOfUsage,
        OutOfWeeklyUsage,
    ] {
        for hour in [NOON, NIGHT] {
            let scene = scene_with(implementers, reviewers, situation, hour);
            let all = office_pictures(&scene, style).into_iter();
            let all = all.map(|placed| placed.picture);
            pictures.extend(all.filter(|picture| {
                !matches!(
                    picture,
                    Picture::Person { .. } | Picture::ScreenLightOnPerson { .. }
                )
            }));
        }
    }
    pictures
}

fn scene_with(implementers: usize, reviewers: usize, situation: Situation, hour: Time) -> Scene {
    let facts = OfficeFacts {
        orchestrator: situation,
        implementers: vec![situation; implementers],
        reviewers: vec![situation; reviewers],
        is_running: true,
        outcome: None,
        rejected_by: Vec::new(),
        may_be_corrected: false,
        has_less_movement: false,
        has_balloons: true,
    };
    scene_of(facts, hour)
}

fn of_the_sky(sky: &Sky) -> HashSet<Picture> {
    let colors = SkyColors::of(sky);
    let height = HEIGHT_OF_THE_SKY;
    let clouds = (0..sky.clouds.len()).map(|number| Picture::Cloud { number, colors });
    [
        Picture::Sky { height, colors },
        Picture::Skyline(colors),
        Picture::Sun,
        Picture::Moon,
        Picture::Stars,
    ]
    .into_iter()
    .chain(clouds)
    .collect()
}
