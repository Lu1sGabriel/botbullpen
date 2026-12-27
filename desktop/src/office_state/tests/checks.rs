//! The checks of the programs and of the project, which arrive when they are ready.

use botbullpen::agents::{AgentKind, QuotaWindow, WindowKind};
use botbullpen::orchestration::SnapshotError;
use botbullpen::program_check::{AgentCheck, CheckStatus, ProgramCheck};

use super::*;

fn program(status: CheckStatus) -> ProgramCheck {
    ProgramCheck {
        version: None,
        status,
    }
}

fn agent(status: CheckStatus) -> AgentCheck {
    AgentCheck {
        program: program(status),
        quota: Vec::new(),
    }
}

fn not_installed() -> CheckStatus {
    CheckStatus::Problem(AgentError::ProgramNotFound)
}

fn check_agent(office: &mut OfficeState, kind: AgentKind, status: CheckStatus) {
    let order = office.begin_agent_check(kind);
    office.agent_checked(kind, &order, agent(status));
}

#[test]
fn a_program_with_a_problem_refuses_only_the_team_that_needs_it() {
    let mut office = ready_office();
    check_agent(&mut office, AgentKind::Gemini, not_installed());
    assert_eq!(
        refusal(&mut office),
        Some(StartRefusal::ProgramWithProblem(AgentKind::Gemini))
    );

    let claude = office.assignment_of(IMPLEMENTER).unwrap().clone();
    office.change_role(REVIEWER, claude);
    begin(&mut office);
}

#[test]
fn only_a_certain_problem_refuses() {
    let mut office = ready_office();
    // Nothing was checked yet, or it is being checked, or nobody could tell.
    let _order = office.begin_agent_check(AgentKind::Claude);
    let _order = office.begin_git_check();
    let _order = office.begin_project_check();
    begin(&mut office);
    end(&mut office, RunOutcome::Stopped);

    let unknown = || CheckStatus::Unknown(AgentError::NotReadyInTime);
    check_agent(&mut office, AgentKind::Claude, unknown());
    let order = office.begin_git_check();
    office.git_checked(&order, program(unknown()));
    let order = office.begin_project_check();
    let git_failed = SnapshotError::GitFailed {
        detail: "words".to_owned(),
    };
    office.project_checked(&order, Err(git_failed));
    begin(&mut office);
}

#[test]
fn git_and_the_folder_with_a_problem_refuse_every_team() {
    let mut office = ready_office();
    let order = office.begin_git_check();
    office.git_checked(&order, program(not_installed()));
    assert_eq!(refusal(&mut office), Some(StartRefusal::GitWithProblem));

    let mut office = ready_office();
    let order = office.begin_project_check();
    office.project_checked(&order, Err(SnapshotError::NotAGitRepository));
    let refusal = refusal(&mut office).unwrap();
    assert!(matches!(refusal, StartRefusal::ProjectWithProblem(_)));
    assert_eq!(
        crate::texts::start_refusal(&refusal).text(),
        "O projeto não serve: a pasta não está em um repositório Git. Corrija a pasta e escolha-a de \
         novo."
    );
}

/// The user signed in and checked again, and only then the first answer arrived.
#[test]
fn an_older_check_does_not_replace_a_newer_one() {
    let mut office = ready_office();
    let first = office.begin_agent_check(AgentKind::Claude);
    let second = office.begin_agent_check(AgentKind::Claude);

    office.agent_checked(AgentKind::Claude, &second, agent(CheckStatus::Ready));
    office.agent_checked(AgentKind::Claude, &first, agent(not_installed()));

    assert!(matches!(
        office.agent_check(AgentKind::Claude),
        CheckState::Done(check) if check.status == ShownStatus::Ready
    ));
    begin(&mut office);
}

#[test]
fn a_check_of_an_older_path_or_project_is_dropped() {
    let mut office = ready_office();
    let of_old_path = office.begin_agent_check(AgentKind::Claude);
    office.change_program_path(AgentKind::Claude, Some("C:/new/claude.exe".into()));
    office.agent_checked(AgentKind::Claude, &of_old_path, agent(not_installed()));
    assert!(matches!(
        office.agent_check(AgentKind::Claude),
        CheckState::NotChecked
    ));

    let of_agent = office.begin_agent_check(AgentKind::Claude);
    assert_eq!(of_agent.program, Some(PathBuf::from("C:/new/claude.exe")));
    assert_eq!(of_agent.project, Some(PathBuf::from(PROJECT)));
    let of_git = office.begin_git_check();
    let of_project = office.begin_project_check();
    office.choose_project(PathBuf::from("C:/projects/other"));
    office.agent_checked(AgentKind::Claude, &of_agent, agent(not_installed()));
    office.git_checked(&of_git, program(not_installed()));
    office.project_checked(&of_project, Err(SnapshotError::NotAGitRepository));

    assert_eq!(refusal(&mut office), Some(StartRefusal::NeedsNotice));
    assert!(matches!(office.git_check(), CheckState::NotChecked));
    assert!(matches!(office.project_check(), CheckState::NotChecked));
}

#[test]
fn a_new_check_forgets_the_problem() {
    let mut office = ready_office();
    check_agent(&mut office, AgentKind::Claude, not_installed());
    assert!(refusal(&mut office).is_some());

    // The user may have installed it since then, or taken it out of the project.
    office.choose_project(PathBuf::from(PROJECT));
    assert!(matches!(
        office.agent_check(AgentKind::Claude),
        CheckState::NotChecked
    ));

    let _order = office.begin_agent_check(AgentKind::Claude);
    assert!(matches!(
        office.agent_check(AgentKind::Claude),
        CheckState::Checking
    ));
    begin(&mut office);
}

#[test]
fn the_newest_limits_of_an_agent_are_kept() {
    let window = |kind, used_percent| QuotaWindow {
        kind,
        used_percent,
        resets_at: None,
    };
    let mut office = ready_office();
    let order = office.begin_agent_check(AgentKind::Claude);
    let check = AgentCheck {
        quota: vec![
            window(WindowKind::FiveHour, 10),
            window(WindowKind::Weekly, 20),
        ],
        ..agent(CheckStatus::Ready)
    };
    office.agent_checked(AgentKind::Claude, &order, check);
    begin(&mut office);

    let told = AgentEvent::Quota(vec![window(WindowKind::FiveHour, 30)]);
    send(&mut office, IMPLEMENTER, told);

    assert_eq!(
        office.limits_of(AgentKind::Claude),
        [
            window(WindowKind::FiveHour, 30),
            window(WindowKind::Weekly, 20)
        ]
    );
    assert_eq!(office.limits_of(AgentKind::Gemini), []);
}

#[test]
fn a_repaired_folder_is_accepted_when_it_is_chosen_again() {
    let mut office = ready_office();
    let order = office.begin_project_check();
    office.project_checked(&order, Err(SnapshotError::NotAGitRepository));
    assert!(refusal(&mut office).is_some());

    office.choose_project(PathBuf::from(PROJECT));

    begin(&mut office);
}

/// The folder was never the problem.
#[test]
fn a_git_that_was_installed_ends_the_refusal_of_the_folder() {
    let mut office = ready_office();
    let order = office.begin_project_check();
    office.project_checked(&order, Err(SnapshotError::GitNotFound));
    assert_eq!(refusal(&mut office), Some(StartRefusal::GitWithProblem));
    let order = office.begin_git_check();
    office.git_checked(&order, program(not_installed()));
    assert_eq!(refusal(&mut office), Some(StartRefusal::GitWithProblem));

    let order = office.begin_git_check();
    office.git_checked(&order, program(CheckStatus::Ready));

    begin(&mut office);
}

#[test]
fn a_check_that_told_no_limits_keeps_the_known_ones() {
    let window = QuotaWindow {
        kind: WindowKind::Weekly,
        used_percent: 20,
        resets_at: None,
    };
    let mut office = ready_office();
    let order = office.begin_agent_check(AgentKind::Claude);
    let check = AgentCheck {
        quota: vec![window.clone()],
        ..agent(CheckStatus::Ready)
    };
    office.agent_checked(AgentKind::Claude, &order, check);

    let unknown = CheckStatus::Unknown(AgentError::NotReadyInTime);
    check_agent(&mut office, AgentKind::Claude, unknown);

    assert_eq!(office.limits_of(AgentKind::Claude), [window]);
}

#[test]
fn what_a_check_found_is_clean() {
    let mut office = ready_office();
    let order = office.begin_agent_check(AgentKind::Claude);
    let check = AgentCheck {
        program: ProgramCheck {
            version: Some("2.1\u{202e}".to_owned()),
            status: CheckStatus::Unknown(AgentError::ExitedWithError("boom\u{0}".to_owned())),
        },
        quota: Vec::new(),
    };
    office.agent_checked(AgentKind::Claude, &order, check);
    let order = office.begin_project_check();
    let path = "а.txt".to_owned();
    office.project_checked(&order, Err(SnapshotError::NotReadable { path }));

    let CheckState::Done(found) = office.agent_check(AgentKind::Claude) else {
        panic!("the check ended");
    };
    assert_eq!(found.version.as_ref().unwrap().as_str(), "2.1\\u{202e}");
    assert!(matches!(
        &found.status,
        ShownStatus::Unknown(reason) if joined(reason).ends_with("| boom\\u{0}")
    ));
    assert!(matches!(
        office.project_check(),
        CheckState::Done(ShownStatus::Unknown(reason)) if joined(reason).ends_with("| \\u{430}.txt")
    ));
}

/// The name of a folder and of a model come from outside, too.
#[test]
fn a_refusal_in_a_log_has_only_its_name() {
    let mut team = RunSettings::default();
    team.implementers[0].model = Some("--secret".to_owned());
    let mut office = ready_office_with(team);

    let refusal = refusal(&mut office).unwrap();

    assert_eq!(format!("{refusal:?}"), "InvalidTeam");
}

#[test]
fn the_folders_have_a_text_to_draw() {
    let mut office = ready_office();
    office.choose_project(PathBuf::from("C:/а"));
    office.accept_notice();
    begin(&mut office);
    let folder = PathBuf::from("C:/а/runs");
    office.receive(BridgeEvent::Run(RunEvent::RecordCreated(folder.clone())));

    assert_eq!(office.project(), Some(Path::new("C:/а")));
    assert_eq!(office.project_text().unwrap().as_str(), "C:/\\u{430}");
    assert_eq!(office.record_folder(), Some(folder.as_path()));
    assert_eq!(
        office.record_folder_text().unwrap().as_str(),
        "C:/\\u{430}/runs"
    );
}

#[test]
fn a_problem_comes_with_what_to_do() {
    let old = || AgentError::UnsupportedVersion {
        found: Some("2.1.1".to_owned()),
        minimum: "2.1.295",
    };
    for (status, expected) in [
        (not_installed(), Some(WhatToDo::Install)),
        (CheckStatus::Problem(old()), Some(WhatToDo::Update)),
        (
            CheckStatus::Problem(AgentError::LoginRequired),
            Some(WhatToDo::SignIn),
        ),
        (
            CheckStatus::Problem(AgentError::SandboxNotReady),
            Some(WhatToDo::SetUpTheSandbox),
        ),
        (CheckStatus::Ready, None),
        (CheckStatus::Unknown(AgentError::NotReadyInTime), None),
    ] {
        let mut office = ready_office();
        check_agent(&mut office, AgentKind::Claude, status);
        let CheckState::Done(found) = office.agent_check(AgentKind::Claude) else {
            panic!("the check ended");
        };
        assert_eq!(found.what_to_do, expected);
    }
}

/// The program may be installed in another place, so installing it again would change nothing.
#[test]
fn a_path_of_the_settings_without_a_program_has_to_be_corrected() {
    let mut office = ready_office();
    office.change_program_path(AgentKind::Claude, Some("C:/gone/claude.exe".into()));
    check_agent(&mut office, AgentKind::Claude, not_installed());

    let CheckState::Done(found) = office.agent_check(AgentKind::Claude) else {
        panic!("the check ended");
    };
    assert_eq!(found.what_to_do, Some(WhatToDo::CorrectThePath));
}

/// Git is not an agent, and its problem has its own words.
#[test]
fn a_git_that_is_missing_is_called_by_its_name() {
    let mut office = ready_office();
    let order = office.begin_git_check();
    office.git_checked(&order, program(not_installed()));

    let CheckState::Done(found) = office.git_check() else {
        panic!("the check ended");
    };
    assert!(matches!(
        &found.status,
        ShownStatus::Problem(reason) if reason.text().starts_with("o Git não foi encontrado")
    ));
    assert_eq!(found.what_to_do, Some(WhatToDo::Install));
}
