//! What is known about the programs and the folder of the project. The checks run in other threads, and
//! their results arrive when they are ready.

use std::path::PathBuf;

use botbullpen::agents::{AgentError, AgentKind, QuotaWindow};
use botbullpen::orchestration::SnapshotError;
use botbullpen::program_check::{AgentCheck, CheckStatus, ProgramCheck};

use super::{OfficeState, StartRefusal};
use crate::clean_text::{CleanMessage, CleanText};

/// What one check has to look at. Its result comes back together with it, and counts only while no newer
/// check began and neither the path nor the project changed.
pub struct CheckOrder {
    number: u64,
    /// The path that the user configured. `None` searches for the program.
    pub program: Option<PathBuf>,
    pub project: Option<PathBuf>,
}

/// What a check found, ready to be drawn. It has no `Debug`, because the reason may have words from outside.
#[derive(PartialEq, Eq)]
pub enum ShownStatus {
    Ready,
    /// A run would surely fail, so none starts.
    Problem(CleanMessage),
    /// Nobody could tell. A run may still work, so this only warns.
    Unknown(CleanMessage),
}

impl ShownStatus {
    fn of_program(status: CheckStatus) -> Self {
        match status {
            CheckStatus::Ready => Self::Ready,
            CheckStatus::Problem(error) => Self::Problem(CleanMessage::of_agent_error(&error)),
            CheckStatus::Unknown(error) => Self::Unknown(CleanMessage::of_agent_error(&error)),
        }
    }

    fn of_project(result: Result<(), SnapshotError>) -> Self {
        match result {
            Ok(()) => Self::Ready,
            Err(error) if is_certain(&error) => {
                Self::Problem(CleanMessage::of_snapshot_error(&error))
            }
            Err(error) => Self::Unknown(CleanMessage::of_snapshot_error(&error)),
        }
    }
}

/// What the user can do about a problem. The program never does it alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhatToDo {
    Install,
    /// The user told where the program is, and it is not there, or the place is inside the project.
    CorrectThePath,
    Update,
    SignIn,
    /// Codex has no protection for the commands that it runs.
    SetUpTheSandbox,
}

impl WhatToDo {
    fn about(status: &CheckStatus) -> Option<Self> {
        match status {
            CheckStatus::Problem(AgentError::ProgramNotFound) => Some(Self::Install),
            CheckStatus::Problem(AgentError::UnsupportedVersion { .. }) => Some(Self::Update),
            CheckStatus::Problem(AgentError::LoginRequired) => Some(Self::SignIn),
            CheckStatus::Problem(AgentError::SandboxNotReady) => Some(Self::SetUpTheSandbox),
            CheckStatus::Ready | CheckStatus::Problem(_) | CheckStatus::Unknown(_) => None,
        }
    }
}

/// What a check found about one program. The limits of an agent are in [`OfficeState::limits_of`].
pub struct ShownProgram {
    /// `None` when the program did not tell it.
    pub version: Option<CleanText>,
    pub status: ShownStatus,
    pub what_to_do: Option<WhatToDo>,
}

impl ShownProgram {
    fn new(check: ProgramCheck) -> Self {
        let ProgramCheck { version, status } = check;
        Self {
            version: version.as_deref().map(CleanText::name),
            what_to_do: WhatToDo::about(&status),
            status: ShownStatus::of_program(status),
        }
    }

    /// `order` tells whether the user chose where the program is.
    fn of_agent(check: ProgramCheck, order: &CheckOrder) -> Self {
        let mut program = Self::new(check);
        if order.program.is_some() && program.what_to_do == Some(WhatToDo::Install) {
            program.what_to_do = Some(WhatToDo::CorrectThePath);
        }
        program
    }

    /// The core tells the problems of Git with the errors of an agent. The one of a missing program has other words.
    fn of_git(check: ProgramCheck) -> Self {
        let is_missing = check.status == CheckStatus::Problem(AgentError::ProgramNotFound);
        let mut program = Self::new(check);
        if is_missing {
            program.status = ShownStatus::of_project(Err(SnapshotError::GitNotFound));
        }
        program
    }

    fn has_problem(&self) -> bool {
        matches!(self.status, ShownStatus::Problem(_))
    }
}

/// How far a check is.
#[derive(Default)]
pub enum CheckState<T> {
    #[default]
    NotChecked,
    Checking,
    Done(T),
}

/// The newest check of one thing.
struct NewestCheck<T> {
    /// The number of its order, or `None` when no result is expected.
    expected: Option<u64>,
    state: CheckState<T>,
}

impl<T> Default for NewestCheck<T> {
    fn default() -> Self {
        Self {
            expected: None,
            state: CheckState::NotChecked,
        }
    }
}

impl<T> NewestCheck<T> {
    fn begin(&mut self, number: u64) {
        self.expected = Some(number);
        self.state = CheckState::Checking;
    }

    /// Tells whether the result counts.
    fn end(&mut self, order: &CheckOrder, result: T) -> bool {
        let is_expected = self.expected == Some(order.number);
        if is_expected {
            self.expected = None;
            self.state = CheckState::Done(result);
        }
        is_expected
    }
}

/// One value for each agent.
#[derive(Default)]
pub(super) struct PerAgent<T> {
    claude: T,
    gemini: T,
    codex: T,
}

impl<T> PerAgent<T> {
    pub(super) fn of(&self, kind: AgentKind) -> &T {
        match kind {
            AgentKind::Claude => &self.claude,
            AgentKind::Gemini => &self.gemini,
            AgentKind::Codex => &self.codex,
        }
    }

    pub(super) fn of_mut(&mut self, kind: AgentKind) -> &mut T {
        match kind {
            AgentKind::Claude => &mut self.claude,
            AgentKind::Gemini => &mut self.gemini,
            AgentKind::Codex => &mut self.codex,
        }
    }
}

#[derive(Default)]
pub(super) struct Checks {
    agents: PerAgent<NewestCheck<ShownProgram>>,
    git: NewestCheck<ShownProgram>,
    project: NewestCheck<ShownStatus>,
    /// The check of the folder did not find Git. The problem is not of the folder, so what ends it is a new
    /// check of Git.
    is_git_missing: bool,
    /// Of all the checks, so that no order can be taken for the one of something else.
    orders: u64,
}

impl Checks {
    fn next_number(&mut self) -> u64 {
        self.orders += 1;
        self.orders
    }

    pub(super) fn forget_agent(&mut self, kind: AgentKind) {
        *self.agents.of_mut(kind) = NewestCheck::default();
    }

    pub(super) fn forget_project(&mut self) {
        self.project = NewestCheck::default();
        self.is_git_missing = false;
    }

    /// Another project: even the programs may be different, because one inside the project is not used.
    pub(super) fn forget_all(&mut self) {
        self.agents = PerAgent::default();
        self.git = NewestCheck::default();
        self.forget_project();
    }

    /// Refuses only what is certain to fail. What was not checked, or could not be, does not count: the
    /// core checks again.
    pub(super) fn refusal(&self, team: impl Iterator<Item = AgentKind>) -> Option<StartRefusal> {
        if self.is_git_missing || has_problem(&self.git.state) {
            return Some(StartRefusal::GitWithProblem);
        }
        if let CheckState::Done(ShownStatus::Problem(reason)) = &self.project.state {
            return Some(StartRefusal::ProjectWithProblem(reason.clone()));
        }
        team.into_iter()
            .find(|kind| has_problem(&self.agents.of(*kind).state))
            .map(StartRefusal::ProgramWithProblem)
    }
}

fn has_problem(state: &CheckState<ShownProgram>) -> bool {
    matches!(state, CheckState::Done(program) if program.has_problem())
}

/// Whether the folder surely does not serve. The others may be only of that moment.
pub(super) fn is_certain(error: &SnapshotError) -> bool {
    match error {
        SnapshotError::FolderNotReadable
        | SnapshotError::NotAGitRepository
        | SnapshotError::FilesElsewhere
        | SnapshotError::GitNotFound
        | SnapshotError::ProjectIgnored => true,
        SnapshotError::NotReadable { .. }
        | SnapshotError::Cancelled
        | SnapshotError::GitFailed { .. } => false,
    }
}

/// Each check has a `begin`, whose order goes with the job to the other thread, and an end, which gets the
/// order back with the result. The result of a cancelled check has no meaning: the caller drops it.
impl OfficeState {
    /// "Conferir de novo": whoever runs the checks begins what is not known.
    pub fn check_everything_again(&mut self) {
        self.checks.forget_all();
    }

    #[must_use]
    pub fn begin_agent_check(&mut self, kind: AgentKind) -> CheckOrder {
        let number = self.checks.next_number();
        self.checks.agents.of_mut(kind).begin(number);
        CheckOrder {
            number,
            program: self.program_path(kind).map(ToOwned::to_owned),
            project: self.project().map(ToOwned::to_owned),
        }
    }

    /// A check that told no limits leaves the known ones: they are still the newest.
    pub fn agent_checked(&mut self, kind: AgentKind, order: &CheckOrder, check: AgentCheck) {
        let AgentCheck { program, quota } = check;
        let counts = self
            .checks
            .agents
            .of_mut(kind)
            .end(order, ShownProgram::of_agent(program, order));
        if counts && !quota.is_empty() {
            *self.limits.of_mut(kind) = quota;
        }
    }

    #[must_use]
    pub fn agent_check(&self, kind: AgentKind) -> &CheckState<ShownProgram> {
        &self.checks.agents.of(kind).state
    }

    #[must_use]
    pub fn begin_git_check(&mut self) -> CheckOrder {
        let number = self.checks.next_number();
        self.checks.git.begin(number);
        self.order_without_program(number)
    }

    /// When it finds the Git that the check of the folder did not find, that check is dropped, and the caller
    /// begins another one.
    pub fn git_checked(&mut self, order: &CheckOrder, check: ProgramCheck) {
        let program = ShownProgram::of_git(check);
        let is_found = !program.has_problem();
        if self.checks.git.end(order, program) && is_found && self.checks.is_git_missing {
            self.checks.forget_project();
        }
    }

    #[must_use]
    pub fn git_check(&self) -> &CheckState<ShownProgram> {
        &self.checks.git.state
    }

    /// Only for the project that is already chosen. One that the user is choosing is checked before
    /// [`choose_project`](Self::choose_project).
    #[must_use]
    pub fn begin_project_check(&mut self) -> CheckOrder {
        let number = self.checks.next_number();
        self.checks.forget_project();
        self.checks.project.begin(number);
        self.order_without_program(number)
    }

    pub fn project_checked(&mut self, order: &CheckOrder, result: Result<(), SnapshotError>) {
        let is_git_missing = result == Err(SnapshotError::GitNotFound);
        let is_gone = result == Err(SnapshotError::FolderNotReadable);
        let status = ShownStatus::of_project(result);
        if self.checks.project.end(order, status) {
            self.checks.is_git_missing = is_git_missing;
            if is_gone && let Some(project) = self.project().map(ToOwned::to_owned) {
                self.tell_about_refused_folder(&project, &SnapshotError::FolderNotReadable);
            }
        }
    }

    #[must_use]
    pub fn project_check(&self) -> &CheckState<ShownStatus> {
        &self.checks.project.state
    }

    /// The newest usage limits that the agent told, in a check or in a run. Empty when it told none, which
    /// is not the same as nothing used. The times come from outside: they are only drawn as dates.
    #[must_use]
    pub fn limits_of(&self, kind: AgentKind) -> &[QuotaWindow] {
        self.limits.of(kind)
    }

    fn order_without_program(&self, number: u64) -> CheckOrder {
        CheckOrder {
            number,
            program: None,
            project: self.project().map(ToOwned::to_owned),
        }
    }
}
