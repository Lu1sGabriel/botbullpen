//! One test for each row of the table of states in the spec, and what the messages have.

use botbullpen::agents::{BlockReason, Notice, QuotaWindow, ResetTime, WindowKind};

use super::*;
use crate::messages::MOST_ENTRIES;

fn window(kind: WindowKind, used_percent: u8, resets_at: Option<ResetTime>) -> QuotaWindow {
    QuotaWindow {
        kind,
        used_percent,
        resets_at,
    }
}

fn iso(time: &str) -> ResetTime {
    ResetTime::Iso8601(time.to_owned())
}

fn fail(office: &mut OfficeState, role: Role, error: AgentError) {
    send(office, role, AgentEvent::Failed(error));
}

#[test]
fn a_desk_waits_before_its_agent_starts() {
    let mut office = ready_office();
    assert_eq!(office.status_of(ORCHESTRATOR), DeskStatus::Waiting);

    begin(&mut office);
    send_started(&mut office, ORCHESTRATOR);

    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Waiting);
}

#[test]
fn a_desk_works_from_the_start_to_the_end() {
    let mut office = running_office();

    send_started(&mut office, ORCHESTRATOR);
    assert_eq!(office.status_of(ORCHESTRATOR), DeskStatus::Working);
    send_text(&mut office, ORCHESTRATOR, "Vou ler o projeto.");
    assert_eq!(office.status_of(ORCHESTRATOR), DeskStatus::Working);

    send(&mut office, ORCHESTRATOR, AgentEvent::Finished);
    assert_eq!(office.status_of(ORCHESTRATOR), DeskStatus::Finished);
}

#[test]
fn a_desk_with_a_request_needs_the_user_until_the_answer() {
    let at = test_clock();
    let mut office = running_office();
    send_started(&mut office, IMPLEMENTER);

    let first = ask(&mut office, IMPLEMENTER);
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::NeedsYou);
    assert_eq!(
        read_and_allow(&mut office, first.id, at(0)),
        Some(Answered::Allowed)
    );
    assert!(first.received(Decision::Allow));
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Working);

    let second = ask(&mut office, IMPLEMENTER);
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::NeedsYou);
    assert_eq!(office.deny(second.id, at(5000)), Some(Answered::Denied));
    assert!(second.received(Decision::Deny));
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Working);
}

#[test]
fn a_desk_that_failed_has_the_reason_in_its_messages() {
    let mut office = running_office();
    send_started(&mut office, IMPLEMENTER);

    fail(
        &mut office,
        IMPLEMENTER,
        AgentError::Agent("boom\u{202e}".to_owned()),
    );

    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Failed);
    assert_eq!(
        messages_of(&office, IMPLEMENTER),
        [
            "program: Começou.",
            "program: Falhou: o agente informou um erro: | boom\\u{202e}",
        ]
    );
}

#[test]
fn an_agent_can_fail_without_a_start() {
    let mut office = running_office();

    fail(&mut office, ORCHESTRATOR, AgentError::Panicked);

    assert_eq!(office.status_of(ORCHESTRATOR), DeskStatus::Failed);
}

#[test]
fn only_the_desk_that_was_working_is_stopped() {
    let mut office = running_office();
    send_started(&mut office, ORCHESTRATOR);
    send(&mut office, ORCHESTRATOR, AgentEvent::Finished);
    send_started(&mut office, IMPLEMENTER);

    let _cancel = office.stop(Instant::now());
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Working);
    end(&mut office, RunOutcome::Stopped);

    assert_eq!(office.status_of(ORCHESTRATOR), DeskStatus::Finished);
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Stopped);
    assert_eq!(office.status_of(REVIEWER), DeskStatus::Waiting);
}

#[test]
fn a_cancelled_agent_was_stopped_and_did_not_fail() {
    let mut office = running_office();
    send_started(&mut office, IMPLEMENTER);
    let _cancel = office.stop(Instant::now());

    fail(&mut office, IMPLEMENTER, AgentError::Cancelled);

    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Stopped);
}

#[test]
fn an_agent_without_usage_left_tells_when_it_renews() {
    let mut office = running_office();
    send_started(&mut office, IMPLEMENTER);
    send(
        &mut office,
        IMPLEMENTER,
        AgentEvent::Quota(vec![
            window(WindowKind::FiveHour, 100, Some(iso("2026-12-28T14:25:38Z"))),
            window(WindowKind::Weekly, 40, Some(iso("2026-12-30T00:00:00Z"))),
        ]),
    );

    fail(
        &mut office,
        IMPLEMENTER,
        AgentError::LimitReached("words".to_owned()),
    );

    assert_eq!(
        office.status_of(IMPLEMENTER),
        DeskStatus::LimitReached {
            resets_at: Some(iso("2026-12-28T14:25:38Z"))
        }
    );
}

#[test]
fn a_failure_with_a_used_up_window_is_the_limit() {
    let mut office = running_office();
    send_started(&mut office, IMPLEMENTER);
    // Claude tells one window at a time, and the newest value of each one counts.
    for (kind, used, time) in [
        (WindowKind::Weekly, 100, ResetTime::UnixSeconds(1_900_000)),
        (WindowKind::FiveHour, 100, ResetTime::UnixSeconds(1_000)),
        (WindowKind::FiveHour, 100, ResetTime::UnixSeconds(2_000)),
    ] {
        send(
            &mut office,
            IMPLEMENTER,
            AgentEvent::Quota(vec![window(kind, used, Some(time))]),
        );
    }

    fail(&mut office, IMPLEMENTER, AgentError::ExitedEarly);

    // The account only works again when the last of the two renews.
    assert_eq!(
        office.status_of(IMPLEMENTER),
        DeskStatus::LimitReached {
            resets_at: Some(ResetTime::UnixSeconds(1_900_000))
        }
    );
}

#[test]
fn a_renewal_that_is_not_certain_is_not_told() {
    for unknown in [None, Some(iso("amanhã"))] {
        let mut office = running_office();
        send(
            &mut office,
            IMPLEMENTER,
            AgentEvent::Quota(vec![
                window(WindowKind::FiveHour, 100, Some(iso("2026-12-28T14:25:38Z"))),
                window(WindowKind::Weekly, 100, unknown),
            ]),
        );
        fail(&mut office, IMPLEMENTER, AgentError::ExitedEarly);

        assert_eq!(
            office.status_of(IMPLEMENTER),
            DeskStatus::LimitReached { resets_at: None }
        );
    }
}

#[test]
fn the_limit_of_another_role_does_not_count() {
    let mut office = running_office();
    send(
        &mut office,
        ORCHESTRATOR,
        AgentEvent::Quota(vec![window(WindowKind::FiveHour, 100, None)]),
    );
    send(&mut office, ORCHESTRATOR, AgentEvent::Finished);

    fail(&mut office, IMPLEMENTER, AgentError::ExitedEarly);

    assert_eq!(office.status_of(ORCHESTRATOR), DeskStatus::Finished);
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Failed);
}

#[test]
fn the_notice_of_a_limit_keeps_the_desk_working() {
    let mut office = running_office();
    send_started(&mut office, IMPLEMENTER);

    send(
        &mut office,
        IMPLEMENTER,
        AgentEvent::Notice(Notice::LimitReached),
    );

    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Working);
    let messages = messages_of(&office, IMPLEMENTER);
    assert!(
        messages[1].starts_with("program: Aviso: o limite de uso"),
        "{messages:?}"
    );
}

#[test]
fn the_words_of_an_agent_are_never_the_ones_of_the_program() {
    let mut office = running_office();
    let role = IMPLEMENTER;
    send(
        &mut office,
        role,
        AgentEvent::Started {
            model: Some("opus\u{200b}".to_owned()),
        },
    );
    send(&mut office, role, AgentEvent::ManualModeFallback);
    send_text(&mut office, role, "ação — 界\u{202e}");
    send(
        &mut office,
        role,
        AgentEvent::ToolUse {
            name: "Read\nfake".to_owned(),
            summary: "a\u{0}".to_owned(),
        },
    );
    send(
        &mut office,
        role,
        AgentEvent::Blocked {
            tool: "Bash".to_owned(),
            reason: BlockReason::ReadOnlyTask,
        },
    );

    assert_eq!(
        messages_of(&office, role),
        [
            "program: Começou. Modelo: | opus\\u{200b}",
            "program: O modo automático não está disponível: o agente vai pedir permissão antes de \
             agir.",
            "agent: ação — 界\\u{202e}",
            "tool: Read\\u{a}fake | a\\u{0}",
            "program: Uma ferramenta foi bloqueada: | Bash",
            "program: Motivo: este papel é só leitura.",
        ]
    );
}

#[test]
fn a_file_name_follows_the_strict_rule_also_in_a_failure() {
    let mut office = running_office();

    fail(
        &mut office,
        REVIEWER,
        AgentError::UnsafeProjectFile {
            path: "а.json".into(),
        },
    );

    let messages = messages_of(&office, REVIEWER);
    assert!(messages[0].ends_with("| \\u{430}.json"), "{messages:?}");
}

#[test]
fn messages_stay_until_the_next_run() {
    let mut office = running_office();
    send_text(&mut office, ORCHESTRATOR, "O plano.");
    end(&mut office, approved());
    assert_eq!(messages_of(&office, ORCHESTRATOR), ["agent: O plano."]);
    assert_eq!(office.status_of(ORCHESTRATOR), DeskStatus::Waiting);

    write_request(&mut office, "Outro pedido.");
    assert_eq!(messages_of(&office, ORCHESTRATOR), ["agent: O plano."]);
    begin(&mut office);

    assert_eq!(messages_of(&office, ORCHESTRATOR), NO_MESSAGES);
}

#[test]
fn the_oldest_entry_leaves_when_there_are_too_many() {
    let mut office = running_office();
    for number in 0..MOST_ENTRIES {
        send_text(&mut office, ORCHESTRATOR, &number.to_string());
    }
    let log = office.messages_of(ORCHESTRATOR).unwrap();
    assert_eq!((log.entries().len(), log.left_out()), (2_000, 0));

    send_text(&mut office, ORCHESTRATOR, "last");

    let log = office.messages_of(ORCHESTRATOR).unwrap();
    assert_eq!((log.entries().len(), log.left_out()), (2_000, 1));
    let messages = messages_of(&office, ORCHESTRATOR);
    assert_eq!(messages.first().unwrap(), "agent: 1");
    assert_eq!(messages.last().unwrap(), "agent: last");
}

#[test]
fn a_huge_text_is_cut_and_the_user_is_told() {
    let mut office = running_office();

    send_text(&mut office, ORCHESTRATOR, &"é".repeat(1_000_000));

    let messages = messages_of(&office, ORCHESTRATOR);
    assert_eq!(messages.len(), 2);
    assert!(messages[0].len() < 100_000);
    assert_eq!(
        messages[1],
        "program: O texto acima era grande demais e foi cortado."
    );
}
