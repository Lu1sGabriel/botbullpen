//! The programs that a run needs: nothing is installed without the click, one at a time, and never together with a run.

use botbullpen::agent_installation::{
    Account, InstallFailure, InstallationEnd, SetupCheck, SetupProgram, SignInFailure,
};

use super::*;

const LATER: u64 = 1_000;

fn installed(account: Account) -> SetupCheck {
    SetupCheck::Installed {
        version: Some("1.2.3".to_owned()),
        account,
    }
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
    }
}

fn row(office: &OfficeState, program: SetupProgram) -> &SetupRow {
    let rows = office.introduction().unwrap().rows();
    rows.iter().find(|row| row.program == program).unwrap()
}

fn step(office: &OfficeState) -> IntroductionStep {
    office.introduction().unwrap().step()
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
    assert!(office.next_installation().is_none(), "nobody looked yet");

    answer(&mut office, &everything_missing(), clock(2 * LATER));
    office.mark_program(SetupProgram::Git, false);
    office.mark_program(SetupProgram::Git, true);
    office.install_again(SetupProgram::Claude);
    office.check_setup_again();
    answer(&mut office, &everything_missing(), clock(2 * LATER));
    assert!(!office.is_installing());
    assert!(office.next_installation().is_none());

    office.install_marked_programs(clock(3 * LATER));
    assert!(office.next_installation().is_some());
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

#[test]
fn only_what_is_missing_and_marked_is_installed() {
    let mut office = ready_office();
    let mut answers = everything_missing();
    answers[0].1 = installed(Account::SignedOut);
    let now = at_the_programs(&mut office, &answers);
    office.mark_program(SetupProgram::Codex, false);
    office.install_marked_programs(now);

    let mut asked = Vec::new();
    while let Some(order) = office.next_installation() {
        asked.push(order.program);
        assert!(office.next_installation().is_none(), "one at a time");
        office.installation_ended(order.program, &ended(Ok(())));
        answer(&mut office, &[], now);
    }
    assert_eq!(asked, [SetupProgram::Antigravity, SetupProgram::Git]);
}

#[test]
fn two_clicks_install_once() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    let first = office.next_installation().unwrap();
    office.install_marked_programs(now + Duration::from_secs(2));
    office.install_again(first.program);
    assert!(office.next_installation().is_none());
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
    while let Some(order) = office.next_installation() {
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

    office.install_again(SetupProgram::Git);
    assert!(office.next_installation().is_none(), "it did not fail");
    office.install_again(SetupProgram::Claude);
    assert_eq!(
        office.next_installation().map(|order| order.program),
        Some(SetupProgram::Claude)
    );
}

/// The installer said yes, and the program is nowhere.
#[test]
fn the_word_of_the_installer_is_not_enough() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    let order = office.next_installation().unwrap();
    office.installation_ended(order.program, &ended(Ok(())));
    assert_eq!(
        row(&office, order.program).install,
        InstallProgress::Checking
    );
    assert!(office.next_installation().is_none(), "it is not sure yet");
    answer(&mut office, &everything_missing(), now);
    let failed = InstallProgress::Failed(WhyNotInstalled::NotFound);
    assert_eq!(row(&office, order.program).install, failed);
    assert!(office.next_installation().is_some(), "the next one");
}

/// The one that runs keeps its place until it really ended.
#[test]
fn a_cancel_empties_the_queue_and_waits_for_who_is_running() {
    let mut office = ready_office();
    install_all(&mut office);
    let order = office.next_installation().unwrap();
    office.cancel_installation();
    assert!(office.introduction().unwrap().is_cancelling());
    assert!(office.is_installing());
    assert!(office.next_installation().is_none());

    office.installation_ended(order.program, &ended(Err(InstallFailure::Cancelled)));
    assert!(!office.is_installing());
    assert!(!office.introduction().unwrap().is_cancelling());
    assert!(office.next_installation().is_none(), "the others too");
}

#[test]
fn a_run_and_an_installation_exclude_each_other() {
    let mut office = ready_office();
    let now = install_all(&mut office);
    assert_eq!(refusal(&mut office), Some(StartRefusal::Installing));
    let order = office.next_installation().unwrap();
    assert_eq!(refusal(&mut office), Some(StartRefusal::Installing));
    office.cancel_installation();
    office.installation_ended(order.program, &ended(Err(InstallFailure::Cancelled)));
    begin(&mut office);

    answer(&mut office, &everything_missing(), now);
    office.prepare_programs(now);
    answer(&mut office, &everything_missing(), now);
    let later = now + Duration::from_secs(2);
    office.install_marked_programs(later);
    office.install_again(order.program);
    assert!(office.next_installation().is_none());
    assert_eq!(
        office.install_refusal(),
        Some(InstallRefusal::AgentsAreWorking)
    );
    assert!(office.begin_sign_in(SetupProgram::Claude).is_none());
}

#[test]
fn closing_in_the_middle_asks_first_and_then_waits_for_the_end() {
    let clock = test_clock();
    let mut office = ready_office();
    assert_eq!(office.close_requested(), CloseAnswer::CloseNow);
    install_all(&mut office);
    let order = office.next_installation().unwrap();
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
        office.begin_sign_in(SetupProgram::Git).is_none(),
        "no account"
    );
    assert!(office.begin_sign_in(SetupProgram::Claude).is_some());
    assert!(
        office.begin_sign_in(SetupProgram::Codex).is_none(),
        "one window"
    );
    office.sign_in_ended(SetupProgram::Claude, Ok(()));
    answer(&mut office, &[], now);
    assert!(row(&office, SetupProgram::Claude).is_ready());
    assert_eq!(step(&office), IntroductionStep::SignIn, "Codex is missing");

    office.skip_sign_in(SetupProgram::Codex, now);
    assert_eq!(step(&office), IntroductionStep::End);
}

#[test]
fn a_login_window_closed_without_a_session_is_told() {
    let mut office = ready_office();
    let signed_out = [(SetupProgram::Claude, installed(Account::SignedOut))];
    let now = at_the_programs(&mut office, &signed_out);
    office.continue_introduction(now);
    office.begin_sign_in(SetupProgram::Claude).unwrap();
    office.sign_in_ended(SetupProgram::Claude, Ok(()));
    answer(&mut office, &signed_out, now);
    assert_eq!(
        row(&office, SetupProgram::Claude).sign_in,
        SignInProgress::ClosedWithoutSession
    );
    assert_eq!(step(&office), IntroductionStep::SignIn);

    office.begin_sign_in(SetupProgram::Claude).unwrap();
    office.sign_in_ended(SetupProgram::Claude, Err(SignInFailure::NoProgram));
    assert_eq!(
        row(&office, SetupProgram::Claude).sign_in,
        SignInProgress::DidNotOpen
    );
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
    let order = office.next_installation().unwrap();
    office.leave_introduction();
    office.installation_ended(order.program, &ended(Ok(())));
    answer(&mut office, &[], now);
    assert!(office.next_installation().is_some());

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
    while let Some(order) = office.next_installation() {
        office.installation_ended(order.program, &ended(Ok(())));
        answer(&mut office, &[], now);
    }
    assert!(matches!(
        office.agent_check(AgentKind::Claude),
        CheckState::NotChecked
    ));
}
