//! Opens the window with the agents of the demonstration, which spend no quota and change only a temporary
//! folder: `cargo run -p botbullpen-desktop --example demo`.
//!
//! Options, all of them for this example only:
//! - `--light` or `--dark`: the theme, instead of the one of the system;
//! - `--large-team`: three implementers and three reviewers;
//! - `--size 1024x640`: the size of the window;
//! - `--screenshots <folder>`: goes through the screens by itself, saves an image of each one and closes;
//! - `--measure`: tells how many frames were drawn in 60 seconds, and closes.
//!
//! It never reads or writes the settings of the user.

#![expect(
    clippy::needless_pass_by_value,
    reason = "a system of Bevy receives its parameters by value"
)]

mod demo_agents;
mod demo_screenshots;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, process, thread};

use bevy::app::AppExit;
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use botbullpen_desktop::agent_factory::AgentFactory;
use botbullpen_desktop::failure_log::hide_text_of_panics;
use botbullpen_desktop::screen::{AgentSource, ScreenPlugin};
use botbullpen_desktop::user_settings::{ThemeChoice, UserSettings};

use crate::demo_agents::{DemoProject, Pace};

/// After it, the window stopped loading and is at rest.
const BEFORE_THE_MEASURE: Duration = Duration::from_secs(10);
const MEASURE: Duration = Duration::from_secs(60);

/// How long the agents have to leave the project after the window closed.
const LONGEST_END: Duration = Duration::from_secs(20);

#[derive(Default)]
struct Options {
    theme: ThemeChoice,
    has_large_team: bool,
    size: Option<Vec2>,
    screenshots: Option<PathBuf>,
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
                "--measure" => options.is_measure = true,
                "--size" => {
                    let size = arguments.next().and_then(|size| parse_size(&size));
                    options.size = Some(size.ok_or("--size precisa de algo como 1024x640")?);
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
}

fn parse_size(size: &str) -> Option<Vec2> {
    let (width, height) = size.split_once('x')?;
    Some(Vec2::new(width.parse().ok()?, height.parse().ok()?))
}

fn main() -> Result<(), Box<dyn Error>> {
    hide_text_of_panics();
    let options = Options::read(env::args().skip(1))?;
    let project = DemoProject::create()?;
    let mut agents = project.agents(Pace::default());
    if options.screenshots.is_some() {
        agents = demo_screenshots::slow_to_stop(agents);
    }

    let exit = open_window(&options, settings(&project, &options), Arc::clone(&agents));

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
    if options.has_large_team {
        let team = &mut settings.team;
        team.implementers = vec![team.implementers[0].clone(); 3];
        team.reviewers.push(team.reviewers[0].clone());
        team.implementers_use_mcp_servers = true;
    }
    settings
}

fn open_window(options: &Options, settings: UserSettings, agents: AgentFactory) -> AppExit {
    let mut app = App::new();
    app.add_plugins(ScreenPlugin {
        settings,
        agents: AgentSource::Fixed(agents),
    });
    if let Some(size) = options.size {
        app.add_systems(
            Startup,
            move |mut window: Single<&mut Window, With<PrimaryWindow>>| {
                window.resolution.set(size.x, size.y);
            },
        );
    }
    if let Some(folder) = &options.screenshots {
        demo_screenshots::play(&mut app, folder.clone());
    }
    if options.is_measure {
        app.add_systems(Last, count_frames);
    }
    app.run()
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
