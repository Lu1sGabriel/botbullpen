//! The films of the movements of the interface. Only the window is in them, and the mouse of the user is never used: each event goes to egui alone.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::window::RequestRedraw;
use bevy_egui::egui::{Event, Modifiers, PointerButton, Pos2, pos2};
use bevy_egui::{EguiInput, PrimaryEguiContext};
use botbullpen::agents::{AgentEvent, PermissionRequest};
use botbullpen::orchestration::{Role, RunEvent, RunFailure};
use botbullpen::presentation::run_failure;
use botbullpen_desktop::office_state::{BridgeEvent, OfficeState};
use botbullpen_desktop::screen::{Office, UserAction};

use crate::demo_screenshots::{REQUEST, take_picture};

/// Of the film, whatever the computer takes for each image: 50 in each second, the most that a GIF can show.
const BETWEEN_IMAGES: Duration = Duration::from_millis(20);
/// Before anything moves, in images. The first ones load the pictures.
const BEFORE_THE_FILM: u32 = 60;

enum Cue {
    /// The mouse goes there in that many images.
    Move(Pos2, u32),
    Press,
    Release,
    /// Nothing happens for that many images.
    Wait(u32),
    Act(UserAction),
    /// Something else of the office, which is not an action of the user.
    Change(fn(&mut OfficeState)),
}

#[derive(Resource)]
struct InterfaceFilm {
    folder: PathBuf,
    cues: VecDeque<Cue>,
    image: u32,
    mouse: Pos2,
    /// From where the mouse left, and how many images ago.
    going: Option<(Pos2, u32)>,
    waited: u32,
    /// Of the last image, for what each one really took.
    drawn_at: Instant,
}

pub fn play(app: &mut App, folder: PathBuf, name: &str) -> Result<(), String> {
    let cues = match name {
        "painel" => the_panel(),
        "configuracoes" => the_settings(),
        "botao" => the_button(),
        "pedido" => the_request(),
        "ampliar" => the_larger_panel(),
        "menu" => the_menu_and_the_dialog(),
        "avisos" => the_notices(),
        "estado" => the_states(),
        other => return Err(format!("filme desconhecido: {other}")),
    };
    app.insert_resource(TimeUpdateStrategy::ManualDuration(BETWEEN_IMAGES))
        .insert_resource(InterfaceFilm {
            folder,
            cues: cues.into(),
            image: 0,
            mouse: pos2(560.0, 420.0),
            going: None,
            waited: 0,
            drawn_at: Instant::now(),
        })
        .add_systems(Update, go_on);
    Ok(())
}

/// Of a window of 1024x640.
const IMPLEMENTER: Pos2 = pos2(752.0, 165.0);
const REVIEWER: Pos2 = pos2(282.0, 174.0);
const CLOSE: Pos2 = pos2(978.0, 122.0);
const ENLARGE: Pos2 = pos2(910.0, 122.0);
/// The same button, in the enlarged panel.
const REDUCE: Pos2 = pos2(910.0, 122.0);
const PROJECT: Pos2 = pos2(80.0, 26.0);
const MODE: Pos2 = pos2(470.0, 26.0);
const SETTINGS: Pos2 = pos2(985.0, 26.0);
const ORCHESTRATOR: Role = Role::Orchestrator;
const LIGHT: Pos2 = pos2(720.0, 169.0);
const DARK: Pos2 = pos2(791.0, 169.0);

fn click(place: Pos2) -> [Cue; 5] {
    [
        Cue::Move(place, 18),
        Cue::Wait(8),
        Cue::Press,
        Cue::Wait(5),
        Cue::Release,
    ]
}

fn the_panel() -> Vec<Cue> {
    let mut cues = vec![Cue::Wait(10)];
    cues.extend(click(IMPLEMENTER));
    cues.push(Cue::Wait(35));
    cues.extend(click(CLOSE));
    cues.push(Cue::Wait(35));
    cues
}

fn the_settings() -> Vec<Cue> {
    let mut cues = vec![Cue::Wait(10)];
    cues.extend(click(SETTINGS));
    cues.push(Cue::Wait(35));
    cues.extend(click(REVIEWER));
    cues.push(Cue::Wait(35));
    cues.extend(click(SETTINGS));
    cues.push(Cue::Wait(35));
    cues
}

fn the_button() -> Vec<Cue> {
    let mut cues = vec![Cue::Act(UserAction::OpenSettings), Cue::Wait(30)];
    cues.extend(click(DARK));
    cues.push(Cue::Wait(30));
    cues.extend(click(LIGHT));
    cues.push(Cue::Wait(30));
    cues.push(Cue::Move(pos2(850.0, 230.0), 15));
    cues.push(Cue::Wait(15));
    cues
}

fn the_larger_panel() -> Vec<Cue> {
    let mut cues = vec![
        Cue::Act(UserAction::OpenPerson(ORCHESTRATOR)),
        Cue::Wait(30),
    ];
    cues.extend(click(ENLARGE));
    cues.push(Cue::Wait(35));
    cues.extend(click(REDUCE));
    cues.push(Cue::Wait(35));
    cues
}

fn the_menu_and_the_dialog() -> Vec<Cue> {
    let mut cues = vec![Cue::Wait(10)];
    cues.extend(click(PROJECT));
    cues.push(Cue::Wait(25));
    cues.extend(click(MODE));
    cues.push(Cue::Wait(10));
    cues.extend(click(MODE));
    cues.push(Cue::Wait(25));
    cues.push(Cue::Act(UserAction::AskForConnectors));
    cues.push(Cue::Wait(35));
    cues.push(Cue::Act(UserAction::DismissDialog));
    cues.push(Cue::Wait(10));
    cues
}

fn the_notices() -> Vec<Cue> {
    vec![
        Cue::Wait(10),
        Cue::Change(|office| {
            let failure = RunFailure::Other("a pasta do projeto sumiu".to_owned());
            office.start_failed(run_failure(&failure));
        }),
        Cue::Wait(35),
        Cue::Act(UserAction::Copied),
        Cue::Wait(200),
    ]
}

/// The panel is closed, for the plates to be seen.
fn the_states() -> Vec<Cue> {
    let mut cues = begin_a_run();
    cues.extend([
        Cue::Act(UserAction::ClosePanel),
        Cue::Wait(40),
        Cue::Change(|office| tell(office, ORCHESTRATOR, AgentEvent::Finished)),
        Cue::Wait(15),
        Cue::Change(|office| {
            tell(
                office,
                Role::Implementer(1),
                AgentEvent::Started { model: None },
            );
        }),
        Cue::Wait(40),
    ]);
    cues
}

fn tell(office: &mut OfficeState, role: Role, event: AgentEvent) {
    office.receive(BridgeEvent::Run(RunEvent::Agent { role, event }));
}

fn begin_a_run() -> Vec<Cue> {
    vec![
        Cue::Act(UserAction::AcceptNotice),
        Cue::Change(|office| {
            if let Some(request) = office.request_mut() {
                request.push_str(REQUEST);
            }
        }),
        Cue::Act(UserAction::Start),
        Cue::Act(UserAction::AcceptNotice),
        Cue::Wait(5),
    ]
}

/// It arrives while the panel still comes from the side.
fn the_request() -> Vec<Cue> {
    let mut cues = begin_a_run();
    cues.extend([
        Cue::Act(UserAction::OpenPerson(ORCHESTRATOR)),
        Cue::Wait(3),
        Cue::Change(|office| {
            // Nobody waits for the answer.
            let (reply, _) = sync_channel(1);
            let request = PermissionRequest::new("Bash".to_owned(), "npm test".to_owned(), reply);
            tell(office, ORCHESTRATOR, AgentEvent::Permission(request));
        }),
        Cue::Wait(12),
    ]);
    cues
}

fn go_on(world: &mut World) {
    world.write_message(RequestRedraw);
    world.resource_scope(|world, mut film: Mut<InterfaceFilm>| {
        film.image += 1;
        if film.image <= BEFORE_THE_FILM {
            return;
        }
        let image = film.image - BEFORE_THE_FILM;
        if !next_cue(world, &mut film) {
            // The last images still have to come from the graphics card.
            film.waited += 1;
            if film.waited > 30 {
                world.write_message(AppExit::Success);
            }
            return;
        }
        let Pos2 { x, y } = film.mouse;
        let took = film.drawn_at.elapsed().as_secs_f64() * 1000.0;
        film.drawn_at = Instant::now();
        println!("imagem {image:04} mouse {x:.0} {y:.0} depois de {took:.1} ms");
        take_picture(world, film.folder.join(format!("{image:04}.bmp")));
    });
}

/// `false` when the film ended.
fn next_cue(world: &mut World, film: &mut InterfaceFilm) -> bool {
    let button = |pressed, pos| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let Some(cue) = film.cues.front() else {
        return false;
    };
    let is_over = match cue {
        Cue::Move(to, images) => {
            let (from, passed) = film.going.unwrap_or((film.mouse, 0));
            #[expect(clippy::cast_precision_loss, reason = "a movement has few images")]
            let part = (passed + 1) as f32 / *images as f32;
            film.mouse = from + (*to - from) * part;
            film.going = Some((from, passed + 1));
            let is_over = passed + 1 >= *images;
            send(world, Event::PointerMoved(film.mouse));
            is_over
        }
        Cue::Press => {
            send(world, button(true, film.mouse));
            true
        }
        Cue::Release => {
            send(world, button(false, film.mouse));
            true
        }
        Cue::Wait(images) => {
            film.waited += 1;
            film.waited >= *images
        }
        Cue::Act(action) => {
            world.write_message(action.clone());
            true
        }
        Cue::Change(change) => {
            change(&mut world.resource_mut::<Office>().0);
            true
        }
    };
    if is_over {
        film.cues.pop_front();
        film.going = None;
        film.waited = 0;
    }
    true
}

fn send(world: &mut World, event: Event) {
    let mut inputs = world.query_filtered::<&mut EguiInput, With<PrimaryEguiContext>>();
    if let Ok(mut input) = inputs.single_mut(world) {
        input.events.push(event);
    }
}
