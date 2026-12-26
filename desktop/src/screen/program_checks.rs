//! Runs the checks of the programs and of the folder in other threads, each one in its own.
//!
//! The state decides what has to be checked: whatever it does not know begins here, and what it forgot is cancelled. So a
//! new project, another path and "Conferir de novo" only have to make the state forget.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::window::RequestRedraw;
use botbullpen::agents::{AgentError, AgentKind, CancelToken};
use botbullpen::orchestration::{SnapshotError, check_project_folder};
use botbullpen::program_check::{AgentCheck, CheckStatus, ProgramCheck, check_agent, check_git};

use super::Office;
use super::window_rules::Wake;
use crate::office_state::{CheckOrder, CheckState, OfficeState};
use crate::run_bridge::Background;

/// While the user types the path of a program, no check of half of it begins.
const PAUSE_AFTER_A_NEW_PATH: Duration = Duration::from_secs(1);

type CheckAgent = dyn Fn(AgentKind, &CheckedPlaces, &CancelToken) -> AgentCheck + Send + Sync;
type CheckGit = dyn Fn(&CheckedPlaces, &CancelToken) -> ProgramCheck + Send + Sync;
pub(super) type CheckFolder =
    dyn Fn(&Path, &CancelToken) -> Result<(), SnapshotError> + Send + Sync;

/// What a check has to look at.
#[derive(Debug, Clone)]
pub struct CheckedPlaces {
    /// The path that the user configured. `None` searches for the program.
    pub program: Option<PathBuf>,
    pub project: Option<PathBuf>,
}

/// Who answers the checks. Only the real one starts the programs of the user, so a test and the demonstration have their
/// own.
#[derive(Clone)]
pub struct CheckSource {
    pub agent: Arc<CheckAgent>,
    pub git: Arc<CheckGit>,
    pub folder: Arc<CheckFolder>,
}

impl CheckSource {
    /// The programs that the user has.
    #[must_use]
    pub fn real() -> Self {
        Self {
            agent: Arc::new(|kind, places, cancel| {
                let program = places.program.as_deref();
                check_agent(kind, program, places.project.as_deref(), cancel)
            }),
            git: Arc::new(|places, cancel| check_git(places.project.as_deref(), cancel)),
            folder: Arc::new(check_project_folder),
        }
    }
}

/// The job ended without a result. The text of a panic stays out of here.
struct NobodyAnswered;

struct Job<T> {
    order: CheckOrder,
    /// `None` when the system gave no thread.
    result: Option<Background<T>>,
}

impl<T: Send + 'static> Job<T> {
    fn start(
        order: CheckOrder,
        wake: &Wake,
        check: impl FnOnce(CheckedPlaces, &CancelToken) -> T + Send + 'static,
    ) -> Self {
        let places = CheckedPlaces {
            program: order.program.clone(),
            project: order.project.clone(),
        };
        let for_the_job = Arc::clone(wake);
        let result = Background::start_cancellable(
            move |cancel| check(places, cancel),
            move || for_the_job(),
        );
        if result.is_err() {
            wake();
        }
        Self {
            order,
            result: result.ok(),
        }
    }

    fn take(&self) -> Option<Result<T, NobodyAnswered>> {
        match &self.result {
            Some(result) => Some(result.take()?.map_err(|_| NobodyAnswered)),
            None => Some(Err(NobodyAnswered)),
        }
    }
}

/// The one of an agent also waits after its path changed.
#[derive(Default)]
struct AgentJob {
    current: Option<Job<AgentCheck>>,
    last_path: Option<PathBuf>,
    begins_at: Option<Instant>,
}

/// The jobs can only be used in one thread, which is the one of the window.
pub(super) struct ProgramChecks {
    claude: AgentJob,
    gemini: AgentJob,
    codex: AgentJob,
    git: Option<Job<ProgramCheck>>,
    folder: Option<Job<Result<(), SnapshotError>>>,
    source: CheckSource,
    wake: Wake,
}

impl ProgramChecks {
    /// The paths of now are not new, so the first checks begin at once.
    pub(super) fn new(source: CheckSource, office: &OfficeState, wake: Wake) -> Self {
        let agent = |kind| AgentJob {
            last_path: office.program_path(kind).map(Path::to_owned),
            ..AgentJob::default()
        };
        Self {
            claude: agent(AgentKind::Claude),
            gemini: agent(AgentKind::Gemini),
            codex: agent(AgentKind::Codex),
            git: None,
            folder: None,
            source,
            wake,
        }
    }

    fn agent_mut(&mut self, kind: AgentKind) -> &mut AgentJob {
        match kind {
            AgentKind::Claude => &mut self.claude,
            AgentKind::Gemini => &mut self.gemini,
            AgentKind::Codex => &mut self.codex,
        }
    }

    /// Gives the state what ended.
    fn deliver(&mut self, office: &mut OfficeState) {
        for kind in AgentKind::ALL {
            let job = &mut self.agent_mut(kind).current;
            if let Some((order, result)) = take_ended(job) {
                let check = result.unwrap_or_else(|_| AgentCheck {
                    program: nobody_could_tell(),
                    quota: Vec::new(),
                });
                office.agent_checked(kind, &order, check);
            }
        }
        if let Some((order, result)) = take_ended(&mut self.git) {
            office.git_checked(&order, result.unwrap_or_else(|_| nobody_could_tell()));
        }
        if let Some((order, result)) = take_ended(&mut self.folder) {
            office.project_checked(&order, result.unwrap_or_else(|_| Err(folder_not_checked())));
        }
    }

    /// Tells whether something began, because the screen says that it is being checked.
    fn follow(&mut self, office: &mut OfficeState, now: Instant) -> bool {
        let mut has_begun = false;
        for kind in AgentKind::ALL {
            has_begun |= self.follow_agent(kind, office, now);
        }
        if matches!(office.git_check(), CheckState::NotChecked) {
            let check = Arc::clone(&self.source.git);
            let job = Job::start(
                office.begin_git_check(),
                &self.wake,
                move |places, cancel| check(&places, cancel),
            );
            self.git = Some(job);
            has_begun = true;
        }
        if matches!(office.project_check(), CheckState::NotChecked) {
            // The one of the project before is cancelled, also when there is none now.
            self.folder = None;
            if let Some(project) = office.project().map(Path::to_owned) {
                let check = Arc::clone(&self.source.folder);
                let order = office.begin_project_check();
                let job = Job::start(order, &self.wake, move |_, cancel| check(&project, cancel));
                self.folder = Some(job);
                has_begun = true;
            }
        }
        has_begun
    }

    fn follow_agent(&mut self, kind: AgentKind, office: &mut OfficeState, now: Instant) -> bool {
        let check = Arc::clone(&self.source.agent);
        let wake = Arc::clone(&self.wake);
        let job = self.agent_mut(kind);
        if !matches!(office.agent_check(kind), CheckState::NotChecked) {
            return false;
        }
        job.current = None;
        if job.last_path.as_deref() != office.program_path(kind) {
            job.last_path = office.program_path(kind).map(Path::to_owned);
            job.begins_at = Some(now + PAUSE_AFTER_A_NEW_PATH);
        }
        if job.begins_at.is_some_and(|begins_at| now < begins_at) {
            return false;
        }
        job.begins_at = None;
        let order = office.begin_agent_check(kind);
        job.current = Some(Job::start(order, &wake, move |places, cancel| {
            check(kind, &places, cancel)
        }));
        true
    }

    /// When a check that waits has to begin.
    pub(super) fn next_moment(&self) -> Option<Instant> {
        let jobs = [&self.claude, &self.gemini, &self.codex];
        jobs.into_iter().filter_map(|job| job.begins_at).min()
    }

    #[cfg(test)]
    pub(super) fn is_at_rest(&self) -> bool {
        self.claude.current.is_none()
            && self.gemini.current.is_none()
            && self.codex.current.is_none()
            && self.git.is_none()
            && self.folder.is_none()
            && self.next_moment().is_none()
    }
}

fn nobody_could_tell() -> ProgramCheck {
    ProgramCheck {
        version: None,
        status: CheckStatus::Unknown(AgentError::Panicked),
    }
}

pub(super) fn folder_not_checked() -> SnapshotError {
    SnapshotError::GitFailed {
        detail: "the check did not run".to_owned(),
    }
}

fn take_ended<T: Send + 'static>(
    job: &mut Option<Job<T>>,
) -> Option<(CheckOrder, Result<T, NobodyAnswered>)> {
    let result = job.as_ref()?.take()?;
    Some((job.take()?.order, result))
}

/// Before anything is drawn.
pub(super) fn hear_from_the_checks(
    mut checks: NonSendMut<ProgramChecks>,
    mut office: ResMut<Office>,
) {
    checks.deliver(&mut office.0);
}

/// After everything that the user can do in a frame.
pub(super) fn begin_what_is_not_checked(
    mut checks: NonSendMut<ProgramChecks>,
    mut office: ResMut<Office>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if checks.follow(&mut office.0, Instant::now()) {
        // This frame still says that it was not checked.
        redraw.write(RequestRedraw);
    }
}
