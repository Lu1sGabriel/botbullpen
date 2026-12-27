//! Runs what the introduction decided in other threads: the checks, one installation at a time and one login at a time.
//!
//! The state decides, and here nothing begins by itself: an installation is only taken from the queue of the state, and a
//! login or a page only opens because of an action of the user.

use std::io;
use std::sync::Arc;
use std::time::Instant;

use bevy::prelude::*;
use bevy::window::RequestRedraw;
use botbullpen::agent_installation::{
    InstallFailure, InstallationEnd, OfficialAddress, ProgramPlaces, SetupCheck, SetupPlaces,
    SetupProgram, SignInFailure, check_setup, install_program, open_official_page,
    replace_what_was_left, update_claude, wait_for_the_sign_in,
};
use botbullpen::agents::CancelToken;

use super::Office;
use super::window_rules::Wake;
use crate::office_state::{InstallOrder, InstallTask, Introduction, OfficeState, SetupOrder};
use crate::run_bridge::Background;

type Check = dyn Fn(&SetupOrder, &CancelToken) -> SetupCheck + Send + Sync;
type Install = dyn Fn(&InstallOrder, &CancelToken) -> InstallationEnd + Send + Sync;
type SignIn = dyn Fn(&SetupOrder, &CancelToken) -> Result<(), SignInFailure> + Send + Sync;
type OpenPage = dyn Fn(OfficialAddress) -> io::Result<()> + Send + Sync;

/// Who prepares the programs. Only the real one installs something or opens a login, so a test and the demonstration have
/// their own.
#[derive(Clone)]
pub struct SetupSource {
    pub check: Arc<Check>,
    pub install: Arc<Install>,
    pub sign_in: Arc<SignIn>,
    pub open_page: Arc<OpenPage>,
}

impl SetupSource {
    /// The computer of the user.
    #[must_use]
    pub fn real() -> Self {
        let places_of = |order: &SetupOrder| SetupPlaces {
            programs: ProgramPlaces::of_this_computer(),
            configured: order.configured.clone(),
            project: order.project.clone(),
        };
        Self {
            check: Arc::new(move |order, cancel| {
                check_setup(order.program, &places_of(order), cancel)
            }),
            install: Arc::new(move |order, cancel| {
                let (program, places) = (order.setup.program, places_of(&order.setup));
                match &order.task {
                    InstallTask::Install => install_program(program, &places, cancel),
                    InstallTask::Update => update_claude(&places, cancel),
                    InstallTask::Replace(left) => {
                        replace_what_was_left(program, left, &places, cancel)
                    }
                }
            }),
            sign_in: Arc::new(move |order, cancel| {
                wait_for_the_sign_in(order.program, &places_of(order), cancel)
            }),
            open_page: Arc::new(|address| {
                open_official_page(address, &ProgramPlaces::of_this_computer())
            }),
        }
    }
}

struct Job<T> {
    program: SetupProgram,
    /// `None` when the system gave no thread.
    result: Option<Background<T>>,
}

impl<T: Send + 'static> Job<T> {
    fn start(
        program: SetupProgram,
        wake: &Wake,
        work: impl FnOnce(&CancelToken) -> T + Send + 'static,
    ) -> Self {
        Self {
            program,
            result: background(wake, work),
        }
    }
}

/// `None` when the system gave no thread. The window still has to be woken, to tell it.
fn background<T: Send + 'static>(
    wake: &Wake,
    work: impl FnOnce(&CancelToken) -> T + Send + 'static,
) -> Option<Background<T>> {
    let for_the_job = Arc::clone(wake);
    let job = Background::start_cancellable(work, move || for_the_job()).ok();
    if job.is_none() {
        wake();
    }
    job
}

/// The result of a job that ended, which leaves its place. The inner `None` is one that ended without a result.
fn take_ended<T: Send + 'static>(job: &mut Option<Job<T>>) -> Option<(SetupProgram, Option<T>)> {
    let current = job.as_ref()?;
    let result = match &current.result {
        Some(result) => result.take()?.ok(),
        None => None,
    };
    let program = current.program;
    *job = None;
    Some((program, result))
}

/// The jobs can only be used in one thread, which is the one of the window.
pub(super) struct IntroductionJobs {
    checks: [Option<Job<SetupCheck>>; SetupProgram::ALL.len()],
    installation: Option<Job<InstallationEnd>>,
    sign_in: Option<Job<Result<(), SignInFailure>>>,
    page: Option<(OfficialAddress, Option<Background<io::Result<()>>>)>,
    source: SetupSource,
    wake: Wake,
}

impl IntroductionJobs {
    pub(super) fn new(source: SetupSource, wake: Wake) -> Self {
        Self {
            checks: [const { None }; SetupProgram::ALL.len()],
            installation: None,
            sign_in: None,
            page: None,
            source,
            wake,
        }
    }

    /// The user clicked on "Entrar" of this program.
    pub(super) fn sign_in(&mut self, program: SetupProgram, office: &mut OfficeState) {
        if let Some(order) = office.begin_sign_in(program, Instant::now()) {
            let sign_in = Arc::clone(&self.source.sign_in);
            let job = Job::start(program, &self.wake, move |cancel| sign_in(&order, cancel));
            self.sign_in = Some(job);
        }
    }

    /// The user clicked on the address of an official page. A second click before the first page opened does nothing.
    pub(super) fn open_page(&mut self, address: OfficialAddress) {
        if self.page.is_none() {
            let open = Arc::clone(&self.source.open_page);
            let job = background(&self.wake, move |_| open(address));
            self.page = Some((address, job));
        }
    }

    /// Gives the state what ended.
    fn deliver(&mut self, office: &mut OfficeState, now: Instant) {
        if let Some((program, end)) = take_ended(&mut self.installation) {
            let end = end.unwrap_or_else(|| InstallationEnd {
                result: Err(InstallFailure::CouldNotStart(io::ErrorKind::Other)),
                details: String::new(),
                left: None,
            });
            office.installation_ended(program, &end);
        }
        if let Some((program, end)) = take_ended(&mut self.sign_in) {
            let could_not_open = Err(SignInFailure::CouldNotOpen(io::ErrorKind::Other));
            office.sign_in_ended(program, end.unwrap_or(could_not_open));
        }
        for job in &mut self.checks {
            if let Some((program, check)) = take_ended(job) {
                office.setup_checked(program, check, now);
            }
        }
        if let Some((address, job)) = &self.page {
            let result = match job {
                Some(job) => job.take(),
                None => Some(Ok(Err(io::ErrorKind::Other.into()))),
            };
            if let Some(result) = result {
                office.page_opened(*address, matches!(result, Ok(Ok(()))));
                self.page = None;
            }
        }
    }

    /// Begins what the state wants, and ends what it does not want anymore. Tells whether something began.
    fn follow(&mut self, office: &mut OfficeState) -> bool {
        let is_cancelling = office
            .introduction()
            .is_some_and(Introduction::is_cancelling);
        // The jobs still tell when they ended: until then something may be running.
        if is_cancelling && let Some(Job { result, .. }) = &self.installation {
            result.iter().for_each(Background::cancel);
        }
        if office.is_closing()
            && let Some(Job { result, .. }) = &self.sign_in
        {
            result.iter().for_each(Background::cancel);
        }
        let mut has_begun = false;
        if self.installation.is_none()
            && let Some(order) = office.next_installation(Instant::now())
        {
            let install = Arc::clone(&self.source.install);
            let program = order.setup.program;
            let job = Job::start(program, &self.wake, move |cancel| install(&order, cancel));
            self.installation = Some(job);
            has_begun = true;
        }
        while let Some(order) = office.next_setup_check() {
            let check = Arc::clone(&self.source.check);
            let program = order.program;
            let place = SetupProgram::ALL.iter().position(|one| *one == program);
            let job = Job::start(program, &self.wake, move |cancel| check(&order, cancel));
            if let Some(place) = place.and_then(|place| self.checks.get_mut(place)) {
                // The one of before, if there is one, is cancelled.
                *place = Some(job);
            }
            has_begun = true;
        }
        // After the loop above, because the check of what is being cancelled may have begun there.
        if let Some(introduction) = office.introduction() {
            let checks = self.checks.iter().flatten();
            checks
                .filter(|check| introduction.is_cancelling_the_check_of(check.program))
                .filter_map(|check| check.result.as_ref())
                .for_each(Background::cancel);
        }
        has_begun
    }

    #[cfg(test)]
    pub(super) fn is_at_rest(&self) -> bool {
        self.checks.iter().all(Option::is_none)
            && self.installation.is_none()
            && self.sign_in.is_none()
            && self.page.is_none()
    }
}

/// Before anything is drawn.
pub(super) fn hear_from_the_introduction(
    mut jobs: NonSendMut<IntroductionJobs>,
    mut office: ResMut<Office>,
) {
    jobs.deliver(&mut office.0, Instant::now());
}

/// After everything that the user can do in a frame.
pub(super) fn follow_the_introduction(
    mut jobs: NonSendMut<IntroductionJobs>,
    mut office: ResMut<Office>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if jobs.follow(&mut office.0) {
        // This frame still says that it was not checked, or that it waits.
        redraw.write(RequestRedraw);
    }
}
