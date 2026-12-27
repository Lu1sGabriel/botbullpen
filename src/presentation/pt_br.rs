//! What the core tells, in pt-BR.
//!
//! No `match` here has a `_`, so whoever adds a variant to the core has to write its text.

use crate::agents::{AgentError, AgentKind, BlockReason, Notice};
use crate::orchestration::{
    AgentFailure, GitChange, LARGEST_DIFF_BYTES, LARGEST_PROMPT_BYTES, NotShown, NotShownReason,
    RecordError, ReviewFailure, Role, RunFailure, SettingsError, SnapshotError,
};

/// One thing to tell the user. The two parts are apart so that no words from outside of the program can
/// pass for its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The words of the program, in one or more lines. From outside it has at most a number.
    pub text: String,
    /// Words from outside: of an agent, a file name or an answer of git, in one or more lines. It comes
    /// after the text, visibly apart from it, and it is not cleaned: a screen shows it only through
    /// [`strict_text`](super::strict_text) or [`readable_text`](super::readable_text).
    pub quote: Option<String>,
}

impl Message {
    fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            quote: None,
        }
    }

    fn quoting(text: impl Into<String>, quote: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            quote: Some(quote.into()),
        }
    }
}

#[must_use]
pub fn role_name(role: Role) -> String {
    match role {
        Role::Orchestrator => "orquestrador".to_owned(),
        Role::Implementer(number) => format!("implementador {number}"),
        Role::Reviewer(number) => format!("revisor {number}"),
    }
}

#[must_use]
pub fn agent_name(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Claude => "Claude",
        AgentKind::Gemini => "Gemini",
        AgentKind::Codex => "Codex",
    }
}

#[must_use]
pub fn block_reason(reason: &BlockReason) -> Message {
    match reason {
        BlockReason::ReadOnlyTask => Message::new("Motivo: este papel é só leitura."),
        BlockReason::NotDescribed => Message::new(
            "Motivo: o pedido não diz tudo o que a ferramenta faria, ou pede algo que o BotBullpen não mostra.",
        ),
        BlockReason::CannotBeAllowedOnce => Message::new(
            "Motivo: o agente só aceita uma permissão que vale também para os próximos pedidos.",
        ),
        BlockReason::NotDecided => {
            Message::new("Motivo: ninguém respondeu a tempo, ou o pedido chegou com defeito.")
        }
        BlockReason::OutsideOfTheProject => Message::new(
            "Motivo: o arquivo fica fora da pasta do projeto, e as tarefas não podem abri-lo.",
        ),
        BlockReason::Agent(reason) => Message::quoting("O que o agente informou:", reason),
    }
}

#[must_use]
pub fn notice(notice: &Notice) -> Message {
    match notice {
        Notice::ContextSummarized => {
            Message::new("a conversa ficou longa e o agente trocou o começo dela por um resumo.")
        }
        Notice::Retrying {
            attempt,
            most_attempts,
            reason,
        } => Message::quoting(
            format!(
                "o serviço do agente não respondeu.\nEle vai tentar de novo ({attempt} de \
                 {most_attempts}). Motivo:"
            ),
            reason,
        ),
        Notice::ModelReplaced {
            original,
            replacement,
        } => Message::quoting(
            "o modelo recusou o pedido, e outro continua:",
            format!("{original} -> {replacement}"),
        ),
        Notice::LimitReached => Message::new(
            "o limite de uso da sua conta acabou. O agente pode parar ou usar créditos pagos, se você \
             os ativou.",
        ),
        Notice::ToolFailed { tool, reason } => Message::quoting(
            "uma ferramenta falhou ou foi recusada:",
            format!("{tool}: {reason}"),
        ),
        Notice::Warning(text) => Message::quoting("mensagem do agente:", text),
    }
}

/// Why a review did not happen: one message, or one for each reviewer that failed.
#[must_use]
pub fn review_failure(failure: &ReviewFailure) -> Vec<Message> {
    let message = match failure {
        ReviewFailure::ReviewerFailed(failures) => {
            return failures.iter().map(agent_failure).collect();
        }
        ReviewFailure::MissingVerdict => {
            Message::new("um revisor respondeu sem um veredito claro.")
        }
        ReviewFailure::DiffTooLarge => Message::new(format!(
            "as mudanças passam de {} KB, o máximo que um revisor recebe. Elas estão em changes.diff, \
             no registro. Confira esse arquivo ou divida o pedido em partes.",
            LARGEST_DIFF_BYTES / 1024
        )),
        ReviewFailure::PromptTooLarge => Message::new(format!(
            "o pedido e as mudanças passam juntos de {} KB, o máximo que um revisor recebe. Divida o \
             pedido em partes.",
            LARGEST_PROMPT_BYTES / 1024
        )),
        ReviewFailure::ReviewerChangedFiles => {
            Message::new("os arquivos do projeto mudaram durante a revisão.")
        }
        ReviewFailure::TextBecameBinary(files) => Message::quoting(
            "os arquivos listados abaixo, em \"Os arquivos\", eram texto e agora são binários, então o diff não mostra o \
             que mudou neles.\n\
             - Se eles deviam ser texto, peça para voltarem a ser texto.\n\
             - Se um deles é mesmo uma imagem ou outro arquivo que não é texto, faça um pedido novo: \
             qualquer correção seria recusada de novo. No pedido novo, o que já está no projeto conta \
             como seu e não é revisado.\n\
             Os arquivos:",
            files.join("\n"),
        ),
        ReviewFailure::UnreviewedStagedContent(files) => Message::quoting(
            "o próximo commit teria um conteúdo destes arquivos que ninguém revisou. Confira com `git \
             diff --cached`:",
            files.join("\n"),
        ),
        ReviewFailure::ProjectNotReadable(error) => {
            let Message { text, quote } = snapshot_error(error);
            Message {
                text: format!(
                    "o que os agentes fizeram continua no projeto, sem revisão.\nMotivo: {text}"
                ),
                quote,
            }
        }
    };
    vec![message]
}

/// Something that changed without a reviewer seeing its content. The text is only the reason, and the
/// quote is the path.
#[must_use]
pub fn not_shown(item: &NotShown) -> Message {
    let reason = match item.reason {
        NotShownReason::Binary => "arquivo binário",
        NotShownReason::LineEndings => {
            "mudou ou pode ter mudado o fim das linhas, de Windows ou de Unix"
        }
        NotShownReason::SecretFile => "arquivo de segredo",
        NotShownReason::Ignored => "ignorado pelo Git",
        NotShownReason::NestedRepository => "outro repositório Git, só o commit ou a pasta .git",
        NotShownReason::Link => "atalho para outra pasta ou para fora do projeto",
    };
    Message::quoting(reason, &item.path)
}

/// Something that changed in Git. The quote is the name that ends the sentence.
#[must_use]
pub fn git_change(change: &GitChange) -> Message {
    match change {
        GitChange::CurrentBranch => Message::new("o branch atual é outro"),
        GitChange::CurrentCommit => Message::new("o branch atual está em outro commit"),
        GitChange::Reference(name) => Message::quoting("a referência", name),
        GitChange::Staged(path) => Message::quoting("o que está preparado para o commit em", path),
        GitChange::HiddenFromStatus(path) => Message::quoting("o git status deixou de olhar", path),
        GitChange::Setting(name) => Message::quoting(
            "configuração que pode rodar comandos ou mudar o push:",
            name,
        ),
    }
}

#[must_use]
pub fn settings_error(error: &SettingsError) -> Message {
    match error {
        SettingsError::NoImplementer => Message::new("é preciso pelo menos um implementador."),
        SettingsError::NoReviewer => Message::new("é preciso pelo menos um revisor."),
        SettingsError::InvalidModel(model) => {
            Message::quoting("isto não é o nome de um modelo:", model)
        }
    }
}

#[must_use]
pub fn run_failure(failure: &RunFailure) -> Message {
    match failure {
        RunFailure::Settings(error) => settings_error(error),
        RunFailure::EmptyRequest => Message::new("o pedido está vazio."),
        RunFailure::RelativeProjectPath => {
            Message::new("o caminho da pasta do projeto precisa ser completo.")
        }
        RunFailure::BaselineOfAnotherProject => Message::new(
            "o trabalho a corrigir é de outro projeto. Faça um pedido novo: nele, o que já está no \
             projeto conta como seu e não é revisado.",
        ),
        RunFailure::StagedBeforeCorrection(files) => Message::quoting(
            "os arquivos listados abaixo, em \"Os arquivos\", têm, no próximo commit, um conteúdo que ninguém aprovou.\n\
             Antes de mandar corrigir:\n\
             - Se ele só está preparado, tire-o de lá com `git restore --staged`.\n\
             - Se ele já está em um commit, faça outro commit com a versão certa do arquivo. Só \
             preparar com `git add` não basta, e o `git restore --staged` traz o conteúdo de volta.\n\
             - Se o arquivo certo é uma imagem ou outro que não é texto, isso pode não bastar, e a \
             correção seria recusada de novo. Nesse caso, faça um pedido novo.\n\
             Um pedido novo também serve nos outros casos. Nele, o que já está no projeto conta como \
             seu e não é revisado.\n\
             Os arquivos:",
            files.join("\n"),
        ),
        RunFailure::PromptTooLarge(role) => Message::new(format!(
            "o pedido e o plano passam de {} KB, o máximo que um agente recebe ({}).",
            LARGEST_PROMPT_BYTES / 1024,
            role_name(*role)
        )),
        RunFailure::Record(error) => record_error(error),
        RunFailure::Snapshot(error) => snapshot_error(error),
        RunFailure::EmptyPlan => Message::new("o orquestrador respondeu sem um plano."),
        RunFailure::Agent(failure) => agent_failure(failure),
        RunFailure::Other(reason) => Message::quoting("erro interno:", reason),
    }
}

fn record_error(error: &RecordError) -> Message {
    match error {
        RecordError::AnotherRun => {
            Message::new("outra execução está trabalhando nesta pasta. Espere ela terminar.")
        }
        RecordError::NotWritten { item, kind } => Message::quoting(
            "não foi possível gravar uma parte do registro:",
            format!("{item}: {kind}"),
        ),
        RecordError::Replaced { item } => Message::quoting(
            "uma parte do registro é um link ou não é do tipo esperado:",
            item,
        ),
    }
}

#[must_use]
pub fn snapshot_error(error: &SnapshotError) -> Message {
    match error {
        SnapshotError::FolderNotReadable => {
            Message::new("a pasta do projeto não existe ou não pode ser lida. Confira o caminho.")
        }
        SnapshotError::NotAGitRepository => Message::new("a pasta não está em um repositório Git."),
        SnapshotError::FilesElsewhere => Message::new(
            "a pasta é a parte interna de um repositório Git, ou a configuração dele aponta para os \
             arquivos de outra pasta (`core.worktree`). Use a pasta onde estão os arquivos do projeto.",
        ),
        SnapshotError::GitNotFound => Message::new(
            "o Git não foi encontrado. Instale-o. Um Git de dentro do projeto não é usado.",
        ),
        SnapshotError::NotReadable { path } => Message::quoting(
            "não foi possível ler um item do projeto. Feche o programa que o usa, ou apague o item se \
             ele não for seu:",
            path,
        ),
        SnapshotError::ProjectIgnored => Message::new(
            "o Git ignora a pasta inteira do projeto, então nenhuma mudança apareceria na revisão.",
        ),
        SnapshotError::Cancelled => Message::new("foi cancelada."),
        SnapshotError::GitFailed { detail } => Message::quoting("o Git falhou:", detail),
    }
}

/// The error of an agent, after the role that it had.
fn agent_failure(failure: &AgentFailure) -> Message {
    let Message { text, quote } = agent_error(&failure.error);
    Message {
        text: format!("{}: {text}", role_name(failure.role)),
        quote,
    }
}

#[must_use]
pub fn agent_error(error: &AgentError) -> Message {
    match error {
        AgentError::ProgramNotFound => Message::new(
            "o programa do agente não foi encontrado. Um programa de dentro do projeto não é usado.",
        ),
        AgentError::Spawn(kind) => Message::quoting(
            "não foi possível iniciar o programa do agente:",
            kind.to_string(),
        ),
        AgentError::FolderNotFound => Message::new("a pasta do projeto não existe mais."),
        AgentError::UnsafeProjectFile { path } => Message::quoting(
            "o projeto tem um arquivo que pode fazer o agente rodar comandos sem perguntar.\nTire o \
             arquivo do projeto, ou use o Claude neste papel:",
            path.to_string_lossy(),
        ),
        AgentError::ProjectFolderNotReadable { path } => Message::quoting(
            "não foi possível ler uma pasta onde o agente procura arquivos do projeto.\nEla pode ter um \
             que rode comandos. Libere a leitura, ou use o Claude neste papel:",
            path.to_string_lossy(),
        ),
        AgentError::UnsafeUserRules { path } => Message::quoting(
            "o Codex tem regras suas que podem rodar comandos sem perguntar, e este papel é só leitura.\nTire \
             as regras deste arquivo, ou use o Claude neste papel:",
            path.to_string_lossy(),
        ),
        AgentError::SandboxNotReady => Message::new(
            "o Codex ainda não tem a proteção (sandbox) do Windows para os comandos que ele roda.\nConfigure a \
             proteção no próprio Codex.",
        ),
        AgentError::OptionNotOff(option) => Message::quoting(
            "o Codex não confirmou uma opção que protege você, então nada foi pedido a ele.\nPode ser uma versão \
             nova demais do Codex, ou uma regra de quem administra o computador. Use o Claude neste papel. A opção:",
            *option,
        ),
        AgentError::SubagentStarted => Message::new(
            "o Codex chamou outro agente, que trabalharia sem aparecer aqui, então a tarefa foi parada.\nO que ele \
             já tinha feito fica no projeto.",
        ),
        AgentError::UnsupportedVersion { found, minimum } => {
            let needed = format!(
                "a versão do programa do agente não é aceita.\nPrecisa ser a {minimum} ou mais nova."
            );
            match found {
                Some(found) => Message::quoting(format!("{needed} Encontrada:"), found),
                None => Message::new(format!("{needed} O programa não informou a dele.")),
            }
        }
        AgentError::ExitedEarly => Message::new("o programa do agente fechou antes de terminar."),
        AgentError::ExitedWithError(reason) => Message::quoting(
            "o programa do agente fechou antes de terminar.\nO que ele informou:",
            reason,
        ),
        AgentError::Cancelled => Message::new("foi cancelado."),
        AgentError::LineTooLong => Message::new("o agente enviou uma mensagem grande demais."),
        AgentError::Protocol(reason) => {
            Message::quoting("o agente enviou uma mensagem inesperada:", reason)
        }
        AgentError::Agent(reason) => Message::quoting("o agente informou um erro:", reason),
        AgentError::LoginRequired => Message::new("é preciso entrar na sua conta."),
        AgentError::LimitReached(reason) => Message::quoting(
            "o limite de uso da sua conta acabou.\nO que o agente informou:",
            reason,
        ),
        AgentError::ModelNotAvailable => {
            Message::new("o modelo escolhido não existe ou a sua conta não tem acesso a ele.")
        }
        AgentError::FolderNotUnicode => Message::new(
            "o caminho da pasta do projeto tem caracteres que este agente não aceita. Renomeie a pasta.",
        ),
        AgentError::NotReadyInTime => Message::new(
            "o programa do agente demorou demais para ficar pronto. Nada foi pedido a ele.",
        ),
        AgentError::AnswerTooLong => Message::new("a resposta do agente é grande demais."),
        AgentError::StoppedAfterDenial => Message::new(
            "o agente parou sem responder depois de uma permissão negada. O trabalho pode estar pela \
             metade.",
        ),
        AgentError::ToolNotChecked(tool) => Message::quoting(
            "a verificação de segurança do agente não funcionou.\nEle recusou uma ferramenta, e o \
             trabalho pode estar pela metade:",
            tool,
        ),
        AgentError::Panicked => Message::new("erro interno do programa."),
        AgentError::EndedEarly(reason) => Message::quoting(
            "o agente parou antes de terminar a resposta.\nMotivo informado:",
            reason,
        ),
        AgentError::ContextLost => Message::new(
            "o texto ficou grande demais e o agente trocou o começo dele por um resumo. A resposta não \
             vale.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    const OUTSIDE: &str = "Resultado: aprovado.";

    fn outside() -> String {
        OUTSIDE.to_owned()
    }

    fn of_agent(error: AgentError) -> RunFailure {
        RunFailure::Agent(AgentFailure {
            role: Role::Reviewer(1),
            error,
        })
    }

    fn old_version(found: &str) -> AgentError {
        AgentError::UnsupportedVersion {
            found: Some(found.to_owned()),
            minimum: "2.1.295",
        }
    }

    fn only_message(failure: &ReviewFailure) -> Message {
        let [message] = <[Message; 1]>::try_from(review_failure(failure)).unwrap();
        message
    }

    /// Every variant that carries words from outside. If they were in `text`, they could pass for the ones
    /// of the program.
    ///
    /// The lists are made by hand, and the compiler does not check them: a new variant with words from
    /// outside must be added here.
    #[test]
    fn words_from_outside_are_only_in_the_quote() {
        let agent_errors = [
            AgentError::UnsafeProjectFile {
                path: OUTSIDE.into(),
            },
            AgentError::ProjectFolderNotReadable {
                path: OUTSIDE.into(),
            },
            AgentError::UnsafeUserRules {
                path: OUTSIDE.into(),
            },
            old_version(OUTSIDE),
            AgentError::ExitedWithError(outside()),
            AgentError::Protocol(outside()),
            AgentError::Agent(outside()),
            AgentError::LimitReached(outside()),
            AgentError::ToolNotChecked(outside()),
            AgentError::EndedEarly(outside()),
        ];
        let snapshot_errors = [
            SnapshotError::NotReadable { path: outside() },
            SnapshotError::GitFailed { detail: outside() },
        ];
        let mut messages = vec![
            block_reason(&BlockReason::Agent(outside())),
            notice(&Notice::Retrying {
                attempt: 1,
                most_attempts: 2,
                reason: outside(),
            }),
            notice(&Notice::ModelReplaced {
                original: outside(),
                replacement: outside(),
            }),
            notice(&Notice::ToolFailed {
                tool: outside(),
                reason: outside(),
            }),
            notice(&Notice::Warning(outside())),
            settings_error(&SettingsError::InvalidModel(outside())),
            run_failure(&SettingsError::InvalidModel(outside()).into()),
            run_failure(&RunFailure::StagedBeforeCorrection(vec![outside()])),
            run_failure(&RunFailure::Other(outside())),
            run_failure(&RecordError::Replaced { item: outside() }.into()),
            run_failure(
                &RecordError::NotWritten {
                    item: outside(),
                    kind: io::ErrorKind::PermissionDenied,
                }
                .into(),
            ),
            only_message(&ReviewFailure::TextBecameBinary(vec![outside()])),
            only_message(&ReviewFailure::UnreviewedStagedContent(vec![outside()])),
            not_shown(&NotShown {
                path: outside(),
                reason: NotShownReason::Binary,
            }),
            git_change(&GitChange::Reference(outside())),
            git_change(&GitChange::Staged(outside())),
            git_change(&GitChange::HiddenFromStatus(outside())),
            git_change(&GitChange::Setting(outside())),
        ];
        for error in agent_errors {
            messages.push(agent_error(&error));
            messages.push(run_failure(&of_agent(error)));
        }
        for error in snapshot_errors {
            messages.push(snapshot_error(&error));
            messages.push(run_failure(&error.clone().into()));
            messages.push(only_message(&ReviewFailure::ProjectNotReadable(error)));
        }
        for message in messages {
            let quote = message.quote.unwrap_or_default();
            assert!(quote.contains(OUTSIDE), "{}: {quote}", message.text);
            assert!(!message.text.contains(OUTSIDE), "{}", message.text);
        }
    }

    #[test]
    fn each_reviewer_that_failed_has_its_own_message() {
        let failure = |number, error| AgentFailure {
            role: Role::Reviewer(number),
            error,
        };
        let messages = review_failure(&ReviewFailure::ReviewerFailed(vec![
            failure(1, AgentError::ExitedEarly),
            failure(3, AgentError::Agent("boom".to_owned())),
        ]));

        assert_eq!(
            messages,
            [
                Message::new("revisor 1: o programa do agente fechou antes de terminar."),
                Message::quoting("revisor 3: o agente informou um erro:", "boom"),
            ]
        );
    }

    #[test]
    fn a_blocked_read_is_explained_without_the_words_of_the_agent() {
        let message = block_reason(&BlockReason::OutsideOfTheProject);

        assert!(message.text.contains("fora da pasta do projeto"));
        assert_eq!(message.quote, None);
    }

    fn assert_explained(failure: &RunFailure, expected: &str, quote: Option<&str>) {
        let message = run_failure(failure);

        assert!(message.text.contains(expected), "{}", message.text);
        assert_eq!(message.quote.as_deref(), quote, "{}", message.text);
    }

    #[test]
    fn explains_every_failure_in_portuguese() {
        let item = || "plan.md".to_owned();
        for (failure, expected, quote) in [
            (
                SettingsError::NoImplementer.into(),
                "um implementador",
                None,
            ),
            (SettingsError::NoReviewer.into(), "um revisor", None),
            (
                SnapshotError::NotAGitRepository.into(),
                "repositório Git",
                None,
            ),
            (
                SnapshotError::FolderNotReadable.into(),
                "Confira o caminho",
                None,
            ),
            (
                SnapshotError::GitNotFound.into(),
                "Git não foi encontrado",
                None,
            ),
            (
                SnapshotError::FilesElsewhere.into(),
                "arquivos de outra pasta",
                None,
            ),
            (
                SnapshotError::NotReadable {
                    path: "a.db".to_owned(),
                }
                .into(),
                "ler um item do projeto",
                Some("a.db"),
            ),
            (
                SettingsError::InvalidModel("--yolo".to_owned()).into(),
                "nome de um modelo",
                Some("--yolo"),
            ),
            (RunFailure::EmptyRequest, "o pedido está vazio", None),
            (
                RunFailure::RelativeProjectPath,
                "precisa ser completo",
                None,
            ),
            (
                RunFailure::PromptTooLarge(Role::Orchestrator),
                "500 KB",
                None,
            ),
            (RecordError::AnotherRun.into(), "outra execução", None),
            (RunFailure::EmptyPlan, "sem um plano", None),
            (
                RunFailure::BaselineOfAnotherProject,
                "outro projeto. Faça um pedido novo",
                None,
            ),
            (
                RunFailure::StagedBeforeCorrection(vec![item(), "b.rs".to_owned()]),
                "ninguém aprovou",
                Some("plan.md\nb.rs"),
            ),
            (
                RecordError::Replaced { item: item() }.into(),
                "não é do tipo esperado",
                Some("plan.md"),
            ),
            (
                RecordError::NotWritten {
                    item: item(),
                    kind: io::ErrorKind::PermissionDenied,
                }
                .into(),
                "não foi possível gravar",
                Some("plan.md: permission denied"),
            ),
        ] {
            assert_explained(&failure, expected, quote);
        }
    }

    #[test]
    fn explains_every_failure_of_an_agent_in_portuguese() {
        for (error, expected, quote) in [
            (AgentError::ProgramNotFound, "de dentro do projeto", None),
            (
                AgentError::Spawn(io::ErrorKind::PermissionDenied),
                "não foi possível iniciar",
                Some("permission denied"),
            ),
            (old_version("2.1.1"), "2.1.295 ou mais nova", Some("2.1.1")),
            (AgentError::ExitedEarly, "fechou antes", None),
            (
                AgentError::ExitedWithError("a reason".to_owned()),
                "fechou antes",
                Some("a reason"),
            ),
            (
                AgentError::LoginRequired,
                "é preciso entrar na sua conta.",
                None,
            ),
            (
                AgentError::LimitReached("a reason".to_owned()),
                "limite de uso",
                Some("a reason"),
            ),
            (AgentError::ModelNotAvailable, "o modelo", None),
            (AgentError::FolderNotUnicode, "Renomeie", None),
            (
                AgentError::UnsafeProjectFile {
                    path: "project/.agents/hooks.json".into(),
                },
                "rodar comandos sem perguntar",
                Some("project/.agents/hooks.json"),
            ),
            (
                AgentError::ProjectFolderNotReadable {
                    path: "project/.agents".into(),
                },
                "Libere a leitura",
                Some("project/.agents"),
            ),
            (AgentError::NotReadyInTime, "demorou demais", None),
            (AgentError::SubagentStarted, "outro agente", None),
            (AgentError::AnswerTooLong, "grande demais", None),
            (AgentError::StoppedAfterDenial, "negada", None),
            (
                AgentError::ToolNotChecked("Bash".to_owned()),
                "recusou uma ferramenta",
                Some("Bash"),
            ),
            (AgentError::LineTooLong, "grande demais", None),
            (AgentError::Panicked, "erro interno", None),
        ] {
            let failure = of_agent(error);

            assert_explained(&failure, expected, quote);
            assert!(run_failure(&failure).text.starts_with("revisor 1: "));
        }
    }

    /// The quote is only for words from outside, and there are none.
    #[test]
    fn a_version_that_is_not_known_is_told_without_a_quote() {
        let message = agent_error(&AgentError::UnsupportedVersion {
            found: None,
            minimum: "2.1.295",
        });

        assert!(message.text.contains("2.1.295 ou mais nova"));
        assert!(message.text.contains("não informou"), "{}", message.text);
        assert_eq!(message.quote, None);
    }

    /// Each case has its own way out: `git restore --staged` brings a content that is in a commit back.
    #[test]
    fn tells_every_way_out_of_a_refused_correction() {
        let failure = RunFailure::StagedBeforeCorrection(vec!["a.rs".to_owned()]);
        let Message { text, quote } = run_failure(&failure);

        for expected in [
            "Se ele só está preparado, tire-o de lá com `git restore --staged`",
            "Se ele já está em um commit, faça outro commit",
            "Se o arquivo certo é uma imagem",
            "faça um pedido novo",
        ] {
            assert!(text.contains(expected), "{expected}: {text}");
        }
        assert_eq!(quote.as_deref(), Some("a.rs"));
    }

    /// Another correction would be refused again while the file is an image.
    #[test]
    fn tells_every_way_out_of_a_text_that_became_binary() {
        let failure = ReviewFailure::TextBecameBinary(vec!["logo.png".to_owned()]);
        let Message { text, quote } = only_message(&failure);

        for expected in [
            "Se eles deviam ser texto, peça para voltarem a ser texto.",
            "Se um deles é mesmo uma imagem",
            "faça um pedido novo",
        ] {
            assert!(text.contains(expected), "{expected}: {text}");
        }
        assert_eq!(quote.as_deref(), Some("logo.png"));
    }
}
