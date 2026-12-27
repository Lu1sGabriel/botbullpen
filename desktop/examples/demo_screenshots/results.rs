//! The steps of `--results`: the panel of the result and the correction.
//!
//! The first run, its refused correction and the one that works are real ones, with the agents of the demonstration,
//! because only a run can make what a correction starts from. Every request is denied. The other results are reports
//! invented here.

use std::collections::BTreeSet;
use std::path::PathBuf;

use bevy::prelude::*;
use botbullpen::agents::AgentError;
use botbullpen::orchestration::{
    AgentFailure, Evidence, GitChange, NotShown, NotShownReason, Review, ReviewFailure, Role,
    RunEvent, RunOutcome, RunReport, Unreviewed, Verdict,
};
use botbullpen_desktop::office_state::{
    BridgeEvent, OfficeState, OutcomeKind, Panel, Phase, ResultTab,
};
use botbullpen_desktop::screen::{Office, UserAction};

use super::panels::{LARGE_ZOOM, deny, scroll_the_panel, zoom};
use super::{REQUEST, Step, act};
use crate::demo_agents::git_in;

/// The file where the agents of the demonstration work.
const REJECTED_FILE: &str = "saudacao.txt";

/// The most that the window keeps of a diff.
const LARGEST_TEXT_BYTES: usize = 2 * 1024 * 1024;

const DIFF: &str = "diff --git a/contato.html b/contato.html
index 1111111111111111111111111111111111111111..2222222222222222222222222222222222222222 100644
--- a/contato.html
+++ b/contato.html
@@ -1,5 +1,8 @@
 <main>
-  <h1>Fale conosco</h1>
+  <h1>Contato</h1>
+  <form action=\"/contato\" method=\"post\">
+    <label>Nome <input name=\"nome\" required autocomplete=\"name\" placeholder=\"Como podemos chamar você?\"></label>
+  </form>
 </main>
 <footer>
   Loja de exemplo
";

/// Lines of an agent that try to look like the ones of git, or like the words of the program.
const HOSTILE_DIFF: &str = "diff --git a/notas.md b/notas.md
--- a/notas.md
+++ b/notas.md
@@ -1,4 +1,8 @@
 Notas
--- a/isto era um comentário de SQL
+++ b/isto é uma linha adicionada
+diff --git a/outro.rs b/outro.rs
+@@ -1 +1 @@
+✔ Aprovado
+Mudou e nenhum revisor viu o conteúdo: Nada.
 fim \u{202e}odavorpa\u{202c} \u{200b}
";

pub(super) fn steps() -> Vec<Step> {
    let mut steps = steps_of_a_real_correction();
    steps.extend(steps_of_the_outcomes());
    steps.extend(steps_of_the_texts());
    steps
}

pub(super) fn steps_of_the_study() -> Vec<Step> {
    vec![Step {
        name: "6-resultado",
        begin: |world| {
            world.resource_mut::<Office>().0.accept_notice();
            end_with_diff(world, DIFF.to_owned());
        },
        is_ready: |_| true,
    }]
}

/// Denies whatever the agents of the demonstration ask.
pub(super) fn deny_every_request(world: &mut World) {
    if world.resource::<Office>().0.waiting_requests() > 0 {
        deny(world);
    }
}

fn steps_of_a_real_correction() -> Vec<Step> {
    vec![
        Step {
            name: "resultado-reprovado",
            begin: |world| {
                // The one without usage: without it, every reviewer has a verdict.
                act(world, UserAction::RemoveRole(Role::Reviewer(2)));
                write_request(world);
                act(world, UserAction::Start);
                act(world, UserAction::AcceptNotice);
            },
            is_ready: |office| has_ended_as(office, OutcomeKind::Rejected),
        },
        Step {
            name: "resultado-correcao-preparada",
            begin: |world| act(world, UserAction::PrepareCorrection),
            is_ready: |_| true,
        },
        Step {
            name: "resultado-correcao-recusada",
            begin: |world| {
                // The rejected work is in the next commit, so the correction is refused.
                git(world, &["add", REJECTED_FILE]);
                act(world, UserAction::Start);
            },
            is_ready: |office| has_ended_as(office, OutcomeKind::Failed),
        },
        Step {
            name: "resultado-correcao-em-execucao",
            begin: |world| {
                // What the refusal tells the user to do.
                git(world, &["restore", "--staged", REJECTED_FILE]);
                act(world, UserAction::PrepareCorrection);
                act(world, UserAction::Start);
            },
            is_ready: OfficeState::is_running,
        },
        Step {
            name: "resultado-corrigido-e-aprovado",
            begin: |_| {},
            is_ready: |office| has_ended_as(office, OutcomeKind::Approved),
        },
    ]
}

fn steps_of_the_outcomes() -> Vec<Step> {
    vec![
        Step {
            name: "resultado-aprovado",
            begin: |world| end(world, RunOutcome::Approved(some_items()), evidence()),
            is_ready: |_| true,
        },
        Step {
            name: "resultado-ampliado",
            begin: |world| act(world, UserAction::EnlargePanel(true)),
            is_ready: |_| true,
        },
        Step {
            name: "resultado-fechado",
            begin: |world| {
                act(world, UserAction::EnlargePanel(false));
                act(world, UserAction::ClosePanel);
            },
            is_ready: |office| office.panel() == Panel::Closed,
        },
        Step {
            name: "resultado-sem-revisao",
            begin: |world| {
                let failure = AgentFailure {
                    role: Role::Reviewer(1),
                    error: AgentError::ExitedEarly,
                };
                let failure = ReviewFailure::ReviewerFailed(vec![failure]);
                let evidence = Evidence {
                    reviews: Vec::new(),
                    ..evidence()
                };
                end(
                    world,
                    RunOutcome::ReviewDidNotHappen(failure, some_items()),
                    evidence,
                );
                act(world, UserAction::OpenResultTab(ResultTab::Reviews));
            },
            is_ready: |_| true,
        },
        Step {
            name: "resultado-falhou",
            begin: |world| {
                let failure = AgentFailure {
                    role: Role::Orchestrator,
                    error: AgentError::ProgramNotFound,
                };
                let outcome = RunOutcome::Failed(failure.into(), Unreviewed::default());
                end(world, outcome, Evidence::default());
            },
            is_ready: |_| true,
        },
    ]
}

fn steps_of_the_texts() -> Vec<Step> {
    vec![
        Step {
            name: "resultado-listas-longas",
            begin: |world| end(world, RunOutcome::Approved(many_items()), evidence()),
            is_ready: |_| true,
        },
        Step {
            name: "resultado-listas-longas-com-zoom",
            begin: |world| zoom(world, LARGE_ZOOM),
            is_ready: |_| true,
        },
        Step {
            // The longest frame of this step is the one that breaks the lines.
            name: "resultado-diff-maior",
            begin: |world| {
                zoom(world, 1.0);
                show_the_largest_diff(world);
            },
            is_ready: |_| true,
        },
        Step {
            name: "resultado-diff-maior-no-fim",
            begin: scroll_the_panel,
            is_ready: |_| true,
        },
        Step {
            name: "resultado-diff-de-uma-linha",
            begin: |world| {
                let line = "function a(b){return b+1};".repeat(LARGEST_TEXT_BYTES / 26 - 100);
                let header = "diff --git a/a.min.js b/a.min.js\n--- a/a.min.js\n+++ b/a.min.js";
                end_with_diff(world, format!("{header}\n@@ -0,0 +1 @@\n+{line}\n"));
            },
            is_ready: |_| true,
        },
        Step {
            name: "resultado-diff-de-uma-linha-no-fim",
            begin: scroll_the_panel,
            is_ready: |_| true,
        },
        Step {
            name: "resultado-diff-hostil",
            begin: |world| end_with_diff(world, HOSTILE_DIFF.to_owned()),
            is_ready: |_| true,
        },
        Step {
            name: "resultado-texto-com-codigos",
            begin: |world| {
                let text = "Tudo certo \u{202e}com o acento\u{202c}.\u{200b}\n\nAPROVADO";
                let evidence = Evidence {
                    reviews: vec![review(text, Verdict::Approved)],
                    ..evidence()
                };
                end(world, RunOutcome::Approved(some_items()), evidence);
                act(world, UserAction::OpenResultTab(ResultTab::Reviews));
            },
            is_ready: |_| true,
        },
    ]
}

fn git(world: &World, arguments: &[&str]) {
    let Some(project) = world.resource::<Office>().0.project() else {
        return;
    };
    if let Err(error) = git_in(project, arguments) {
        eprintln!("O Git não mudou o projeto da demonstração: {error}");
    }
}

fn has_ended_as(office: &OfficeState, kind: OutcomeKind) -> bool {
    *office.phase() == Phase::Ended && office.outcome_view().is_some_and(|view| view.kind == kind)
}

fn write_request(world: &mut World) {
    if let Some(request) = world.resource_mut::<Office>().0.request_mut() {
        REQUEST.clone_into(request);
    }
}

/// A run that is only in the state, from its start to this end.
fn end(world: &mut World, outcome: RunOutcome, evidence: Evidence) {
    write_request(world);
    let office = &mut world.resource_mut::<Office>().0;
    if let Err(refusal) = office.start() {
        eprintln!("A execução inventada não começou: {refusal:?}");
        return;
    }
    let folder = PathBuf::from("C:/registros/demonstracao");
    office.receive(BridgeEvent::Run(RunEvent::RecordCreated(folder)));
    office.receive(BridgeEvent::Ended(Box::new(RunReport {
        outcome,
        evidence,
        baseline: None,
    })));
}

pub fn show_the_largest_diff(world: &mut World) {
    world.resource_mut::<Office>().0.accept_notice();
    end_with_diff(world, largest_diff());
}

fn end_with_diff(world: &mut World, diff: String) {
    let evidence = Evidence {
        diff: Some(diff),
        ..evidence()
    };
    end(world, RunOutcome::Approved(Unreviewed::default()), evidence);
}

fn review(text: &str, verdict: Verdict) -> Review {
    Review {
        reviewer: 1,
        text: text.to_owned(),
        verdict,
    }
}

fn evidence() -> Evidence {
    Evidence {
        plan: Some("1. Criar a página de contato.\n2. Avisar quando o envio falhar.".to_owned()),
        diff: Some(DIFF.to_owned()),
        implementer_answers: vec![
            "Criei a página de contato, com o aviso de falha no envio.".to_owned(),
        ],
        reviews: vec![review(
            "A página segue o visual das outras e avisa quando o envio falha.\n\nAPROVADO",
            Verdict::Approved,
        )],
    }
}

fn not_shown(path: &str, reason: NotShownReason) -> NotShown {
    NotShown {
        path: path.to_owned(),
        reason,
    }
}

fn some_items() -> Unreviewed {
    Unreviewed {
        not_shown: BTreeSet::from([
            not_shown("imagens/mapa.png", NotShownReason::Binary),
            not_shown(".env.local", NotShownReason::SecretFile),
        ]),
        git_changes: BTreeSet::from([
            GitChange::CurrentCommit,
            GitChange::Setting("core.hooksPath".to_owned()),
        ]),
    }
}

fn many_items() -> Unreviewed {
    let pictures = (1..=2000).map(|number| {
        let path = format!("imagens/produtos/foto-{number:04}-com-um-nome-comprido-de-verdade.png");
        not_shown(&path, NotShownReason::Binary)
    });
    let staged = (1..=2000).map(|number| GitChange::Staged(format!("src/pagina-{number:04}.html")));
    let mut items = some_items();
    items.not_shown.extend(pictures);
    items.git_changes.extend(staged);
    items
}

/// Of many files, as a real one, and with letters that take more than one byte.
fn largest_diff() -> String {
    let mut diff = String::new();
    let mut number = 0;
    while diff.len() < LARGEST_TEXT_BYTES + DIFF.len() {
        number += 1;
        diff.push_str(&DIFF.replace("contato", &format!("página-{number}")));
    }
    diff
}
