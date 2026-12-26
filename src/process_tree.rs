//! A process that ends together with everything that it started.

use std::io;
use std::process::{ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus};
use std::thread;
use std::time::{Duration, Instant};

use process_wrap::std::{ChildWrapper, CommandWrap, KillOnDrop};
#[cfg(windows)]
use process_wrap::std::{CreationFlags, JobObject};

/// Without it, each console program would open a window over a program that has no console.
///
/// Reference: <https://learn.microsoft.com/windows/win32/procthread/process-creation-flags>.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How long to wait for the end of the group. Windows ends it at once, except for a process that is
/// stuck in the system, such as in a driver, and that one would block the program for ever.
const LONGEST_END: Duration = Duration::from_secs(5);
const END_CHECK_INTERVAL: Duration = Duration::from_millis(5);

/// A process and, on Windows, everything that it started. None of them outlives this value, nor this
/// program, even when it is ended by force.
///
/// The group is a Job Object of Windows, which ends when its last handle closes, and only this program
/// has one. The process joins it before it runs, and what it starts joins too.
pub(crate) struct ProcessTree {
    child: Box<dyn ChildWrapper>,
}

impl ProcessTree {
    pub(crate) fn spawn(command: Command) -> io::Result<Self> {
        let mut command = CommandWrap::from(command);
        #[cfg(windows)]
        command
            .wrap(CreationFlags(CREATE_NO_WINDOW))
            .wrap(JobObject);
        // It asks the Job Object to end with its last handle. The process that it gives waits without
        // a limit when it is dropped, so only the one inside of it, which does not, is kept.
        command.wrap(KillOnDrop);
        Ok(Self {
            child: command.spawn()?.into_inner(),
        })
    }

    /// The pipes of the process, when the command asked for all of them and nobody took one yet.
    pub(crate) fn take_pipes(&mut self) -> Option<(ChildStdin, ChildStdout, ChildStderr)> {
        Some((
            self.child.stdin().take()?,
            self.child.stdout().take()?,
            self.child.stderr().take()?,
        ))
    }

    /// The input of the process, when the command asked for it and nobody took it yet.
    pub(crate) fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.child.stdin().take()
    }

    /// The output of the process, when the command asked for it and nobody took it yet.
    pub(crate) fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.stdout().take()
    }

    /// The two outputs of the process, each one when the command asked for it and nobody took it yet.
    pub(crate) fn take_outputs(&mut self) -> (Option<ChildStdout>, Option<ChildStderr>) {
        (self.child.stdout().take(), self.child.stderr().take())
    }

    /// `None` while the process runs. Only the process itself matters: the wrapper of the Job Object
    /// waits for the whole group, and a program that it left behind would look like a process that is
    /// still working. On other systems there is no wrapper, and the process gives itself.
    pub(crate) fn exit_status(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.inner_mut().try_wait()
    }
}

impl Drop for ProcessTree {
    /// Ends the group and waits until it is over, so that nothing still writes in the project after
    /// that, but not longer than [`LONGEST_END`].
    fn drop(&mut self) {
        let end = Instant::now() + LONGEST_END;
        // When it fails, or the time is over, Windows still ends the group when the handle closes.
        if self.child.start_kill().is_err() {
            return;
        }
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < end {
            thread::sleep(END_CHECK_INTERVAL);
        }
    }
}
