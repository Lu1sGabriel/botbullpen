//! The steps of `--panels`: the panel of a person and the card of a permission request, which is always denied here.

use std::sync::mpsc::sync_channel;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{Event, Modifiers, MouseWheelUnit, TouchPhase, pos2, vec2};
use bevy_egui::{EguiContext, EguiInput, PrimaryEguiContext};
use botbullpen::agents::{AgentEvent, AgentKind, PermissionId, PermissionRequest};
use botbullpen::orchestration::{Role, RunEvent};
use botbullpen_desktop::office_state::{BridgeEvent, OfficeState, PersonTab, Phase};
use botbullpen_desktop::screen::{Office, UserAction};

use super::{REQUEST, Step, act};

const IMPLEMENTER: Role = Role::Implementer(1);
/// The one of the demonstration that has no usage left.
const REVIEWER_WITHOUT_USAGE: Role = Role::Reviewer(2);
/// More than any text of the demonstration.
const TO_THE_END: f32 = -1e9;
/// As with Ctrl and "+". In the smallest window, the card of a request does not fit.
pub(super) const LARGE_ZOOM: f32 = 1.4;

pub(super) fn steps() -> Vec<Step> {
    let mut steps = steps_until_the_requests();
    steps.extend(steps_of_the_requests());
    steps.extend(steps_after_the_run());
    steps
}

fn steps_until_the_requests() -> Vec<Step> {
    vec![
        Step {
            name: "painel-ajustes",
            begin: |world| act(world, UserAction::OpenPerson(IMPLEMENTER)),
            is_ready: |_| true,
        },
        Step {
            name: "painel-ajustes-com-avisos",
            begin: |world| {
                act(
                    world,
                    UserAction::ChangeAgent(IMPLEMENTER, AgentKind::Gemini),
                );
            },
            is_ready: |_| true,
        },
        Step {
            name: "painel-ajustes-com-codex",
            begin: |world| {
                act(
                    world,
                    UserAction::ChangeAgent(IMPLEMENTER, AgentKind::Codex),
                );
            },
            is_ready: |_| true,
        },
        Step {
            name: "permissao-dois-na-fila",
            begin: |world| {
                act(
                    world,
                    UserAction::ChangeAgent(IMPLEMENTER, AgentKind::Claude),
                );
                if let Some(request) = world.resource_mut::<Office>().0.request_mut() {
                    request.push_str(REQUEST);
                }
                act(world, UserAction::Start);
                act(world, UserAction::AcceptNotice);
            },
            is_ready: |office| office.waiting_requests() == 2,
        },
    ]
}

fn steps_of_the_requests() -> Vec<Step> {
    vec![
        Step {
            name: "permissao-nao-cabe",
            begin: |world| zoom(world, LARGE_ZOOM),
            is_ready: |_| true,
        },
        Step {
            name: "painel-mensagens-de-outra-pessoa",
            begin: |world| {
                zoom(world, 1.0);
                let tab = UserAction::OpenTab(Role::Orchestrator, PersonTab::Messages);
                act(world, tab);
            },
            is_ready: |_| true,
        },
        Step {
            name: "painel-ajustes-travados",
            begin: |world| {
                act(
                    world,
                    UserAction::OpenTab(IMPLEMENTER, PersonTab::Adjustments),
                );
            },
            is_ready: |_| true,
        },
        Step {
            name: "permissao-comando",
            begin: deny,
            is_ready: |office| office.waiting_requests() == 1,
        },
        Step {
            name: "permissao-1mb-sem-ver-o-fim",
            begin: deny,
            is_ready: has_a_long_request,
        },
        Step {
            name: "permissao-1mb-depois-do-fim",
            begin: scroll_the_panel,
            is_ready: |_| true,
        },
        Step {
            name: "permissao-caso-mais-cheio",
            begin: ask_with_everything_that_takes_height,
            is_ready: |_| true,
        },
    ]
}

fn steps_after_the_run() -> Vec<Step> {
    vec![
        Step {
            name: "painel-resultado-no-fim",
            begin: |world| {
                act(world, UserAction::DismissNotice);
                deny(world);
            },
            is_ready: |office| *office.phase() == Phase::Ended,
        },
        Step {
            name: "painel-mensagens",
            begin: |world| act(world, UserAction::OpenTab(IMPLEMENTER, PersonTab::Messages)),
            is_ready: |_| true,
        },
        Step {
            name: "painel-ampliado",
            begin: |world| act(world, UserAction::EnlargePanel(true)),
            is_ready: |_| true,
        },
        Step {
            name: "painel-limite-atingido",
            begin: |world| {
                act(world, UserAction::EnlargePanel(false));
                let tab = UserAction::OpenTab(REVIEWER_WITHOUT_USAGE, PersonTab::Messages);
                act(world, tab);
            },
            is_ready: |_| true,
        },
    ]
}

pub(super) fn zoom(world: &mut World, factor: f32) {
    let mut contexts = world.query_filtered::<&mut EguiContext, With<PrimaryEguiContext>>();
    if let Ok(mut context) = contexts.single_mut(world) {
        context.get_mut().set_zoom_factor(factor);
    }
}

pub(super) fn deny(world: &mut World) {
    let office = &world.resource::<Office>().0;
    if let Some(request) = office.current_request().map(|request| request.id) {
        act(world, UserAction::Deny(request));
    }
}

/// The card that needs the most height, below the highest notice. The request comes from this example, and the one of the
/// implementer ends here, which denies it.
fn ask_with_everything_that_takes_height(world: &mut World) {
    let office = &mut world.resource_mut::<Office>().0;
    let open = office.current_request().map(|request| request.id);
    // The first notice is the one on the screen.
    let of_the_notice = "ferramenta_com_um_nome_muito_longo_".repeat(12);
    let gone = ask(office, IMPLEMENTER, &of_the_notice, "x");
    tell(office, IMPLEMENTER, AgentEvent::PermissionEnded(gone));
    if let Some(open) = open {
        tell(office, IMPLEMENTER, AgentEvent::PermissionEnded(open));
    }
    let tool = "mcp__servidor_com_um_nome__e_uma_ferramenta_com_nome_longo";
    let details = format!("echo \u{202e}{}", "\nmais uma linha do pedido".repeat(30));
    ask(office, Role::Reviewer(1), tool, &details);
}

/// Nobody waits for the answer.
fn ask(office: &mut OfficeState, role: Role, tool: &str, details: &str) -> PermissionId {
    let (reply, _) = sync_channel(1);
    let request = PermissionRequest::new(tool.to_owned(), details.to_owned(), reply);
    let id = request.id;
    tell(office, role, AgentEvent::Permission(request));
    id
}

fn tell(office: &mut OfficeState, role: Role, event: AgentEvent) {
    office.receive(BridgeEvent::Run(RunEvent::Agent { role, event }));
}

fn has_a_long_request(office: &OfficeState) -> bool {
    office
        .current_request()
        .is_some_and(|request| request.details.as_str().len() > 100_000)
}

/// To the end of the text at the bottom of the panel, with the wheel of the mouse over it, as the user does.
pub(super) fn scroll_the_panel(world: &mut World) {
    let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
    let Ok(size) = windows.single(world).map(Window::size) else {
        return;
    };
    let mut inputs = world.query_filtered::<&mut EguiInput, With<PrimaryEguiContext>>();
    let Ok(mut input) = inputs.single_mut(world) else {
        return;
    };
    input.events.extend([
        Event::PointerMoved(pos2(size.x - 200.0, size.y * 0.7)),
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, TO_THE_END),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        },
    ]);
}
