//! Opens the window with the agents of the demonstration, which spend no quota and change only a temporary
//! folder: `cargo run -p botbullpen-desktop --example demo`.
//!
//! The window opens maximized, as the one of the program. With `--size`, with the pictures and with the measure it has a
//! fixed size, which is 1280x800 when no other one is given.
//!
//! Options, all of them for this example only:
//! - `--light` or `--dark`: the theme, instead of the one of the system;
//! - `--large-team`: three implementers and three reviewers;
//! - `--team 5x4`: that many implementers and reviewers;
//! - `--looks`: everybody with a look by chance, as the user can choose in the settings;
//! - `--style corporate`: how the office looks: `startup`, `corporate` or `gamer`;
//! - `--size 1024x640`: the size of the window;
//! - `--scale 1.25`: the scale of Windows, instead of the one of the monitor;
//! - `--full-screen`: as the user can choose in the settings;
//! - `--hour 21:30`: the hour in the office, instead of the one of the computer;
//! - `--day-in 60`: a whole day passes in that many seconds, from that hour;
//! - `--less-movement`: as the user can choose in the settings;
//! - `--stop-in-another-program`: the same, for when the user is in another program;
//! - `--run`: starts a run by itself, with agents that work for minutes;
//! - `--pace 10`: with `--run`, how many seconds the agents wait before each message;
//! - `--everybody works` or `--everybody walks`: all the team at the same time, which no run does. No agent runs;
//! - `--busy`: with `--run`, they tell something every second and a half instead;
//! - `--with-panel`: with `--run`, opens the panel of the first agent;
//! - `--with-result`: opens the panel of an invented result with the largest diff, and stays at rest;
//! - `--minimized`: minimizes the window after it opens;
//! - `--screenshots <folder>`: goes through the screens by itself, saves an image of each one and closes;
//! - `--panels <folder>`: the same for the panel of a person and the permission requests, and it never allows one;
//! - `--results <folder>`: the same for the panel of the result and the correction, and it denies every request;
//! - `--settings <folder>`: the same for the project, the check of the programs and the settings;
//! - `--introduction`: opens as in the first use, with an invented computer where nothing is really installed;
//! - `--introduction-pictures <folder>`: goes through the introduction by itself and saves an image of each step;
//! - `--film <folder>`: plays a whole run by itself, then a larger team and "Parar tudo", saves 8 images for
//!   each second and closes;
//! - `--interface-film <folder>`, with `--film-of painel`, `ampliar`, `configuracoes`, `botao`, `menu`, `avisos`, `estado` or
//!   `pedido`: the movements of the interface;
//! - `--measure`: tells how many frames were drawn in 60 seconds, and closes.
//!
//! With the pictures, the films, `--measure` and `--with-result` the window opens without the focus of the system and never
//! asks for it: nobody uses the mouse there, and whoever is at the computer goes on writing in another program.
//!
//! It never reads or writes the settings of the user.

#![expect(
    clippy::needless_pass_by_value,
    reason = "a system of Bevy receives its parameters by value"
)]

mod demo_agents;
mod demo_film;
mod demo_movements;
mod demo_screenshots;
mod demo_setup;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, iter, process, thread};

use bevy::app::AppExit;
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, RequestRedraw};
use botbullpen::agents::AgentEvent;
use botbullpen::orchestration::{Role, RunEvent};
use botbullpen_desktop::agent_factory::AgentFactory;
use botbullpen_desktop::failure_log::hide_text_of_panics;
use botbullpen_desktop::office_state::{BridgeEvent, Phase};
use botbullpen_desktop::office_style::OfficeStyle;
use botbullpen_desktop::pixel_art::PersonLook;
use botbullpen_desktop::screen::{AgentSource, Office, ScreenPlugin, TimeOfDay, UserAction};
use botbullpen_desktop::user_settings::{LoadedSettings, ThemeChoice, UserSettings};
use jiff::civil::Time as Hour;
use jiff::{SignedDuration, ZonedDateTime};

use crate::demo_agents::abandoned_folders::delete_abandoned_folders;
use crate::demo_agents::{DemoProject, Pace};

/// After it, the window stopped loading and is at rest.
const BEFORE_THE_MEASURE: Duration = Duration::from_secs(10);
const MEASURE: Duration = Duration::from_secs(60);

/// The first one types during the whole measure.
const AT_WORK_FOR_MINUTES: Pace = Pace {
    before_each_message: Duration::from_secs(40),
    expiry: Duration::from_secs(5),
    rounds_of_reading: 1,
};
/// Longer than the measure, before the first permission request.
const BUSY_FOR_A_MINUTE: Pace = Pace {
    before_each_message: Duration::from_millis(1_500),
    expiry: Duration::from_secs(5),
    rounds_of_reading: 8,
};

/// What the whole team does at the same time.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Everybody {
    Works,
    Walks,
}

/// Long enough for a sheet to get to the next desk.
const BEFORE_THE_NEXT_WALK: Duration = Duration::from_secs(4);
const BEFORE_THE_NEXT_FILE: Duration = Duration::from_secs(3);

/// How long the agents have to leave the project after the window closed.
const LONGEST_END: Duration = Duration::from_secs(20);

#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is an option of the command line, and any of them can go together"
)]
struct Options {
    theme: ThemeChoice,
    has_large_team: bool,
    /// How many implementers and reviewers.
    team: Option<(usize, usize)>,
    has_looks: bool,
    style: OfficeStyle,
    size: Option<Vec2>,
    scale: Option<f32>,
    hour: Option<Hour>,
    /// In how many seconds a day passes.
    day_in: Option<f64>,
    has_less_movement: bool,
    stops_in_another_program: bool,
    is_full_screen: bool,
    is_run: bool,
    pace: Option<Duration>,
    everybody: Option<Everybody>,
    is_busy: bool,
    has_panel: bool,
    has_result: bool,
    is_minimized: bool,
    screenshots: Option<PathBuf>,
    panels: Option<PathBuf>,
    results: Option<PathBuf>,
    settings: Option<PathBuf>,
    has_introduction: bool,
    introduction: Option<PathBuf>,
    film: Option<PathBuf>,
    interface_film: Option<PathBuf>,
    film_of: String,
    is_measure: bool,
}

impl Options {
    fn read(mut arguments: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--light" => options.theme = ThemeChoice::Light,
                "--dark" => options.theme = ThemeChoice::Dark,
                "--large-team" => options.has_large_team = true,
                "--team" => {
                    let team = arguments.next().and_then(|team| parse_team(&team));
                    options.team = Some(team.ok_or("--team precisa de algo como 5x4")?);
                }
                "--style" => {
                    let style = arguments.next().and_then(|style| parse_style(&style));
                    options.style =
                        style.ok_or("--style precisa de startup, corporate ou gamer")?;
                }
                "--looks" => options.has_looks = true,
                "--less-movement" => options.has_less_movement = true,
                "--stop-in-another-program" => options.stops_in_another_program = true,
                "--full-screen" => options.is_full_screen = true,
                "--run" => options.is_run = true,
                "--pace" => {
                    let seconds = arguments.next().and_then(|seconds| seconds.parse().ok());
                    let seconds = seconds.ok_or("--pace precisa de segundos")?;
                    options.pace = Some(Duration::from_secs(seconds));
                }
                "--everybody" => {
                    options.everybody = Some(match arguments.next().as_deref() {
                        Some("works") => Everybody::Works,
                        Some("walks") => Everybody::Walks,
                        _ => return Err("--everybody precisa de works ou walks".to_owned()),
                    });
                }
                "--busy" => options.is_busy = true,
                "--with-panel" => options.has_panel = true,
                "--with-result" => options.has_result = true,
                "--minimized" => options.is_minimized = true,
                "--measure" => options.is_measure = true,
                "--introduction" => options.has_introduction = true,
                "--introduction-pictures" => {
                    let folder = arguments
                        .next()
                        .ok_or("--introduction-pictures precisa de uma pasta")?;
                    options.introduction = Some(folder.into());
                    options.has_introduction = true;
                }
                "--hour" => {
                    let hour = arguments.next().and_then(|hour| hour.parse().ok());
                    options.hour = Some(hour.ok_or("--hour precisa de algo como 21:30")?);
                }
                "--day-in" => {
                    let seconds = arguments.next().and_then(|seconds| seconds.parse().ok());
                    let seconds = seconds.filter(|seconds| *seconds >= 1.0);
                    options.day_in = Some(seconds.ok_or("--day-in precisa de segundos")?);
                }
                "--film" => {
                    let folder = arguments.next().ok_or("--film precisa de uma pasta")?;
                    options.film = Some(folder.into());
                }
                "--interface-film" => {
                    let folder = arguments
                        .next()
                        .ok_or("--interface-film precisa de uma pasta")?;
                    options.interface_film = Some(folder.into());
                }
                "--film-of" => {
                    options.film_of = arguments.next().ok_or("--film-of precisa de um nome")?;
                }
                "--panels" => {
                    let folder = arguments.next().ok_or("--panels precisa de uma pasta")?;
                    options.panels = Some(folder.into());
                }
                "--results" => {
                    let folder = arguments.next().ok_or("--results precisa de uma pasta")?;
                    options.results = Some(folder.into());
                }
                "--settings" => {
                    let folder = arguments.next().ok_or("--settings precisa de uma pasta")?;
                    options.settings = Some(folder.into());
                }
                "--size" => {
                    let size = arguments.next().and_then(|size| parse_size(&size));
                    options.size = Some(size.ok_or("--size precisa de algo como 1024x640")?);
                }
                "--scale" => {
                    let scale = arguments.next().and_then(|scale| scale.parse().ok());
                    let scale = scale.filter(|scale| (0.5..=4.0).contains(scale));
                    options.scale = Some(scale.ok_or("--scale precisa de algo como 1.25")?);
                }
                "--screenshots" => {
                    let folder = arguments
                        .next()
                        .ok_or("--screenshots precisa de uma pasta")?;
                    options.screenshots = Some(folder.into());
                }
                other => return Err(format!("opção desconhecida: {other}")),
            }
        }
        Ok(options)
    }

    /// Whether it goes through the screens by itself, for pictures or a film.
    fn takes_pictures(&self) -> bool {
        let pictures = [
            &self.screenshots,
            &self.panels,
            &self.results,
            &self.settings,
            &self.film,
            &self.interface_film,
            &self.introduction,
        ];
        pictures.into_iter().any(Option::is_some)
    }

    /// Whether nobody is going to use the window: it only shows itself to a file or to a measure.
    fn is_without_the_user(&self) -> bool {
        self.takes_pictures() || self.is_measure || self.has_result
    }

    /// Whatever has to be compared with another time needs the same size.
    fn has_fixed_size(&self) -> bool {
        self.size.is_some() || self.scale.is_some() || self.is_measure || self.takes_pictures()
    }
}

fn parse_team(team: &str) -> Option<(usize, usize)> {
    let (implementers, reviewers) = team.split_once('x')?;
    let count = |text: &str| text.parse().ok().filter(|count| *count > 0);
    Some((count(implementers)?, count(reviewers)?))
}

fn parse_style(style: &str) -> Option<OfficeStyle> {
    match style {
        "startup" => Some(OfficeStyle::Startup),
        "corporate" => Some(OfficeStyle::Corporate),
        "gamer" => Some(OfficeStyle::GamerStudio),
        _ => None,
    }
}

fn parse_size(size: &str) -> Option<Vec2> {
    let (width, height) = size.split_once('x')?;
    Some(Vec2::new(width.parse().ok()?, height.parse().ok()?))
}

fn main() -> Result<(), Box<dyn Error>> {
    hide_text_of_panics();
    let options = Options::read(env::args().skip(1))?;
    // It may have a lot to delete, and the window does not wait. What is left when this one closes waits for the next.
    thread::spawn(|| delete_abandoned_folders(&env::temp_dir()));
    let project = DemoProject::create()?;
    let mut pace = if options.is_busy {
        BUSY_FOR_A_MINUTE
    } else if options.is_run {
        AT_WORK_FOR_MINUTES
    } else {
        Pace::default()
    };
    if let Some(before_each_message) = options.pace {
        pace.before_each_message = before_each_message;
    }
    let mut agents = project.agents(pace);
    if options.screenshots.is_some() {
        agents = demo_screenshots::slow_to_stop(agents);
    }

    let exit = open_window(&options, &project, Arc::clone(&agents))?;

    // The window can close by force, and the project has to be there until the last agent leaves it.
    let closed = Instant::now();
    while Arc::strong_count(&agents) > 1 && closed.elapsed() < LONGEST_END {
        thread::sleep(Duration::from_millis(20));
    }
    drop(project);
    match exit {
        AppExit::Success => Ok(()),
        AppExit::Error(code) => process::exit(code.get().into()),
    }
}

fn settings(project: &DemoProject, options: &Options) -> UserSettings {
    let mut settings = project.settings();
    settings.theme = options.theme;
    settings.reduce_motion = options.has_less_movement;
    settings.stop_animations_in_another_program = options.stops_in_another_program;
    settings.full_screen = options.is_full_screen;
    settings.office_style = options.style;
    if let Some((implementers, reviewers)) = options.team {
        let team = &mut settings.team;
        team.implementers = vec![team.implementers[0].clone(); implementers];
        team.reviewers = vec![team.reviewers[0].clone(); reviewers];
    }
    settings.is_introduction_unfinished = options.has_introduction;
    if options.has_introduction {
        // Nobody chose one before the first use.
        settings.recent_projects.clear();
    }
    if options.has_large_team {
        let team = &mut settings.team;
        team.implementers = vec![team.implementers[0].clone(); 3];
        team.reviewers.push(team.reviewers[0].clone());
        team.implementers_use_mcp_servers = true;
    }
    if options.has_looks {
        choose_looks(&mut settings);
    }
    settings
}

/// The same ones every time.
fn choose_looks(settings: &mut UserSettings) {
    let implementers = (1..=settings.team.implementers.len()).map(Role::Implementer);
    let reviewers = (1..=settings.team.reviewers.len()).map(Role::Reviewer);
    let everybody = iter::once(Role::Orchestrator)
        .chain(implementers)
        .chain(reviewers);
    for (seed, role) in (1..).zip(everybody) {
        settings
            .looks
            .choose(role, PersonLook::by_chance(role, seed));
    }
}

fn open_window(
    options: &Options,
    project: &DemoProject,
    agents: AgentFactory,
) -> Result<AppExit, Box<dyn Error>> {
    let mut app = App::new();
    app.add_plugins(ScreenPlugin {
        data_folder: Some(project.data_folder().to_owned()),
        settings: LoadedSettings::Found(settings(project, options)),
        agents: AgentSource::Fixed(agents),
        checks: if options.settings.is_some() {
            demo_screenshots::checks()
        } else {
            demo_agents::checks()
        },
        setup: demo_setup::invented_setup(),
    });
    if options.is_without_the_user() {
        // Whoever uses the computer goes on writing in another program. A system of `Startup` would be too late: the window
        // is already there.
        let world = app.world_mut();
        let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
        windows.single_mut(world)?.focused = false;
    }
    let (size, scale) = (options.size, options.scale);
    if options.has_fixed_size() {
        app.add_systems(
            Startup,
            move |mut window: Single<&mut Window, With<PrimaryWindow>>| {
                // In the place of what the program asked for, which nobody did yet.
                window.set_maximized(false);
                if scale.is_some() {
                    window.resolution.set_scale_factor_override(scale);
                }
                if let Some(size) = size {
                    window.resolution.set(size.x, size.y);
                }
            },
        );
    }
    app.insert_resource(time_of_day(options));
    if options.is_run {
        app.add_systems(Update, start_a_run);
    }
    if let Some(everybody) = options.everybody {
        app.add_systems(PostStartup, start_without_agents);
        app.add_systems(Update, keep_everybody_busy(everybody));
    }
    if options.has_panel {
        app.add_systems(Update, open_a_panel);
    }
    if options.has_result {
        app.add_systems(PostStartup, demo_screenshots::show_the_largest_diff);
    }
    if options.is_minimized {
        app.add_systems(Update, minimize);
    }
    if let Some(folder) = &options.film {
        demo_film::play(&mut app, folder.clone());
    }
    if let Some(folder) = &options.screenshots {
        demo_screenshots::play(&mut app, folder.clone());
    }
    if let Some(folder) = &options.panels {
        demo_screenshots::play_panels(&mut app, folder.clone());
    }
    if let Some(folder) = &options.results {
        demo_screenshots::play_results(&mut app, folder.clone());
    }
    if let Some(folder) = &options.settings {
        demo_screenshots::play_settings(&mut app, folder.clone());
    }
    if let Some(folder) = &options.interface_film {
        demo_movements::play(&mut app, folder.clone(), &options.film_of)?;
    }
    if let Some(folder) = &options.introduction {
        demo_screenshots::play_introduction(&mut app, folder.clone());
    }
    if options.is_measure {
        app.add_systems(Last, count_frames);
    }
    Ok(app.run())
}

fn time_of_day(options: &Options) -> TimeOfDay {
    let first = options.hour;
    let Some(day_in) = options.day_in else {
        return TimeOfDay(Box::new(move || {
            first.unwrap_or_else(|| ZonedDateTime::now().time())
        }));
    };
    let start = Instant::now();
    let first = first.unwrap_or_else(|| ZonedDateTime::now().time());
    let times_faster = 24.0 * 60.0 * 60.0 / day_in;
    TimeOfDay(Box::new(move || {
        let passed = start.elapsed().as_secs_f64() * times_faster;
        first.wrapping_add(SignedDuration::from_secs_f64(passed))
    }))
}

/// One step in each frame, because the state changes only after it.
fn start_a_run(
    mut office: ResMut<Office>,
    mut writer: MessageWriter<UserAction>,
    mut redraw: MessageWriter<RequestRedraw>,
    mut steps: Local<u8>,
) {
    match *steps {
        0 => {
            if let Some(request) = office.0.request_mut() {
                request.push_str(demo_screenshots::REQUEST);
            }
            writer.write(UserAction::Start);
        }
        1 => {
            writer.write(UserAction::AcceptNotice);
        }
        _ => return,
    }
    *steps += 1;
    redraw.write(RequestRedraw);
}

/// Only the window knows of this run: no agent gets an order.
fn start_without_agents(mut office: ResMut<Office>) {
    let office = &mut office.0;
    office.accept_notice();
    if let Some(request) = office.request_mut() {
        request.push_str(demo_screenshots::REQUEST);
    }
    if let Err(refusal) = office.start() {
        eprintln!("A execução inventada não começou: {refusal:?}");
    }
}

/// Everybody starts together, and then reads one file after the other. Or every other implementer takes the work to the next
/// one, who works, and then it is the turn of those: half of them goes while the other half comes back.
fn keep_everybody_busy(
    everybody: Everybody,
) -> impl FnMut(ResMut<Office>, Res<Time<Real>>, MessageWriter<RequestRedraw>) {
    let pause = match everybody {
        Everybody::Works => BEFORE_THE_NEXT_FILE,
        Everybody::Walks => BEFORE_THE_NEXT_WALK,
    };
    let mut last = None;
    let mut times = 0_usize;
    move |mut office, time, mut redraw| {
        let now = time.elapsed();
        if last.is_some_and(|last| now.saturating_sub(last) < pause) {
            return;
        }
        last = Some(now);
        let events = |role| match everybody {
            Everybody::Works if times > 0 => vec![AgentEvent::ToolUse {
                name: "Read".to_owned(),
                summary: format!("pagina{times}.html"),
            }],
            Everybody::Walks if times > 0 && is_the_turn_of(role, times) => vec![
                AgentEvent::Text("Pronto, pode conferir.".to_owned()),
                AgentEvent::Finished,
            ],
            _ => vec![AgentEvent::Started { model: None }],
        };
        let team = &office.0.settings().team;
        let implementers = (1..=team.implementers.len()).map(Role::Implementer);
        let reviewers = (1..=team.reviewers.len()).map(Role::Reviewer);
        let roles: Vec<Role> = implementers.chain(reviewers).collect();
        for role in roles {
            for event in events(role) {
                let event = RunEvent::Agent { role, event };
                office.0.receive(BridgeEvent::Run(event));
            }
        }
        times += 1;
        redraw.write(RequestRedraw);
    }
}

fn is_the_turn_of(role: Role, times: usize) -> bool {
    matches!(role, Role::Implementer(number) if number % 2 == times % 2)
}

fn open_a_panel(
    office: Res<Office>,
    mut writer: MessageWriter<UserAction>,
    mut is_done: Local<bool>,
) {
    if !*is_done && *office.0.phase() == Phase::Running {
        writer.write(UserAction::OpenPerson(Role::Orchestrator));
        *is_done = true;
    }
}

fn minimize(
    time: Res<Time<Real>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    mut is_done: Local<bool>,
) {
    if !*is_done && time.elapsed() >= BEFORE_THE_MEASURE / 2 {
        window.set_minimized(true);
        *is_done = true;
    }
}

/// It asks for no frame, so it only tells the result in the first one after the end of the time.
fn count_frames(
    time: Res<Time<Real>>,
    frames: Res<FrameCount>,
    mut start: Local<Option<(Duration, u32)>>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed();
    match *start {
        None if now >= BEFORE_THE_MEASURE => {
            *start = Some((now, frames.0));
            println!("medida: começou");
        }
        Some((begin, first)) if now.saturating_sub(begin) >= MEASURE => {
            let seconds = now.saturating_sub(begin).as_secs_f32();
            println!("medida: {} quadros em {seconds:.1} s", frames.0 - first);
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}
