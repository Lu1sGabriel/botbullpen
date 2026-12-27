//! Asks a program one question and reads its whole answer, for what does not come in JSON lines.

use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::sync::mpsc::sync_channel;
use std::thread;
use std::time::{Duration, Instant};

use super::process::{agent_command, start_error};
use super::{AgentError, CancelToken};
use crate::process_tree::ProcessTree;

/// How long the check of a program waits for each answer. The real ones took less than half a second for the version and
/// 4 for the usage limits, but a computer that is compiling made them take more than 10. It is as long as a run waits for
/// its agent to be ready, so the check does not give up on a program that a run would accept. The screen says that it is
/// checking, and a run does not wait for it. Only the check that ends an installation holds a run and the closing, as the
/// installation does, and there the cancel, or the closing itself, ends the wait at once.
pub(crate) const LONGEST_ANSWER: Duration = Duration::from_secs(60);

/// A longer answer is not one of the questions of this program.
const LARGEST_OUTPUT_BYTES: usize = 64 * 1024;

/// The standard library cannot wait for the output, for the exit and for a cancel at the same time.
const CHECK_INTERVAL: Duration = Duration::from_millis(10);

/// Runs `program` and gives what it printed, whatever its exit code is. Its error output is lost. The
/// process is ended when this returns.
///
/// It runs in the folder of the program itself, because some CLIs load settings, which may name
/// commands, from the folder where they start. Who can write there can already replace the program.
///
/// # Errors
///
/// - [`AgentError::Cancelled`] when the token is cancelled, also while waiting.
/// - [`AgentError::ProgramNotFound`] or [`AgentError::Spawn`] when it does not start.
/// - [`AgentError::NotReadyInTime`] when its output is still open after `limit`.
/// - [`AgentError::Protocol`] when it prints more than [`LARGEST_OUTPUT_BYTES`].
pub(crate) fn read_program_output(
    program: &Path,
    arguments: &[&str],
    limit: Duration,
    cancel: &CancelToken,
) -> Result<Vec<u8>, AgentError> {
    if cancel.is_cancelled() {
        return Err(AgentError::Cancelled);
    }
    let deadline = Instant::now() + limit;
    let folder = program.parent().ok_or(AgentError::ProgramNotFound)?;
    let mut command = agent_command(program, arguments, folder);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut tree = ProcessTree::spawn(command).map_err(|error| start_error(program, &error))?;

    let (sender, answer) = sync_channel(1);
    let stdout = tree.take_stdout();
    // Never joined, because a process left behind by the program can hold the output open. It ends when
    // the output closes.
    thread::Builder::new()
        .name("program output".to_owned())
        .spawn(move || {
            let mut output = Vec::new();
            if let Some(stdout) = stdout {
                // An output that cannot be read is the same as a closed one.
                let _ = stdout
                    .take(LARGEST_OUTPUT_BYTES as u64 + 1)
                    .read_to_end(&mut output);
            }
            // It fails when nobody waits anymore.
            let _ = sender.send(output);
        })
        .map_err(|error| AgentError::Spawn(error.kind()))?;

    let output = wait_for(deadline, cancel, || answer.try_recv().ok())?;
    if output.len() > LARGEST_OUTPUT_BYTES {
        return Err(AgentError::Protocol("an answer that is too long".into()));
    }
    // Lets the program end by itself. One that does not is ended with `tree`, and the answer is the same.
    let exit = wait_for(deadline, cancel, || {
        (!matches!(tree.exit_status(), Ok(None))).then_some(())
    });
    if exit == Err(AgentError::Cancelled) {
        return Err(AgentError::Cancelled);
    }
    Ok(output)
}

/// Looks again and again until there is something, the token is cancelled or the time is over.
fn wait_for<Found>(
    deadline: Instant,
    cancel: &CancelToken,
    mut look: impl FnMut() -> Option<Found>,
) -> Result<Found, AgentError> {
    loop {
        if cancel.is_cancelled() {
            return Err(AgentError::Cancelled);
        }
        if let Some(found) = look() {
            return Ok(found);
        }
        if Instant::now() >= deadline {
            return Err(AgentError::NotReadyInTime);
        }
        thread::sleep(CHECK_INTERVAL);
    }
}
