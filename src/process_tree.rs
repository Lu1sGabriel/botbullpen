//! A process that ends together with everything that it started.

use std::io;
use std::process::{ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus};

use process_wrap::std::{ChildWrapper, CommandWrap, KillOnDrop};
#[cfg(windows)]
use process_wrap::std::{CreationFlags, JobObject};

/// Without it, each console program would open a window over a program that has no console.
///
/// Reference: <https://learn.microsoft.com/windows/win32/procthread/process-creation-flags>.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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
        // The last one, because its drop ends the group of the wrappers before it, and waits for it.
        command.wrap(KillOnDrop);
        Ok(Self {
            child: command.spawn()?,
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

    /// `None` while the process runs. Only the process itself matters: the outer wrappers wait for the
    /// whole group, and a program that it left behind would look like a process that is still working.
    /// There are two wrappers on Windows and one on other systems, where the process gives itself as
    /// its own inner process.
    pub(crate) fn exit_status(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.inner_mut().inner_mut().try_wait()
    }
}
