//! The steps of `--settings`: the project, the check of the programs and the settings.
//!
//! No program is checked: each step says what the checks answer. The dialog of the system never opens here.

use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread;
use std::time::Duration;

use bevy::prelude::*;
use bevy_egui::egui::{Event, Modifiers, PointerButton, Pos2, pos2};
use bevy_egui::{EguiInput, PrimaryEguiContext};
use botbullpen::agents::{AgentError, AgentKind, CODEX_MINIMUM_VERSION, CancelToken};
use botbullpen::orchestration::Role;
use botbullpen::program_check::{AgentCheck, CheckStatus, ProgramCheck};
use botbullpen_desktop::office_state::{
    CheckState, LookTab, OfficeState, OutcomeKind, ProjectChoice, SettingsTrouble,
};
use botbullpen_desktop::pixel_art::{HairStyle, PersonLook};
use botbullpen_desktop::screen::{CheckSource, Office, UserAction};
use botbullpen_desktop::user_settings::UserSettings;

use super::panels::{LARGE_ZOOM, scroll_the_panel, zoom};
use super::{REQUEST, Step, act};
use crate::demo_agents;

/// What the checks answer now. A thread of its own reads it.
static ANSWER: AtomicU8 = AtomicU8::new(READY);
const READY: u8 = 0;
const WITH_PROBLEMS: u8 = 1;
const OLD_VERSION: u8 = 2;
const UNKNOWN: u8 = 3;
const NEVER: u8 = 4;

/// In the first bar, at the left.
const PROJECT_BUTTON: Pos2 = pos2(80.0, 26.0);

pub fn checks() -> CheckSource {
    let real = demo_agents::checks();
    let ready = Arc::clone(&real.agent);
    CheckSource {
        agent: Arc::new(move |kind, places, cancel| {
            let answer = ANSWER.load(Ordering::SeqCst);
            if answer == NEVER {
                wait_for_the_cancel(cancel);
            }
            let mut check = ready(kind, places, cancel);
            if let Some(program) = invented(kind, answer) {
                check = AgentCheck {
                    program,
                    quota: Vec::new(),
                };
            }
            check
        }),
        ..real
    }
}

fn wait_for_the_cancel(cancel: &CancelToken) {
    while !cancel.is_cancelled() {
        thread::sleep(Duration::from_millis(10));
    }
}

fn invented(kind: AgentKind, answer: u8) -> Option<ProgramCheck> {
    let (version, status) = match (kind, answer) {
        (AgentKind::Claude, WITH_PROBLEMS) => {
            ("2.1.295", CheckStatus::Problem(AgentError::LoginRequired))
        }
        (AgentKind::Gemini, WITH_PROBLEMS) => {
            return Some(ProgramCheck {
                version: None,
                status: CheckStatus::Problem(AgentError::ProgramNotFound),
            });
        }
        (AgentKind::Codex, WITH_PROBLEMS) => {
            ("0.180.0", CheckStatus::Problem(AgentError::SandboxNotReady))
        }
        (AgentKind::Claude, OLD_VERSION) => {
            let old = AgentError::UnsupportedVersion {
                found: Some("2.0.14".to_owned()),
                minimum: "2.1.295",
            };
            ("2.0.14", CheckStatus::Problem(old))
        }
        (AgentKind::Codex, OLD_VERSION) => {
            let old = AgentError::UnsupportedVersion {
                found: Some("0.179.0".to_owned()),
                minimum: CODEX_MINIMUM_VERSION,
            };
            ("0.179.0", CheckStatus::Problem(old))
        }
        (AgentKind::Claude, UNKNOWN) => {
            ("2.1.295", CheckStatus::Unknown(AgentError::NotReadyInTime))
        }
        _ => return None,
    };
    Some(ProgramCheck {
        version: Some(version.to_owned()),
        status,
    })
}

pub(super) fn steps() -> Vec<Step> {
    let mut steps = steps_of_the_project();
    steps.extend(steps_of_the_check());
    steps.extend(steps_of_the_settings());
    steps.extend(steps_of_the_look());
    steps.extend(steps_of_the_file());
    steps.extend(steps_with_rejected_work());
    steps
}

fn steps_of_the_project() -> Vec<Step> {
    vec![
        Step {
            name: "projeto-escolhido",
            begin: |world| {
                let recent = ["loja", "site da padaria", "projeto apagado"];
                let office = &mut world.resource_mut::<Office>().0;
                let settings = UserSettings {
                    recent_projects: recent.map(|name| gone().with_file_name(name)).into(),
                    ..office.settings().clone()
                };
                office.use_settings_of_the_file(settings);
                // A click only counts where the mouse already was in the frame before.
                send(world, [Event::PointerMoved(PROJECT_BUTTON)]);
            },
            is_ready: |_| true,
        },
        Step {
            name: "projeto-menu",
            begin: click_on_the_project,
            is_ready: |_| true,
        },
        Step {
            name: "projeto-que-sumiu",
            begin: |world| {
                click_on_the_project(world);
                act(world, UserAction::ChooseProject(gone()));
            },
            is_ready: |office| office.notice().is_some(),
        },
    ]
}

/// A folder of a project that nobody has.
fn gone() -> PathBuf {
    env::temp_dir()
        .join("projetos da demonstração")
        .join("projeto apagado")
}

fn click_on_the_project(world: &mut World) {
    let button = |pressed| Event::PointerButton {
        pos: PROJECT_BUTTON,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    send(world, [button(true), button(false)]);
}

fn send<const COUNT: usize>(world: &mut World, events: [Event; COUNT]) {
    let mut inputs = world.query_filtered::<&mut EguiInput, With<PrimaryEguiContext>>();
    if let Ok(mut input) = inputs.single_mut(world) {
        input.events.extend(events);
    }
}

fn check_again(world: &mut World, answer: u8) {
    ANSWER.store(answer, Ordering::SeqCst);
    act(world, UserAction::CheckAgain);
}

fn steps_of_the_check() -> Vec<Step> {
    vec![
        Step {
            name: "conferencia-tudo-pronto",
            begin: |world| {
                act(world, UserAction::DismissNotice);
                act(world, UserAction::OpenCheck);
            },
            is_ready: |_| true,
        },
        Step {
            name: "conferencia-com-problemas",
            begin: |world| check_again(world, WITH_PROBLEMS),
            is_ready: |_| true,
        },
        Step {
            name: "conferencia-com-zoom",
            begin: |world| zoom(world, LARGE_ZOOM),
            is_ready: |_| true,
        },
        Step {
            name: "conferencia-versao-antiga",
            begin: |world| {
                zoom(world, 1.0);
                check_again(world, OLD_VERSION);
            },
            is_ready: |_| true,
        },
        Step {
            name: "conferencia-nao-deu-para-conferir",
            begin: |world| check_again(world, UNKNOWN),
            is_ready: |_| true,
        },
        Step {
            name: "conferencia-em-andamento",
            begin: |world| check_again(world, NEVER),
            is_ready: |_| true,
        },
        Step {
            name: "conferencia-ver-o-motivo",
            begin: |world| {
                check_again(world, WITH_PROBLEMS);
                act(world, UserAction::ClosePanel);
                write_request(world);
            },
            is_ready: |_| true,
        },
        Step {
            name: "conferencia-copiado",
            begin: |world| {
                act(world, UserAction::OpenCheck);
                act(world, UserAction::Copied);
            },
            is_ready: |_| true,
        },
    ]
}

fn write_request(world: &mut World) {
    if let Some(request) = world.resource_mut::<Office>().0.request_mut() {
        REQUEST.clone_into(request);
    }
}

fn steps_of_the_settings() -> Vec<Step> {
    vec![
        Step {
            name: "configuracoes",
            begin: |world| {
                check_again(world, READY);
                act(world, UserAction::OpenSettings);
            },
            is_ready: |_| true,
        },
        Step {
            name: "configuracoes-ligando-os-conectores",
            begin: |world| {
                act(
                    world,
                    UserAction::ChangeAgent(Role::Implementer(1), AgentKind::Gemini),
                );
                act(world, UserAction::AskForConnectors);
            },
            is_ready: |_| true,
        },
        Step {
            name: "configuracoes-conectores-ligados",
            begin: |world| {
                act(world, UserAction::TurnConnectorsOn);
                scroll_the_panel(world);
            },
            is_ready: |_| true,
        },
        Step {
            name: "configuracoes-caminho-que-nao-serve",
            begin: |world| {
                act(world, UserAction::TurnConnectorsOff);
                act(
                    world,
                    UserAction::ChangeAgent(Role::Implementer(1), AgentKind::Claude),
                );
                ANSWER.store(WITH_PROBLEMS, Ordering::SeqCst);
                world.resource_mut::<Office>().0.change_program_path(
                    AgentKind::Gemini,
                    Some(r"C:\Ferramentas\antigravity\agy.exe".into()),
                );
                act(world, UserAction::EnlargePanel(true));
            },
            is_ready: |office| matches!(office.agent_check(AgentKind::Gemini), CheckState::Done(_)),
        },
        Step {
            name: "conferencia-caminho-que-nao-serve",
            begin: |world| {
                act(world, UserAction::EnlargePanel(false));
                act(world, UserAction::OpenCheck);
            },
            is_ready: |_| true,
        },
        Step {
            name: "configuracoes-salvo",
            begin: |world| {
                check_again(world, READY);
                act(world, UserAction::OpenSettings);
                act(world, UserAction::AddReviewer);
            },
            is_ready: |_| true,
        },
        Step {
            name: "configuracoes-com-zoom",
            begin: |world| zoom(world, LARGE_ZOOM),
            is_ready: |_| true,
        },
    ]
}

const WHO: Role = Role::Implementer(1);

fn steps_of_the_look() -> Vec<Step> {
    vec![
        Step {
            name: "aparencia-corpo",
            begin: |world| {
                zoom(world, 1.0);
                act(world, UserAction::OpenLook(WHO));
            },
            is_ready: |_| true,
        },
        Step {
            name: "aparencia-cabelo",
            begin: |world| act(world, UserAction::OpenLookTab(WHO, LookTab::Hair)),
            is_ready: |_| true,
        },
        Step {
            name: "aparencia-rosto",
            begin: |world| act(world, UserAction::OpenLookTab(WHO, LookTab::Face)),
            is_ready: |_| true,
        },
        Step {
            name: "aparencia-roupa",
            begin: |world| act(world, UserAction::OpenLookTab(WHO, LookTab::Clothes)),
            is_ready: |_| true,
        },
        Step {
            name: "aparencia-extras-com-coque",
            begin: |world| {
                let look = PersonLook {
                    hair_style: HairStyle::Bun,
                    ..PersonLook::of(WHO)
                };
                act(world, UserAction::DraftLook(WHO, look));
                act(world, UserAction::OpenLookTab(WHO, LookTab::Extras));
            },
            is_ready: |_| true,
        },
        Step {
            name: "aparencia-sorteada-ampliada",
            begin: |world| {
                act(
                    world,
                    UserAction::DraftLook(WHO, PersonLook::by_chance(WHO, 5)),
                );
                act(world, UserAction::OpenLookTab(WHO, LookTab::Hair));
                act(world, UserAction::EnlargePanel(true));
            },
            is_ready: |_| true,
        },
        Step {
            name: "aparencia-com-zoom",
            begin: |world| {
                act(world, UserAction::EnlargePanel(false));
                zoom(world, LARGE_ZOOM);
            },
            is_ready: |_| true,
        },
        Step {
            name: "aparencia-salva",
            begin: |world| {
                zoom(world, 1.0);
                act(world, UserAction::SaveLook(WHO));
            },
            is_ready: |_| true,
        },
    ]
}

fn steps_of_the_file() -> Vec<Step> {
    vec![
        Step {
            name: "configuracoes-arquivo-estragado",
            begin: |world| {
                zoom(world, 1.0);
                act(world, UserAction::ClosePanel);
                let copy = r"C:\Users\Alguém\AppData\Roaming\BotBullpen\settings.broken.json";
                let copy = Some(copy.into());
                tell(world, SettingsTrouble::Broken { copy });
            },
            is_ready: |_| true,
        },
        Step {
            name: "configuracoes-arquivo-nao-lido",
            begin: |world| {
                act(world, UserAction::DismissNotice);
                act(world, UserAction::OpenSettings);
                tell(world, SettingsTrouble::Unreadable);
            },
            is_ready: |_| true,
        },
        Step {
            name: "configuracoes-arquivo-estragado-ao-tentar-de-novo",
            begin: |world| {
                let copy = r"C:\Users\Alguém\AppData\Roaming\BotBullpen\settings.broken.json";
                let copy = Some(copy.into());
                tell(world, SettingsTrouble::BrokenWhileOpen { copy });
            },
            is_ready: |_| true,
        },
        Step {
            name: "configuracoes-arquivo-mais-novo",
            begin: |world| {
                act(world, UserAction::DismissNotice);
                tell(world, SettingsTrouble::NewerVersion);
            },
            is_ready: |_| true,
        },
    ]
}

fn tell(world: &mut World, trouble: SettingsTrouble) {
    world
        .resource_mut::<Office>()
        .0
        .tell_about_settings(trouble);
}

/// A real run, with the agents of the demonstration.
fn steps_with_rejected_work() -> Vec<Step> {
    vec![
        Step {
            name: "projeto-travado-na-execucao",
            begin: |world| {
                act(world, UserAction::DismissNotice);
                act(world, UserAction::ClosePanel);
                act(world, UserAction::RemoveRole(Role::Reviewer(2)));
                write_request(world);
                act(world, UserAction::Start);
                act(world, UserAction::AcceptNotice);
            },
            is_ready: OfficeState::is_running,
        },
        Step {
            name: "projeto-com-trabalho-reprovado",
            begin: |_| {},
            is_ready: |office| {
                let kind = office.outcome_view().map(|view| view.kind);
                kind == Some(OutcomeKind::Rejected)
            },
        },
        Step {
            name: "projeto-trocar-mesmo-assim",
            begin: |world| act(world, UserAction::ChooseProject(another_repository())),
            is_ready: |office| {
                matches!(office.project_choice(), ProjectChoice::NeedsConfirmation(_))
            },
        },
        Step {
            name: "projeto-nenhum",
            begin: |world| {
                act(world, UserAction::ConfirmChoice);
                act(world, UserAction::ClosePanel);
                world.insert_resource(ForgetTheProject);
            },
            is_ready: |office| office.project().is_none(),
        },
        Step {
            name: "conferencia-sem-projeto",
            begin: |world| act(world, UserAction::OpenCheck),
            is_ready: |_| true,
        },
    ]
}

/// The one of `BotBullpen` itself, where nothing runs: its project is only another folder that serves.
fn another_repository() -> PathBuf {
    let desktop = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    desktop.parent().map_or(desktop.clone(), Into::into)
}

/// The project leaves the list after it was chosen, which takes a frame.
#[derive(Resource)]
pub(super) struct ForgetTheProject;

pub(super) fn forget_the_project(mut commands: Commands, mut office: ResMut<Office>) {
    if let Some(project) = office.0.project().map(ToOwned::to_owned) {
        office.0.forget_recent_project(&project);
    } else {
        commands.remove_resource::<ForgetTheProject>();
    }
}
