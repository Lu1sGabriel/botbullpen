//! Test helper, not part of the product: a small program that behaves like an agent process.
//!
//! The first argument chooses the behavior. `tests/agent_process.rs` starts it, and
//! `tests/claude_session.rs` starts it in the place of the Claude Code CLI.

use std::fs::File;
use std::io::{self, BufRead, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use std::{env, thread};

use serde_json::{Value, json};

/// A hanging helper ends by itself after this time, in case the test that should end it was aborted.
const LONGEST_HANG: Duration = Duration::from_secs(60);

fn main() -> io::Result<()> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();

    match arguments.as_slice() {
        ["echo"] => echo(),
        ["describe", ..] => describe(&arguments),
        ["print-noise"] => print_noise(),
        ["print-many", count] => print_many(count),
        ["fill-stderr"] => fill_stderr(),
        ["print-long-line"] => print_long_line(),
        ["hang", lock] => hang(Path::new(lock)),
        ["hang-with-child", lock, child_lock] => {
            start_itself(&["hang", child_lock])?;
            hang(Path::new(lock))
        }
        ["leave-child-behind"] => {
            start_itself(&["wait-for-closed-input"])?;
            print_message(&json!({ "type": "ready" }))
        }
        ["wait-for-closed-input"] => wait_for_closed_input(),
        ["-p", ..] => follow_script(&arguments),
        _ => Err(io::Error::other("unknown behavior")),
    }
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
    io::stdout().write_all(b"starting up\n\n{\"broken\": \n\xff\xfe\n{\"type\":\"ready\"}\nbye")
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

/// Keeps the inherited stdin and stdout open until the other side closes the input.
fn wait_for_closed_input() -> io::Result<()> {
    io::stdin().read_to_end(&mut Vec::new())?;
    Ok(())
}

/// Starts another copy of this program that shares its stdin and stdout.
fn start_itself(arguments: &[&str]) -> io::Result<Child> {
    Command::new(env::current_exe()?)
        .args(arguments)
        .stderr(Stdio::null())
        .spawn()
}

/// Plays the Claude Code CLI. The prompt is a JSON list of steps, and each step is an object with one
/// field. After the last step it waits for more input, as the CLI does.
fn follow_script(arguments: &[&str]) -> io::Result<()> {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let message: Value = serde_json::from_str(&line)?;
    let script = message["message"]["content"].as_str().unwrap_or_default();
    let steps: Vec<Value> = serde_json::from_str(script)?;

    for step in &steps {
        if let Some(message) = step.get("print") {
            print_message(message)?;
        } else if step.get("describe").is_some() {
            let description = json!({ "arguments": arguments, "folder": env::current_dir()? });
            print_text(&description.to_string())?;
        } else if let Some(hook_input) = step.get("ask_permission") {
            print_text(&read_decision(send_hook_input(arguments, hook_input)?)?)?;
        } else if let Some(hook_input) = step.get("ask_permission_and_exit_when_exists") {
            let _connection = send_hook_input(arguments, &hook_input["input"])?;
            let signal = Path::new(hook_input["path"].as_str().unwrap_or_default());
            while !signal.exists() {
                thread::sleep(Duration::from_millis(20));
            }
            return Ok(());
        } else if step.get("exit").is_some() {
            return Ok(());
        } else {
            return Err(io::Error::other("unknown step"));
        }
    }
    wait_for_closed_input()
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
