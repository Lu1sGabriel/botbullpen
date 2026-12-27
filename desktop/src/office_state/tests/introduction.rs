//! The programs that a run needs: nothing is installed without the click, one at a time, and never together with a run.

use botbullpen::agent_installation::{
    Account, FoundIn, InstallFailure, InstallationEnd, ProgramFile, SetupCheck, SetupProgram,
    SignInFailure,
};

use super::*;

const LATER: u64 = 1_000;

fn installed(account: Account) -> SetupCheck {
    SetupCheck::Installed {
        version: "1.2.3".to_owned(),
        account,
    }
}

/// The next one of the queue.
fn next(office: &mut OfficeState) -> Option<SetupOrder> {
    let order = office.next_installation(test_clock()(0))?;
    Some(order.setup)
}

/// Answers every check that waits. What is not in the list is ready.
fn answer(office: &mut OfficeState, answers: &[(SetupProgram, SetupCheck)], now: Instant) {
    while let Some(order) = office.next_setup_check() {
        let mut answers = answers.iter();
        let found = answers.find(|(program, _)| *program == order.program);
        let check = found.map_or(installed(Account::SignedIn), |(_, check)| check.clone());
        office.setup_checked(order.program, Some(check), now);
    }
}

fn everything_missing() -> Vec<(SetupProgram, SetupCheck)> {
    SetupProgram::ALL
        .map(|program| (program, SetupCheck::NotInstalled))
        .into()
}

/// In the step of the programs, with these answers, and seen for long enough for a click.
fn at_the_programs(office: &mut OfficeState, answers: &[(SetupProgram, SetupCheck)]) -> Instant {
    let clock = test_clock();
    office.prepare_programs(clock(0));
    answer(office, answers, clock(0));
    clock(LATER)
}

fn install_all(office: &mut OfficeState) -> Instant {
    let now = at_the_programs(office, &everything_missing());
    office.install_marked_programs(now);
    now
}

fn ended(result: Result<(), InstallFailure>) -> InstallationEnd {
    InstallationEnd {
        result,
        details: "the last words".to_owned(),
        left: None,
    }
}

fn row(office: &OfficeState, program: SetupProgram) -> &SetupRow {
    let rows = office.introduction().unwrap().rows();
    rows.iter().find(|row| row.program == program).unwrap()
}

fn step(office: &OfficeState) -> IntroductionStep {
    office.introduction().unwrap().step()
}

#[test]
fn each_program_is_searched_where_the_settings_say() {
    let mut office = ready_office();
    let path = |name: &str| Some(PathBuf::from(format!("C:/tools/{name}.exe")));
    let configured = [
        (SetupProgram::Claude, path("claude")),
        (SetupProgram::Antigravity, path("agy")),
        (SetupProgram::Codex, path("codex")),
        (SetupProgram::Git, None),
    ];
    for (kind, name) in [
        (AgentKind::Claude, "claude"),
        (AgentKind::Gemini, "agy"),
        (AgentKind::Codex, "codex"),
    ] {
        office.change_program_path(kind, path(name));
    }
    office.prepare_programs(test_clock()(0));
    let orders = std::iter::from_fn(|| office.next_setup_check());
    let orders: Vec<_> = orders
        .map(|order| (order.program, order.configured))
        .collect();
    assert_eq!(orders, configured);
}

/// Every action that is not the button, for as long as it takes.
#[test]
fn nothing_is_installed_before_the_click() {
    let clock = test_clock();
    let mut office = ready_office();
    office.begin_introduction(clock(0));
    assert_eq!(step(&office), IntroductionStep::Welcome);
    office.install_marked_programs(clock(LATER));
    office.continue_introduction(clock(LATER));
    assert_eq!(step(&office), IntroductionStep::Programs);
    office.install_marked_programs(clock(2 * LATER));
    assert!(next(&mut office).is_none(), "nobody looked yet");

    answer(&mut office, &everything_missing(), clock(2 * LATER));
    office.mark_program(SetupProgram::Git, false);
    office.mark_program(SetupProgram::Git, true);
    office.install_again(SetupProgram::Claude, clock(3 * LATER));
    office.check_setup_again();
    answer(&mut office, &everything_missing(), clock(2 * LATER));
    assert!(!office.is_installing());
    assert!(next(&mut office).is_none());

    office.install_marked_programs(clock(3 * LATER));
    assert!(next(&mut office).is_some());
}

/// The second click of a double click on the button before falls on the button that installs.
#[test]
fn a_click_right_after_the_step_changed_installs_nothing() {
    let clock = test_clock();
    let mut office = ready_office();
    office.prepare_programs(clock(0));
    answer(&mut office, &everything_missing(), clock(10));
    office.install_marked_programs(clock(200));
    office.continue_introduction(clock(200));
    assert!(!office.is_installing());
    assert_eq!(step(&office), IntroductionStep::Programs);
}

/// The checks may take longer than the time to see a step, and only their end shows what the click does.
#[test]
fn a_click_right_after_the_checks_ended_installs_nothing() {
    let clock = test_clock();
    let mut office = ready_office();
    office.prepare_programs(clock(0));
    answer(&mut office, &everything_missing(), clock(9_000));
    office.install_marked_programs(clock(9_200));
    office.continue_introduction(clock(9_200));
    assert!(!office.is_installing());
    assert_eq!(step(&office), IntroductionStep::Programs);

    office.check_setup_again();
    answer(&mut office, &everything_missing(), clock(20_000));
    office.install_marked_programs(clock(20_200));
    assert!(!office.is_installing());
    office.install_marked_programs(clock(20_600));
    assert!(office.is_installing());
}

/// The button stays enabled during the checks, to keep the focus of the keyboard.
#[test]
fn checking_again_during_the_checks_does_nothing() {
    let mut office = ready_office();
    office.prepare_programs(test_clock()(0));
    while office.next_setup_check().is_some() {}
    office.check_setup_again();
    assert!(office.next_setup_check().is_none(), "each one once");
}

/// The button of the first step means the same before and after the checks, which go on behind it.
#[test]
fn the_end_of_the_checks_does_not_hold_the_first_step() {
    let clock = test_clock();
    let mut office = ready_office();
    office.begin_introduction(clock(0));
    answer(&mut office, &everything_missing(), clock(LATER));
    office.continue_introduction(clock(LATER));
    assert_eq!(step(&office), IntroductionStep::Programs);
}

#[test]
fn only_what_is_missing_and_marked_is_installed() {
    let mut office = ready_office();
    let mut answers = everything_missing();
    answers[0].1 = installed(Account::SignedOut);
    let now = at_the_programs(&mut office, &answers);
    office.mark_program(SetupProgram::Codex, false);
    office.install_marked_programs(now);

    let mut asked = Vec::new();
    while let Some(order) = next(&mut office) {
        asked.push(order.program);
        assert!(next(&mut office).is_none(), "one at a time");
        office.installation_ended(order.program, &ended(Ok(())));
        answer(&mut office, &[], now);
    }
    assert_eq!(asked, [SetupProgram::Antigravity, SetupProgram::Git]);
}

#[test]
fn two_clicks_install_once() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    let first = next(&mut office).unwrap();
    office.install_marked_programs(now + Duration::from_secs(2));
    office.install_again(first.program, now + Duration::from_secs(2));
    assert!(next(&mut office).is_none());
    assert_eq!(
        office.install_refusal(),
        Some(InstallRefusal::AlreadyInstalling)
    );
}

#[test]
fn a_failure_does_not_stop_the_others_and_can_be_tried_again() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    let mut results = vec![Err(InstallFailure::NoInternet), Ok(()), Ok(()), Ok(())].into_iter();
    while let Some(order) = next(&mut office) {
        let result = results.next().unwrap();
        let check = if result.is_ok() {
            installed(Account::SignedOut)
        } else {
            SetupCheck::NotInstalled
        };
        office.installation_ended(order.program, &ended(result));
        answer(&mut office, &[(order.program, check)], now);
    }
    let why = WhyNotInstalled::Installer(InstallFailure::NoInternet);
    let claude = row(&office, SetupProgram::Claude);
    assert_eq!(claude.install, InstallProgress::Failed(why));
    assert_eq!(claude.details.as_ref().unwrap().as_str(), "the last words");
    assert_eq!(
        row(&office, SetupProgram::Git).install,
        InstallProgress::Installed
    );

    let now = now + Duration::from_secs(1);
    office.install_again(SetupProgram::Git, now);
    assert!(next(&mut office).is_none(), "it did not fail");
    office.install_again(SetupProgram::Claude, now);
    assert_eq!(
        next(&mut office).map(|order| order.program),
        Some(SetupProgram::Claude)
    );
}

/// The installer said yes, and the program is nowhere.
#[test]
fn the_word_of_the_installer_is_not_enough() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    let order = next(&mut office).unwrap();
    office.installation_ended(order.program, &ended(Ok(())));
    assert_eq!(
        row(&office, order.program).install,
        InstallProgress::Checking
    );
    assert!(next(&mut office).is_none(), "it is not sure yet");
    answer(&mut office, &everything_missing(), now);
    let failed = InstallProgress::Failed(WhyNotInstalled::NotFound);
    assert_eq!(row(&office, order.program).install, failed);
    assert!(next(&mut office).is_some(), "the next one");
}

/// The one that runs keeps its place until it really ended.
#[test]
fn a_cancel_empties_the_queue_and_waits_for_who_is_running() {
    let mut office = ready_office();
    install_all(&mut office);
    let order = next(&mut office).unwrap();
    office.cancel_installation();
    assert!(office.introduction().unwrap().is_cancelling());
    assert!(office.is_installing());
    assert!(next(&mut office).is_none());

    office.installation_ended(order.program, &ended(Err(InstallFailure::Cancelled)));
    assert!(!office.is_installing());
    assert!(!office.introduction().unwrap().is_cancelling());
    assert!(next(&mut office).is_none(), "the others too");
}

/// Whatever a cancelled check says: neither "it failed" nor "it is there" would be true.
#[test]
fn a_cancel_during_the_check_after_an_installation_leaves_it_not_checked() {
    for check in [
        Some(SetupCheck::NoAnswerYet),
        Some(SetupCheck::NotInstalled),
        Some(installed(Account::Unknown)),
        None,
    ] {
        let mut office = ready_office();
        let now = install_all(&mut office);
        let order = next(&mut office).unwrap();
        office.installation_ended(order.program, &ended(Ok(())));
        assert!(office.next_setup_check().is_some());
        let is_cancelling_the_check = |office: &OfficeState, program| {
            let introduction = office.introduction().unwrap();
            introduction.is_cancelling_the_check_of(program)
        };
        assert!(!is_cancelling_the_check(&office, order.program));

        let _ = office.confirm_close(now);
        assert!(is_cancelling_the_check(&office, order.program));
        assert!(!is_cancelling_the_check(&office, SetupProgram::Git));
        assert!(!office.should_close(), "something still runs");

        office.setup_checked(order.program, check, now);
        assert!(office.should_close());
        let row = row(&office, order.program);
        assert_eq!(row.install, InstallProgress::NotChecked);
        assert!(row.state == SetupState::CheckCancelled);
        assert!(!row.has_failed() && row.was_cancelled());
        assert!(office.next_setup_check().is_none(), "it began again");
        assert!(next(&mut office).is_none());
    }
}

/// The installer ended by itself in the moment of the cancel.
#[test]
fn a_check_that_begins_during_the_cancel_is_cancelled_too() {
    let mut office = ready_office();
    install_all(&mut office);
    let order = next(&mut office).unwrap();
    office.cancel_installation();
    office.installation_ended(order.program, &ended(Ok(())));
    assert!(office.next_setup_check().is_some());
    let introduction = office.introduction().unwrap();
    assert!(introduction.is_cancelling_the_check_of(order.program));
}

#[test]
fn a_run_and_an_installation_exclude_each_other() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    assert_eq!(refusal(&mut office), Some(StartRefusal::Installing));
    let order = next(&mut office).unwrap();
    assert_eq!(refusal(&mut office), Some(StartRefusal::Installing));
    office.cancel_installation();
    office.installation_ended(order.program, &ended(Err(InstallFailure::Cancelled)));
    begin(&mut office);

    answer(&mut office, &everything_missing(), now);
    office.prepare_programs(now);
    answer(&mut office, &everything_missing(), now);
    let later = now + Duration::from_secs(2);
    office.install_marked_programs(later);
    office.install_again(order.program, later);
    assert!(next(&mut office).is_none());
    assert_eq!(
        office.install_refusal(),
        Some(InstallRefusal::AgentsAreWorking)
    );
    assert!(office.begin_sign_in(SetupProgram::Claude, now).is_none());
}

#[test]
fn closing_in_the_middle_asks_first_and_then_waits_for_the_end() {
    let clock = test_clock();
    let mut office = ready_office();
    assert_eq!(office.close_requested(), CloseAnswer::CloseNow);
    install_all(&mut office);
    let order = next(&mut office).unwrap();
    assert_eq!(office.close_requested(), CloseAnswer::AskFirst);
    assert!(!office.introduction().unwrap().is_cancelling());

    let _ = office.confirm_close(clock(0));
    assert!(office.introduction().unwrap().is_cancelling());
    assert!(!office.should_close());
    assert!(office.can_force_close(clock(60_000)));

    office.installation_ended(order.program, &ended(Err(InstallFailure::Cancelled)));
    assert!(office.should_close());
}

#[test]
fn a_login_leads_to_a_check_and_the_last_one_to_the_end() {
    let mut office = ready_office();
    let answers = [
        (SetupProgram::Claude, installed(Account::SignedOut)),
        (SetupProgram::Codex, installed(Account::Unknown)),
    ];
    let now = at_the_programs(&mut office, &answers);
    office.continue_introduction(now);
    assert_eq!(step(&office), IntroductionStep::SignIn);
    assert!(
        office.begin_sign_in(SetupProgram::Claude, now).is_none(),
        "nobody saw the button yet"
    );
    let now = now + Duration::from_secs(1);

    assert!(
        office.begin_sign_in(SetupProgram::Git, now).is_none(),
        "no account"
    );
    assert!(office.begin_sign_in(SetupProgram::Claude, now).is_some());
    assert!(
        office.begin_sign_in(SetupProgram::Codex, now).is_none(),
        "one window"
    );
    office.sign_in_ended(SetupProgram::Claude, Ok(()));
    answer(&mut office, &[], now);
    assert!(row(&office, SetupProgram::Claude).is_ready());
    assert_eq!(step(&office), IntroductionStep::SignIn, "Codex is missing");

    office.skip_sign_in(SetupProgram::Codex, now);
    assert_eq!(step(&office), IntroductionStep::SignIn, "too soon");
    office.skip_sign_in(SetupProgram::Codex, now + Duration::from_secs(1));
    assert_eq!(step(&office), IntroductionStep::End);
}

#[test]
fn a_login_window_closed_without_a_session_is_told() {
    let mut office = ready_office();
    let signed_out = [(SetupProgram::Claude, installed(Account::SignedOut))];
    let now = at_the_programs(&mut office, &signed_out);
    office.continue_introduction(now);
    let now = now + Duration::from_secs(1);
    office.begin_sign_in(SetupProgram::Claude, now).unwrap();
    office.sign_in_ended(SetupProgram::Claude, Ok(()));
    answer(&mut office, &signed_out, now);
    assert_eq!(
        row(&office, SetupProgram::Claude).sign_in,
        SignInProgress::ClosedWithoutSession
    );
    assert_eq!(step(&office), IntroductionStep::SignIn);

    let mut now = now;
    for expected in [SignInProgress::DidNotOpen, SignInProgress::DidNotOpenAgain] {
        now += Duration::from_secs(1);
        office.begin_sign_in(SetupProgram::Claude, now).unwrap();
        office.sign_in_ended(SetupProgram::Claude, Err(SignInFailure::NoProgram));
        assert_eq!(row(&office, SetupProgram::Claude).sign_in, expected);
    }
}

#[test]
fn it_stays_unfinished_only_while_the_user_did_not_leave_it() {
    let clock = test_clock();
    let is_unfinished = |office: &OfficeState| office.settings().is_introduction_unfinished;
    for leave in [
        OfficeState::leave_introduction as fn(&mut OfficeState),
        OfficeState::close_panel,
        |office| office.show_panel(Panel::Settings),
    ] {
        let mut office = ready_office();
        assert!(!is_unfinished(&office));
        office.begin_introduction(clock(0));
        office.continue_introduction(clock(LATER));
        assert!(is_unfinished(&office), "the program may close here");
        leave(&mut office);
        assert!(!is_unfinished(&office));
    }
    let mut office = ready_office();
    office.prepare_programs(clock(0));
    assert!(!is_unfinished(&office), "it is not the first use");
}

/// The panel is only the place where it is seen.
#[test]
fn an_installation_goes_on_with_the_panel_closed_and_is_found_again() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    let order = next(&mut office).unwrap();
    office.leave_introduction();
    office.installation_ended(order.program, &ended(Ok(())));
    answer(&mut office, &[], now);
    assert!(next(&mut office).is_some());

    office.prepare_programs(now);
    assert_eq!(office.panel(), Panel::Introduction);
    assert_eq!(step(&office), IntroductionStep::Installation);
}

/// What was found before is old after an installation.
#[test]
fn the_other_checks_begin_again_after_an_installation() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    let order = office.begin_agent_check(AgentKind::Claude);
    assert!(matches!(
        office.agent_check(AgentKind::Claude),
        CheckState::Checking
    ));
    drop(order);
    while let Some(order) = next(&mut office) {
        office.installation_ended(order.program, &ended(Ok(())));
        answer(&mut office, &[], now);
    }
    assert!(matches!(
        office.agent_check(AgentKind::Claude),
        CheckState::NotChecked
    ));
}

fn file(path: &str) -> ProgramFile {
    ProgramFile {
        path: path.into(),
        written: Some((1_000, std::time::SystemTime::UNIX_EPOCH)),
    }
}

fn broken(file: ProgramFile) -> SetupCheck {
    SetupCheck::DoesNotAnswer {
        file,
        found_in: FoundIn::TheFolderOfItsScript,
    }
}

/// Installs only Antigravity, and the installer leaves half of the program.
fn leave_half_of_antigravity(office: &mut OfficeState, result: InstallFailure) -> Instant {
    let missing = [(SetupProgram::Antigravity, SetupCheck::NotInstalled)];
    let now = at_the_programs(office, &missing);
    office.install_marked_programs(now);
    next(office).unwrap();
    let end = InstallationEnd {
        left: Some(file("C:/agy.exe")),
        ..ended(Err(result))
    };
    office.installation_ended(SetupProgram::Antigravity, &end);
    let check = [(SetupProgram::Antigravity, broken(file("C:/agy.exe")))];
    answer(office, &check, now);
    now + Duration::from_secs(1)
}

/// Neither the cancel nor the error may end as "Instalado".
#[test]
fn a_failure_that_left_a_broken_program_stays_a_failure() {
    for reason in [InstallFailure::Cancelled, InstallFailure::DiskIsFull] {
        let mut office = ready_office();
        let now = leave_half_of_antigravity(&mut office, reason);
        let broken_row = row(&office, SetupProgram::Antigravity);
        let failed = InstallProgress::Failed(WhyNotInstalled::Installer(reason));
        assert_eq!(broken_row.install, failed);
        assert!(!broken_row.is_ready());

        office.install_again(SetupProgram::Antigravity, now);
        let order = office.next_installation(now).unwrap();
        assert_eq!(order.task, InstallTask::Install, "it removes nothing");
    }
}

#[test]
fn only_the_file_of_this_installation_is_removed_and_only_by_its_button() {
    let mut office = ready_office();
    let now = leave_half_of_antigravity(&mut office, InstallFailure::Cancelled);
    // Also after the user left and came back.
    office.prepare_programs(now);
    let check = [(SetupProgram::Antigravity, broken(file("C:/agy.exe")))];
    answer(&mut office, &check, now);
    let now = now + Duration::from_secs(1);
    office.replace_program(SetupProgram::Antigravity, now);
    assert_eq!(step(&office), IntroductionStep::Installation);
    let order = office.next_installation(now).unwrap();
    assert_eq!(order.task, InstallTask::Replace(file("C:/agy.exe")));

    let of_this_window = file("C:/agy.exe");
    let (size, date) = of_this_window.written.unwrap();
    let written_as = |written| ProgramFile {
        written,
        ..of_this_window.clone()
    };
    for another in [
        file("D:/agy.exe"),
        written_as(Some((size + 1, date))),
        written_as(Some((size, date + Duration::from_secs(1)))),
        written_as(None),
    ] {
        let mut office = ready_office();
        let now = leave_half_of_antigravity(&mut office, InstallFailure::Cancelled);
        office.check_setup_again();
        let another = [(SetupProgram::Antigravity, broken(another))];
        answer(&mut office, &another, now);
        let now = now + Duration::from_secs(1);
        assert_eq!(
            row(&office, SetupProgram::Antigravity).file_to_replace(),
            None
        );
        office.replace_program(SetupProgram::Antigravity, now);
        assert!(next(&mut office).is_none());
    }
}

/// It opens, so it is only a warning: the user can sign in, and nothing offers to remove it.
#[test]
fn a_version_that_nobody_can_read_is_only_a_warning() {
    let unknown = |account| SetupCheck::UnknownVersion { account };
    let program = SetupProgram::Claude;
    let mut office = ready_office();
    let now = install_all(&mut office);
    while let Some(order) = next(&mut office) {
        office.installation_ended(order.program, &ended(Ok(())));
        answer(&mut office, &[(program, unknown(Account::SignedOut))], now);
    }
    let claude = row(&office, program);
    assert_eq!(claude.install, InstallProgress::Installed);
    assert!(!claude.is_ready() && claude.file_to_replace().is_none());

    let now = now + Duration::from_secs(1);
    office.continue_introduction(now);
    assert_eq!(step(&office), IntroductionStep::SignIn);
    let now = now + Duration::from_secs(1);
    assert!(office.begin_sign_in(program, now).is_some());
    office.sign_in_ended(program, Ok(()));
    answer(&mut office, &[(program, unknown(Account::SignedIn))], now);
    assert_eq!(step(&office), IntroductionStep::End);
}

/// What is broken there later is of somebody else.
#[test]
fn the_file_is_forgotten_after_an_installation_that_worked() {
    let mut office = ready_office();
    let now = leave_half_of_antigravity(&mut office, InstallFailure::Cancelled);
    office.replace_program(SetupProgram::Antigravity, now);
    next(&mut office).unwrap();
    office.installation_ended(SetupProgram::Antigravity, &ended(Ok(())));
    answer(&mut office, &[], now);
    assert!(row(&office, SetupProgram::Antigravity).is_ready());

    office.check_setup_again();
    let check = [(SetupProgram::Antigravity, broken(file("C:/agy.exe")))];
    answer(&mut office, &check, now);
    let antigravity = row(&office, SetupProgram::Antigravity);
    assert!(antigravity.file_to_replace().is_none());
}

/// The installer said yes each time.
#[test]
fn what_is_there_after_an_installation_decides_how_it_ended() {
    let version = "2.0.0".to_owned();
    for (check, why) in [
        (
            broken(file("C:/claude.exe")),
            WhyNotInstalled::DoesNotAnswer,
        ),
        (SetupCheck::NoAnswerYet, WhyNotInstalled::NotSure),
        (SetupCheck::TooOld { version }, WhyNotInstalled::StillOld),
    ] {
        let mut office = ready_office();
        let now = install_all(&mut office);
        let order = next(&mut office).unwrap();
        office.installation_ended(order.program, &ended(Ok(())));
        answer(&mut office, &[(order.program, check)], now);
        let failed = InstallProgress::Failed(why);
        assert_eq!(row(&office, order.program).install, failed);
    }
}

#[test]
fn an_old_claude_is_updated_with_a_click_and_then_the_rest_is_offered() {
    let mut office = ready_office();
    let mut answers = everything_missing();
    let version = "2.0.0".to_owned();
    answers[0].1 = SetupCheck::TooOld { version };
    let now = at_the_programs(&mut office, &answers);
    office.update_program(SetupProgram::Git, now);
    assert!(!office.is_installing(), "only what is old");

    office.update_program(SetupProgram::Claude, now);
    assert_eq!(refusal(&mut office), Some(StartRefusal::Installing));
    let order = office.next_installation(now).unwrap();
    assert_eq!(order.task, InstallTask::Update);
    office.installation_ended(
        SetupProgram::Claude,
        &ended(Err(InstallFailure::NoInternet)),
    );
    answer(&mut office, &answers, now);
    let why = WhyNotInstalled::Installer(InstallFailure::NoInternet);
    assert_eq!(
        row(&office, SetupProgram::Claude).install,
        InstallProgress::Failed(why)
    );

    let now = now + Duration::from_secs(1);
    office.install_again(SetupProgram::Claude, now);
    let order = office.next_installation(now).unwrap();
    assert_eq!(order.task, InstallTask::Update);
    office.installation_ended(SetupProgram::Claude, &ended(Ok(())));
    answers.remove(0);
    answer(&mut office, &answers, now);

    let now = now + Duration::from_secs(1);
    office.continue_introduction(now);
    assert_eq!(step(&office), IntroductionStep::Programs);
    office.continue_introduction(now + Duration::from_secs(1));
    assert_eq!(step(&office), IntroductionStep::End, "without installing");
}

/// A slow computer is no reason to say that the program is ready, nor that it is broken.
#[test]
fn a_program_that_did_not_answer_yet_waits_with_the_accounts() {
    let mut office = ready_office();
    let slow = [(SetupProgram::Claude, SetupCheck::NoAnswerYet)];
    let now = at_the_programs(&mut office, &slow);
    assert!(!row(&office, SetupProgram::Claude).is_ready());
    office.continue_introduction(now);
    assert_eq!(step(&office), IntroductionStep::SignIn);
    let now = now + Duration::from_secs(1);
    assert!(office.begin_sign_in(SetupProgram::Claude, now).is_none());
    office.check_setup_again();
    answer(&mut office, &[], now);
    assert_eq!(step(&office), IntroductionStep::End);
}

#[test]
fn a_long_installation_says_it_and_goes_on() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    let order = office.next_installation(now).unwrap();
    let is_long = |office: &OfficeState, seconds| {
        let introduction = office.introduction().unwrap();
        introduction.is_taking_long(now + Duration::from_secs(seconds))
    };
    assert!(!is_long(&office, 299));
    assert!(is_long(&office, 300));
    assert!(office.is_installing());
    office.installation_ended(order.setup.program, &ended(Ok(())));
    assert!(!is_long(&office, 300));
}
