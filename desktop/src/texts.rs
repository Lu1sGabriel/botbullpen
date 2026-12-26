//! The pt-BR texts that belong only to the window. The ones about what the core tells are in
//! `botbullpen::presentation`.

use botbullpen::orchestration::Role;
use botbullpen::presentation::{agent_name, role_name};

use crate::clean_text::CleanMessage;
use crate::office_state::{DeskStatus, ListsState, OutcomeKind, StartRefusal};

/// The title of the list of what changed without its content in the diff.
pub const NOT_SHOWN_TITLE: &str = "Mudou e nenhum revisor viu o conteúdo:";
/// The title of the list of what changed in Git.
pub const GIT_CHANGES_TITLE: &str = "Mudou no Git durante a execução, por você ou por um agente:";

/// Told when the approval was delivered and the agent did not wait for it anymore.
pub const ANSWER_CAME_TOO_LATE: &str = "A resposta chegou tarde: nada foi permitido.";
/// Told before a request whose review does not cover work that was rejected before, and again in its
/// result. It is not known whether that work is still in the project.
pub const REJECTED_WORK_IS_LEFT_OUT: &str = "O trabalho reprovado antes não entra na revisão deste pedido. Confira se ele ainda está no \
     projeto.";

pub(crate) const REJECTED_WORK_STAYS: &str = "O trabalho reprovado continua no projeto.";
pub(crate) const HALF_DONE_WORK: &str = "Pode haver trabalho pela metade no projeto.";
pub(crate) const APPROVAL_COVERS_THE_DIFF: &str =
    "A aprovação vale só para o diff. O que nenhum revisor viu está nas listas abaixo.";
pub(crate) const REJECTION_IS_EXPLAINED: &str = "Os motivos estão na aba Revisões.";
pub(crate) const WORK_WITHOUT_REVIEW: &str = "O trabalho dos agentes está no projeto, sem revisão.";
pub(crate) const EMPTY_DIFF: &str = "Não há diff do projeto, então não houve revisão. A última resposta do implementador pode dizer \
     por quê.";
pub(crate) const STOPPED_BEFORE_THE_END: &str = "A execução foi parada antes do fim.";
pub(crate) const RESULT_OF_ANOTHER_PROJECT: &str = "Este resultado é do projeto:";
/// The record may not have been written, so it only says where to look.
pub(crate) const EVIDENCE_WAS_CUT: &str = "Um dos textos nas abas é grande demais e aparece cortado. Procure o texto inteiro na pasta do \
     registro.";
pub(crate) const ANSWER_WAS_CUT: &str = "A resposta de um implementador é grande demais e aparece cortada. O registro não guarda as \
     respostas dos implementadores.";
pub(crate) const OUTCOME_WAS_CUT: &str =
    "Um dos textos deste resultado é grande demais e aparece cortado.";
pub(crate) const REASON: &str = "Motivo: ";

pub(crate) const ENTRY_WAS_CUT: &str = "O texto acima era grande demais e foi cortado.";
pub(crate) const STARTED: &str = "Começou.";
pub(crate) const STARTED_WITH_MODEL: &str = "Começou. Modelo:";
pub(crate) const FINISHED: &str = "Terminou.";
pub(crate) const FAILED: &str = "Falhou: ";
pub(crate) const NOTICE: &str = "Aviso: ";
pub(crate) const NO_AUTOMATIC_MODE: &str =
    "O modo automático não está disponível: o agente vai pedir permissão antes de agir.";
pub(crate) const TOOL_BLOCKED: &str = "Uma ferramenta foi bloqueada:";

pub(crate) const ASKED_PERMISSION: &str = "Pediu permissão para usar uma ferramenta:";
/// It does not say that the tool was allowed, because the agent may not have waited for the answer.
pub(crate) const APPROVAL_SENT: &str = "Resposta enviada: permitir.";
pub(crate) const DENIED: &str = "Negado por você.";
pub(crate) const DENIED_BY_THE_STOP: &str = "Negado, porque a execução está parando.";

pub(crate) const COULD_NOT_START: &str = "Não deu para começar: ";

/// `Implementador 1`, to start a line.
#[must_use]
pub fn role_title(role: Role) -> String {
    let name = role_name(role);
    let mut characters = name.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => name,
    }
}

/// The state of a desk. The time of a renewal is not in it.
#[must_use]
pub fn desk_status(status: &DeskStatus) -> &'static str {
    match status {
        DeskStatus::Waiting => "Esperando",
        DeskStatus::Working => "Trabalhando",
        DeskStatus::NeedsYou => "Precisa de você",
        DeskStatus::Finished => "Terminou",
        DeskStatus::Failed => "Falhou",
        DeskStatus::Stopped => "Parado",
        DeskStatus::LimitReached { .. } => "Limite esgotado",
    }
}

#[must_use]
pub fn outcome_title(kind: OutcomeKind) -> &'static str {
    match kind {
        OutcomeKind::Approved => "Aprovado",
        OutcomeKind::Rejected => "Reprovado",
        OutcomeKind::NotReviewed => "A revisão não aconteceu",
        OutcomeKind::NothingChanged => "Nada mudou",
        OutcomeKind::Failed => "Falhou",
        OutcomeKind::Stopped => "Parado",
    }
}

/// What the screen says beside the lists of what nobody reviewed, when an empty one does not mean that nothing
/// changed.
#[must_use]
pub fn lists_warning(lists: ListsState) -> Option<&'static str> {
    match lists {
        ListsState::Complete => None,
        ListsState::MayBeIncomplete => {
            Some("Estas listas podem estar incompletas: pode haver mudanças que elas não mostram.")
        }
        ListsState::NotMade => {
            Some("Não há listas do que mudou: a execução terminou antes do fim.")
        }
    }
}

/// Why "Começar" did nothing, and what to do about it.
#[must_use]
pub fn start_refusal(refusal: &StartRefusal) -> CleanMessage {
    let not_ready = |name: &str| {
        CleanMessage::program(format!(
            "O {name} não está pronto. Veja o motivo na verificação e, depois de resolver, confira de \
             novo."
        ))
    };
    match refusal {
        StartRefusal::NoProject => CleanMessage::program("Escolha a pasta do projeto."),
        StartRefusal::EmptyRequest => CleanMessage::program("Escreva o pedido."),
        StartRefusal::AlreadyRunning => {
            CleanMessage::program("Já há uma execução. Espere ela terminar.")
        }
        StartRefusal::InvalidTeam(error) => {
            CleanMessage::of_settings_error(error).after("Confira a equipe: ")
        }
        // The reasons that refuse a start have no quote, so what to do can come after them.
        StartRefusal::ProjectWithProblem(reason) => reason
            .clone()
            .after("O projeto não serve: ")
            .before(" Corrija a pasta e escolha-a de novo."),
        StartRefusal::ProgramWithProblem(kind) => not_ready(agent_name(*kind)),
        StartRefusal::GitWithProblem => not_ready("Git"),
        StartRefusal::NeedsNotice => CleanMessage::program(
            "O pedido, o plano e as mudanças nos arquivos são enviados aos serviços dos agentes. \
             Confirme antes da primeira execução neste projeto.",
        ),
    }
}

/// A request that nobody answered and that left the screen.
pub(crate) fn request_expired(role: Role) -> String {
    format!(
        "O pedido de permissão do {} não espera mais uma resposta: nada foi permitido.",
        role_name(role)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_starts_a_line_with_a_capital_letter() {
        assert_eq!(role_title(Role::Orchestrator), "Orquestrador");
        assert_eq!(role_title(Role::Reviewer(2)), "Revisor 2");
    }

    #[test]
    fn only_an_approval_has_its_title() {
        for kind in [
            OutcomeKind::Rejected,
            OutcomeKind::NotReviewed,
            OutcomeKind::NothingChanged,
            OutcomeKind::Failed,
            OutcomeKind::Stopped,
        ] {
            assert!(!outcome_title(kind).to_lowercase().contains("aprovado"));
        }
    }
}
