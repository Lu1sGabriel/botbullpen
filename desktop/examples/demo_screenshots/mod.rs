//! Goes through the screens of the window by itself and saves an image of each one, taken by Bevy: only the
//! window is in it, and never the rest of the screen of the user.

mod panels;
mod results;
mod settings;

pub use results::show_the_largest_diff;
pub use settings::checks;

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::SyncSender;
use std::thread;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::window::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{PrimaryWindow, RequestRedraw, WindowCloseRequested};
use botbullpen::agents::{
    Agent, AgentError, AgentEvent, AgentTask, CancelToken, QuotaWindow, ResetTime, WindowKind,
};
use botbullpen::orchestration::{Role, RunEvent, RunFailure};
use botbullpen::presentation::run_failure;
use botbullpen_desktop::agent_factory::AgentFactory;
use botbullpen_desktop::office_state::{BridgeEvent, DeskStatus, OfficeState, PersonTab};
use botbullpen_desktop::screen::{Office, UserAction};

pub const REQUEST: &str = "Crie uma página de contato com nome, e-mail e mensagem.\nUse o mesmo visual das outras \
     páginas e avise quando o envio falhar.";

/// Long enough for the program to offer to close without waiting.
const SLOW_STOP: Duration = Duration::from_secs(14);

/// Every transition ended, and the image of the step before was taken.
const SETTLE: Duration = Duration::from_millis(1200);

struct Step {
    name: &'static str,
    /// What happens before the image.
    begin: fn(&mut World),
    is_ready: fn(&OfficeState) -> bool,
}

#[derive(Resource)]
struct Show {
    folder: PathBuf,
    waiting: VecDeque<Step>,
    current: Option<Step>,
    ready_since: Option<Instant>,
    ended_at: Option<Instant>,
}

/// The time that the main thread spends in each frame, without waiting for the monitor.
#[derive(Resource)]
struct FrameTimes {
    start: Instant,
    /// Of the step that goes on, in milliseconds.
    times: Vec<f32>,
}

/// The whole window, from the first request to the end.
pub fn play(app: &mut App, folder: PathBuf) {
    play_steps(app, folder, every_screen());
}

/// The panel of a person and the permission requests.
pub fn play_panels(app: &mut App, folder: PathBuf) {
    play_steps(app, folder, panels::steps());
}

/// The panel of the result and the correction.
pub fn play_results(app: &mut App, folder: PathBuf) {
    play_steps(app, folder, results::steps());
    app.add_systems(Update, results::deny_every_request);
}

/// One picture of each part of the window, for the study of the fonts.
pub fn play_study(app: &mut App, folder: PathBuf) {
    play_steps(app, folder, study_steps());
}

fn study_steps() -> Vec<Step> {
    vec![
        Step {
            name: "1-configuracoes",
            begin: |world| act(world, UserAction::OpenSettings),
            is_ready: |_| true,
        },
        Step {
            name: "2-permissao",
            begin: |world| {
                if let Some(request) = world.resource_mut::<Office>().0.request_mut() {
                    request.push_str(REQUEST);
                }
                act(world, UserAction::Start);
                act(world, UserAction::AcceptNotice);
            },
            is_ready: |office| office.waiting_requests() > 0,
        },
        Step {
            name: "3-mensagens",
            begin: |world| {
                let tab = UserAction::OpenTab(Role::Orchestrator, PersonTab::Messages);
                act(world, tab);
            },
            is_ready: |_| true,
        },
        Step {
            name: "4-escritorio",
            begin: |world| {
                show_every_status(world);
                act(world, UserAction::ClosePanel);
            },
            is_ready: |_| true,
        },
        Step {
            name: "5-aviso",
            begin: |world| {
                let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
                if let Ok(window) = windows.single(world) {
                    world.write_message(WindowCloseRequested { window });
                }
            },
            is_ready: |_| true,
        },
    ]
}

/// The panel of a result with a short diff.
pub fn play_diff(app: &mut App, folder: PathBuf) {
    play_steps(app, folder, results::steps_of_the_study());
}

/// The project, the check of the programs and the settings.
pub fn play_settings(app: &mut App, folder: PathBuf) {
    play_steps(app, folder, settings::steps());
    app.add_systems(
        Update,
        (
            results::deny_every_request,
            settings::forget_the_project.run_if(resource_exists::<settings::ForgetTheProject>),
        ),
    );
}

fn play_steps(app: &mut App, folder: PathBuf, steps: Vec<Step>) {
    app.insert_resource(Show {
        folder,
        waiting: steps.into(),
        current: None,
        ready_since: None,
        ended_at: None,
    })
    .insert_resource(FrameTimes {
        start: Instant::now(),
        times: Vec::new(),
    })
    .add_systems(First, start_the_time)
    .add_systems(Last, keep_the_time)
    .add_systems(Update, go_on);
}

fn start_the_time(mut frames: ResMut<FrameTimes>) {
    frames.start = Instant::now();
}

fn keep_the_time(mut frames: ResMut<FrameTimes>) {
    let time = frames.start.elapsed().as_secs_f32() * 1000.0;
    frames.times.push(time);
}

fn tell_the_times(world: &mut World, step: &str) {
    let mut times = std::mem::take(&mut world.resource_mut::<FrameTimes>().times);
    times.sort_by(f32::total_cmp);
    if let (Some(middle), Some(longest)) = (times.get(times.len() / 2), times.last()) {
        println!(
            "{step}: {} quadros, mediana {middle:.2} ms, maior {longest:.2} ms",
            times.len()
        );
    }
}

fn every_screen() -> Vec<Step> {
    vec![
        Step {
            name: "01-repouso",
            begin: |_| {},
            is_ready: |_| true,
        },
        Step {
            name: "02-pedido-escrito",
            begin: |world| {
                if let Some(request) = world.resource_mut::<Office>().0.request_mut() {
                    request.push_str(REQUEST);
                }
            },
            is_ready: |_| true,
        },
        Step {
            name: "03-nao-deu-para-comecar",
            begin: |world| {
                // A long one, which has to leave the office and the request on the screen.
                let failure = RunFailure::Other("a line of a very long error\n".repeat(200));
                let office = &mut world.resource_mut::<Office>().0;
                office.start_failed(run_failure(&failure));
            },
            is_ready: |_| true,
        },
        Step {
            name: "04-aviso-da-primeira-execucao",
            begin: |world| {
                act(world, UserAction::DismissNotice);
                act(world, UserAction::Start);
            },
            is_ready: |_| true,
        },
        Step {
            name: "05-execucao",
            begin: |world| act(world, UserAction::AcceptNotice),
            is_ready: |office| office.status_of(Role::Orchestrator) == DeskStatus::Working,
        },
        Step {
            name: "06-precisa-de-voce",
            begin: |_| {},
            is_ready: |office| office.waiting_requests() > 0,
        },
        Step {
            name: "07-todos-os-estados",
            begin: show_every_status,
            is_ready: |_| true,
        },
        Step {
            name: "08-fechar",
            begin: |world| {
                let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
                if let Ok(window) = windows.single(world) {
                    world.write_message(WindowCloseRequested { window });
                }
            },
            is_ready: |_| true,
        },
        Step {
            name: "09-fechando",
            begin: |world| act(world, UserAction::ConfirmClose),
            is_ready: |_| true,
        },
        Step {
            name: "10-fechar-mesmo-assim",
            begin: |_| {},
            is_ready: |office| office.can_force_close(Instant::now()),
        },
    ]
}

fn act(world: &mut World, action: UserAction) {
    world.write_message(action);
}

fn full(kind: WindowKind) -> QuotaWindow {
    QuotaWindow {
        kind,
        used_percent: 100,
        resets_at: Some(ResetTime::Iso8601("2027-01-02T15:00:00Z".to_owned())),
    }
}

/// What the agents would do after the user answers the first request. Nothing is allowed here: the messages come
/// from this example.
fn show_every_status(world: &mut World) {
    let office = &mut world.resource_mut::<Office>().0;
    let mut tell = |role, event| office.receive(BridgeEvent::Run(RunEvent::Agent { role, event }));
    let start = || AgentEvent::Started { model: None };
    tell(Role::Implementer(2), start());
    tell(Role::Implementer(3), start());
    tell(Role::Implementer(3), AgentEvent::Finished);
    tell(Role::Reviewer(1), start());
    tell(Role::Reviewer(2), start());
    tell(
        Role::Reviewer(2),
        AgentEvent::Quota(vec![full(WindowKind::FiveHour)]),
    );
    // The longest texts that the bar at the top can have.
    tell(
        Role::Reviewer(1),
        AgentEvent::Quota(vec![full(WindowKind::FiveHour), full(WindowKind::Weekly)]),
    );
    tell(
        Role::Reviewer(2),
        AgentEvent::Failed(AgentError::LimitReached("sem uso".to_owned())),
    );
    tell(Role::Reviewer(3), start());
    tell(
        Role::Reviewer(3),
        AgentEvent::Failed(AgentError::ExitedEarly),
    );
    office.open_person(Role::Reviewer(1));
}

fn go_on(world: &mut World) {
    // Only this example draws without a pause.
    world.write_message(RequestRedraw);
    world.resource_scope(|world, mut show: Mut<Show>| {
        let Some(step) = &show.current else {
            if let Some(step) = show.waiting.pop_front() {
                (step.begin)(world);
                show.current = Some(step);
                show.ready_since = None;
            } else if show.ended_at.get_or_insert_with(Instant::now).elapsed() >= SETTLE {
                world.write_message(AppExit::Success);
            }
            return;
        };
        if !(step.is_ready)(&world.resource::<Office>().0) {
            return;
        }
        let ready_since = *show.ready_since.get_or_insert_with(Instant::now);
        if ready_since.elapsed() < SETTLE {
            return;
        }
        if let Some(step) = show.current.take() {
            tell_the_times(world, step.name);
            take_picture(world, show.folder.join(step.name).with_extension("bmp"));
        }
    });
}

pub fn take_picture(world: &mut World, file: PathBuf) {
    world
        .spawn(Screenshot::primary_window())
        .observe(move |captured: On<ScreenshotCaptured>| {
            match save_bitmap(&captured.image, &file) {
                Ok(()) => {}
                Err(error) => eprintln!("Não deu para salvar {}: {error}", file.display()),
            }
        });
}

/// Bevy was built without the formats of image files, and a bitmap is only a header before the points.
fn save_bitmap(image: &Image, file: &Path) -> io::Result<()> {
    const HEADER_BYTES: u32 = 54;
    let has_blue_first = match image.texture_descriptor.format {
        TextureFormat::Bgra8UnormSrgb | TextureFormat::Bgra8Unorm => true,
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm => false,
        _ => return Err(io::Error::other("formato de imagem desconhecido")),
    };
    let points = image
        .data
        .as_deref()
        .ok_or_else(|| io::Error::other("imagem sem dados"))?;
    let size = u32::try_from(points.len()).map_err(io::Error::other)?;

    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut output = BufWriter::new(File::create(file)?);
    output.write_all(b"BM")?;
    for number in [HEADER_BYTES + size, 0, HEADER_BYTES, 40, image.width()] {
        output.write_all(&number.to_le_bytes())?;
    }
    // A negative height is a picture that starts at the top.
    output.write_all(&(-i64::from(image.height())).to_le_bytes()[..4])?;
    output.write_all(&1_u16.to_le_bytes())?;
    output.write_all(&32_u16.to_le_bytes())?;
    for number in [0, size, 0, 0, 0, 0_u32] {
        output.write_all(&number.to_le_bytes())?;
    }
    for point in points.as_chunks::<4>().0 {
        let [first, green, third, _] = *point;
        let (blue, red) = if has_blue_first {
            (first, third)
        } else {
            (third, first)
        };
        output.write_all(&[blue, green, red, u8::MAX])?;
    }
    output.flush()
}

/// The same agents, but each one takes long to leave after a stop, as a real one can.
pub fn slow_to_stop(agents: AgentFactory) -> AgentFactory {
    Arc::new(move |kind| Arc::new(SlowToStop(agents(kind))))
}

struct SlowToStop(Arc<dyn Agent>);

impl Agent for SlowToStop {
    fn check_project(&self, folder: &Path) -> Result<(), AgentError> {
        self.0.check_project(folder)
    }

    fn run(
        &self,
        task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        let answer = self.0.run(task, events, cancel);
        if cancel.is_cancelled() {
            thread::sleep(SLOW_STOP);
        }
        answer
    }
}
