//! Wakes the window when the next frame is needed, and never before: for the scene of the office, or because "Permitir"
//! can be enabled then.
//!
//! The window draws only when something happens, and the time that passes is nothing that happens. egui and
//! Bevy could draw without a pause until then, or in fixed steps, and both cost frames that change nothing. So one
//! small thread sleeps until that moment and calls the same [`Wake`] as the threads of a run.

use std::io;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Instant;

use bevy::prelude::Resource;

use super::window_rules::Wake;

/// Dropping it ends the thread, which never waits for anything else.
#[derive(Resource)]
pub(super) struct FrameAlarm {
    /// At most one for each frame, and the thread takes it at once.
    changes: Sender<Option<Instant>>,
}

impl FrameAlarm {
    /// # Errors
    ///
    /// When the system gives no other thread.
    pub(super) fn start(wake: Wake) -> io::Result<Self> {
        let (changes, received) = channel();
        thread::Builder::new()
            .name("frame alarm".to_owned())
            .spawn(move || wait_and_wake(&received, &wake))?;
        Ok(Self { changes })
    }

    /// Takes the place of the moment of before. `None` wakes nobody.
    pub(super) fn set(&self, moment: Option<Instant>) {
        // The thread only ends after this sender does, so it is always there.
        let _ = self.changes.send(moment);
    }
}

/// Each moment wakes once: the frame that comes from it tells the next one.
fn wait_and_wake(changes: &Receiver<Option<Instant>>, wake: &Wake) {
    let mut moment: Option<Instant> = None;
    loop {
        let change = match moment {
            Some(moment) => changes.recv_timeout(moment.saturating_duration_since(Instant::now())),
            None => changes.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match change {
            Ok(new_moment) => moment = new_moment,
            Err(RecvTimeoutError::Timeout) => {
                moment = None;
                wake();
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;

    const SHORT: Duration = Duration::from_millis(20);
    const QUIET: Duration = Duration::from_millis(200);
    /// Only stops a test that would hang.
    const DEADLINE: Duration = Duration::from_secs(30);

    fn alarm() -> (FrameAlarm, Receiver<Instant>) {
        let (sender, wakes) = channel();
        let wake: Wake = Arc::new(move || {
            // The test ended when nobody listens.
            let _ = sender.send(Instant::now());
        });
        (FrameAlarm::start(wake).unwrap(), wakes)
    }

    #[test]
    fn it_wakes_once_and_not_before_the_moment() {
        let (alarm, wakes) = alarm();
        let moment = Instant::now() + SHORT;
        alarm.set(Some(moment));
        assert!(wakes.recv_timeout(DEADLINE).unwrap() >= moment);
        assert!(wakes.recv_timeout(QUIET).is_err());
    }

    /// The user moves the mouse, and each frame of it sets the alarm again.
    #[test]
    fn a_new_moment_takes_the_place_of_the_one_before() {
        let (alarm, wakes) = alarm();
        alarm.set(Some(Instant::now() + DEADLINE * 10));
        alarm.set(Some(Instant::now() + SHORT));
        assert!(wakes.recv_timeout(DEADLINE).is_ok());

        alarm.set(Some(Instant::now() + QUIET / 2));
        alarm.set(None);
        assert!(wakes.recv_timeout(QUIET).is_err());
    }

    #[test]
    fn its_thread_ends_with_it() {
        let (alarm, wakes) = alarm();
        alarm.set(Some(Instant::now() + DEADLINE * 10));
        drop(alarm);
        // The thread has the only sender.
        assert_eq!(
            wakes.recv_timeout(DEADLINE),
            Err(RecvTimeoutError::Disconnected)
        );
    }
}
