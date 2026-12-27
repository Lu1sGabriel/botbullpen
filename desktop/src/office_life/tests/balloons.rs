//! Who has a balloon, which one and for how long. The messages come from the real state, after the real events.

use std::collections::HashSet;

use botbullpen::agents::{AgentEvent, AgentKind, BlockReason, Decision, PermissionRequest};
use botbullpen::orchestration::{RunOutcome, Unreviewed, Verdict};

use super::facts::{end, facts_of, running_office, send};
use super::*;
use crate::office_state::OfficeState;

const IMPLEMENTER: Role = Role::Implementer(1);
const REVIEWER: Role = Role::Reviewer(1);
const SECOND_REVIEWER: Role = Role::Reviewer(2);
/// More than one frame, and less than anything that is told.
const A_MOMENT: u64 = 100;

/// A run whose agents say what the test tells, and the clock of who looks at it.
struct TalkingOffice {
    state: OfficeState,
    life: OfficeLife,
    start: Instant,
    milliseconds: u64,
    is_minimized: bool,
}

impl TalkingOffice {
    fn new() -> Self {
        let mut office = Self {
            state: running_office(),
            life: OfficeLife::default(),
            start: Instant::now(),
            milliseconds: 0,
            is_minimized: false,
        };
        office.draw();
        office
    }

    /// Everybody waits for the plan of the orchestrator.
    fn with_a_working_orchestrator() -> Self {
        let mut office = Self::new();
        office.start(ORCHESTRATOR);
        office
    }

    fn start(&mut self, role: Role) {
        self.send(role, AgentEvent::Started { model: None });
    }

    /// Until they are at the own desk.
    fn start_and_come(&mut self, role: Role) {
        self.start(role);
        self.draw();
        self.after(20_000);
    }

    fn send(&mut self, role: Role, event: AgentEvent) {
        send(&mut self.state, role, event);
    }

    fn say(&mut self, role: Role, text: &str) {
        self.send(role, AgentEvent::Text(text.to_owned()));
    }

    fn use_tool(&mut self, role: Role, name: &str, summary: &str) {
        self.send(
            role,
            AgentEvent::ToolUse {
                name: name.to_owned(),
                summary: summary.to_owned(),
            },
        );
    }

    fn draw(&mut self) -> Scene {
        let moment = Moment {
            now: self.start + Duration::from_millis(self.milliseconds),
            time_of_day: NOON,
            is_minimized: self.is_minimized,
            is_stopped_for_now: false,
        };
        self.life.listen(&self.state);
        self.life.update(facts_of(&self.state), &moment)
    }

    fn after(&mut self, milliseconds: u64) -> Scene {
        self.milliseconds += milliseconds;
        self.draw()
    }

    /// Draws as often as a person who walks needs, until one frame has what is searched.
    fn until(&mut self, is_there: impl Fn(&Scene) -> bool) -> Scene {
        for _ in 0..600 {
            let scene = self.after(A_MOMENT);
            if is_there(&scene) {
                return scene;
            }
        }
        panic!("it never happens");
    }
}

fn spoken(scene: &Scene, role: Role) -> Option<&Spoken> {
    scene.spoken.iter().find(|spoken| spoken.role == role)
}

fn words(scene: &Scene, role: Role) -> Option<String> {
    Some(match &*spoken(scene, role)?.words {
        Words::Doing { action, what } => format!("{action} {}", what.as_str()),
        Words::Said(text) => text.as_str().to_owned(),
    })
}

fn drawn(scene: &Scene, role: Role) -> Option<Balloon> {
    character(scene, role).balloon
}

fn is_silent(scene: &Scene) -> bool {
    scene.spoken.is_empty()
        && scene
            .characters
            .iter()
            .all(|character| character.balloon.is_none())
}

#[test]
fn the_words_appear_small_grow_stay_and_leave() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.use_tool(ORCHESTRATOR, "Read", "C:/site/src/login.rs");

    let first = office.draw();
    assert_eq!(words(&first, ORCHESTRATOR).unwrap(), "Lendo login.rs");
    assert!(spoken(&first, ORCHESTRATOR).unwrap().is_small);
    assert!(first.next_frame.unwrap() <= FRAME);
    let grown = office.after(A_MOMENT);
    assert!(!spoken(&grown, ORCHESTRATOR).unwrap().is_small);
    // As long as the shortest time to read something.
    assert!(!spoken(&office.after(2_000), ORCHESTRATOR).unwrap().is_small);
    assert!(spoken(&office.after(50), ORCHESTRATOR).unwrap().is_small);
    assert!(is_silent(&office.after(A_MOMENT)));
}

#[test]
fn a_longer_text_stays_longer() {
    let how_long = |text: &str| {
        let mut office = TalkingOffice::with_a_working_orchestrator();
        office.say(ORCHESTRATOR, text);
        office.draw();
        let start = office.milliseconds;
        office.until(|scene| scene.spoken.is_empty());
        office.milliseconds - start
    };

    let short = how_long("Certo.");
    let long = how_long("Vou começar pelo formulário de entrada, que é onde a senha chega.");
    assert!((2_200..=2_300).contains(&short), "{short}");
    assert!((4_000..=5_000).contains(&long), "{long}");
}

#[test]
fn fast_events_do_not_flicker_and_the_newest_one_wins() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    let mut seen = Vec::new();
    for number in 0..40 {
        office.use_tool(ORCHESTRATOR, "Read", &format!("src/{number}.rs"));
        let scene = office.after(A_MOMENT);
        let words = words(&scene, ORCHESTRATOR).expect("the balloon never leaves meanwhile");
        if number > 0 {
            assert!(!spoken(&scene, ORCHESTRATOR).unwrap().is_small);
        }
        if seen.last() != Some(&words) {
            seen.push(words);
        }
    }

    assert_eq!(
        seen,
        ["Lendo 0.rs", "Lendo 12.rs", "Lendo 24.rs", "Lendo 36.rs"]
    );
    assert_eq!(
        words(&office.after(1_200), ORCHESTRATOR).unwrap(),
        "Lendo 39.rs"
    );
}

/// Otherwise "Vou mudar o login" would be gone before anybody could read it.
#[test]
fn a_sentence_is_not_replaced_as_fast_as_an_action() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.say(
        ORCHESTRATOR,
        "Vou começar pelo formulário de entrada do site.",
    );
    office.draw();
    office.use_tool(ORCHESTRATOR, "Read", "login.rs");

    let scene = office.after(2_500);
    assert!(words(&scene, ORCHESTRATOR).unwrap().starts_with("Vou"));
    let scene = office.after(400);
    assert_eq!(words(&scene, ORCHESTRATOR).unwrap(), "Lendo login.rs");
}

#[test]
fn the_time_of_the_next_frame_is_the_one_of_the_next_change() {
    for is_reduced in [false, true] {
        let mut office = TalkingOffice::with_a_working_orchestrator();
        office.state.change_reduce_motion(is_reduced);
        office.draw();
        office.say(ORCHESTRATOR, "Certo.");
        let mut last = office.draw();
        // Whoever only draws when the scene asks for it sees each change on time.
        for _ in 0..30 {
            let wait = last.next_frame.unwrap();
            // The clock of the test only has whole milliseconds, and the wait is never shorter than a frame.
            let wait = u64::try_from(wait.as_micros().div_ceil(1_000)).unwrap();
            let before = office.after(wait - 2);
            assert_eq!(before.spoken, last.spoken);
            last = office.after(2);
            if last.spoken.is_empty() {
                break;
            }
        }
        assert_eq!(last.spoken, []);
        assert!((2_200..2_300).contains(&office.milliseconds));
    }
}

#[test]
fn less_movement_has_the_words_without_the_pop() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.state.change_reduce_motion(true);
    office.say(ORCHESTRATOR, "Certo.");
    for _ in 0..22 {
        assert!(!spoken(&office.draw(), ORCHESTRATOR).unwrap().is_small);
        office.milliseconds += A_MOMENT;
    }
    assert!(is_silent(&office.draw()));
}

#[test]
fn nobody_has_a_balloon_when_the_user_does_not_want_them() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.say(ORCHESTRATOR, "Certo.");
    assert!(!is_silent(&office.draw()));

    office.state.change_show_balloons(false);
    assert!(is_silent(&office.after(A_MOMENT)));
    office.say(ORCHESTRATOR, "Mais uma coisa.");
    for _ in 0..200 {
        assert!(is_silent(&office.after(1_000)));
    }
    // What was said meanwhile is not told later.
    office.state.change_show_balloons(true);
    assert_eq!(office.after(A_MOMENT).spoken, []);
}

fn ask(office: &mut TalkingOffice, role: Role) -> std::sync::mpsc::Receiver<Decision> {
    let (reply, decision) = std::sync::mpsc::sync_channel(1);
    let request = PermissionRequest::new("Bash".to_owned(), "cargo test".to_owned(), reply);
    office.send(role, AgentEvent::Permission(request));
    decision
}

#[test]
fn a_permission_request_silences_everybody() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.start_and_come(IMPLEMENTER);
    office.say(IMPLEMENTER, "Vou começar.");
    office.say(ORCHESTRATOR, "Certo.");
    assert_eq!(office.draw().spoken.len(), 2);

    let _decision = ask(&mut office, IMPLEMENTER);
    for _ in 0..300 {
        // They may still tell something.
        office.use_tool(ORCHESTRATOR, "Read", "a.rs");
        office.say(IMPLEMENTER, "Ainda estou aqui.");
        let scene = office.after(200);
        assert_eq!(scene.spoken, []);
        for person in &scene.characters {
            let expected = (person.role == IMPLEMENTER).then_some(Balloon::Exclamation);
            assert_eq!(person.balloon, expected, "{}", person.role);
        }
    }
}

/// A tool that was refused does not run, and neither does the last one of who finished.
#[test]
fn what_is_not_done_anymore_leaves() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.use_tool(ORCHESTRATOR, "Read", "a.rs");
    office.draw();
    office.send(ORCHESTRATOR, AgentEvent::Finished);
    assert_eq!(office.after(A_MOMENT).spoken, []);

    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.say(ORCHESTRATOR, "Pronto.");
    office.send(ORCHESTRATOR, AgentEvent::Finished);
    office.start_and_come(IMPLEMENTER);
    office.use_tool(IMPLEMENTER, "Bash", "cargo test");
    office.send(
        IMPLEMENTER,
        AgentEvent::Blocked {
            tool: "Bash".to_owned(),
            reason: BlockReason::ReadOnlyTask,
        },
    );
    assert_eq!(words(&office.after(A_MOMENT), IMPLEMENTER), None);

    // Also when the balloon was already there.
    office.use_tool(IMPLEMENTER, "Bash", "cargo test");
    office.draw();
    assert!(words(&office.after(A_MOMENT), IMPLEMENTER).is_some());
    office.send(
        IMPLEMENTER,
        AgentEvent::Blocked {
            tool: "Bash".to_owned(),
            reason: BlockReason::ReadOnlyTask,
        },
    );
    assert_eq!(words(&office.draw(), IMPLEMENTER), None);
}

/// The refusal is older than the new words, and the tool does not wait for its time on the screen.
#[test]
fn a_refused_tool_leaves_also_when_something_new_is_said() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.use_tool(ORCHESTRATOR, "Bash", "cargo test");
    office.draw();
    assert_eq!(
        words(&office.after(A_MOMENT), ORCHESTRATOR).unwrap(),
        "Rodando cargo test"
    );

    let reason = BlockReason::ReadOnlyTask;
    let tool = "Bash".to_owned();
    office.send(ORCHESTRATOR, AgentEvent::Blocked { tool, reason });
    office.say(ORCHESTRATOR, "Então só leio.");
    assert_eq!(
        words(&office.draw(), ORCHESTRATOR).unwrap(),
        "Então só leio."
    );
}

/// The window may not have drawn anything meanwhile.
#[test]
fn what_waited_for_too_long_is_not_said() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.say(ORCHESTRATOR, "Primeiro isto.");
    office.draw();
    office.say(ORCHESTRATOR, "Depois isto.");
    office.after(A_MOMENT);
    assert!(is_silent(&office.after(6_000)));
    assert!(is_silent(&office.after(A_MOMENT)));
}

#[test]
fn who_delivers_tells_the_beginning_and_who_gets_it_answers() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.say(
        ORCHESTRATOR,
        "# Plano\n\nTrocar o formulário de entrada. Depois testar.",
    );
    office.send(ORCHESTRATOR, AgentEvent::Finished);
    office.start(IMPLEMENTER);
    office.say(IMPLEMENTER, "Vou ler o plano.");

    // On the way nobody talks for the messenger, who then waits for the other one to come in from the street.
    let arrived = office.until(|scene| spoken(scene, ORCHESTRATOR).is_some());
    assert!(!is_walking(&arrived, IMPLEMENTER));
    assert_eq!(
        words(&arrived, ORCHESTRATOR).unwrap(),
        "Trocar o formulário de entrada."
    );
    assert_eq!(
        spoken(&arrived, ORCHESTRATOR).unwrap().beside,
        Some(IMPLEMENTER)
    );
    office.say(IMPLEMENTER, "Isto fica para depois.");

    let mut answers = Vec::new();
    let mut time = 0;
    loop {
        let scene = office.after(A_MOMENT);
        if spoken(&scene, ORCHESTRATOR).is_none() {
            break;
        }
        time += A_MOMENT;
        assert_eq!(words(&scene, IMPLEMENTER), None, "it listens");
        let answer = drawn(&scene, IMPLEMENTER);
        if answers.last() != Some(&answer) {
            answers.push(answer);
        }
    }
    assert!((4_000..4_300).contains(&time), "{time}");
    let [
        None,
        Some(Balloon::Opening),
        Some(Balloon::Dots),
        Some(last),
        ..,
    ] = answers[..]
    else {
        panic!("{answers:?}");
    };
    assert!([Balloon::ThumbsUp, Balloon::Sheet].contains(&last));
}

#[test]
fn nobody_talks_to_an_empty_chair() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.say(ORCHESTRATOR, "O plano.");
    office.send(ORCHESTRATOR, AgentEvent::Finished);
    office.start(IMPLEMENTER);
    office.until(|scene| spoken(scene, ORCHESTRATOR).is_some());
    office.after(1_000);

    // It takes the own sheet to somebody else.
    office.send(IMPLEMENTER, AgentEvent::Finished);
    let left = office.draw();
    assert!(is_walking(&left, IMPLEMENTER));
    assert!(is_silent(&left));
    let there = character(&left, ORCHESTRATOR).at;
    let (mut last, mut steps) = (there, 0);
    while is_walking(&office.after(A_MOMENT), ORCHESTRATOR) {
        let at = character(&office.draw(), ORCHESTRATOR).at;
        let far = (at.x - last.x).abs() + (at.y - last.y).abs();
        assert!(far < 0.8, "it jumps from {last:?} to {at:?}");
        (last, steps) = (at, steps + 1);
    }
    assert!(last != there && steps > 5);
}

/// The one who gets the criticism may still be on the way back from the reviewer.
#[test]
fn a_messenger_waits_for_who_comes_back() {
    let mut office = TalkingOffice::new();
    office.start(IMPLEMENTER);
    office.say(IMPLEMENTER, "Pronto.");
    office.send(IMPLEMENTER, AgentEvent::Finished);
    office.start(REVIEWER);
    office.until(|scene| spoken(scene, IMPLEMENTER).is_some_and(|one| one.beside.is_some()));
    office.say(REVIEWER, "Faltou o acento.");
    office.send(REVIEWER, AgentEvent::Finished);
    end(
        &mut office.state,
        RunOutcome::Rejected(Unreviewed::default()),
        &[Verdict::Rejected],
    );
    assert!(is_walking(&office.draw(), REVIEWER));

    let told = office.until(|scene| spoken(scene, REVIEWER).is_some());
    assert_eq!(spoken(&told, REVIEWER).unwrap().beside, Some(IMPLEMENTER));
    assert!(!is_walking(&told, IMPLEMENTER));
    // The whole time of a conversation.
    assert!(spoken(&office.after(4_000), REVIEWER).is_some());
}

#[test]
fn a_criticism_is_delivered_and_nobody_is_glad_with_it() {
    let mut office = TalkingOffice::new();
    office.start(IMPLEMENTER);
    office.send(IMPLEMENTER, AgentEvent::Finished);
    office.after(LONG_ENOUGH);
    office.start(REVIEWER);
    office.say(REVIEWER, "A senha aparece no log. Corrija isso.");
    office.send(REVIEWER, AgentEvent::Finished);
    end(
        &mut office.state,
        RunOutcome::Rejected(Unreviewed::default()),
        &[Verdict::Rejected],
    );

    let arrived =
        office.until(|scene| spoken(scene, REVIEWER).is_some_and(|spoken| spoken.beside.is_some()));
    assert_eq!(
        words(&arrived, REVIEWER).unwrap(),
        "A senha aparece no log."
    );
    let to = spoken(&arrived, REVIEWER).unwrap().beside.unwrap();
    for _ in 0..41 {
        assert_ne!(drawn(&office.after(A_MOMENT), to), Some(Balloon::ThumbsUp));
    }
}

/// Without a text there is nothing to tell, and nothing is invented.
#[test]
fn a_messenger_who_wrote_nothing_says_nothing() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.send(ORCHESTRATOR, AgentEvent::Finished);
    for _ in 0..300 {
        assert_eq!(office.after(A_MOMENT).spoken, []);
    }
}

#[test]
fn a_new_run_does_not_tell_what_the_last_one_said() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.say(ORCHESTRATOR, "Certo.");
    office.send(ORCHESTRATOR, AgentEvent::Finished);
    end(
        &mut office.state,
        RunOutcome::Approved(Unreviewed::default()),
        &[Verdict::Approved],
    );
    // The last words of a run came with its end.
    assert_eq!(words(&office.draw(), ORCHESTRATOR).unwrap(), "Certo.");
    office.after(LONG_ENOUGH);

    "Outra página.".clone_into(office.state.request_mut().unwrap());
    assert!(office.state.start().is_ok());
    office.start(ORCHESTRATOR);
    assert_eq!(office.after(A_MOMENT).spoken, []);
    office.send(ORCHESTRATOR, AgentEvent::Finished);
    for _ in 0..300 {
        assert_eq!(office.after(A_MOMENT).spoken, []);
    }
}

/// A run that just ended, whose two reviewers said these things.
fn two_reviewers_who_said(texts: [&[&str]; 2]) -> TalkingOffice {
    let mut office = TalkingOffice::new();
    // The team only changes between two runs.
    end(
        &mut office.state,
        RunOutcome::Approved(Unreviewed::default()),
        &[Verdict::Approved],
    );
    assert!(office.state.add_reviewer());
    "Outra página.".clone_into(office.state.request_mut().unwrap());
    assert!(office.state.start().is_ok());
    office.draw();
    for (role, texts) in [REVIEWER, SECOND_REVIEWER].into_iter().zip(texts) {
        office.start(role);
        for text in texts {
            office.say(role, text);
        }
        office.send(role, AgentEvent::Finished);
    }
    end(
        &mut office.state,
        RunOutcome::Approved(Unreviewed::default()),
        &[Verdict::Approved, Verdict::Approved],
    );
    office
}

/// The messages of who stays change of person then, and that is not something that somebody says.
#[test]
fn nobody_speaks_because_somebody_left_the_team() {
    // More than the messages that the other one has, so that some of them look new.
    let mut office = two_reviewers_who_said([&[], &["Vou conferir.", "Está certo."]]);
    assert!(words(&office.draw(), SECOND_REVIEWER).is_some());
    office.after(LONG_ENOUGH);

    assert!(office.state.remove_role(REVIEWER));
    office.draw();
    assert_eq!(office.after(A_MOMENT).spoken, []);
}

/// The second reviewer becomes the first one, and never says what the one who left said.
#[test]
fn the_words_of_who_left_are_not_of_who_takes_the_place() {
    let mut office = two_reviewers_who_said([&["A senha aparece."], &["Está certo."]]);
    assert_eq!(words(&office.draw(), REVIEWER).unwrap(), "A senha aparece.");
    assert!(office.state.remove_role(REVIEWER));
    assert_eq!(office.draw().spoken, []);
    for _ in 0..300 {
        assert_eq!(office.after(A_MOMENT).spoken, []);
    }
}

#[test]
fn another_agent_does_not_say_the_words_of_the_one_before() {
    let mut office = two_reviewers_who_said([&["A senha aparece."], &["Está certo."]]);
    office.draw();
    let agent = office.state.assignment_of(REVIEWER).unwrap().agent;
    let other = if agent == AgentKind::Claude {
        AgentKind::Gemini
    } else {
        AgentKind::Claude
    };
    assert!(office.state.change_agent(REVIEWER, other));
    assert_eq!(office.draw().spoken, []);
}

/// A drawing that is only there to look nice is movement too. What tells something about a person stays.
#[test]
fn less_movement_leaves_out_what_is_only_decoration() {
    let mut office = TestOffice::new(OfficeFacts {
        has_balloons: true,
        has_less_movement: true,
        orchestrator: Situation::Failed,
        ..waiting_team(3, 2)
    });
    for _ in 0..1_200 {
        let scene = office.after(1_000);
        for person in &scene.characters {
            let expected = (person.role == ORCHESTRATOR).then_some(Balloon::Cross);
            assert_eq!(person.balloon, expected, "{}", person.role);
        }
    }
}

/// What they do is already in the panel, and it is not said later.
#[test]
fn who_is_on_the_way_to_the_desk_says_nothing() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.start(IMPLEMENTER);
    let mut steps = 0;
    loop {
        office.use_tool(IMPLEMENTER, "Read", "login.rs");
        let scene = office.after(A_MOMENT);
        if find(&scene, IMPLEMENTER).is_some_and(|who| !who.pose.is_walking()) {
            break;
        }
        assert!(is_silent(&scene));
        steps += 1;
    }
    assert!(steps > 50, "{steps}");
    office.use_tool(IMPLEMENTER, "Read", "login.rs");
    let scene = office.after(A_MOMENT);
    assert_eq!(words(&scene, IMPLEMENTER).unwrap(), "Lendo login.rs");
}

#[test]
fn who_waits_sometimes_has_a_drawn_balloon() {
    const SECONDS: u64 = 1_200;
    let mut team = waiting_team(3, 2);
    for role in team.clone().roles() {
        set(&mut team, role, Situation::Finished);
    }
    let mut office = TestOffice::new(team);
    office.draw();
    // Another run begins, and everybody is still there.
    office.change(|facts| {
        *facts = OfficeFacts {
            is_running: true,
            has_balloons: true,
            ..waiting_team(3, 2)
        };
    });
    office.after(LONG_ENOUGH);
    let mut on_a_break = 0;
    let mut talks: Vec<(Role, Balloon, u64)> = Vec::new();
    let mut last = None;
    for tenth in 0..SECONDS * 10 {
        let scene = office.after(100);
        assert!(scene.spoken.is_empty(), "what is invented has no words");
        let with_balloon: Vec<_> = scene
            .characters
            .iter()
            .filter_map(|person| Some((person.role, person.balloon?)))
            .collect();
        assert!(with_balloon.len() <= 1);
        let now = with_balloon.first().copied();
        if let Some((role, balloon)) = now
            && balloon != Balloon::Opening
            && last != now
        {
            talks.push((role, balloon, tenth));
            let at = character(&scene, role).at;
            on_a_break += usize::from(!station(&scene, role).has(at));
        }
        if now.is_none_or(|(_, balloon)| balloon != Balloon::Opening) {
            last = now;
        }
    }

    let kinds: HashSet<_> = talks.iter().map(|(_, balloon, _)| *balloon).collect();
    assert_eq!(
        kinds,
        HashSet::from([
            Balloon::Coffee,
            Balloon::MusicNote,
            Balloon::Laugh,
            Balloon::Idea
        ])
    );
    let people: HashSet<_> = talks.iter().map(|(role, _, _)| *role).collect();
    assert_eq!(people.len(), 6);
    assert!(on_a_break > 0 && on_a_break < talks.len(), "{on_a_break}");
    // Now and then, and not like a machine. Whose turn comes on the way to a break has none.
    assert!((50..=80).contains(&talks.len()), "{}", talks.len());
    let gaps: HashSet<_> = talks
        .windows(2)
        .map(|pair| (pair[1].2 - pair[0].2) / 10)
        .collect();
    assert!(gaps.len() >= 3, "{gaps:?}");
    assert!(gaps.iter().all(|seconds| *seconds >= 9), "{gaps:?}");
    let one_after_the_other = |pair: &&[(Role, Balloon, u64)]| pair[1].2 - pair[0].2 < 220;
    for pair in talks.windows(2).filter(one_after_the_other) {
        assert_ne!(pair[0].1, pair[1].1, "the same again");
    }
}

/// The clock goes on, but no frame is asked for.
#[test]
fn nothing_of_a_minimized_office_asks_for_a_frame() {
    let mut office = TalkingOffice::with_a_working_orchestrator();
    office.is_minimized = true;
    office.say(ORCHESTRATOR, "Certo.");
    assert_eq!(office.draw().next_frame, None);
}
