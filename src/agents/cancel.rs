//! The "Stop all" signal, shared by everything that runs on behalf of the user.

use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Stops the agents of one run. Every clone is the same signal, and it cannot be undone: use a new
/// token for each run.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    state: Arc<Mutex<CancelState>>,
}

#[derive(Debug, Default)]
struct CancelState {
    is_cancelled: bool,
    listeners: Vec<SyncSender<()>>,
}

impl CancelToken {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks every agent process started with this token to end. Returns at once, from any thread.
    pub fn cancel(&self) {
        let mut state = self.lock();
        state.is_cancelled = true;
        for listener in state.listeners.drain(..) {
            notify(&listener);
        }
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.lock().is_cancelled
    }

    /// Sends one message to `listener` when the token is cancelled, or now if it already is.
    pub(super) fn notify_on_cancel(&self, listener: SyncSender<()>) {
        let mut state = self.lock();
        if state.is_cancelled {
            notify(&listener);
        } else {
            state.listeners.push(listener);
        }
    }

    /// The state is valid at every moment, so a panic in another thread does not matter.
    fn lock(&self) -> MutexGuard<'_, CancelState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn notify(listener: &SyncSender<()>) {
    // It fails when the listener already ended or already has a message waiting: nothing to do.
    let _ = listener.try_send(());
}
