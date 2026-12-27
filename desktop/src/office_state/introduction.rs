//! The introduction, which prepares the programs that a run needs: its steps, what is known about each program, and
//! what is being installed. The jobs run in other threads, and only do what is decided here.
//!
//! Nothing is installed before the user asks for it in this same screen, and never two things at once.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use botbullpen::agent_installation::{
    Account, CAN_INSTALL, FoundIn, InstallFailure, InstallationEnd, OfficialAddress, ProgramFile,
    SetupCheck, SetupProgram, SignInFailure,
};
use botbullpen::agents::AgentKind;

use super::{OfficeState, Panel};
use crate::clean_text::CleanText;

/// A click this soon after the buttons changed was for what was there before, as the second one of a double click.
const TIME_TO_SEE_THE_BUTTONS: Duration = Duration::from_millis(500);

/// After this, the screen tells that a slow installation is still going on. Nothing stops it but the user.
const LONG_INSTALLATION: Duration = Duration::from_mins(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntroductionStep {
    Welcome,
    /// What is there and what is missing.
    Programs,
    Installation,
    SignIn,
    End,
}

/// What is known about one program. It has no `Debug`, because the version is of a text from outside.
#[derive(PartialEq, Eq)]
pub enum SetupState {
    /// The check begins in the next frame.
    NotChecked,
    Checking,
    NotInstalled,
    WrongPath,
    CouldNotLook,
    TooOld(CleanText),
    /// There is a file, and it does not work.
    DoesNotAnswer {
        file: ProgramFile,
        found_in: FoundIn,
    },
    /// It opens, and its version cannot be read. It is only a warning.
    UnknownVersion(Account),
    /// It is there, and took too long to answer.
    NoAnswerYet,
    /// The user cancelled before the check of an installation ended. Nothing is known about the program.
    CheckCancelled,
    Installed {
        version: CleanText,
        account: Account,
    },
}

/// What the user asked for, about one program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallTask {
    Install,
    /// Only Claude has one, because only it can be too old.
    Update,
    /// Removes this file, which an installation of before left, and installs again.
    Replace(ProgramFile),
}

/// How far the installation of one program is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallProgress {
    NotAsked,
    Waiting,
    Installing,
    /// The installer said that it worked, and now the program is looked for.
    Checking,
    /// The same, and the user cancelled before anybody knew whether the program works. It is no failure.
    NotChecked,
    Installed,
    Failed(WhyNotInstalled),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyNotInstalled {
    Installer(InstallFailure),
    /// The installer said that it worked, and the program is not in any known place.
    NotFound,
    /// The same, and the program does not start.
    DoesNotAnswer,
    /// The same, and nobody could tell whether the program works.
    NotSure,
    /// The same, and the version is still too old.
    StillOld,
}

/// How far the login of one program is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInProgress {
    NotAsked,
    /// The window of the program is open.
    InTheWindow,
    /// It closed, and the program is asked whether there is a session.
    Checking,
    /// It closed, and there is still no session.
    ClosedWithoutSession,
    DidNotOpen,
    /// More than once, so trying again may not be enough.
    DidNotOpenAgain,
    /// The user wants to do it later.
    Skipped,
}

/// One program in the introduction.
pub struct SetupRow {
    pub program: SetupProgram,
    pub state: SetupState,
    /// To be installed, if it is missing.
    pub is_marked: bool,
    pub install: InstallProgress,
    /// What `install` is about.
    pub task: InstallTask,
    /// The file that an installation of this same window put there, until the program works.
    left: Option<ProgramFile>,
    pub sign_in: SignInProgress,
    has_login_failed: bool,
    /// The end of what the installer wrote: words from outside.
    pub details: Option<CleanText>,
}

impl SetupRow {
    fn new(program: SetupProgram) -> Self {
        Self {
            program,
            state: SetupState::NotChecked,
            is_marked: true,
            install: InstallProgress::NotAsked,
            task: InstallTask::Install,
            left: None,
            sign_in: SignInProgress::NotAsked,
            has_login_failed: false,
            details: None,
        }
    }

    #[must_use]
    pub fn is_being_checked(&self) -> bool {
        matches!(self.state, SetupState::NotChecked | SetupState::Checking)
    }

    /// The button would install it.
    #[must_use]
    pub fn will_be_installed(&self) -> bool {
        CAN_INSTALL && self.is_marked && self.state == SetupState::NotInstalled
    }

    /// What is known about the session of a program that is there and opens.
    #[must_use]
    pub fn account(&self) -> Option<Account> {
        match self.state {
            SetupState::Installed { account, .. } | SetupState::UnknownVersion(account) => {
                Some(account)
            }
            _ => None,
        }
    }

    /// It is there, and it is not sure that it has a session.
    #[must_use]
    pub fn needs_sign_in(&self) -> bool {
        matches!(self.account(), Some(Account::SignedOut | Account::Unknown))
    }

    /// It opens and has its session. Its version may be one that nobody can read.
    #[must_use]
    pub fn can_be_used(&self) -> bool {
        matches!(self.account(), Some(Account::SignedIn | Account::NotNeeded))
    }

    /// The user gave up on it, or on its check, which is not a problem.
    #[must_use]
    pub fn was_cancelled(&self) -> bool {
        self.install == cancelled() || self.install == InstallProgress::NotChecked
    }

    /// Nobody knows yet whether it works: it took too long, or the user did not want to wait.
    #[must_use]
    pub fn has_no_answer(&self) -> bool {
        matches!(
            self.state,
            SetupState::NoAnswerYet | SetupState::CheckCancelled
        )
    }

    /// The installation had a problem.
    #[must_use]
    pub fn has_failed(&self) -> bool {
        matches!(self.install, InstallProgress::Failed(_)) && !self.was_cancelled()
    }

    /// Nothing else has to be done before a run uses it.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        matches!(
            self.state,
            SetupState::Installed {
                account: Account::SignedIn | Account::NotNeeded,
                ..
            }
        )
    }

    /// The file that an installation of this same window left, that does not work and that nobody changed since then: the
    /// only one that a button removes.
    #[must_use]
    pub fn file_to_replace(&self) -> Option<&ProgramFile> {
        match &self.state {
            SetupState::DoesNotAnswer { file, .. } => {
                self.left.as_ref().filter(|left| file.is_the_same_as(left))
            }
            _ => None,
        }
    }

    fn is_in_the_queue(&self) -> bool {
        matches!(
            self.install,
            InstallProgress::Waiting | InstallProgress::Installing | InstallProgress::Checking
        )
    }

    fn waits_for_the_sign_in(&self) -> bool {
        let may_need_it =
            self.needs_sign_in() || (self.has_no_answer() && self.program != SetupProgram::Git);
        may_need_it && self.sign_in != SignInProgress::Skipped
    }

    /// It would be installed, and nobody asked for it yet.
    fn was_forgotten(&self) -> bool {
        self.will_be_installed() && self.install == InstallProgress::NotAsked
    }

    fn ask_for(&mut self, task: InstallTask) {
        self.install = InstallProgress::Waiting;
        self.task = task;
        self.details = None;
    }

    /// How an installation that ended without an error really was, when it is known what is there now.
    fn result_of_the_installation(&self) -> InstallProgress {
        // The check that the user cancelled may be asked for again.
        let is_to_be_known = matches!(
            self.install,
            InstallProgress::Checking | InstallProgress::NotChecked
        );
        let had_failed = matches!(self.install, InstallProgress::Failed(_));
        let why = match &self.state {
            SetupState::Installed { .. } if is_to_be_known || had_failed => {
                return InstallProgress::Installed;
            }
            _ if !is_to_be_known => return self.install,
            SetupState::UnknownVersion(_) => return InstallProgress::Installed,
            SetupState::CheckCancelled => return InstallProgress::NotChecked,
            SetupState::TooOld(_) => WhyNotInstalled::StillOld,
            SetupState::DoesNotAnswer { .. } => WhyNotInstalled::DoesNotAnswer,
            SetupState::NoAnswerYet | SetupState::CouldNotLook => WhyNotInstalled::NotSure,
            _ => WhyNotInstalled::NotFound,
        };
        InstallProgress::Failed(why)
    }
}

/// Everything about the introduction. It stays while something is being installed, also when its panel is closed.
pub struct Introduction {
    step: IntroductionStep,
    /// When what the buttons do last changed: another step, or the end of the checks.
    buttons_since: Instant,
    /// The one that runs now.
    installing_since: Option<Instant>,
    rows: [SetupRow; 4],
    is_cancelling: bool,
    /// Something was installed, or has a session now, and the checks of the rest of the window are old.
    has_news: bool,
    /// The system did not open this page in the browser, so the user has to copy its address.
    page_not_opened: Option<OfficialAddress>,
}

impl Introduction {
    fn new(step: IntroductionStep, now: Instant) -> Self {
        Self {
            step,
            buttons_since: now,
            installing_since: None,
            rows: SetupProgram::ALL.map(SetupRow::new),
            is_cancelling: false,
            has_news: false,
            page_not_opened: None,
        }
    }

    #[must_use]
    pub fn step(&self) -> IntroductionStep {
        self.step
    }

    #[must_use]
    pub fn rows(&self) -> &[SetupRow] {
        &self.rows
    }

    /// The user asked to stop, and what was running is ending.
    #[must_use]
    pub fn is_cancelling(&self) -> bool {
        self.is_cancelling
    }

    /// The check of this program is a part of the installation that the user is cancelling. Any other check goes on.
    #[must_use]
    pub fn is_cancelling_the_check_of(&self, program: SetupProgram) -> bool {
        let mut rows = self.rows.iter();
        let is_of_the_installation =
            |row: &SetupRow| row.program == program && row.install == InstallProgress::Checking;
        self.is_cancelling && rows.any(is_of_the_installation)
    }

    #[must_use]
    pub fn page_not_opened(&self) -> Option<OfficialAddress> {
        self.page_not_opened
    }

    #[must_use]
    pub fn is_checking(&self) -> bool {
        self.rows.iter().any(SetupRow::is_being_checked)
    }

    /// Something is being installed, or waits for its turn.
    #[must_use]
    pub fn is_installing(&self) -> bool {
        self.rows.iter().any(SetupRow::is_in_the_queue)
    }

    /// The program whose login window is open.
    #[must_use]
    pub fn signing_in(&self) -> Option<SetupProgram> {
        let mut rows = self.rows.iter();
        let row = rows.find(|row| row.sign_in == SignInProgress::InTheWindow)?;
        Some(row.program)
    }

    /// Whether a click may be for the buttons that are there now.
    #[must_use]
    pub fn was_seen(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.buttons_since) >= TIME_TO_SEE_THE_BUTTONS
    }

    /// What is being installed needs more time than usual. It goes on.
    #[must_use]
    pub fn is_taking_long(&self, now: Instant) -> bool {
        self.installing_since
            .is_some_and(|since| now.saturating_duration_since(since) >= LONG_INSTALLATION)
    }

    fn row_mut(&mut self, program: SetupProgram) -> &mut SetupRow {
        let index = match program {
            SetupProgram::Claude => 0,
            SetupProgram::Antigravity => 1,
            SetupProgram::Codex => 2,
            SetupProgram::Git => 3,
        };
        &mut self.rows[index]
    }

    fn go_to(&mut self, step: IntroductionStep, now: Instant) {
        self.step = step;
        self.buttons_since = now;
        self.page_not_opened = None;
    }

    /// After the programs: what still needs the user, if there is something.
    fn step_after_the_programs(&self) -> IntroductionStep {
        if self.rows.iter().any(SetupRow::waits_for_the_sign_in) {
            IntroductionStep::SignIn
        } else {
            IntroductionStep::End
        }
    }
}

/// An installation that has to begin now.
pub struct InstallOrder {
    pub setup: SetupOrder,
    pub task: InstallTask,
}

/// What an installation, a login or a check has to look at.
pub struct SetupOrder {
    pub program: SetupProgram,
    /// The path that the user configured.
    pub configured: Option<PathBuf>,
    pub project: Option<PathBuf>,
}

/// Why nothing can be installed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallRefusal {
    AgentsAreWorking,
    Closing,
    AlreadyInstalling,
    /// Nothing that is missing is marked, or it is not known yet what is missing.
    NothingToInstall,
}

impl OfficeState {
    /// `None` before it is opened for the first time.
    #[must_use]
    pub fn introduction(&self) -> Option<&Introduction> {
        self.introduction.as_ref()
    }

    /// The first use of the program. Until the user leaves it, the program opens with it.
    pub fn begin_introduction(&mut self, now: Instant) {
        self.settings.is_introduction_unfinished = true;
        self.introduction = Some(Introduction::new(IntroductionStep::Welcome, now));
        self.show_panel(Panel::Introduction);
    }

    /// From the settings. What is going on is shown as it is, and otherwise everything is looked at again.
    pub fn prepare_programs(&mut self, now: Instant) {
        if !self.is_installing() && !self.is_waiting_for_a_sign_in() {
            let mut introduction = Introduction::new(IntroductionStep::Programs, now);
            if let Some(before) = self.introduction.take() {
                for (row, before) in introduction.rows.iter_mut().zip(before.rows) {
                    row.left = before.left;
                }
            }
            self.introduction = Some(introduction);
        }
        self.show_panel(Panel::Introduction);
    }

    /// Something is being installed, or waits for its turn. No run starts meanwhile.
    #[must_use]
    pub fn is_installing(&self) -> bool {
        self.introduction
            .as_ref()
            .is_some_and(Introduction::is_installing)
    }

    #[must_use]
    pub fn is_waiting_for_a_sign_in(&self) -> bool {
        self.introduction
            .as_ref()
            .is_some_and(|introduction| introduction.signing_in().is_some())
    }

    /// The main button of a step that has nothing to install.
    pub fn continue_introduction(&mut self, now: Instant) {
        let Some(introduction) = &mut self.introduction else {
            return;
        };
        if !introduction.was_seen(now) {
            return;
        }
        let next = match introduction.step {
            IntroductionStep::Welcome => IntroductionStep::Programs,
            IntroductionStep::Programs | IntroductionStep::Installation
                if introduction.is_installing() || introduction.is_checking() =>
            {
                return;
            }
            // After an update, what is missing still waits there.
            IntroductionStep::Installation
                if introduction.rows.iter().any(SetupRow::was_forgotten) =>
            {
                IntroductionStep::Programs
            }
            IntroductionStep::Programs | IntroductionStep::Installation => {
                introduction.step_after_the_programs()
            }
            IntroductionStep::SignIn | IntroductionStep::End => IntroductionStep::End,
        };
        introduction.go_to(next, now);
    }

    /// The user does not want to go on now. What is being installed goes on.
    pub fn leave_introduction(&mut self) {
        if self.panel() == Panel::Introduction {
            self.close_panel();
        }
    }

    pub fn mark_program(&mut self, program: SetupProgram, is_marked: bool) {
        if let Some(introduction) = &mut self.introduction
            && !introduction.is_installing()
        {
            introduction.row_mut(program).is_marked = is_marked;
        }
    }

    /// Why the button would do nothing now.
    #[must_use]
    pub fn install_refusal(&self) -> Option<InstallRefusal> {
        if self.is_running() {
            return Some(InstallRefusal::AgentsAreWorking);
        }
        if self.is_closing() {
            return Some(InstallRefusal::Closing);
        }
        if self.is_installing() {
            return Some(InstallRefusal::AlreadyInstalling);
        }
        let has_something = self.introduction.as_ref().is_some_and(|introduction| {
            !introduction.is_checking() && introduction.rows.iter().any(SetupRow::will_be_installed)
        });
        (!has_something).then_some(InstallRefusal::NothingToInstall)
    }

    /// The user clicked on the button that installs. Only what is missing and marked goes to the queue.
    ///
    /// Together with [`install_again`](Self::install_again), [`update_program`](Self::update_program) and
    /// [`replace_program`](Self::replace_program), the only way for something to be installed.
    pub fn install_marked_programs(&mut self, now: Instant) {
        if self.panel() != Panel::Introduction || self.install_refusal().is_some() {
            return;
        }
        let Some(introduction) = &mut self.introduction else {
            return;
        };
        if introduction.step != IntroductionStep::Programs || !introduction.was_seen(now) {
            return;
        }
        for row in &mut introduction.rows {
            if row.will_be_installed() {
                row.ask_for(InstallTask::Install);
            }
        }
        introduction.go_to(IntroductionStep::Installation, now);
    }

    /// "Tentar de novo", for one that failed. It never removes a file.
    pub fn install_again(&mut self, program: SetupProgram, now: Instant) {
        self.ask_for_one(program, now, |row| {
            let has_failed = matches!(row.install, InstallProgress::Failed(_));
            has_failed.then_some(match row.state {
                SetupState::TooOld(_) => InstallTask::Update,
                _ => InstallTask::Install,
            })
        });
    }

    /// "Atualizar", for one that is too old.
    pub fn update_program(&mut self, program: SetupProgram, now: Instant) {
        self.ask_for_one(program, now, |row| {
            matches!(row.state, SetupState::TooOld(_)).then_some(InstallTask::Update)
        });
    }

    /// The button that names the file, for one that an installation left in the middle.
    pub fn replace_program(&mut self, program: SetupProgram, now: Instant) {
        self.ask_for_one(program, now, |row| {
            let file = row.file_to_replace()?;
            Some(InstallTask::Replace(file.to_owned()))
        });
    }

    /// Whether the button of one program can begin something now.
    #[must_use]
    pub fn can_install_one(&self) -> bool {
        !self.is_running()
            && !self.is_closing()
            && self.introduction.as_ref().is_some_and(|introduction| {
                !introduction.is_installing() && !introduction.is_checking()
            })
    }

    /// Puts one program in the queue, with the task that `task_of` gives it.
    fn ask_for_one(
        &mut self,
        program: SetupProgram,
        now: Instant,
        task_of: impl FnOnce(&SetupRow) -> Option<InstallTask>,
    ) {
        if self.panel() != Panel::Introduction || !self.can_install_one() {
            return;
        }
        let Some(introduction) = &mut self.introduction else {
            return;
        };
        if !introduction.was_seen(now) {
            return;
        }
        let row = introduction.row_mut(program);
        if let Some(task) = task_of(row) {
            row.ask_for(task);
            introduction.go_to(IntroductionStep::Installation, now);
        }
    }

    /// Everything that did not end yet.
    pub fn cancel_installation(&mut self) {
        let Some(introduction) = &mut self.introduction else {
            return;
        };
        if !introduction.is_installing() {
            return;
        }
        introduction.is_cancelling = true;
        for row in &mut introduction.rows {
            if row.install == InstallProgress::Waiting {
                row.install = cancelled();
            }
        }
        introduction.follow_the_queue();
    }

    /// The next one of the queue, which is being installed from here on. `None` while another one is.
    pub(crate) fn next_installation(&mut self, now: Instant) -> Option<InstallOrder> {
        let introduction = self.introduction.as_mut()?;
        let is_busy = introduction.rows.iter().any(|row| {
            matches!(
                row.install,
                InstallProgress::Installing | InstallProgress::Checking
            )
        });
        if is_busy {
            return None;
        }
        let mut rows = introduction.rows.iter_mut();
        let row = rows.find(|row| row.install == InstallProgress::Waiting)?;
        row.install = InstallProgress::Installing;
        let (program, task) = (row.program, row.task.clone());
        introduction.installing_since = Some(now);
        Some(InstallOrder {
            setup: self.setup_order(program),
            task,
        })
    }

    pub(crate) fn installation_ended(&mut self, program: SetupProgram, end: &InstallationEnd) {
        let Some(introduction) = &mut self.introduction else {
            return;
        };
        let row = introduction.row_mut(program);
        if row.install != InstallProgress::Installing {
            return;
        }
        if end.left.is_some() {
            row.left.clone_from(&end.left);
        }
        row.details = (!end.details.is_empty()).then(|| {
            let most = crate::clean_text::LONGEST_ENTRY_BYTES;
            CleanText::readable(&end.details, most)
        });
        row.install = match end.result {
            Ok(()) => InstallProgress::Checking,
            Err(reason) => InstallProgress::Failed(WhyNotInstalled::Installer(reason)),
        };
        // Also after a failure: the installer may have done a part, or the program may have come in another way.
        row.state = SetupState::NotChecked;
        introduction.installing_since = None;
        introduction.has_news = true;
        introduction.follow_the_queue();
    }

    /// The next program that nobody looked at, which is being checked from here on.
    pub(crate) fn next_setup_check(&mut self) -> Option<SetupOrder> {
        let introduction = self.introduction.as_mut()?;
        let mut rows = introduction.rows.iter_mut();
        let row = rows.find(|row| row.state == SetupState::NotChecked)?;
        row.state = SetupState::Checking;
        let program = row.program;
        Some(self.setup_order(program))
    }

    /// `None` when nobody could tell.
    pub(crate) fn setup_checked(
        &mut self,
        program: SetupProgram,
        check: Option<SetupCheck>,
        now: Instant,
    ) {
        let Some(introduction) = &mut self.introduction else {
            return;
        };
        let was_checking = introduction.is_checking();
        let was_cancelled = introduction.is_cancelling_the_check_of(program);
        let row = introduction.row_mut(program);
        row.state = match check {
            // What a cancelled check says has no meaning.
            _ if was_cancelled => SetupState::CheckCancelled,
            None | Some(SetupCheck::CouldNotLook) => SetupState::CouldNotLook,
            Some(SetupCheck::NotInstalled) => SetupState::NotInstalled,
            Some(SetupCheck::WrongPath) => SetupState::WrongPath,
            Some(SetupCheck::TooOld { version }) => SetupState::TooOld(CleanText::name(&version)),
            Some(SetupCheck::DoesNotAnswer { file, found_in }) => {
                SetupState::DoesNotAnswer { file, found_in }
            }
            Some(SetupCheck::UnknownVersion { account }) => SetupState::UnknownVersion(account),
            Some(SetupCheck::NoAnswerYet) => SetupState::NoAnswerYet,
            Some(SetupCheck::Installed { version, account }) => SetupState::Installed {
                version: CleanText::name(&version),
                account,
            },
        };
        row.install = row.result_of_the_installation();
        if row.account().is_some() {
            // What is broken there later is not of that installation.
            row.left = None;
        }
        if row.sign_in == SignInProgress::Checking {
            row.sign_in = if row.needs_sign_in() {
                SignInProgress::ClosedWithoutSession
            } else {
                SignInProgress::NotAsked
            };
        }
        introduction.follow_the_queue();
        // The buttons of the first and of the last step do not depend on the checks.
        let depends_on_the_checks = !matches!(
            introduction.step,
            IntroductionStep::Welcome | IntroductionStep::End
        );
        if depends_on_the_checks && was_checking && !introduction.is_checking() {
            introduction.buttons_since = now;
        }
        let is_waiting = introduction.is_checking()
            || introduction.signing_in().is_some()
            || introduction
                .rows
                .iter()
                .any(SetupRow::waits_for_the_sign_in);
        if introduction.step == IntroductionStep::SignIn && !is_waiting {
            introduction.go_to(IntroductionStep::End, now);
        }
        let is_over = !introduction.is_installing() && !introduction.is_checking();
        if is_over && std::mem::take(&mut introduction.has_news) {
            self.check_everything_again();
        }
    }

    /// "Conferir de novo", for who did something outside of the program. A click during the checks does nothing.
    pub fn check_setup_again(&mut self) {
        let is_free = !self.is_installing() && !self.is_waiting_for_a_sign_in();
        if let Some(introduction) = &mut self.introduction
            && is_free
            && !introduction.is_checking()
        {
            for row in &mut introduction.rows {
                row.state = SetupState::NotChecked;
            }
        }
    }

    /// Whether the login of a program can be opened now: one at a time, and with nothing else going on.
    #[must_use]
    pub fn can_sign_in(&self) -> bool {
        !self.is_running()
            && !self.is_closing()
            && !self.is_installing()
            && !self.is_waiting_for_a_sign_in()
    }

    /// The user asked for the login of this program. Gives what to open.
    pub(crate) fn begin_sign_in(
        &mut self,
        program: SetupProgram,
        now: Instant,
    ) -> Option<SetupOrder> {
        if self.panel() != Panel::Introduction || !self.can_sign_in() {
            return None;
        }
        let introduction = self.introduction.as_mut()?;
        // The rows move when one of them is ready.
        if !introduction.was_seen(now) {
            return None;
        }
        let row = introduction.row_mut(program);
        if !row.needs_sign_in() {
            return None;
        }
        row.sign_in = SignInProgress::InTheWindow;
        Some(self.setup_order(program))
    }

    /// The window of the login closed, or did not open.
    pub(crate) fn sign_in_ended(
        &mut self,
        program: SetupProgram,
        result: Result<(), SignInFailure>,
    ) {
        let Some(introduction) = &mut self.introduction else {
            return;
        };
        let row = introduction.row_mut(program);
        if row.sign_in != SignInProgress::InTheWindow {
            return;
        }
        let is_over = result.is_ok();
        row.sign_in = match result {
            Ok(()) => {
                row.state = SetupState::NotChecked;
                row.has_login_failed = false;
                SignInProgress::Checking
            }
            Err(SignInFailure::Cancelled) => SignInProgress::NotAsked,
            Err(SignInFailure::NoProgram | SignInFailure::CouldNotOpen(_)) => {
                if std::mem::replace(&mut row.has_login_failed, true) {
                    SignInProgress::DidNotOpenAgain
                } else {
                    SignInProgress::DidNotOpen
                }
            }
        };
        introduction.has_news |= is_over;
    }

    pub fn skip_sign_in(&mut self, program: SetupProgram, now: Instant) {
        let Some(introduction) = &mut self.introduction else {
            return;
        };
        if !introduction.was_seen(now) {
            return;
        }
        let row = introduction.row_mut(program);
        if row.sign_in == SignInProgress::InTheWindow {
            return;
        }
        row.sign_in = SignInProgress::Skipped;
        if introduction.step == IntroductionStep::SignIn
            && !introduction.is_checking()
            && introduction.step_after_the_programs() == IntroductionStep::End
        {
            introduction.go_to(IntroductionStep::End, now);
        }
    }

    pub(crate) fn page_opened(&mut self, address: OfficialAddress, is_open: bool) {
        if let Some(introduction) = &mut self.introduction {
            introduction.page_not_opened = (!is_open).then_some(address);
        }
    }

    /// Where the file of this program is, when it does not work.
    #[must_use]
    pub fn folder_of_a_broken_program(&self, program: SetupProgram) -> Option<&Path> {
        let mut rows = self.introduction.as_ref()?.rows.iter();
        match &rows.find(|row| row.program == program)?.state {
            SetupState::DoesNotAnswer { file, .. } => file.path.parent(),
            _ => None,
        }
    }

    fn setup_order(&self, program: SetupProgram) -> SetupOrder {
        let configured = match program {
            SetupProgram::Claude => self.program_path(AgentKind::Claude),
            SetupProgram::Antigravity => self.program_path(AgentKind::Gemini),
            SetupProgram::Codex => self.program_path(AgentKind::Codex),
            SetupProgram::Git => None,
        };
        SetupOrder {
            program,
            configured: configured.map(ToOwned::to_owned),
            project: self.project().map(ToOwned::to_owned),
        }
    }
}

impl Introduction {
    /// Nothing is left to cancel after the queue is over.
    fn follow_the_queue(&mut self) {
        if !self.is_installing() {
            self.is_cancelling = false;
        }
    }
}

fn cancelled() -> InstallProgress {
    InstallProgress::Failed(WhyNotInstalled::Installer(InstallFailure::Cancelled))
}
