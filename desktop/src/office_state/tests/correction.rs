//! Correcting what was rejected, without losing the way back to it.

use botbullpen::orchestration::{AgentFailure, RecordError, ReviewFailure, RunFailure};

use super::*;
use crate::texts::REJECTED_WORK_IS_LEFT_OUT;

const CRITICISM: &str = "Revisor 1:\nFalta o teste.\nREPROVADO";

fn reject(office: &mut OfficeState, baseline: Baseline) {
    let evidence = evidence_with(vec![review(
        1,
        "Falta o teste.\nREPROVADO",
        Verdict::Rejected,
    )]);
    end_with(
        office,
        RunOutcome::Rejected(Unreviewed::default()),
        evidence,
        Some(baseline),
    );
}

fn rejected_office() -> (OfficeState, Baseline) {
    let baseline = new_baseline();
    let mut office = running_office();
    reject(&mut office, baseline.clone());
    (office, baseline)
}

struct Correction {
    original: String,
    criticism: String,
    baseline: Baseline,
}

fn correct(office: &mut OfficeState) -> Correction {
    office.prepare_correction();
    begin_correction(office)
}

fn begin_correction(office: &mut OfficeState) -> Correction {
    match begin(office).order {
        WorkOrder::Correction {
            original,
            criticism,
            baseline,
        } => Correction {
            original,
            criticism,
            baseline,
        },
        WorkOrder::New { .. } => panic!("it should be a correction"),
    }
}

fn is_new_request(office: &mut OfficeState) -> bool {
    matches!(begin(office).order, WorkOrder::New { .. })
}

#[test]
fn a_rejected_run_can_be_corrected() {
    let baseline = new_baseline();
    let mut office = ready_office_with(team_with(1, 3));
    assert!(!office.can_correct());
    begin(&mut office);
    assert!(!office.can_correct());
    let evidence = evidence_with(vec![
        review(1, "Falta o teste.\u{202e}", Verdict::Rejected),
        review(2, "Tudo certo.", Verdict::Approved),
        review(3, "Falta a validação.", Verdict::Rejected),
    ]);
    end_with(
        &mut office,
        RunOutcome::Rejected(Unreviewed::default()),
        evidence,
        Some(baseline.clone()),
    );
    assert!(office.can_correct());
    assert_eq!(office.request_under_correction(), None);

    office.prepare_correction();

    assert_eq!(office.request_under_correction(), Some(REQUEST));
    let criticism = "Revisor 1:\nFalta o teste.\\u{202e}\n\nRevisor 3:\nFalta a validação.";
    assert_eq!(office.request(), criticism);
    office.request_mut().unwrap().push_str("\nE o título.");
    // A second click does not throw away what the user wrote.
    office.prepare_correction();

    let order = begin_correction(&mut office);
    assert_eq!(order.original, REQUEST);
    assert_eq!(order.criticism, format!("{criticism}\nE o título."));
    assert!(is_same_baseline(&order.baseline, &baseline));
}

#[test]
fn an_empty_criticism_does_not_start() {
    let (mut office, _) = rejected_office();
    office.prepare_correction();
    write_request(&mut office, " ");

    assert_eq!(refusal(&mut office), Some(StartRefusal::EmptyRequest));
}

#[test]
fn the_second_correction_keeps_the_first_request() {
    let (mut office, first) = rejected_office();
    correct(&mut office);
    let second = new_baseline();
    let evidence = evidence_with(vec![review(1, "Ainda falta.", Verdict::Rejected)]);
    end_with(
        &mut office,
        RunOutcome::Rejected(Unreviewed::default()),
        evidence,
        Some(second.clone()),
    );

    let order = correct(&mut office);

    assert_eq!(order.original, REQUEST);
    assert_eq!(order.criticism, "Revisor 1:\nAinda falta.");
    assert!(is_same_baseline(&order.baseline, &second));
    assert!(!is_same_baseline(&order.baseline, &first));
}

#[test]
fn a_correction_without_a_verdict_can_be_tried_again() {
    let nothing = Unreviewed::default;
    let (mut office, baseline) = rejected_office();
    for outcome in [
        RunOutcome::Stopped,
        RunOutcome::Failed(RecordError::AnotherRun.into(), nothing()),
        RunOutcome::Failed(RunFailure::BaselineOfAnotherProject, nothing()),
        RunOutcome::Failed(
            RunFailure::StagedBeforeCorrection(vec!["a.rs".to_owned()]),
            nothing(),
        ),
        RunOutcome::Failed(RunFailure::EmptyPlan, nothing()),
        RunOutcome::ReviewDidNotHappen(ReviewFailure::MissingVerdict, nothing()),
        RunOutcome::NothingChanged(nothing()),
    ] {
        office.prepare_correction();
        write_request(&mut office, "Escrito pelo usuário.");
        begin_correction(&mut office);

        // The bridge gives no baseline when a program is not found.
        end(&mut office, outcome);

        assert!(office.can_correct());
        assert_eq!(office.request(), "");
        office.prepare_correction();
        assert_eq!(office.request(), "Escrito pelo usuário.");
        let order = begin_correction(&mut office);
        assert_eq!(order.original, REQUEST);
        assert!(is_same_baseline(&order.baseline, &baseline));
        end(&mut office, RunOutcome::Stopped);
    }
}

#[test]
fn a_correction_that_did_not_finish_says_that_the_rejected_work_stays() {
    let (mut office, _) = rejected_office();
    correct(&mut office);
    end(&mut office, RunOutcome::Stopped);

    let view = office.outcome_view().unwrap();
    assert_eq!(
        view.messages.last().unwrap().text(),
        "O trabalho reprovado continua no projeto."
    );
}

#[test]
fn an_approved_correction_ends_the_matter() {
    let (mut office, _) = rejected_office();
    correct(&mut office);
    end_with(
        &mut office,
        approved(),
        Evidence::default(),
        Some(new_baseline()),
    );

    assert!(!office.can_correct());
    write_request(&mut office, "Outro pedido.");
    assert_eq!(office.start_warning(), None);
    assert!(is_new_request(&mut office));
}

#[test]
fn only_a_rejection_makes_a_first_run_correctable() {
    let baseline = new_baseline();
    let nothing = Unreviewed::default;
    for outcome in [
        approved(),
        RunOutcome::Stopped,
        RunOutcome::NothingChanged(nothing()),
        RunOutcome::Failed(RunFailure::EmptyPlan, nothing()),
        RunOutcome::ReviewDidNotHappen(ReviewFailure::MissingVerdict, nothing()),
    ] {
        let mut office = running_office();
        end_with(
            &mut office,
            outcome,
            Evidence::default(),
            Some(baseline.clone()),
        );
        assert!(!office.can_correct());
        office.prepare_correction();
        assert_eq!(office.request_under_correction(), None);
    }
}

#[test]
fn a_new_request_over_rejected_work_is_warned() {
    let (mut office, _) = rejected_office();
    // There is no new request yet.
    assert_eq!(office.start_warning(), None);

    write_request(&mut office, "Outro pedido.");
    assert_eq!(office.start_warning(), Some(REJECTED_WORK_IS_LEFT_OUT));
    assert_eq!(
        REJECTED_WORK_IS_LEFT_OUT,
        "O trabalho reprovado antes não entra na revisão deste pedido. Confira se ele ainda está no \
         projeto."
    );
    office.prepare_correction();
    assert_eq!(office.start_warning(), None);
    office.cancel_correction();
    assert_eq!(office.request(), "Outro pedido.");

    assert!(is_new_request(&mut office));
    end_with(
        &mut office,
        approved(),
        Evidence::default(),
        Some(new_baseline()),
    );

    // The approval does not cover the rejected work, and says so.
    let view = office.outcome_view().unwrap();
    assert!(
        view.messages
            .iter()
            .any(|message| message.text() == REJECTED_WORK_IS_LEFT_OUT)
    );
}

#[test]
fn another_project_or_a_new_request_drops_the_baseline() {
    let (mut office, _) = rejected_office();
    office.choose_project(PathBuf::from(PROJECT));
    assert!(office.can_correct());
    write_request(&mut office, "Rascunho.");
    office.prepare_correction();
    office.choose_project(PathBuf::from("C:/projects/other"));
    assert!(!office.can_correct());
    // The criticism is about the other project.
    assert_eq!(office.request(), "Rascunho.");
    assert_eq!(office.request_under_correction(), None);
    office.choose_project(PathBuf::from(PROJECT));
    assert!(!office.can_correct());

    let (mut office, _) = rejected_office();
    write_request(&mut office, "Outro pedido.");
    begin(&mut office);
    send_started(&mut office, ORCHESTRATOR);
    end(&mut office, RunOutcome::Stopped);
    assert!(!office.can_correct());
}

/// Nothing was done for the new request, and the next one would take the rejected work for the user's.
#[test]
fn a_new_request_that_never_began_keeps_the_rejected_work() {
    let (mut office, baseline) = rejected_office();
    write_request(&mut office, "Outro pedido.");
    begin(&mut office);
    office.start_failed(Message {
        text: "o sistema recusou.".to_owned(),
        quote: None,
    });
    assert!(office.can_correct());
    assert_eq!(office.start_warning(), Some(REJECTED_WORK_IS_LEFT_OUT));

    begin(&mut office);
    assert!(!office.can_correct());
    end(
        &mut office,
        RunOutcome::Failed(RecordError::AnotherRun.into(), Unreviewed::default()),
    );

    assert_eq!(office.start_warning(), Some(REJECTED_WORK_IS_LEFT_OUT));
    let order = correct(&mut office);
    assert_eq!(order.original, REQUEST);
    assert_eq!(order.criticism, CRITICISM);
    assert!(is_same_baseline(&order.baseline, &baseline));
}

/// The first snapshot was already taken, and it does not matter: no agent touched the rejected work.
#[test]
fn a_new_request_stopped_before_any_agent_keeps_the_rejected_work() {
    let (mut office, baseline) = rejected_office();
    write_request(&mut office, "Outro pedido.");
    begin(&mut office);
    let _cancel = office.stop(Instant::now());
    end_with(
        &mut office,
        RunOutcome::Stopped,
        Evidence::default(),
        Some(new_baseline()),
    );

    let order = correct(&mut office);

    assert_eq!(order.original, REQUEST);
    assert!(is_same_baseline(&order.baseline, &baseline));
}

#[test]
fn a_correction_that_could_not_begin_is_still_prepared() {
    let (mut office, _) = rejected_office();
    correct(&mut office);

    office.start_failed(Message {
        text: "o sistema recusou.".to_owned(),
        quote: None,
    });

    assert_eq!(office.request(), CRITICISM);
    assert_eq!(office.request_under_correction(), Some(REQUEST));
    assert_eq!(begin_correction(&mut office).original, REQUEST);
}

#[test]
fn a_correction_cannot_be_prepared_during_a_run() {
    let (mut office, _) = rejected_office();
    correct(&mut office);
    assert!(!office.can_correct());
    let before = office.request().to_owned();

    office.prepare_correction();
    office.cancel_correction();

    assert_eq!(office.request(), before);
    assert_eq!(office.request_under_correction(), Some(REQUEST));
}

fn result_warns(office: &OfficeState) -> bool {
    let view = office.outcome_view().expect("the run ended");
    view.messages
        .iter()
        .any(|message| message.text() == REJECTED_WORK_IS_LEFT_OUT)
}

/// Starts what is in the bar, and lets an agent work on it.
fn begin_and_work(office: &mut OfficeState) {
    begin(office);
    send_started(office, ORCHESTRATOR);
}

fn begin_new_and_work(office: &mut OfficeState, request: &str) {
    write_request(office, request);
    begin_and_work(office);
}

fn approve(office: &mut OfficeState) {
    let baseline = Some(new_baseline());
    end_with(office, approved(), Evidence::default(), baseline);
}

/// Both adapters tell `Failed` without `Started` when the program does not get ready.
#[test]
fn an_agent_that_failed_before_the_start_did_not_touch_the_rejected_work() {
    let (mut office, baseline) = rejected_office();
    write_request(&mut office, "Outro pedido.");
    begin(&mut office);
    let error = AgentError::NotReadyInTime;
    send(&mut office, ORCHESTRATOR, AgentEvent::Quota(Vec::new()));
    send(&mut office, ORCHESTRATOR, AgentEvent::Failed(error.clone()));
    let failure = AgentFailure {
        role: ORCHESTRATOR,
        error,
    };
    end_with(
        &mut office,
        RunOutcome::Failed(failure.into(), Unreviewed::default()),
        Evidence::default(),
        Some(new_baseline()),
    );

    assert_eq!(office.start_warning(), Some(REJECTED_WORK_IS_LEFT_OUT));
    assert!(office.can_correct());
    assert!(is_same_baseline(&correct(&mut office).baseline, &baseline));
}

/// The way that the reviewer of this code found: A rejected, B over it rejected, B corrected and approved.
#[test]
fn the_approval_of_a_later_request_does_not_cover_the_first_rejected_work() {
    let (mut office, _) = rejected_office();
    begin_new_and_work(&mut office, "B");
    reject(&mut office, new_baseline());
    assert!(result_warns(&office));

    office.prepare_correction();
    assert_eq!(office.start_warning(), Some(REJECTED_WORK_IS_LEFT_OUT));
    begin_and_work(&mut office);
    approve(&mut office);
    assert!(result_warns(&office));

    // Nothing can cover the work of A anymore, so every later request has it.
    for request in ["C", "D"] {
        write_request(&mut office, request);
        assert_eq!(office.start_warning(), Some(REJECTED_WORK_IS_LEFT_OUT));
        begin_and_work(&mut office);
        approve(&mut office);
        assert!(result_warns(&office));
    }

    office.choose_project(PathBuf::from("C:/projects/other"));
    office.accept_notice();
    write_request(&mut office, "E");
    assert_eq!(office.start_warning(), None);
}

#[test]
fn the_warning_outlives_the_baseline_whatever_the_second_request_became() {
    let nothing = Unreviewed::default;
    for outcome in [
        approved(),
        RunOutcome::Stopped,
        RunOutcome::NothingChanged(nothing()),
        RunOutcome::Failed(RunFailure::EmptyPlan, nothing()),
        RunOutcome::ReviewDidNotHappen(ReviewFailure::MissingVerdict, nothing()),
    ] {
        let (mut office, _) = rejected_office();
        begin_new_and_work(&mut office, "B");
        let baseline = Some(new_baseline());
        end_with(&mut office, outcome, Evidence::default(), baseline);
        assert!(result_warns(&office));
        assert!(!office.can_correct());

        write_request(&mut office, "C");
        assert_eq!(office.start_warning(), Some(REJECTED_WORK_IS_LEFT_OUT));
        begin_and_work(&mut office);
        approve(&mut office);
        assert!(result_warns(&office));
    }
}

/// A second request that no agent began leaves everything as it was, so the correction covers all of it.
#[test]
fn an_approved_correction_covers_the_work_that_a_failed_start_left_alone() {
    let (mut office, _) = rejected_office();
    write_request(&mut office, "B");
    begin(&mut office);
    end(&mut office, RunOutcome::Stopped);

    office.prepare_correction();
    assert_eq!(office.start_warning(), None);
    begin_and_work(&mut office);
    approve(&mut office);
    assert!(!result_warns(&office));

    write_request(&mut office, "C");
    assert_eq!(office.start_warning(), None);
}

#[test]
fn a_correction_of_the_only_rejected_work_is_not_warned() {
    let (mut office, _) = rejected_office();
    for outcome in [
        RunOutcome::Stopped,
        RunOutcome::NothingChanged(Unreviewed::default()),
    ] {
        office.prepare_correction();
        assert_eq!(office.start_warning(), None);
        begin_and_work(&mut office);
        end(&mut office, outcome);
        assert!(!result_warns(&office));

        write_request(&mut office, "B");
        assert_eq!(office.start_warning(), Some(REJECTED_WORK_IS_LEFT_OUT));
    }
}
