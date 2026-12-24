//! Test helper, not part of the product: a small program that behaves like an agent process.
//!
//! The first argument chooses the behavior. `tests/agent_process.rs` starts it.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use std::{env, thread};

use serde_json::json;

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

fn print_message(message: &serde_json::Value) -> io::Result<()> {
    let mut stdout = io::stdout();
    writeln!(stdout, "{message}")?;
    stdout.flush()
}
