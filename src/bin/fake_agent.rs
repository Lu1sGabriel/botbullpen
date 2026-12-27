//! Test helper, not part of the product: a small program that behaves like an agent process.
//!
//! The first argument chooses the behavior. `tests/agent_process.rs` starts it, and
//! `tests/claude_session.rs`, `tests/gemini_session.rs`, `tests/codex_session.rs` and `tests/sequence.rs` start it
//! in the place of the real CLIs. `tests/program_check.rs` starts copies of it that only answer questions, and
//! `tests/agent_installation.rs` also puts them in the place of the installers.

use std::fs::{self, File};
use std::io::{self, BufRead, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, mem, thread};

use botbullpen::agents::{CancelToken, JsonLinesProcess};
use serde_json::{Value, json};

/// A hanging helper ends by itself after this time, in case the test that should end it was aborted.
const LONGEST_HANG: Duration = Duration::from_secs(60);

/// Exists after a fake CLI was asked for the usage limits.
const USAGE_MARKER: &str = "usage_asked.txt";

fn main() -> io::Result<()> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let program = env::current_exe()?;
    if let Ok(answers) = fs::read_to_string(program.with_file_name("check.json")) {
        return answer_check(&program, &arguments, &serde_json::from_str(&answers)?);
    }

    match arguments.as_slice() {
        ["echo"] => echo(),
        ["describe", ..] => describe(&arguments),
        ["print-noise"] => print_noise(),
        ["print-broken-message"] => io::stdout().write_all(b"{\"broken\": \n{}\n"),
        ["print-half-message"] => io::stdout().write_all(b"{\"type\":\"res"),
        ["print-many", count] => print_many(count),
        ["fill-stderr"] => fill_stderr(),
        ["complain", count] => complain(count),
        ["print-long-line"] => print_long_line(),
        ["hang", lock] => hang(Path::new(lock)),
        ["hang-with-child", lock, child_lock] => {
            start_itself(&["hang", child_lock])?;
            hang(Path::new(lock))
        }
        ["hang-with-orphan", lock, signal] => {
            start_itself(&["leave-orphan", signal])?.wait()?;
            hang(Path::new(lock))
        }
        ["leave-orphan", signal] => start_itself(&["wait-for-file", signal]).map(drop),
        ["wait-for-file", signal] => {
            wait_for_file(Path::new(signal));
            Ok(())
        }
        ["hang-with-busy-child", lock, folder] => {
            start_itself(&["keep-starting", folder])?;
            hang(Path::new(lock))
        }
        ["keep-starting", folder] => keep_starting(Path::new(folder)),
        ["leave-hanging-child", lock] => leave_hanging_child(lock),
        ["own-an-agent", lock] => own_an_agent(lock),
        ["leave-child-behind"] => {
            start_itself(&["wait-for-closed-input"])?;
            print_message(&json!({ "type": "ready" }))
        }
        ["wait-for-closed-input"] => wait_for_closed_input(),
        ["-p", ..] if arguments.contains(&"--safe-mode") => play_claude_usage(&arguments),
        ["-p", ..] => follow_script(&arguments),
        ["acp"] => ScriptedAgent::start(Protocol::Acp)?.serve(),
        [.., "app-server"] => {
            fs::write("arguments.json", json!(arguments).to_string())?;
            ScriptedAgent::start(Protocol::Codex)?.serve()
        }
        ["usage", "--json"] => play_usage(),
        // What `orchestration` gives to every git.
        ["-c", "core.quotePath=false", ..] => hang(Path::new("git.lock")),
        _ => Err(io::Error::other("unknown behavior")),
    }
}

/// Plays a CLI that is only asked for its version, its sign-in or its limits, or a program that installs
/// another one. `check.json`, beside the program, has the steps of each answer, and `questions.jsonl` gets the questions.
fn answer_check(program: &Path, arguments: &[&str], answers: &Value) -> io::Result<()> {
    let question = json!({ "arguments": arguments.join(" "), "folder": env::current_dir()? });
    let mut questions = File::options()
        .create(true)
        .append(true)
        .open(program.with_file_name("questions.jsonl"))?;
    writeln!(questions, "{question}")?;

    let answer = match arguments {
        ["--version"] => "version",
        ["auth" | "login", "status"] | ["login", "--status"] => "auth",
        ["update"] => "update",
        // `PowerShell` and `winget`, as the program starts them.
        ["-NoLogo" | "install", ..] => "install",
        ["hang", lock] => return hang(Path::new(lock)),
        ["usage", "--json"] => "usage",
        ["-p", ..] => {
            io::stdin().lock().read_line(&mut String::new())?;
            "usage"
        }
        [.., "app-server"] => {
            let script = answers["app-server"].clone();
            return ScriptedAgent::with_script(Protocol::Codex, script, &folder_of(program))?
                .serve();
        }
        _ => return Err(io::Error::other("unknown question")),
    };
    let steps: Vec<Value> = serde_json::from_value(answers[answer].clone())?;
    take_script_steps(arguments, &steps).map(drop)
}

/// Sends every input line back.
fn echo() -> io::Result<()> {
    for line in io::stdin().lines() {
        println!("{}", line?);
    }
    Ok(())
}

/// Tells how the process was started.
fn describe(arguments: &[&str]) -> io::Result<()> {
    let variables: Vec<String> = env::vars_os()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    print_message(&json!({
        "arguments": arguments,
        "folder": env::current_dir()?,
        "variables": variables,
    }))
}

/// Prints lines that are not JSON around the only message, and exits.
fn print_noise() -> io::Result<()> {
    io::stdout().write_all(b"starting up\n\n[not JSON {\n\xff\xfe\n{\"type\":\"ready\"}\nbye")
}

/// Prints numbered messages and exits at once.
fn print_many(count: &str) -> io::Result<()> {
    let count: u32 = count.parse().map_err(io::Error::other)?;
    for number in 0..count {
        print_message(&json!({ "number": number }))?;
    }
    Ok(())
}

/// Writes more to stderr than a pipe holds, and only then sends a message.
fn fill_stderr() -> io::Result<()> {
    io::stderr().write_all(&vec![b'x'; 1024 * 1024])?;
    print_message(&json!({ "type": "ready" }))
}

/// Writes numbered lines to stderr and exits without a message.
fn complain(count: &str) -> io::Result<()> {
    let mut stderr = io::stderr().lock();
    let count: u32 = count.parse().map_err(io::Error::other)?;
    for number in 1..=count {
        writeln!(stderr, "reason {number}")?;
    }
    Ok(())
}

/// Prints a line of 17 MiB, over the limit of 16 MiB.
fn print_long_line() -> io::Result<()> {
    io::stdout().write_all(&vec![b'x'; 17 * 1024 * 1024])
}

/// Holds a lock on the file, so the test can see whether this process is alive, and never reads its
/// input.
fn hang(lock: &Path) -> io::Result<()> {
    let file = File::create(lock)?;
    file.lock()?;
    print_message(&json!({ "type": "ready" }))?;
    thread::sleep(LONGEST_HANG);
    Ok(())
}

/// Starts programs without a pause, as a build or a test runner does. Each one locks its own file in
/// the folder.
fn keep_starting(folder: &Path) -> io::Result<()> {
    let start = Instant::now();
    let mut number = 0_u32;
    while start.elapsed() < LONGEST_HANG && folder.exists() {
        let lock: PathBuf = folder.join(format!("{number}.lock"));
        start_itself(&["hang", &lock.to_string_lossy()])?;
        number += 1;
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

/// Exits only when the child holds its lock, so the test never finds a child that did not start.
fn leave_hanging_child(lock: &str) -> io::Result<()> {
    start_itself(&["hang", lock])?;
    let is_held = || File::open(lock).is_ok_and(|file| file.try_lock().is_err());
    while !is_held() {
        thread::sleep(Duration::from_millis(10));
    }
    print_message(&json!({ "type": "leaving" }))
}

/// Plays the part of this program: it owns an agent and is ended by force.
fn own_an_agent(lock: &str) -> io::Result<()> {
    let arguments = ["hang".to_owned(), lock.to_owned()];
    let cancel = CancelToken::new();
    let mut agent = JsonLinesProcess::start(
        &env::current_exe()?,
        &arguments,
        &env::temp_dir(),
        &[],
        &cancel,
    )
    .map_err(io::Error::other)?;
    agent.receive().map_err(io::Error::other)?;
    print_message(&json!({ "type": "ready" }))?;
    thread::sleep(LONGEST_HANG);
    Ok(())
}

/// Keeps the inherited stdin and stdout open until the other side closes the input.
fn wait_for_closed_input() -> io::Result<()> {
    io::stdin().read_to_end(&mut Vec::new())?;
    Ok(())
}

/// Never reads its input. It also ends when the folder of the file is gone, because the test may delete
/// it before this process sees the file, and it gives up after [`LONGEST_HANG`].
fn wait_for_file(path: &Path) {
    let start = Instant::now();
    while path.parent().is_some_and(Path::exists)
        && !path.exists()
        && start.elapsed() < LONGEST_HANG
    {
        thread::sleep(Duration::from_millis(20));
    }
}

/// Starts another copy of this program that shares its stdin and stdout.
fn start_itself(arguments: &[&str]) -> io::Result<Child> {
    Command::new(env::current_exe()?)
        .args(arguments)
        .stderr(Stdio::null())
        .spawn()
}

/// Plays the Claude Code CLI. The prompt is a JSON list of steps, and each step is an object with one
/// field. For the prompt of a role, the steps are in `claude_script.json`, in the current folder, under
/// the first line of the prompt. After the last step it waits for more input, as the CLI does.
fn follow_script(arguments: &[&str]) -> io::Result<()> {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let message: Value = serde_json::from_str(&line)?;
    let prompt = message["message"]["content"].as_str().unwrap_or_default();
    let steps: Vec<Value> = if let Ok(script) = fs::read_to_string("claude_script.json") {
        let mut script: Value = serde_json::from_str(&script)?;
        let role = prompt.lines().next().unwrap_or_default();
        serde_json::from_value(script[role].take())?
    } else {
        serde_json::from_str(prompt)?
    };

    if take_script_steps(arguments, &steps)? == AfterSteps::Exit {
        return Ok(());
    }
    wait_for_closed_input()
}

/// What the fake CLI does after its steps.
#[derive(PartialEq, Eq)]
enum AfterSteps {
    Wait,
    Exit,
}

fn take_script_steps(arguments: &[&str], steps: &[Value]) -> io::Result<AfterSteps> {
    let mut last_decision = String::new();
    // A request whose answer no step reads.
    let mut open_permission = None;
    for step in steps {
        if let Some(message) = step.get("print") {
            print_message(message)?;
        } else if let Some(line) = step.get("print_raw") {
            print_raw(line)?;
        } else if step.get("describe").is_some() {
            let description = json!({ "arguments": arguments, "folder": env::current_dir()? });
            print_text(&description.to_string())?;
        } else if let Some(hook_input) = step.get("ask_permission") {
            last_decision = read_decision(send_hook_input(arguments, hook_input)?)?;
            print_text(&last_decision)?;
        } else if let Some(hook_input) = step.get("open_permission") {
            open_permission = Some(send_hook_input(arguments, hook_input)?);
        } else if step.get("give_up_permission").is_some() {
            drop(open_permission.take());
        } else if let Some(path) = step.get("wait_for_file") {
            wait_for_file(Path::new(path.as_str().unwrap_or_default()));
        } else if let Some(path) = step.get("write_if_allowed_or_hang") {
            // Without the permission it goes on with something else, so only the program can end it.
            if last_decision != "allow" {
                thread::sleep(LONGEST_HANG);
            }
            fs::write(path.as_str().unwrap_or_default(), "")?;
        } else if let Some(hook_input) = step.get("ask_permission_and_exit_when_exists") {
            let _connection = send_hook_input(arguments, &hook_input["input"])?;
            let signal = Path::new(hook_input["path"].as_str().unwrap_or_default());
            while !signal.exists() {
                thread::sleep(Duration::from_millis(20));
            }
            return Ok(AfterSteps::Exit);
        } else if let Some(path) = step.get("record_next_input") {
            record_next_input(Path::new(path.as_str().unwrap_or_default()))?;
        } else if let Some(path) = step.get("write_later") {
            thread::sleep(Duration::from_millis(500));
            fs::write(path.as_str().unwrap_or_default(), "")?;
        } else if step.get("print_garbage").is_some() {
            print_garbage()?;
        } else if let Some(lock) = step.get("lock_until_the_end") {
            let file = File::create(lock.as_str().unwrap_or_default())?;
            file.lock()?;
            // Never closed, so the lock lasts as long as the process.
            mem::forget(file);
        } else if let Some(installed) = step.get("install") {
            install_itself(installed)?;
        } else if let Some(lock) = step.get("start_child_holding") {
            start_itself(&["hang", lock.as_str().unwrap_or_default()])?;
        } else if let Some(lock) = step.get("hang_holding") {
            hang_holding(lock)?;
        } else if step.get("complain_about_arguments").is_some() {
            writeln!(io::stderr(), "unknown option: {}", arguments.join(" "))?;
        } else if let Some(text) = step.get("complain") {
            writeln!(io::stderr(), "{}", text.as_str().unwrap_or_default())?;
        } else if let Some(code) = step.get("exit_with") {
            let code = code.as_i64().and_then(|code| i32::try_from(code).ok());
            process::exit(code.unwrap_or(1));
        } else if step.get("exit").is_some() {
            return Ok(AfterSteps::Exit);
        } else {
            return Err(io::Error::other("unknown step"));
        }
    }
    Ok(AfterSteps::Wait)
}

/// Puts a copy of this program in `path`, which answers with `answers`. With `is_half`, the copy stops in the middle, as
/// when the disk is full.
fn install_itself(installed: &Value) -> io::Result<()> {
    let path = Path::new(installed["path"].as_str().unwrap_or_default());
    let folder = path.parent().ok_or_else(|| io::Error::other("no folder"))?;
    fs::create_dir_all(folder)?;
    fs::write(folder.join("check.json"), installed["answers"].to_string())?;
    if installed["is_half"] == true {
        let whole = fs::read(env::current_exe()?)?;
        return fs::write(path, &whole[..whole.len() / 2]);
    }
    fs::copy(env::current_exe()?, path).map(drop)
}

/// Writes the file when another message comes.
fn record_next_input(path: &Path) -> io::Result<()> {
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line)? > 0 {
        fs::write(path, line)?;
    }
    Ok(())
}

/// Plays the Claude Code CLI that is asked for the usage limits. The file `usage_steps.json`, in the
/// current folder, says what it does. Without the file it just ends.
fn play_claude_usage(arguments: &[&str]) -> io::Result<()> {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let message: Value = serde_json::from_str(&line)?;
    if message["message"]["content"] != "/usage" {
        return Err(io::Error::other("not the usage command"));
    }
    let Ok(steps) = fs::read_to_string("usage_steps.json") else {
        return Ok(());
    };
    fs::write(USAGE_MARKER, json!(arguments).to_string())?;
    let steps: Vec<Value> = serde_json::from_str(&steps)?;
    if take_script_steps(arguments, &steps)? == AfterSteps::Wait {
        wait_for_closed_input()?;
    }
    Ok(())
}

/// Plays `agy usage --json`. The `usage` steps of `script.json` say what it does, and without them it
/// prints nothing. The marker tells whether `agy acp` had already ended.
fn play_usage() -> io::Result<()> {
    let script: Value = serde_json::from_str(&fs::read_to_string("script.json")?)?;
    let is_acp_ended = fs::read_to_string("received.jsonl")?.contains("end of input");
    fs::write(USAGE_MARKER, is_acp_ended.to_string())?;
    let steps = script["usage"].as_array().map_or(&[][..], Vec::as_slice);
    take_script_steps(&[], steps)?;
    Ok(())
}

/// Prints a line exactly as it is in the script, for what a JSON value cannot hold.
fn print_raw(line: &Value) -> io::Result<()> {
    let mut stdout = io::stdout();
    writeln!(stdout, "{}", line.as_str().unwrap_or_default())?;
    stdout.flush()
}

/// Prints a line that is not JSON.
fn print_garbage() -> io::Result<()> {
    let mut stdout = io::stdout();
    writeln!(stdout, "Usage: not JSON {{")?;
    stdout.flush()
}

/// Says nothing while it holds a lock on the file, so the test can see whether it is alive. The file is only written after
/// the lock, so the test can also see that this one got here.
fn hang_holding(lock: &Value) -> io::Result<()> {
    let mut file = File::create(lock.as_str().unwrap_or_default())?;
    file.lock()?;
    file.write_all(b"held")?;
    thread::sleep(LONGEST_HANG);
    Ok(())
}

/// Sends a permission request to the hook in the `--settings` argument.
fn send_hook_input(arguments: &[&str], hook_input: &Value) -> io::Result<TcpStream> {
    let settings = arguments
        .iter()
        .skip_while(|argument| **argument != "--settings")
        .nth(1)
        .ok_or_else(|| io::Error::other("no settings"))?;
    let settings: Value = serde_json::from_str(settings)?;
    let (address, path) = settings["hooks"]["PermissionRequest"][0]["hooks"][0]["url"]
        .as_str()
        .and_then(|url| url.strip_prefix("http://"))
        .and_then(|url| url.split_once('/'))
        .ok_or_else(|| io::Error::other("no hook"))?;

    let body = hook_input.to_string();
    let mut connection = TcpStream::connect(address)?;
    write!(
        connection,
        "POST /{path} HTTP/1.1\r\nHost: {address}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )?;
    Ok(connection)
}

/// Returns `allow` or `deny`.
fn read_decision(mut connection: TcpStream) -> io::Result<String> {
    let mut response = String::new();
    connection.read_to_string(&mut response)?;
    let (_, body) = response
        .split_once("\r\n\r\n")
        .ok_or_else(|| io::Error::other("no body"))?;
    let body: Value = serde_json::from_str(body)?;
    Ok(body["hookSpecificOutput"]["decision"]["behavior"]
        .as_str()
        .unwrap_or("nothing")
        .to_owned())
}

fn folder_of(program: &Path) -> PathBuf {
    program.parent().unwrap_or(program).to_path_buf()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Protocol {
    /// The one of `agy acp`.
    Acp,
    /// The one of `codex app-server`, whose messages have no `jsonrpc`.
    Codex,
}

/// Plays `agy acp` or `codex app-server`. The file `script.json`, in the current folder, may replace what it does
/// with each method, or with `method/mode`: a list of steps, and each step is an object with one field. `received.jsonl` gets every
/// message that it receives, and `"end of input"` when the other side closes the input. Then
/// `last_silence.txt` gets the milliseconds between the last message and that end.
struct ScriptedAgent {
    protocol: Protocol,
    folder: PathBuf,
    script: Value,
    received: File,
    last_message_at: Instant,
    /// Answers to its own requests that no step waited for yet.
    answers: Vec<Value>,
}

impl ScriptedAgent {
    fn start(protocol: Protocol) -> io::Result<Self> {
        let script = serde_json::from_str(&fs::read_to_string("script.json")?)?;
        Self::with_script(protocol, script, &env::current_dir()?)
    }

    fn with_script(protocol: Protocol, script: Value, folder: &Path) -> io::Result<Self> {
        Ok(Self {
            protocol,
            folder: folder.to_path_buf(),
            script,
            received: File::create(folder.join("received.jsonl"))?,
            last_message_at: Instant::now(),
            answers: Vec::new(),
        })
    }

    fn serve(mut self) -> io::Result<()> {
        while let Some(message) = self.read()? {
            self.follow(&message)?;
        }
        Ok(())
    }

    fn read(&mut self) -> io::Result<Option<Value>> {
        let mut line = String::new();
        if io::stdin().lock().read_line(&mut line)? == 0 {
            let silence = self.last_message_at.elapsed().as_millis();
            fs::write(self.folder.join("last_silence.txt"), silence.to_string())?;
            writeln!(self.received, "{}", json!("end of input"))?;
            return Ok(None);
        }
        self.last_message_at = Instant::now();
        let message: Value = serde_json::from_str(&line)?;
        writeln!(self.received, "{message}")?;
        Ok(Some(message))
    }

    fn follow(&mut self, message: &Value) -> io::Result<()> {
        let Some(method) = message["method"].as_str() else {
            self.answers.push(message.clone());
            return Ok(());
        };
        let name_of_the_mode = match self.protocol {
            Protocol::Acp => "modeId",
            Protocol::Codex => "approvalsReviewer",
        };
        let mode = message["params"][name_of_the_mode]
            .as_str()
            .unwrap_or_default();
        let usual_steps = match self.protocol {
            Protocol::Acp => usual_steps(method, mode),
            Protocol::Codex => usual_codex_steps(method, &message["params"])?,
        };
        let steps = [format!("{method}/{mode}"), method.to_owned()]
            .iter()
            .find_map(|key| self.script.get(key).cloned())
            .unwrap_or_else(|| usual_steps.clone());
        for step in steps.as_array().into_iter().flatten() {
            if let Some(fields) = step.get("usual_result_with") {
                let mut result = usual_steps[0]["result"].clone();
                for (field, value) in fields.as_object().into_iter().flatten() {
                    result[field] = value.clone();
                }
                self.respond(&message["id"], "result", &result)?;
            } else {
                self.take_step(step, &message["id"])?;
            }
        }
        Ok(())
    }

    /// `field` is `result` or `error`.
    fn respond(&self, request_id: &Value, field: &str, value: &Value) -> io::Result<()> {
        let mut response = json!({ "id": request_id, field: value });
        if self.protocol == Protocol::Acp {
            response["jsonrpc"] = json!("2.0");
        }
        print_message(&response)
    }

    fn take_step(&mut self, step: &Value, request_id: &Value) -> io::Result<()> {
        if let Some(result) = step.get("result") {
            self.respond(request_id, "result", result)
        } else if let Some(error) = step.get("error") {
            self.respond(request_id, "error", error)
        } else if step.get("exit").is_some() {
            process::exit(0)
        } else if let Some(message) = step.get("print") {
            print_message(message)
        } else if let Some(line) = step.get("print_raw") {
            print_raw(line)
        } else if let Some(update) = step.get("update") {
            print_acp_update(update)
        } else if let Some(id) = step.get("tell_answer_to") {
            match self.wait_for_answer_to(id)? {
                Some(answer) => print_acp_update(&json!({
                    "sessionUpdate": "agent_message_chunk",
                    "content": { "type": "text", "text": format!("{answer}\n") },
                })),
                None => Ok(()),
            }
        } else if let Some(id) = step.get("wait_for_answer_to") {
            self.wait_for_answer_to(id).map(drop)
        } else if let Some(path) = step.get("exit_when_exists") {
            while !Path::new(path.as_str().unwrap_or_default()).exists() {
                thread::sleep(Duration::from_millis(20));
            }
            std::process::exit(0)
        } else if let Some(path) = step.get("write") {
            let path = Path::new(path.as_str().unwrap_or_default());
            fs::create_dir_all(path.parent().unwrap_or(path))?;
            fs::write(path, "")
        } else if let Some(message) = step.get("print_forever") {
            let message = message.clone();
            let pause = Duration::from_millis(step["pause_ms"].as_u64().unwrap_or_default());
            // It ends with the process, or when nobody reads anymore.
            thread::spawn(move || {
                while print_message(&message).is_ok() {
                    thread::sleep(pause);
                }
            });
            Ok(())
        } else if step.get("hang").is_some() {
            thread::sleep(LONGEST_HANG);
            Ok(())
        } else if let Some(lock) = step.get("hang_holding") {
            hang_holding(lock)
        } else {
            Err(io::Error::other("unknown step"))
        }
    }

    /// Waits for the answer to one of its own requests, or for the end of the input.
    fn wait_for_answer_to(&mut self, id: &Value) -> io::Result<Option<Value>> {
        loop {
            if let Some(message) = self.answers.iter().find(|answer| answer["id"] == *id) {
                let answer = message.get("result").unwrap_or(&message["error"]);
                return Ok(Some(answer.clone()));
            }
            let Some(message) = self.read()? else {
                return Ok(None);
            };
            self.follow(&message)?;
        }
    }
}

/// What the real CLI does when nothing goes wrong. It tells the new mode after the response.
fn usual_steps(method: &str, mode: &str) -> Value {
    match method {
        "initialize" => json!([{ "result": { "protocolVersion": 1 } }]),
        "session/new" => json!([{ "result": {
            "sessionId": "session-1",
            "modes": { "currentModeId": "default" },
            "configOptions": [
                { "id": "model", "category": "model", "currentValue": "test-model" },
            ],
        } }]),
        "session/set_mode" => json!([
            { "result": {} },
            { "update": { "sessionUpdate": "current_mode_update", "currentModeId": mode } },
        ]),
        "session/set_config_option" | "session/close" => json!([{ "result": {} }]),
        _ => json!([]),
    }
}

/// What `codex app-server` of version 0.180.0 answers when nothing goes wrong, by its documentation. It repeats
/// the rules that the other side asked for.
fn usual_codex_steps(method: &str, params: &Value) -> io::Result<Value> {
    let folder = env::current_dir()?;
    let result = match method {
        "initialize" => json!({
            "userAgent": "botbullpen/0.180.0 (Windows 11; x86_64) unknown",
            "codexHome": folder.join("codex home"),
            "platformFamily": "windows",
            "platformOs": "windows",
        }),
        "account/read" => json!({ "account": { "type": "apiKey" }, "requiresOpenaiAuth": true }),
        "windowsSandbox/readiness" => json!({ "status": "ready" }),
        "experimentalFeature/list" => json!({ "data": features(params), "nextCursor": null }),
        "config/read" => json!({ "config": settings(), "origins": {} }),
        "thread/start" => {
            let sandbox = match params["sandbox"].as_str() {
                Some("read-only") => json!({ "type": "readOnly", "networkAccess": false }),
                _ => json!({
                    "type": "workspaceWrite", "networkAccess": false, "writableRoots": [],
                    "excludeTmpdirEnvVar": false, "excludeSlashTmp": false,
                }),
            };
            let model = params["model"].as_str().unwrap_or("test-model");
            json!({
                "thread": {
                    "id": "thr_123", "status": { "type": "idle" },
                    "environments": [
                        { "environmentId": "local", "cwd": folder, "runtimeWorkspaceRoots": [folder] },
                    ],
                },
                "model": model,
                "cwd": folder,
                "approvalPolicy": params["approvalPolicy"],
                "approvalsReviewer": params["approvalsReviewer"],
                "sandbox": sandbox,
            })
        }
        "turn/start" => {
            json!({ "turn": { "id": "turn_456", "status": "inProgress", "items": [] } })
        }
        "thread/read" => json!({ "thread": { "id": "thr_123", "status": { "type": "active" } } }),
        "turn/interrupt" => json!({}),
        "thread/unsubscribe" => json!({ "status": "unsubscribed" }),
        "account/rateLimits/read" => json!({ "rateLimits": {} }),
        _ => return Ok(json!([])),
    };
    Ok(json!([{ "result": result }]))
}

/// What the user has in his settings, with what the command line changed.
fn settings() -> Value {
    let is_given = |setting: &str| env::args().any(|argument| argument == setting);
    let mut settings = json!({
        "mcp_servers": { "files": {} },
        "agents": { "enabled": !is_given("agents.enabled=false") },
        "notify": ["a-program-of-the-user"],
    });
    if is_given("notify=[]") {
        settings["notify"] = json!([]);
    }
    settings
}

/// The features that were asked about. One is off only when the command line turned it off.
fn features(params: &Value) -> Vec<Value> {
    let arguments: Vec<String> = env::args().collect();
    let names = params["names"].as_array().into_iter().flatten();
    names
        .filter_map(Value::as_str)
        .map(|name| {
            let is_off = arguments.contains(&format!("features.{name}=false"));
            json!({
                "name": name, "stage": "stable", "displayName": null, "description": null, "announcement": null,
                "enabled": !is_off, "defaultEnabled": true,
            })
        })
        .collect()
}

fn print_acp_update(update: &Value) -> io::Result<()> {
    print_message(&json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": { "sessionId": "session-1", "update": update },
    }))
}

fn print_text(text: &str) -> io::Result<()> {
    print_message(&json!({
        "type": "assistant",
        "message": { "content": [{ "type": "text", "text": text }] },
    }))
}

fn print_message(message: &Value) -> io::Result<()> {
    let mut stdout = io::stdout();
    writeln!(stdout, "{message}")?;
    stdout.flush()
}
