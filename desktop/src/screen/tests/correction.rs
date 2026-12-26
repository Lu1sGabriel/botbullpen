//! "Mandar corrigir" in the whole screen: the user reads and edits what goes to the agents, and only "Começar" sends it.

use bevy_egui::egui::vec2;
use botbullpen::orchestration::{Evidence, RunFailure, RunOutcome, Unreviewed, Verdict};

use super::result_panel::{REQUEST, evidence, review, start_a_run, started};
use super::*;
use crate::office_state::StartOrder;
use crate::office_state::tests::new_baseline;
use crate::screen::drawn_screen::LEAST_WINDOW;

const CRITICISM: &str = "Tests are missing.";

fn rejected() -> DrawnWindow {
    let mut window = started();
    reject(&mut window, CRITICISM);
    window
}

pub(super) fn reject(window: &mut DrawnWindow, criticism: &str) {
    let evidence = Evidence {
        reviews: vec![review(
            1,
            &format!("{criticism}\nREPROVADO"),
            Verdict::Rejected,
        )],
        ..evidence()
    };
    let outcome = RunOutcome::Rejected(Unreviewed::default());
    window.end(outcome, evidence, Some(new_baseline()));
}

fn preparing() -> DrawnWindow {
    let mut window = rejected();
    window.click(texts::CORRECT);
    window.settle();
    window
}

#[test]
fn the_first_request_the_criticism_and_the_notice_are_in_the_bar() {
    let window = preparing();
    for words in [
        texts::FIRST_REQUEST,
        REQUEST,
        texts::WHAT_TO_CORRECT,
        "Revisor 1:",
        texts::EDITS_ARE_ALSO_IN_THE_DIFF,
        texts::GIVE_UP_CORRECTION,
        texts::CORRECTION_IS_IN_THE_BAR,
        texts::outcome_title(OutcomeKind::Rejected),
    ] {
        assert!(window.sees_text(words), "{words}");
    }
    assert!(!window.sees_text(texts::CORRECT));
}

/// It is one click away from the text that the user probably wants to change.
#[test]
fn the_focus_goes_to_what_has_to_be_corrected() {
    let mut window = preparing();
    window.frame(vec![Event::Text("Also the title. ".to_owned())]);
    let request = window.window.office().request().to_owned();
    assert!(request.contains("Also the title."), "{request}");
    assert_eq!(
        window.window.office().request_under_correction(),
        Some(REQUEST)
    );
}

/// The first request can be read and copied, and nothing that the user types changes it.
#[test]
fn the_first_request_cannot_be_edited() {
    let mut window = preparing();
    window.click(REQUEST);
    window.frame(vec![Event::Text("x".to_owned())]);
    let office = window.window.office();
    assert_eq!(office.request_under_correction(), Some(REQUEST));
}

#[test]
fn nothing_starts_before_the_click_on_start() {
    let mut window = preparing();
    assert!(!window.window.office().is_running());
    window.click(texts::GIVE_UP_CORRECTION);
    window.settle();
    assert_eq!(window.window.office().request_under_correction(), None);
    assert!(!window.sees_text(texts::FIRST_REQUEST));
    assert!(window.sees_text(texts::CORRECT));
}

#[test]
fn only_rejected_work_can_be_corrected() {
    for outcome in [
        RunOutcome::Approved(Unreviewed::default()),
        RunOutcome::NothingChanged(Unreviewed::default()),
        RunOutcome::Stopped,
        RunOutcome::Failed(RunFailure::EmptyPlan, Unreviewed::default()),
    ] {
        let mut window = started();
        window.end(outcome, evidence(), Some(new_baseline()));
        assert!(!window.sees_text(texts::CORRECT));
    }
}

/// A long criticism scrolls in its place, and the result above it stays.
#[test]
fn a_long_criticism_and_a_long_request_leave_the_result_on_the_screen() {
    for zoom in [1.0, 1.2] {
        let mut window = started();
        window.screen.zoom(zoom);
        reject(&mut window, &"One more thing is wrong.\n".repeat(200));
        window.click(texts::CORRECT);
        window.settle();
        // Some lines of it can be read at once.
        let criticism = window.drawn.place_of("Revisor 1:").unwrap();
        assert!(criticism.height() > 75.0, "{zoom}: {criticism}");
        let bar = window.place_of(texts::FIRST_REQUEST);
        assert!(bar.y > 0.45 * LEAST_WINDOW.y / zoom, "{zoom}: {bar}");
        for words in [
            texts::outcome_title(OutcomeKind::Rejected),
            texts::START,
            texts::GIVE_UP_CORRECTION,
            texts::EDITS_ARE_ALSO_IN_THE_DIFF,
        ] {
            assert!(window.sees_text(words), "{zoom}: {words}");
        }
    }
}

/// Each refusal of a correction has its reason in the panel, with what to do, and the correction can be tried again.
#[test]
fn a_refused_correction_tells_what_to_do() {
    for (failure, what_to_do) in [
        (
            RunFailure::StagedBeforeCorrection(vec!["a.rs".to_owned()]),
            "git restore --staged",
        ),
        (RunFailure::BaselineOfAnotherProject, "Faça um pedido novo"),
    ] {
        let mut window = preparing();
        window.screen.window = vec2(1280.0, 800.0);
        let order: Result<StartOrder, _> = window.window.office().start();
        assert!(order.is_ok());
        window.settle();
        assert!(!window.sees_text(texts::FIRST_REQUEST));
        let outcome = RunOutcome::Failed(failure, Unreviewed::default());
        window.end(outcome, Evidence::default(), None);
        assert!(window.sees_text(what_to_do), "{what_to_do}");
    }
}

/// The bar of a run of a correction is the one of any run: the card of a request has all of its height.
#[test]
fn during_a_correction_the_bar_is_as_low_as_in_any_run() {
    let mut window = started();
    let top = window.place_of(texts::REQUEST_IS_LOCKED).y;
    reject(&mut window, &"One more thing is wrong.\n".repeat(200));
    window.click(texts::CORRECT);
    assert!(window.window.office().start().is_ok());
    window.settle();
    assert!((window.place_of(texts::REQUEST_IS_LOCKED).y - top).abs() < 1.0);
    assert!(!window.sees_text(texts::GIVE_UP_CORRECTION));

    let mut again = started();
    again.end(RunOutcome::Stopped, Evidence::default(), None);
    start_a_run(again.window.office());
    again.settle();
    assert!((again.place_of(texts::REQUEST_IS_LOCKED).y - top).abs() < 1.0);
}

/// Another project takes the correction away, so the user is asked first, and only then.
#[test]
fn another_project_asks_before_the_rejected_work_is_left() {
    let another = TestFolder::new();
    let project = another.path().to_owned();
    let is_chosen = |window: &mut DrawnWindow| window.window.office().project() == Some(&project);
    let mut window = rejected();
    let choose = |window: &mut DrawnWindow| {
        window
            .window
            .act(UserAction::ChooseProject(project.clone()));
        window
            .window
            .run_until(|window| window.dialog() == Some(Dialog::LeaveRejectedWork));
        window.settle();
        assert!(window.sees_text(texts::LEAVE_REJECTED_WORK_EXPLAINED));
    };
    choose(&mut window);
    window.click(texts::KEEP_PROJECT);
    assert_eq!(window.window.dialog(), None);
    assert!(!is_chosen(&mut window) && window.window.office().can_correct());

    choose(&mut window);
    window.click(texts::CHANGE_PROJECT);
    assert_eq!(window.window.dialog(), None);
    assert!(is_chosen(&mut window) && !window.window.office().can_correct());

    // Nothing is left to lose.
    let third = TestFolder::new();
    window
        .window
        .act(UserAction::ChooseProject(third.path().to_owned()));
    window
        .window
        .run_until(|window| window.office().project() == Some(third.path()));
    assert_eq!(window.window.dialog(), None);
}
