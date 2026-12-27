//! Plays a whole run by itself, with its correction, then two new people and a run that is stopped, and saves many images
//! of it, to see how the office moves. Only the window is in them.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use botbullpen_desktop::office_state::{OfficeState, Phase};
use botbullpen_desktop::screen::{Office, UserAction};

use crate::demo_screenshots::{REQUEST, take_picture};

/// The images of a film are this far from each other.
const BETWEEN_IMAGES: Duration = Duration::from_millis(125);
/// Before the run, between its two parts and after it: long enough to see everybody rest or celebrate.
const PAUSE: Duration = Duration::from_secs(5);
/// Before the first run, for somebody who waits to have a balloon.
const REST: Duration = Duration::from_secs(22);
/// For the reviewer to take the criticism to the implementer.
const CRITICISM: Duration = Duration::from_secs(14);
/// How long somebody waves before this example says no.
const BEFORE_THE_ANSWER: Duration = Duration::from_secs(3);

#[derive(Resource)]
struct Film {
    folder: PathBuf,
    images: u32,
    next_image: Instant,
    part: Part,
    part_since: Instant,
    /// The request on the screen, and since when.
    asked_since: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    BeforeTheRun,
    Run,
    /// The result says that the work was rejected.
    BeforeTheCorrection,
    Correction,
    /// Everybody celebrates.
    AfterTheRun,
    /// The place of each new person is put together.
    NewImplementer,
    NewReviewer,
    StoppedRun,
    End,
}

pub fn play(app: &mut App, folder: PathBuf) {
    let now = Instant::now();
    app.insert_resource(Film {
        folder,
        images: 0,
        next_image: now,
        part: Part::BeforeTheRun,
        part_since: now,
        asked_since: None,
    })
    .add_systems(Update, go_on);
}

fn go_on(world: &mut World) {
    // Only an example draws without a pause.
    world.write_message(RequestRedraw);
    world.resource_scope(|world, mut film: Mut<Film>| {
        let now = Instant::now();
        if now >= film.next_image {
            film.next_image = now + BETWEEN_IMAGES;
            film.images += 1;
            let name = format!("{:04}.bmp", film.images);
            take_picture(world, film.folder.join(name));
        }
        say_no(&mut world.resource_mut::<Office>().0, &mut film, now);
        play_part(world, &mut film, now);
    });
}

/// Nobody is there to answer the card, and the film cannot stop there. It never allows anything.
fn say_no(office: &mut OfficeState, film: &mut Film, now: Instant) {
    let Some(request) = office.current_request().map(|request| request.id) else {
        film.asked_since = None;
        return;
    };
    let since = *film.asked_since.get_or_insert(now);
    if now.duration_since(since) >= BEFORE_THE_ANSWER && office.deny(request, now).is_some() {
        film.asked_since = None;
    }
}

fn play_part(world: &mut World, film: &mut Film, now: Instant) {
    let office = &mut world.resource_mut::<Office>().0;
    let pause = match film.part {
        Part::BeforeTheRun => REST,
        Part::BeforeTheCorrection => CRITICISM,
        _ => PAUSE,
    };
    let has_paused = now.duration_since(film.part_since) >= pause;
    let has_ended = *office.phase() == Phase::Ended;
    let next = match film.part {
        Part::BeforeTheRun if has_paused => {
            if let Some(request) = office.request_mut() {
                request.push_str(REQUEST);
            }
            world.write_message(UserAction::Start);
            world.write_message(UserAction::AcceptNotice);
            Part::Run
        }
        Part::Run if has_paused && has_ended => Part::BeforeTheCorrection,
        Part::BeforeTheCorrection if has_paused => {
            office.prepare_correction();
            world.write_message(UserAction::Start);
            Part::Correction
        }
        Part::Correction if has_paused && has_ended => Part::AfterTheRun,
        Part::AfterTheRun if has_paused => {
            world.write_message(UserAction::AddImplementer);
            Part::NewImplementer
        }
        Part::NewImplementer if has_paused => {
            world.write_message(UserAction::AddReviewer);
            Part::NewReviewer
        }
        Part::NewReviewer if has_paused => {
            if let Some(request) = office.request_mut() {
                request.push_str(REQUEST);
            }
            world.write_message(UserAction::Start);
            Part::StoppedRun
        }
        Part::StoppedRun if has_paused => {
            world.write_message(UserAction::StopAll);
            Part::End
        }
        Part::End if has_paused => {
            world.write_message(AppExit::Success);
            Part::End
        }
        same => same,
    };
    if next != film.part {
        film.part = next;
        film.part_since = now;
    }
}
