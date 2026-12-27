//! The requests, from their arrival to the answer or to the end.

use botbullpen::orchestration::RunFailure;

use super::*;
use crate::texts::ANSWER_CAME_TOO_LATE;

const EXPIRED: &str = "O pedido de permissão do implementador 1 não espera mais uma resposta: nada foi \
    permitido.";

fn request_ended(office: &mut OfficeState, id: PermissionId) {
    send(office, IMPLEMENTER, AgentEvent::PermissionEnded(id));
}

#[test]
fn stop_denies_what_is_pending() {
    let mut office = running_office();
    let first = ask(&mut office, IMPLEMENTER);
    let second = ask(&mut office, REVIEWER);

    let _cancel = office.stop(Instant::now());

    assert!(first.received(Decision::Deny));
    assert!(second.received(Decision::Deny));
    assert!(office.current_request().is_none());
    assert_eq!(
        messages_of(&office, REVIEWER).last().unwrap(),
        "program: Negado, porque a execução está parando."
    );
}

#[test]
fn a_request_that_arrives_while_stopping_is_denied() {
    let mut office = running_office();
    let _cancel = office.stop(Instant::now());
    office.close_panel();

    let late = ask(&mut office, IMPLEMENTER);

    assert!(late.received(Decision::Deny));
    assert!(office.current_request().is_none());
    assert_eq!(office.panel(), Panel::Closed);
}

#[test]
fn a_request_without_a_run_is_denied() {
    let mut office = ready_office();

    let asking = ask(&mut office, IMPLEMENTER);

    assert!(asking.was_not_allowed());
    assert!(office.current_request().is_none());
    assert_eq!(office.panel(), Panel::Closed);
}

#[test]
fn an_approval_can_be_too_late_also_while_stopping() {
    let at = test_clock();
    let mut office = running_office();
    let allowed = ask(&mut office, IMPLEMENTER);
    read_and_allow(&mut office, allowed.id, at(0));
    let denied = ask(&mut office, IMPLEMENTER);
    let _cancel = office.stop(at(2000));

    // The stop already told what became of this one.
    request_ended(&mut office, denied.id);
    assert_eq!(notice_text(&office), None);
    request_ended(&mut office, allowed.id);
    assert_eq!(notice_text(&office), Some(ANSWER_CAME_TOO_LATE));
}

#[test]
fn a_request_still_open_at_the_end_is_denied() {
    let mut office = running_office();
    let asking = ask(&mut office, IMPLEMENTER);

    end(
        &mut office,
        RunOutcome::Failed(RunFailure::EmptyPlan, Unreviewed::default()),
    );

    assert!(asking.was_not_allowed());
    assert!(office.current_request().is_none());
    assert!(matches!(office.panel(), Panel::Result(_)));
}

#[test]
fn an_expired_request_leaves_the_screen_with_a_notice() {
    let mut office = running_office();
    let asking = ask(&mut office, IMPLEMENTER);
    send_started(&mut office, IMPLEMENTER);

    request_ended(&mut office, asking.id);

    assert!(asking.was_not_allowed());
    assert!(office.current_request().is_none());
    assert_eq!(office.status_of(IMPLEMENTER), DeskStatus::Working);
    assert_eq!(
        office.notice().map(joined).unwrap(),
        format!("{EXPIRED} | Bash")
    );
    assert_eq!(
        messages_of(&office, IMPLEMENTER).last().unwrap(),
        &format!("program: {EXPIRED} | Bash")
    );

    office.dismiss_notice();
    assert!(office.notice().is_none());
}

#[test]
fn an_approval_that_was_too_late_is_told() {
    let at = test_clock();
    let mut office = running_office();
    let asking = ask(&mut office, IMPLEMENTER);
    assert_eq!(
        read_and_allow(&mut office, asking.id, at(0)),
        Some(Answered::Allowed)
    );
    // The delivery alone proves nothing, and no text says that the tool was allowed.
    assert_eq!(notice_text(&office), None);
    assert_eq!(
        messages_of(&office, IMPLEMENTER).last().unwrap(),
        "program: Resposta enviada: permitir. | Bash"
    );

    request_ended(&mut office, asking.id);

    assert_eq!(
        ANSWER_CAME_TOO_LATE,
        "A resposta chegou tarde: nada foi permitido."
    );
    assert_eq!(notice_text(&office), Some(ANSWER_CAME_TOO_LATE));

    // It is told once.
    office.dismiss_notice();
    request_ended(&mut office, asking.id);
    assert_eq!(notice_text(&office), None);
}

/// The agent already dropped the other side, so the click itself finds it out.
#[test]
fn a_click_on_a_request_that_nobody_waits_for_is_told_once() {
    let at = test_clock();
    let mut office = running_office();
    let Asking { id, decision } = ask(&mut office, IMPLEMENTER);
    drop(decision);
    assert_eq!(
        read_and_allow(&mut office, id, at(0)),
        Some(Answered::TooLate)
    );
    assert_eq!(notice_text(&office), Some(ANSWER_CAME_TOO_LATE));

    office.dismiss_notice();
    request_ended(&mut office, id);
    assert_eq!(notice_text(&office), None);

    let Asking { id, decision } = ask(&mut office, IMPLEMENTER);
    drop(decision);
    assert_eq!(office.deny(id, at(9000)), Some(Answered::TooLate));
    assert_eq!(notice_text(&office), Some(EXPIRED));
}

#[test]
fn the_end_of_a_denied_or_unknown_request_is_not_told() {
    let mut office = running_office();
    let denied = ask(&mut office, IMPLEMENTER);
    office.deny(denied.id, Instant::now());
    let (reply, _decision) = sync_channel(1);
    let unknown = PermissionRequest::new(String::new(), String::new(), reply).id;

    request_ended(&mut office, denied.id);
    request_ended(&mut office, unknown);

    assert_eq!(notice_text(&office), None);
}

#[test]
fn the_requests_of_an_agent_that_ended_leave_the_screen() {
    for last_event in [
        AgentEvent::Finished,
        AgentEvent::Failed(AgentError::ExitedEarly),
        AgentEvent::Failed(AgentError::SubagentStarted),
    ] {
        let at = test_clock();
        let mut office = running_office();
        let allowed = ask(&mut office, IMPLEMENTER);
        read_and_allow(&mut office, allowed.id, at(0));
        let open = ask(&mut office, IMPLEMENTER);
        let of_another = ask(&mut office, REVIEWER);

        send(&mut office, IMPLEMENTER, last_event);

        assert!(open.was_not_allowed());
        assert!(of_another.still_waits());
        assert_eq!(notice_text(&office), Some(EXPIRED));

        // The end of each one may come after the one of the agent.
        office.dismiss_notice();
        request_ended(&mut office, open.id);
        assert_eq!(notice_text(&office), None);
        request_ended(&mut office, allowed.id);
        assert_eq!(notice_text(&office), Some(ANSWER_CAME_TOO_LATE));
        assert_ne!(office.status_of(IMPLEMENTER), DeskStatus::Working);
    }
}

#[test]
fn a_request_is_clean_and_whole() {
    let mut office = running_office();
    let long_command = "x".repeat(200_000);
    let details = format!("{{\"command\":\"{long_command}\u{202e} — end\"}}");
    let (reply, _decision) = sync_channel(1);
    let request = PermissionRequest::new("Bash\nfake".to_owned(), details, reply);
    send(&mut office, IMPLEMENTER, AgentEvent::Permission(request));

    let shown = office.current_request().unwrap();

    assert_eq!(shown.role, IMPLEMENTER);
    assert_eq!(shown.tool.as_str(), "Bash\\u{a}fake");
    assert_eq!(
        shown.details.as_str(),
        format!("{{\n  \"command\": \"{long_command}\\u{{202e}} \\u{{2014}} end\"\n}}")
    );
    assert!(!shown.details.was_cut());
}

/// The queue cannot know which panel is open, and this state can.
#[test]
fn a_request_that_is_not_on_the_open_panel_cannot_be_allowed() {
    let at = test_clock();
    let mut office = running_office();
    let asking = ask(&mut office, IMPLEMENTER);
    office.requests_visible_again();
    office.request_shown(asking.id, true, at(0));
    assert!(office.can_allow(at(1000)));

    for other in [
        Panel::Closed,
        Panel::Settings,
        Panel::Person {
            role: REVIEWER,
            tab: PersonTab::Messages,
        },
        Panel::Person {
            role: IMPLEMENTER,
            tab: PersonTab::Adjustments,
        },
    ] {
        office.show_panel(other);
        assert!(!office.can_allow(at(2000)));
        assert_eq!(read_and_allow(&mut office, asking.id, at(2000)), None);
    }
    assert!(asking.still_waits());

    office.open_person(IMPLEMENTER);
    assert!(!office.can_allow(at(9000)));
    assert_eq!(
        read_and_allow(&mut office, asking.id, at(9000)),
        Some(Answered::Allowed)
    );
}

#[test]
fn a_window_out_of_sight_allows_nothing() {
    let at = test_clock();
    let mut office = running_office();
    let asking = ask(&mut office, IMPLEMENTER);
    office.requests_visible_again();
    office.request_shown(asking.id, true, at(0));

    office.requests_hidden();

    assert!(!office.can_allow(at(1000)));
    office.allow_pressed(asking.id, at(1000));
    office.allow_cancelled();
    assert_eq!(office.allow_released(asking.id, at(1000)), None);
    assert!(asking.still_waits());
}

#[test]
fn the_ids_of_an_earlier_run_mean_nothing_in_the_next() {
    let at = test_clock();
    let mut office = running_office();
    let allowed = ask(&mut office, IMPLEMENTER);
    read_and_allow(&mut office, allowed.id, at(0));
    end(&mut office, RunOutcome::Stopped);
    begin(&mut office);

    request_ended(&mut office, allowed.id);

    assert_eq!(notice_text(&office), None);
}

#[test]
fn a_newer_notice_waits_until_the_user_dismisses_the_older_one() {
    let at = test_clock();
    let mut office = running_office();
    let allowed = ask(&mut office, IMPLEMENTER);
    read_and_allow(&mut office, allowed.id, at(0));
    request_ended(&mut office, allowed.id);
    let expired = ask(&mut office, IMPLEMENTER);
    request_ended(&mut office, expired.id);
    end(&mut office, RunOutcome::Stopped);

    assert_eq!(office.waiting_notices(), 2);
    assert_eq!(notice_text(&office), Some(ANSWER_CAME_TOO_LATE));
    office.dismiss_notice();
    assert_eq!(notice_text(&office), Some(EXPIRED));
    office.dismiss_notice();
    assert_eq!(notice_text(&office), None);
    office.dismiss_notice();
}

/// The one on the screen does not change under the click, and the messages have all of them.
#[test]
fn notices_have_a_limit_and_none_is_lost() {
    let mut office = running_office();
    for _ in 0..15 {
        let asking = ask(&mut office, IMPLEMENTER);
        request_ended(&mut office, asking.id);
    }

    assert_eq!(office.waiting_notices(), 10);
    let told = messages_of(&office, IMPLEMENTER)
        .iter()
        .filter(|message| message.contains(EXPIRED))
        .count();
    assert_eq!(told, 15);
}
