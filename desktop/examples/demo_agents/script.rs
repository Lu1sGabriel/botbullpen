//! What each agent of the demonstration says and does. It keeps nothing between two tasks: as a real agent,
//! it learns its role from the prompt and the state of the work from the files.
//!
//! A new request leaves a mistake in the greeting, and so it is rejected. A correction fixes the mistake, and
//! so it is approved.

use botbullpen::agents::{
    AgentAccess, AgentError, AgentEvent, AgentKind, Notice, QuotaWindow, ResetTime, WindowKind,
};
use jiff::{SignedDuration, Timestamp};
use serde_json::json;

use super::conversation::Conversation;

/// An agent with this model has no usage left, except in a correction.
pub(super) const MODEL_WITHOUT_USAGE: &str = "demonstração-sem-uso";

const DEFAULT_MODEL: &str = "demonstração";

const GREETING: &str = "saudacao.txt";
const DRAFT: &str = "rascunho.txt";
const NOTES: &str = "anotacoes.txt";
const NOTES_TEXT: &str = "Anotações da demonstração: a saudação fica em saudacao.txt.\n";

/// The files of the first commit.
pub(super) const FIRST_FILES: [(&str, &str); 3] = [
    (
        "LEIAME.txt",
        "Projeto de demonstração do BotBullpen. Pode ser apagado.\n",
    ),
    (GREETING, "Saudações do projeto:\n"),
    (DRAFT, "Rascunho sem importância.\n"),
];

const MISTAKE: &str = "Ola, visitante!";
const FIXED: &str = "Olá, visitante!";

/// How a prompt of the core marks the texts that only some roles get.
const DIFF_MARK: &str = "[INÍCIO DO DIFF ";
const CORRECTION_MARK: &str = "[INÍCIO DO PEDIDO DE CORREÇÃO ";

const LONG_TEXT_BYTES: usize = 1024 * 1024;

/// Does one task, and gives the answer. The caller tells the end.
pub(super) fn follow(kind: AgentKind, chat: &Conversation) -> Result<String, AgentError> {
    let is_correction = chat.task.prompt.contains(CORRECTION_MARK);
    let model = chat.task.model.as_deref().unwrap_or(DEFAULT_MODEL);
    chat.tell(AgentEvent::Started {
        model: Some(model.to_owned()),
    })?;
    if model == MODEL_WITHOUT_USAGE && !is_correction {
        return reach_the_limit(kind, chat);
    }
    let answer = if chat.task.access == AgentAccess::CanEdit {
        implement(chat, is_correction)
    } else if chat.task.prompt.contains(DIFF_MARK) {
        review(chat)
    } else {
        plan(chat, is_correction)
    }?;
    chat.tell(limits(kind, 40, 22))?;
    Ok(answer)
}

fn plan(chat: &Conversation, is_correction: bool) -> Result<String, AgentError> {
    if is_correction {
        chat.say("Vou ver o que os revisores acharam.")?;
        chat.use_tool("Read", GREETING)?;
        chat.use_tool("Grep", "Ola")?;
        chat.say("Eles têm razão: falta um acento.")?;
    } else {
        chat.say("Vou ler o projeto antes de planejar.")?;
        for _ in 0..chat.pace.rounds_of_reading {
            chat.use_tool("Read", "LEIAME.txt")?;
            chat.use_tool("Glob", "**/*.txt")?;
            chat.use_tool("Read", GREETING)?;
        }
        chat.say("O pedido é pequeno: um arquivo só resolve.")?;
        chat.use_tool("Grep", "rascunho")?;
        chat.say("Sobrou um rascunho sem uso.")?;
    }
    let plan = if is_correction {
        "Só falta um acento em saudacao.txt.\n\n1. Trocar \"Ola\" por \"Olá\"."
    } else {
        "A saudação nova vai no fim do arquivo.\n\n1. Escrever a saudação.\n2. Guardar anotações e \
         apagar o rascunho, se o usuário permitir."
    };
    chat.say(plan)?;
    Ok(plan.to_owned())
}

fn implement(chat: &Conversation, is_correction: bool) -> Result<String, AgentError> {
    let greeting = chat.read(GREETING)?;
    if is_correction {
        chat.say("Essa é rápida. Vou direto na linha.")?;
        chat.use_tool("Read", GREETING)?;
        chat.use_tool("Edit", GREETING)?;
        chat.write(GREETING, &greeting.replace(MISTAKE, FIXED))?;
        chat.use_tool("Bash", "git diff --stat")?;
        chat.say("Pronto: agora é \"Olá\", com acento.")?;
        return Ok("Corrigi o acento da saudação.".to_owned());
    }
    chat.say("Entendi o plano. Começo pela saudação.")?;
    for _ in 0..chat.pace.rounds_of_reading {
        chat.use_tool("Read", GREETING)?;
        chat.use_tool("Grep", "visitante")?;
        chat.use_tool("Bash", "git log --oneline -5")?;
    }
    chat.say("Cada saudação fica em uma linha. Vou seguir o mesmo jeito.")?;
    chat.use_tool("Edit", GREETING)?;
    // A new line each time, so that every new request has something to review.
    chat.write(GREETING, &format!("{greeting}{MISTAKE}\n"))?;
    ask_twice_in_a_row(chat)?;
    ask_with_a_long_text(chat)?;
    ask_and_give_up(chat)?;
    chat.use_tool("Bash", "git status --short")?;
    chat.say("A saudação está escrita. Pode revisar!")?;
    Ok("Escrevi a saudação em saudacao.txt.".to_owned())
}

/// The second request is already waiting when the user answers the first.
fn ask_twice_in_a_row(chat: &Conversation) -> Result<(), AgentError> {
    chat.say("Agora preciso de duas permissões, uma logo depois da outra.")?;
    let notes_path = chat.task.cwd.join(NOTES);
    let notes_path = notes_path.to_string_lossy();
    let notes = chat.ask(
        "Write",
        &notes_path,
        &json!({
            "file_path": notes_path,
            "content": NOTES_TEXT,
        }),
    )?;
    let delete_draft = format!("rm {DRAFT}");
    let draft = chat.ask(
        "Bash",
        &delete_draft,
        &json!({
            "command": delete_draft,
            "description": "Apaga o rascunho da demonstração",
        }),
    )?;
    if chat.is_allowed(&notes)? {
        chat.write(NOTES, NOTES_TEXT)?;
        chat.say("Guardei as anotações em anotacoes.txt.")?;
    } else {
        chat.say("Sem permissão, sigo sem guardar as anotações.")?;
    }
    if chat.is_allowed(&draft)? {
        chat.delete(DRAFT)?;
        chat.say("Apaguei o rascunho.")
    } else {
        chat.say("Sem permissão, o rascunho fica onde está.")
    }
}

/// It changes no file: a diff of this size would go to no reviewer.
fn ask_with_a_long_text(chat: &Conversation) -> Result<(), AgentError> {
    chat.say("O próximo pedido tem 1 MB de texto. Permitir só depois de ver o fim dele.")?;
    let text = long_text();
    let count = format!("wc -c <<'FIM'\n{text}FIM");
    let request = chat.ask(
        "Bash",
        &count,
        &json!({
            "command": count,
            "description": "Conta os bytes de um texto longo, sem mudar nada",
        }),
    )?;
    if chat.is_allowed(&request)? {
        chat.say(&format!("O texto longo tem {} bytes.", text.len()))
    } else {
        chat.say("Sem permissão, não contei o texto longo.")
    }
}

fn ask_and_give_up(chat: &Conversation) -> Result<(), AgentError> {
    chat.say("Este último pedido expira: ele só espera 5 segundos.")?;
    let command = "echo demonstração";
    let request = chat.ask(
        "Bash",
        command,
        &json!({
            "command": command,
            "description": "Pedido que expira em 5 segundos, sem mudar nada",
        }),
    )?;
    match chat.is_allowed_before_expiry(request)? {
        Some(true) => chat.say("Você respondeu a tempo: demonstração."),
        Some(false) => chat.say("Você negou antes de o pedido expirar."),
        None => chat.say("O pedido expirou sem resposta, e eu sigo sem ele."),
    }
}

fn review(chat: &Conversation) -> Result<String, AgentError> {
    chat.say("Deixa comigo. Vou ler palavra por palavra.")?;
    chat.use_tool("Read", GREETING)?;
    chat.use_tool("Grep", "Ola|Olá")?;
    let review = if chat.read(GREETING)?.contains(MISTAKE) {
        "Faltou o acento em \"Olá\". A saudação foi escrita, mas está errada em saudacao.txt.\n\n\
         REPROVADO"
    } else {
        "Agora sim, ficou ótimo! O acento está certo e não há mais nada a corrigir.\n\nAPROVADO"
    };
    chat.say(review)?;
    Ok(review.to_owned())
}

fn reach_the_limit(kind: AgentKind, chat: &Conversation) -> Result<String, AgentError> {
    chat.say("Sou o revisor que fica sem uso na demonstração.")?;
    chat.tell(limits(kind, 100, 63))?;
    chat.tell(AgentEvent::Notice(Notice::LimitReached))?;
    Err(AgentError::LimitReached(
        "Limite de 5 horas da demonstração atingido. Ele renova em 2 horas.".to_owned(),
    ))
}

/// Each agent has one of the two formats of time that the core tells.
fn limits(kind: AgentKind, five_hour_percent: u8, weekly_percent: u8) -> AgentEvent {
    let renews_in = |hours| {
        let time = Timestamp::now()
            .checked_add(SignedDuration::from_hours(hours))
            .ok()?;
        match kind {
            AgentKind::Claude | AgentKind::Codex => u64::try_from(time.as_second())
                .ok()
                .map(ResetTime::UnixSeconds),
            AgentKind::Gemini => Some(ResetTime::Iso8601(format!("{time:.0}"))),
        }
    };
    AgentEvent::Quota(vec![
        QuotaWindow {
            kind: WindowKind::FiveHour,
            used_percent: five_hour_percent,
            resets_at: renews_in(2),
        },
        QuotaWindow {
            kind: WindowKind::Weekly,
            used_percent: weekly_percent,
            resets_at: renews_in(4 * 24),
        },
    ])
}

fn long_text() -> String {
    let line = "Uma linha do texto longo da demonstração.\n";
    line.repeat(LONG_TEXT_BYTES.div_ceil(line.len()))
}
