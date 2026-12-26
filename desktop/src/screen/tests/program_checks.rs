//! When the checks run, and which answers count. No program of the computer is started.

use std::sync::mpsc::{Sender, channel};

use botbullpen::agents::AgentKind;
use botbullpen::orchestration::SnapshotError;

use super::*;
use crate::office_state::{CheckState, ShownStatus};

/// A check that waits for the answer of the test, or for its cancel.
struct HeldCheck {
    kind: AgentKind,
    places: CheckedPlaces,
    answer: Sender<CheckStatus>,
    was_cancelled: Receiver<()>,
}

/// The checks of the agents wait for the test, and the others are ready at once.
fn held_agents() -> (CheckSource, Receiver<HeldCheck>) {
    let (began, checks) = channel();
    let began = Mutex::new(began);
    let agent = move |kind, places: &CheckedPlaces, cancel: &CancelToken| {
        let (answer, answers) = channel();
        let (tell_cancel, was_cancelled) = channel();
        let held = HeldCheck {
            kind,
            places: places.clone(),
            answer,
            was_cancelled,
        };
        // The test ended when nobody listens to any of the two.
        let _ = began.lock().unwrap().send(held);
        let status = loop {
            if cancel.is_cancelled() {
                let _ = tell_cancel.send(());
                break CheckStatus::Ready;
            }
            match answers.recv_timeout(Duration::from_millis(1)) {
                Ok(status) => break status,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break CheckStatus::Ready,
            }
        };
        AgentCheck {
            program: ProgramCheck {
                version: None,
                status,
            },
            quota: Vec::new(),
        }
    };
    let source = CheckSource {
        agent: Arc::new(agent),
        ..everything_ready()
    };
    (source, checks)
}

fn use_checks(window: &mut TestWindow, source: CheckSource) {
    let wakes = Arc::clone(&window.wakes);
    let wake: Wake = Arc::new(move || {
        wakes.fetch_add(1, Ordering::SeqCst);
    });
    let checks = ProgramChecks::new(source, window.office(), wake);
    window.app.insert_non_send(checks);
}

fn window_with(source: CheckSource) -> TestWindow {
    let mut window = TestWindow::new(0);
    use_checks(&mut window, source);
    window.frame();
    window
}

/// The one of Claude, whatever the order is.
fn next_of_claude(checks: &Receiver<HeldCheck>) -> HeldCheck {
    loop {
        let check = checks.recv_timeout(DEADLINE).unwrap();
        if check.kind == AgentKind::Claude {
            return check;
        }
    }
}

fn not_installed() -> CheckStatus {
    CheckStatus::Problem(AgentError::ProgramNotFound)
}

fn has_problem(window: &mut TestWindow) -> bool {
    matches!(
        window.office().agent_check(AgentKind::Claude),
        CheckState::Done(found) if matches!(found.status, ShownStatus::Problem(_))
    )
}

#[test]
fn everything_is_checked_when_the_window_opens() {
    let mut window = window_with(everything_ready());

    window.settle();

    let office = window.office();
    for kind in [AgentKind::Claude, AgentKind::Gemini] {
        assert!(matches!(
            office.agent_check(kind),
            CheckState::Done(found) if found.status == ShownStatus::Ready
        ));
    }
    assert!(matches!(office.git_check(), CheckState::Done(_)));
    assert!(matches!(
        office.project_check(),
        CheckState::Done(ShownStatus::Ready)
    ));
}

#[test]
fn a_new_check_cancels_the_one_before_and_ignores_its_answer() {
    let (source, checks) = held_agents();
    let mut window = window_with(source);
    let first = next_of_claude(&checks);
    assert!(matches!(
        window.office().agent_check(AgentKind::Claude),
        CheckState::Checking
    ));

    window.act(UserAction::CheckAgain);
    first.was_cancelled.recv_timeout(DEADLINE).unwrap();
    // The answer of the cancelled one says that everything is ready.
    let second = next_of_claude(&checks);
    second.answer.send(not_installed()).unwrap();
    window.run_until(has_problem);
}

#[test]
fn another_path_is_checked_only_after_the_user_stops_typing() {
    let (source, checks) = held_agents();
    let mut window = window_with(source);
    let first = next_of_claude(&checks);
    for path in ["C:/c", "C:/cl", "C:/claude.exe"] {
        window
            .office()
            .change_program_path(AgentKind::Claude, Some(path.into()));
        window.frame();
    }
    first.was_cancelled.recv_timeout(DEADLINE).unwrap();
    assert!(
        checks
            .try_iter()
            .all(|check| check.kind == AgentKind::Gemini)
    );

    // The alarm wakes it: nobody touches the window.
    window.run_until(|window| {
        matches!(
            window.office().agent_check(AgentKind::Claude),
            CheckState::Checking
        )
    });
    let second = next_of_claude(&checks);
    assert_eq!(second.places.program, Some("C:/claude.exe".into()));
}

#[test]
fn a_check_that_panics_leaves_the_result_unknown_and_stops_nothing() {
    let source = CheckSource {
        agent: Arc::new(|_, _, _| panic!("a check of the test")),
        git: Arc::new(|_, _| panic!("a check of the test")),
        folder: Arc::new(|_, _| panic!("a check of the test")),
    };
    let mut window = window_with(source);
    window.settle();

    assert!(matches!(
        window.office().git_check(),
        CheckState::Done(found) if matches!(found.status, ShownStatus::Unknown(_))
    ));
    window.start();
}

/// The folder of the project is the only thing that has to be looked at in the disk to know it.
#[test]
fn a_project_that_is_gone_is_told_after_the_window_opened() {
    let source = CheckSource {
        folder: Arc::new(|_, _| Err(SnapshotError::FolderNotReadable)),
        ..everything_ready()
    };
    let mut window = window_with(source);
    assert!(window.office().notice().is_none());

    window.run_until(|window| window.office().notice().is_some());

    assert!(window.office().project().is_some());
}
