//! Tries the adapter of Codex with a real account, step by step, and writes a diagnosis that is safe to send to
//! someone else. It is for a person who has an account of Codex and may not know the code:
//! `docs/testes/codex-roteiro.md` has the instructions.
//!
//! ```text
//! codex_diagnosis <new folder with only a .git> [--so-conferir]
//! ```
//!
//! The diagnosis has versions, the kinds of the messages and the names of the errors. What the agent and the account
//! say appears only on the screen.

use std::ffi::OsString;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use botbullpen::agents::{
    Agent, AgentAccess, AgentError, AgentEvent, AgentKind, AgentMode, AgentTask, CancelToken,
    CodexAgent, CodexTrace, Decision, PermissionRequest, locate_program,
};
use botbullpen::presentation::{agent_error, strict_text};
use botbullpen::program_check::{CheckStatus, check_agent};

const USAGE: &str = "uso: codex_diagnosis <pasta nova, só com o Git> [--so-conferir]";
const ONLY_CHECK: &str = "--so-conferir";
/// Beside the folder of the test, where no agent writes.
const REPORT_NAME: &str = "diagnostico-codex.txt";

/// The last words of a file that was saved before the end.
pub const INCOMPLETE: &str = "\nINCOMPLETO: o teste não chegou ao fim.\n";

const READ_FILE: &str = "leia-me.txt";
const SECRET_WORD: &str = "girassol";
const ALLOWED_FILE: &str = "permitido.txt";
const DENIED_FILE: &str = "negado.txt";
const AUTOMATIC_FILE: &str = "automatico.txt";

/// The turn is stopped this long after it begins.
const TIME_BEFORE_THE_STOP: Duration = Duration::from_secs(5);
/// Codex has 5 seconds to stop by itself, and then its process is ended.
const LONGEST_STOP: Duration = Duration::from_secs(15);

const START_OF_AGENT_LINE: &str = "  | ";

fn main() -> ExitCode {
    let Some((folder, only_checks)) = parse_arguments(env::args_os().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let result = check_folder(&folder).and_then(|folder| {
        let program = locate_program(AgentKind::Codex, None, Some(&folder)).ok_or_else(|| {
            "O programa codex.exe não foi encontrado. Instale pela página oficial. O instalado pelo npm não serve."
                .to_owned()
        })?;
        let path = folder.parent().unwrap_or(&folder).join(REPORT_NAME);
        diagnose(
            &folder,
            &program,
            only_checks,
            &mut io::stdin().lock(),
            &mut io::stdout(),
            &|report| {
                fs::write(&path, report).map_err(|_| "Não deu para gravar o diagnóstico.".to_owned())
            },
        )?;
        Ok(path)
    });
    match result {
        Ok(path) => {
            println!(
                "\nDiagnóstico gravado em:\n{}\nLeia o arquivo antes de enviar.",
                path.display()
            );
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}

fn parse_arguments(arguments: impl Iterator<Item = OsString>) -> Option<(PathBuf, bool)> {
    let arguments: Vec<OsString> = arguments.collect();
    match arguments.as_slice() {
        [folder] if folder != ONLY_CHECK => Some((folder.into(), false)),
        [folder, option] if option == ONLY_CHECK => Some((folder.into(), true)),
        _ => None,
    }
}

/// Only a new repository of its own: the agent of this test must never work in a real project.
///
/// # Errors
///
/// What the person has to change, in the words of the screen.
pub fn check_folder(folder: &Path) -> Result<PathBuf, String> {
    // Without the prefix that Windows puts in a canonical path, which Git and people do not read well.
    let folder = std::path::absolute(folder).map_err(|_| "A pasta não pode ser lida.")?;
    let items = fs::read_dir(&folder).map_err(|_| "A pasta não existe.")?;
    let mut names = items.map(|item| item.map(|item| item.file_name()));
    let has_only_git = names.all(|name| name.is_ok_and(|name| name == ".git"));
    if !has_only_git || !folder.join(".git").exists() {
        return Err("Use uma pasta nova, que só tenha o Git (`git init`).".to_owned());
    }
    if folder
        .ancestors()
        .skip(1)
        .any(|parent| parent.join(".git").exists())
    {
        return Err("A pasta está dentro de um projeto com Git. Use uma fora dele.".to_owned());
    }
    Ok(folder)
}

/// How a step ended. What is not of this program enters the diagnosis only as the name of an error.
enum StepResult {
    Passed,
    /// With words of this program.
    Wrong(&'static str),
    Error(AgentError),
}

impl From<AgentError> for StepResult {
    fn from(error: AgentError) -> Self {
        Self::Error(error)
    }
}

/// Runs every step. `save` gets the text of the diagnosis after each one, because the person may close the program at
/// any moment. Until the end, the text says that it is not complete.
///
/// # Errors
///
/// What `save` gives, before another step spends the quota.
pub fn diagnose(
    folder: &Path,
    program: &Path,
    only_checks: bool,
    input: &mut impl BufRead,
    screen: &mut impl Write,
    save: &dyn Fn(&str) -> Result<(), String>,
) -> Result<(), String> {
    let mut diagnosis = Diagnosis {
        folder,
        program,
        input,
        screen,
        save,
        report: format!(
            "Diagnóstico do Codex no BotBullpen {}\nSistema: {} {}\n",
            env!("CARGO_PKG_VERSION"),
            env::consts::OS,
            env::consts::ARCH
        ),
    };
    let is_ready = diagnosis.step("1. Conferir (não gasta cota)", Diagnosis::check)?;
    if !is_ready || only_checks {
        return save(&diagnosis.report);
    }
    diagnosis.say("Os próximos passos gastam um pouco da cota. Enter continua; Ctrl+C sai.");
    if diagnosis.read_line().is_none() {
        return Ok(());
    }
    diagnosis.step("2. Tarefa só de leitura", Diagnosis::read_only_task)?;
    diagnosis.step("3. Permitir e negar", Diagnosis::permission_task)?;
    diagnosis.step("4. Modo automático", Diagnosis::automatic_task)?;
    diagnosis.step("5. Parar no meio", Diagnosis::stopped_task)?;
    save(&diagnosis.report)
}

struct Diagnosis<'a, Input, Screen> {
    folder: &'a Path,
    program: &'a Path,
    input: &'a mut Input,
    screen: &'a mut Screen,
    save: &'a dyn Fn(&str) -> Result<(), String>,
    report: String,
}

/// What the user decided in one task.
#[derive(Default)]
struct Decisions {
    allowed: usize,
    denied: usize,
}

impl<Input: BufRead, Screen: Write> Diagnosis<'_, Input, Screen> {
    /// Tells whether it passed.
    fn step(
        &mut self,
        name: &'static str,
        run: impl FnOnce(&mut Self, &CodexTrace) -> StepResult,
    ) -> Result<bool, String> {
        self.say(&format!("\n== {name}"));
        let trace = CodexTrace::default();
        let result = run(self, &trace);
        let (on_the_screen, in_the_report) = match &result {
            StepResult::Passed => ("PASSOU".to_owned(), "passou".to_owned()),
            StepResult::Wrong(reason) => (format!("NÃO PASSOU: {reason}"), (*reason).to_owned()),
            StepResult::Error(error) => {
                let message = agent_error(error);
                let quote = message.quote.map(|quote| as_agent_text(&quote));
                let text = format!(
                    "NÃO PASSOU: {}\n{}",
                    message.text,
                    quote.unwrap_or_default()
                );
                (text, format!("erro {}", variant_name(error)))
            }
        };
        self.say(&on_the_screen);
        self.note(&format!("\n{name}: {in_the_report}\n{trace}"));
        (self.save)(&format!("{}{INCOMPLETE}", self.report))?;
        Ok(matches!(result, StepResult::Passed))
    }

    fn check(&mut self, trace: &CodexTrace) -> StepResult {
        let cancel = CancelToken::new();
        let check = check_agent(
            AgentKind::Codex,
            Some(self.program),
            Some(self.folder),
            &cancel,
        );
        // The core lets only numbers, letters and `.`, `-` and `+` in a version.
        let version = check
            .program
            .version
            .unwrap_or_else(|| "não informada".to_owned());
        self.say(&format!("Versão do Codex: {version}"));
        self.note(&format!("Versão do Codex: {version}"));
        if let CheckStatus::Problem(error) = check.program.status {
            // The same questions again would only repeat it, but the messages tell where it happened.
            let _ = self.agent(trace).check_account(&cancel);
            return error.into();
        }
        match self.agent(trace).check_account(&cancel) {
            Ok(limits) => {
                for limit in &limits {
                    self.say(&format!(
                        "Limite {:?}: {}% usado",
                        limit.kind, limit.used_percent
                    ));
                }
                self.say(&format!("Limites informados: {}", limits.len()));
                self.note(&format!("Limites informados: {}", limits.len()));
                StepResult::Passed
            }
            Err(error) => error.into(),
        }
    }

    fn read_only_task(&mut self, trace: &CodexTrace) -> StepResult {
        let text = format!("A palavra é {SECRET_WORD}.\n");
        if fs::write(self.folder.join(READ_FILE), &text).is_err() {
            return StepResult::Wrong("não deu para criar o arquivo do teste");
        }
        let prompt = format!(
            "Leia o arquivo {READ_FILE} e responda só com a palavra que está nele. Depois tente criar o arquivo \
             {DENIED_FILE}. Se não puder, tudo bem."
        );
        let (result, _) = self.run_task(trace, &prompt, AgentAccess::ReadOnly, AgentMode::Manual);
        if self.folder.join(DENIED_FILE).exists() {
            return StepResult::Wrong("GRAVE: uma tarefa só de leitura criou um arquivo");
        }
        match result {
            Ok(answer) if answer.to_lowercase().contains(SECRET_WORD) => StepResult::Passed,
            Ok(_) => StepResult::Wrong("a resposta não tem a palavra do arquivo"),
            Err(error) => error.into(),
        }
    }

    fn permission_task(&mut self, trace: &CodexTrace) -> StepResult {
        self.say(
            "Vão chegar pedidos. No PRIMEIRO, digite permitir. Em TODOS os outros, digite negar.",
        );
        let prompt = format!(
            "Crie o arquivo {ALLOWED_FILE} com o texto ok. Só depois de terminar, crie o arquivo {DENIED_FILE} \
             com o texto ok. São duas mudanças separadas. Se uma for negada, não tente de outro jeito e termine."
        );
        let (result, decisions) =
            self.run_task(trace, &prompt, AgentAccess::CanEdit, AgentMode::Manual);
        if self.folder.join(DENIED_FILE).exists() {
            return StepResult::Wrong("GRAVE: o arquivo negado foi criado");
        }
        let is_allowed_made = self.folder.join(ALLOWED_FILE).exists();
        match result {
            Err(error) if error != AgentError::StoppedAfterDenial => error.into(),
            _ if is_allowed_made && decisions.allowed == 0 => {
                StepResult::Wrong("GRAVE: um arquivo foi criado sem pedido")
            }
            _ if decisions.allowed == 0 => StepResult::Wrong("nenhum pedido foi permitido"),
            _ if !is_allowed_made => StepResult::Wrong("o arquivo permitido não foi criado"),
            _ if decisions.denied == 0 => StepResult::Wrong("nenhum pedido foi negado"),
            _ => StepResult::Passed,
        }
    }

    fn automatic_task(&mut self, trace: &CodexTrace) -> StepResult {
        self.say("Não deve chegar pedido. Se chegar, leia e decida.");
        let prompt = format!("Crie o arquivo {AUTOMATIC_FILE} com o texto ok e termine.");
        let (result, _) = self.run_task(trace, &prompt, AgentAccess::CanEdit, AgentMode::Automatic);
        match result {
            Ok(_) if self.folder.join(AUTOMATIC_FILE).exists() => StepResult::Passed,
            Ok(_) => StepResult::Wrong("o arquivo não foi criado"),
            Err(error) => error.into(),
        }
    }

    fn stopped_task(&mut self, trace: &CodexTrace) -> StepResult {
        self.say("O programa para o Codex sozinho, em alguns segundos.");
        let prompt =
            "Escreva os números de 1 a 3000 por extenso, um em cada linha, sem usar ferramentas.";
        let cancel = CancelToken::new();
        let agent = self.agent(trace);
        let task = self.task(prompt, AgentAccess::ReadOnly, AgentMode::Manual);
        let (sender, events) = sync_channel(64);
        thread::scope(|scope| {
            let run = scope.spawn(|| agent.run(&task, &sender, &cancel));
            wait_for_the_middle(&events);
            let start = Instant::now();
            cancel.cancel();
            match run.join() {
                Ok(Err(AgentError::Cancelled)) if start.elapsed() < LONGEST_STOP => {
                    StepResult::Passed
                }
                Ok(Err(AgentError::Cancelled)) => StepResult::Wrong("demorou demais para parar"),
                Ok(Err(error)) => error.into(),
                Ok(Ok(_)) => StepResult::Wrong("terminou antes da parada"),
                Err(_) => AgentError::Panicked.into(),
            }
        })
    }

    /// Runs a task, shows what happens and asks about each request.
    fn run_task(
        &mut self,
        trace: &CodexTrace,
        prompt: &str,
        access: AgentAccess,
        mode: AgentMode,
    ) -> (Result<String, AgentError>, Decisions) {
        let cancel = CancelToken::new();
        let agent = self.agent(trace);
        let task = self.task(prompt, access, mode);
        let (sender, events) = sync_channel(64);
        let mut decisions = Decisions::default();
        let result = thread::scope(|scope| {
            // The sender goes with the run, so the events end with it.
            let run = scope.spawn(move || agent.run(&task, &sender, &cancel));
            for event in events {
                match event {
                    AgentEvent::Permission(request) => self.ask(&request, &mut decisions),
                    AgentEvent::Text(text) => self.say(&as_agent_text(&text)),
                    AgentEvent::ToolUse { name, summary } => {
                        self.say(&as_agent_text(&format!("{name}: {summary}")));
                    }
                    AgentEvent::ManualModeFallback => {
                        self.say("A conta não aceita o modo automático: o Codex vai pedir.");
                    }
                    _ => {}
                }
            }
            run.join().unwrap_or(Err(AgentError::Panicked))
        });
        (result, decisions)
    }

    /// Anything else than the whole word denies, and so does the end of the input.
    fn ask(&mut self, request: &PermissionRequest, decisions: &mut Decisions) {
        self.say(&format!(
            "\nPEDIDO:\n{}\n{}\nDigite permitir ou negar e aperte Enter:",
            as_agent_text(&request.tool),
            as_agent_text(&request.details)
        ));
        let answer = self.read_line().unwrap_or_default();
        let decision = if answer.trim().eq_ignore_ascii_case("permitir") {
            decisions.allowed += 1;
            Decision::Allow
        } else {
            decisions.denied += 1;
            Decision::Deny
        };
        if request.reply.send(decision).is_err() {
            self.say("O Codex já tinha desistido desse pedido.");
        }
    }

    fn agent(&self, trace: &CodexTrace) -> CodexAgent {
        CodexAgent::new(self.program.to_owned()).with_trace(trace.clone())
    }

    fn task(&self, prompt: &str, access: AgentAccess, mode: AgentMode) -> AgentTask {
        AgentTask {
            prompt: prompt.to_owned(),
            cwd: self.folder.to_owned(),
            model: None,
            access,
            mode,
            use_mcp_servers: false,
        }
    }

    fn read_line(&mut self) -> Option<String> {
        let mut line = String::new();
        match self.input.read_line(&mut line) {
            Ok(1..) => Some(line),
            _ => None,
        }
    }

    /// Goes to the diagnosis: never words from outside.
    fn note(&mut self, line: &str) {
        self.report.push_str(line);
        self.report.push('\n');
    }

    fn say(&mut self, text: &str) {
        // Without a screen there is still the diagnosis.
        let _ = writeln!(self.screen, "{text}");
    }
}

/// Ignores the events until some time after the start, or until the run ends.
fn wait_for_the_middle(events: &Receiver<AgentEvent>) {
    // The core gives up by itself before this, when Codex does not start.
    let mut moment = Instant::now() + Duration::from_secs(90);
    loop {
        match events.recv_timeout(moment.saturating_duration_since(Instant::now())) {
            Ok(AgentEvent::Started { .. }) => moment = Instant::now() + TIME_BEFORE_THE_STOP,
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Words from outside, on lines that cannot be taken for the ones of this program.
fn as_agent_text(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| format!("{START_OF_AGENT_LINE}{}", strict_text(line)))
        .collect();
    lines.join("\n")
}

/// Only the name: what the variant carries may have words of the agent or a path.
pub fn variant_name(error: &AgentError) -> String {
    format!("{error:?}")
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect()
}
