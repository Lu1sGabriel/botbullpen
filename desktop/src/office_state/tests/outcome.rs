//! What the screen tells about the end of a run.

use botbullpen::agents::AgentKind;
use botbullpen::orchestration::{
    AgentFailure, RecordError, ReviewFailure, RunFailure, SnapshotError,
};

use super::*;

fn view_of(outcome: RunOutcome) -> Vec<String> {
    let mut office = running_office();
    send_started(&mut office, IMPLEMENTER);
    end(&mut office, outcome);
    outcome_messages(&office)
}

fn outcome_messages(office: &OfficeState) -> Vec<String> {
    let view = office.outcome_view().expect("the run ended");
    view.messages.iter().map(joined).collect()
}

fn unfinished_outcomes() -> [(RunOutcome, OutcomeKind); 5] {
    let nothing = Unreviewed::default;
    [
        (RunOutcome::Stopped, OutcomeKind::Stopped),
        (
            RunOutcome::Failed(RunFailure::EmptyPlan, nothing()),
            OutcomeKind::Failed,
        ),
        (
            RunOutcome::Failed(RecordError::AnotherRun.into(), nothing()),
            OutcomeKind::Failed,
        ),
        (
            RunOutcome::ReviewDidNotHappen(ReviewFailure::MissingVerdict, nothing()),
            OutcomeKind::NotReviewed,
        ),
        (
            RunOutcome::ReviewDidNotHappen(ReviewFailure::ReviewerChangedFiles, nothing()),
            OutcomeKind::NotReviewed,
        ),
    ]
}

#[test]
fn every_outcome_comes_with_what_nobody_reviewed() {
    for (outcome, kind) in [
        (
            RunOutcome::Approved(unreviewed_items()),
            OutcomeKind::Approved,
        ),
        (
            RunOutcome::Rejected(unreviewed_items()),
            OutcomeKind::Rejected,
        ),
        (
            RunOutcome::NothingChanged(unreviewed_items()),
            OutcomeKind::NothingChanged,
        ),
        (
            RunOutcome::Failed(RunFailure::EmptyPlan, unreviewed_items()),
            OutcomeKind::Failed,
        ),
        (
            RunOutcome::ReviewDidNotHappen(ReviewFailure::MissingVerdict, unreviewed_items()),
            OutcomeKind::NotReviewed,
        ),
    ] {
        let mut office = running_office();
        end(&mut office, outcome);

        let view = office.outcome_view().unwrap();
        assert_eq!(view.kind, kind);
        let not_shown: Vec<_> = view.not_shown.iter().map(joined).collect();
        assert_eq!(not_shown, ["arquivo binário | logo\\u{202e}.png"]);
        let git_changes: Vec<_> = view.git_changes.iter().map(joined).collect();
        assert_eq!(
            git_changes,
            ["configuração que pode rodar comandos ou mudar o push: | core.hooksPath"]
        );
    }
}

#[test]
fn an_unfinished_run_never_suggests_an_approval() {
    for (outcome, kind) in unfinished_outcomes() {
        let mut office = running_office();
        send_started(&mut office, IMPLEMENTER);
        let evidence = evidence_with(vec![review(1, "APROVADO", Verdict::Approved)]);
        end_with(&mut office, outcome, evidence, None);

        assert_eq!(office.outcome_view().unwrap().kind, kind);
        let title = crate::texts::outcome_title(kind).to_owned();
        for text in outcome_messages(&office).into_iter().chain([title]) {
            assert!(!text.to_lowercase().contains("aprova"), "{text}");
        }
    }
}

#[test]
fn each_outcome_tells_the_reason_and_what_stays_in_the_project() {
    let half_done = "Pode haver trabalho pela metade no projeto.";
    assert_eq!(
        view_of(RunOutcome::Stopped),
        ["A execução foi parada antes do fim.", half_done]
    );
    assert_eq!(
        view_of(RunOutcome::Failed(
            AgentFailure {
                role: IMPLEMENTER,
                error: AgentError::Agent("boom".to_owned())
            }
            .into(),
            Unreviewed::default()
        )),
        [
            "Motivo: implementador 1: o agente informou um erro: | boom",
            half_done
        ]
    );
    assert_eq!(
        view_of(RunOutcome::ReviewDidNotHappen(
            ReviewFailure::UnreviewedStagedContent(vec!["а.rs".to_owned(), "b.rs".to_owned()]),
            Unreviewed::default()
        )),
        [
            "Motivo: o próximo commit teria um conteúdo destes arquivos que ninguém revisou. Confira \
             com `git diff --cached`: | \\u{430}.rs\nb.rs",
            "O trabalho dos agentes está no projeto, sem revisão."
        ]
    );
}

#[test]
fn a_run_where_nobody_worked_left_nothing_half_done() {
    let mut office = running_office();
    end(
        &mut office,
        RunOutcome::Failed(RecordError::AnotherRun.into(), Unreviewed::default()),
    );

    assert_eq!(
        outcome_messages(&office),
        ["Motivo: outra execução está trabalhando nesta pasta. Espere ela terminar."]
    );
}

/// The bridge ends a run like this when a program is not found.
#[test]
fn a_program_that_is_not_found_ends_the_run() {
    let mut office = running_office();
    let failure = AgentFailure {
        role: REVIEWER,
        error: AgentError::ProgramNotFound,
    };
    end(
        &mut office,
        RunOutcome::Failed(failure.into(), Unreviewed::default()),
    );

    assert!(matches!(office.phase(), Phase::Ended));
    assert_eq!(office.status_of(REVIEWER), DeskStatus::Waiting);
    assert_eq!(office.request(), REQUEST);
}

#[test]
fn the_evidence_is_clean_and_belongs_to_the_last_run() {
    let mut office = running_office();
    let evidence = Evidence {
        plan: Some("plano\u{202e}".to_owned()),
        diff: Some("+a\r\n+b\u{200b}\n".to_owned()),
        implementer_answers: vec!["feito".to_owned()],
        reviews: vec![review(2, "ok\u{0}\nAPROVADO", Verdict::Approved)],
    };
    end_with(&mut office, approved(), evidence, None);

    let shown = office.evidence().unwrap();
    assert_eq!(shown.plan.as_ref().unwrap().as_str(), "plano\\u{202e}");
    assert_eq!(shown.diff.as_ref().unwrap().as_str(), "+a\n+b\\u{200b}\n");
    assert_eq!(shown.implementer_answers[0].as_str(), "feito");
    assert_eq!(shown.reviews[0].reviewer, 2);
    assert_eq!(shown.reviews[0].verdict, Verdict::Approved);
    assert_eq!(shown.reviews[0].text.as_str(), "ok\\u{0}\nAPROVADO");

    write_request(&mut office, REQUEST);
    begin(&mut office);
    assert!(office.evidence().is_none());
    assert!(office.outcome_view().is_none());
}

#[test]
fn a_huge_diff_is_cut_and_the_user_is_told() {
    let mut office = running_office();
    let evidence = Evidence {
        diff: Some("+linha\n".repeat(1_000_000)),
        ..Evidence::default()
    };
    end_with(
        &mut office,
        RunOutcome::ReviewDidNotHappen(ReviewFailure::DiffTooLarge, Unreviewed::default()),
        evidence,
        None,
    );

    let diff = office.evidence().unwrap().diff.as_ref().unwrap();
    assert!(diff.was_cut());
    assert!(diff.as_str().len() < 3 * 1024 * 1024);
    assert_eq!(
        outcome_messages(&office).last().unwrap(),
        "Um dos textos nas abas é grande demais e aparece cortado. Procure o texto inteiro na pasta do \
         registro."
    );
}

/// The result stays on the screen, and it is not about the project whose name is now in the top bar.
#[test]
fn a_result_of_another_project_says_so() {
    let mut office = running_office();
    end(&mut office, approved());
    let before = outcome_messages(&office).len();

    for project in ["C:/projects/other", PROJECT, "C:/projects/third"] {
        office.choose_project(PathBuf::from(project));
    }

    let messages = outcome_messages(&office);
    assert_eq!(messages.len(), before + 1);
    assert_eq!(
        messages.last().unwrap(),
        "Este resultado é do projeto: | C:/projects/site"
    );
}

#[test]
fn a_check_after_the_end_does_not_touch_the_result() {
    let mut office = running_office();
    end(&mut office, approved());

    let _order = office.begin_agent_check(AgentKind::Claude);

    assert_eq!(office.outcome_view().unwrap().kind, OutcomeKind::Approved);
}

/// One role of each kind that fails before it starts, after the others did their part.
#[test]
fn half_done_work_is_told_only_when_someone_may_have_left_it() {
    let half_done = "Pode haver trabalho pela metade no projeto.";
    for (finished, failed, is_told) in [
        (&[][..], ORCHESTRATOR, false),
        (&[ORCHESTRATOR][..], IMPLEMENTER, false),
        (&[ORCHESTRATOR, IMPLEMENTER][..], Role::Implementer(2), true),
        (&[ORCHESTRATOR, IMPLEMENTER][..], REVIEWER, true),
    ] {
        let mut office = ready_office_with(team_with(2, 1));
        begin(&mut office);
        for role in finished {
            send_started(&mut office, *role);
            send(&mut office, *role, AgentEvent::Finished);
        }
        let error = AgentError::NotReadyInTime;
        send(&mut office, failed, AgentEvent::Failed(error.clone()));
        let failure = AgentFailure {
            role: failed,
            error,
        };
        end(
            &mut office,
            RunOutcome::Failed(failure.into(), Unreviewed::default()),
        );

        let messages = outcome_messages(&office);
        assert!(
            messages[0].contains("Nada foi pedido a ele."),
            "{messages:?}"
        );
        assert_eq!(
            messages.iter().any(|message| message == half_done),
            is_told,
            "{failed:?}"
        );
    }
}

/// It is read-only, and that is a rule that it can break.
#[test]
fn an_orchestrator_that_was_stopped_may_have_left_half_done_work() {
    let mut office = running_office();
    send_started(&mut office, ORCHESTRATOR);
    end(&mut office, RunOutcome::Stopped);

    assert_eq!(
        outcome_messages(&office)[1],
        "Pode haver trabalho pela metade no projeto."
    );
}

/// The record does not have the answers, so the user is not sent there.
#[test]
fn a_huge_answer_is_cut_and_the_record_is_not_promised() {
    let mut office = running_office();
    let evidence = Evidence {
        implementer_answers: vec!["palavra ".repeat(400_000)],
        ..Evidence::default()
    };
    end_with(&mut office, approved(), evidence, None);

    let messages = outcome_messages(&office);
    assert_eq!(
        messages.last().unwrap(),
        "A resposta de um implementador é grande demais e aparece cortada. O registro não guarda as \
         respostas dos implementadores."
    );
    assert!(!messages.iter().any(|message| message.contains("Procure")));
}

#[test]
fn a_huge_reason_is_cut_and_the_user_is_told() {
    let failure = AgentFailure {
        role: IMPLEMENTER,
        error: AgentError::Agent("boom ".repeat(20_000)),
    };

    let messages = view_of(RunOutcome::Failed(failure.into(), Unreviewed::default()));

    assert_eq!(
        messages.last().unwrap(),
        "Um dos textos deste resultado é grande demais e aparece cortado."
    );
}

#[test]
fn a_project_that_is_not_readable_gives_one_reason() {
    let git_failed = SnapshotError::GitFailed {
        detail: "words".to_owned(),
    };

    assert_eq!(
        view_of(RunOutcome::ReviewDidNotHappen(
            ReviewFailure::ProjectNotReadable(git_failed),
            Unreviewed::default()
        )),
        [
            "Motivo: o Git falhou: | words",
            "O trabalho dos agentes está no projeto, sem revisão."
        ]
    );
}

/// An outcome without anything in its lists, and the diff that comes with it.
type EmptyLists = (RunOutcome, Option<&'static str>);

const DIFF: Option<&str> = Some("+a");

fn not_reviewed(failure: ReviewFailure) -> RunOutcome {
    RunOutcome::ReviewDidNotHappen(failure, Unreviewed::default())
}

fn failed(failure: impl Into<RunFailure>) -> RunOutcome {
    RunOutcome::Failed(failure.into(), Unreviewed::default())
}

fn failure_of(role: Role) -> AgentFailure {
    AgentFailure {
        role,
        error: AgentError::ExitedEarly,
    }
}

fn not_readable() -> ReviewFailure {
    ReviewFailure::ProjectNotReadable(SnapshotError::FolderNotReadable)
}

/// Runs until `role` began to work, and gives the outcomes whose lists are not in the `expected` state.
fn with_another_state(
    expected: ListsState,
    role: Role,
    outcomes: impl IntoIterator<Item = EmptyLists>,
) -> Vec<String> {
    outcomes
        .into_iter()
        .filter_map(|(outcome, diff)| {
            let text = outcome.to_string();
            let mut office = running_office();
            send_started(&mut office, role);
            let evidence = Evidence {
                diff: diff.map(ToOwned::to_owned),
                ..Evidence::default()
            };
            end_with(&mut office, outcome, evidence, None);
            let lists = office.outcome_view().unwrap().lists;
            (lists != expected).then(|| format!("{lists:?} instead of {expected:?}: {text}"))
        })
        .collect()
}

/// The core gives the same empty lists when it found nothing and when it did not look.
#[test]
fn lists_that_were_not_made_are_not_empty_lists() {
    let nothing = Unreviewed::default;
    let files = || vec!["logo.png".to_owned()];

    // The project was compared, and nobody changed its files after that.
    let complete = [
        (approved(), DIFF),
        (RunOutcome::Rejected(nothing()), DIFF),
        (RunOutcome::NothingChanged(nothing()), None),
        (not_reviewed(ReviewFailure::DiffTooLarge), DIFF),
        (not_reviewed(ReviewFailure::PromptTooLarge), DIFF),
        (not_reviewed(ReviewFailure::TextBecameBinary(files())), DIFF),
        (not_reviewed(ReviewFailure::MissingVerdict), DIFF),
        (
            not_reviewed(ReviewFailure::ReviewerFailed(vec![failure_of(REVIEWER)])),
            DIFF,
        ),
        (failed(failure_of(IMPLEMENTER)), DIFF),
        (failed(RunFailure::PromptTooLarge(IMPLEMENTER)), DIFF),
    ];
    // A reviewer may have changed what the diff does not have, or the comparison may have failed.
    let in_doubt = [
        (not_reviewed(ReviewFailure::ReviewerChangedFiles), DIFF),
        (
            not_reviewed(ReviewFailure::UnreviewedStagedContent(files())),
            DIFF,
        ),
        // The staged content is also refused when the diff is empty.
        (
            not_reviewed(ReviewFailure::UnreviewedStagedContent(files())),
            None,
        ),
        (not_reviewed(not_readable()), DIFF),
        (
            RunOutcome::ReviewDidNotHappen(not_readable(), unreviewed_items()),
            None,
        ),
        (failed(RecordError::AnotherRun), DIFF),
        (failed(RunFailure::Other("no thread".to_owned())), DIFF),
        (failed(failure_of(IMPLEMENTER)), None),
    ];
    let not_made = [
        (RunOutcome::Stopped, None),
        (not_reviewed(not_readable()), None),
    ];
    let before_the_implementers = [
        (failed(RunFailure::EmptyPlan), None),
        (failed(failure_of(ORCHESTRATOR)), None),
    ];

    let wrong = [
        with_another_state(ListsState::Complete, IMPLEMENTER, complete),
        with_another_state(ListsState::MayBeIncomplete, IMPLEMENTER, in_doubt),
        with_another_state(ListsState::NotMade, IMPLEMENTER, not_made),
        with_another_state(ListsState::NotMade, ORCHESTRATOR, before_the_implementers),
    ]
    .concat();
    assert_eq!(wrong, Vec::<String>::new());
}

/// It does not say why: the comparison may have failed, or the last change may have come after it.
#[test]
fn the_warning_of_incomplete_lists_is_true_for_every_reason() {
    assert_eq!(crate::texts::lists_warning(ListsState::Complete), None);
    assert!(crate::texts::lists_warning(ListsState::NotMade).is_some());
    assert_eq!(
        crate::texts::lists_warning(ListsState::MayBeIncomplete),
        Some("Estas listas podem estar incompletas: pode haver mudanças que elas não mostram.")
    );
}

#[test]
fn a_cut_in_the_lists_is_told() {
    let huge = "x".repeat(100_000);
    let not_shown = Unreviewed {
        not_shown: BTreeSet::from([NotShown {
            path: huge.clone(),
            reason: NotShownReason::Binary,
        }]),
        ..Unreviewed::default()
    };
    let git_changes = Unreviewed {
        git_changes: BTreeSet::from([GitChange::Setting(huge)]),
        ..Unreviewed::default()
    };
    for unreviewed in [not_shown, git_changes] {
        let messages = view_of(RunOutcome::Approved(unreviewed));

        assert_eq!(
            messages.last().unwrap(),
            "Um dos textos deste resultado é grande demais e aparece cortado."
        );
    }
}

/// The core compares the project after an implementer fails, whatever the reason is.
#[test]
fn an_implementer_that_failed_before_the_start_still_had_a_turn() {
    let mut office = running_office();
    let error = AgentError::NotReadyInTime;
    send(&mut office, IMPLEMENTER, AgentEvent::Failed(error.clone()));
    let failure = AgentFailure {
        role: IMPLEMENTER,
        error,
    };
    end(
        &mut office,
        RunOutcome::Failed(failure.into(), Unreviewed::default()),
    );

    assert_eq!(
        office.outcome_view().unwrap().lists,
        ListsState::MayBeIncomplete
    );
}

/// A setting may run a command, and the names in the list do not say which change is one.
#[test]
fn only_a_setting_makes_git_unsafe() {
    for (change, is_unsafe) in [
        (GitChange::Setting("core.hooksPath".to_owned()), true),
        (GitChange::CurrentBranch, false),
        (GitChange::Staged("core.hooksPath".to_owned()), false),
    ] {
        let mut office = running_office();
        let unreviewed = Unreviewed {
            git_changes: BTreeSet::from([change]),
            ..Unreviewed::default()
        };
        end(&mut office, RunOutcome::Rejected(unreviewed));
        assert_eq!(office.outcome_view().unwrap().is_git_unsafe, is_unsafe);
    }
}

/// To tell who did not answer, also after the user changes the team.
#[test]
fn the_result_knows_the_size_of_its_team() {
    let mut office = ready_office_with(team_with(2, 3));
    begin(&mut office);
    end(&mut office, approved());
    assert!(office.add_reviewer());

    let evidence = office.evidence().unwrap();
    assert_eq!((evidence.implementers, evidence.reviewers), (2, 3));
}

#[test]
fn each_result_has_its_own_number() {
    let mut office = running_office();
    assert_eq!(office.result_number(), None);
    end(&mut office, RunOutcome::Stopped);
    let first = office.result_number();
    begin(&mut office);
    end(&mut office, RunOutcome::Stopped);
    assert!(first.is_some() && office.result_number().is_some());
    assert_ne!(office.result_number(), first);
}
