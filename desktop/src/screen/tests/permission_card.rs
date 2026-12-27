//! The card of a permission request as the user meets it: the whole screen is drawn, with real events and the real time,
//! and behind it are the systems of the window and the queue. What the agent receives is what counts.

use std::sync::mpsc::TryRecvError;

use bevy_egui::egui::accesskit::{Action, ActionRequest, TreeId};
use bevy_egui::egui::{MouseWheelUnit, Rect, TouchDeviceId, TouchId, TouchPhase, pos2, vec2};

use super::*;
use crate::permission_queue::{LEAST_TIME_ON_SCREEN, WhenToAllow};
use crate::screen::drawn_screen::LEAST_WINDOW;

pub(super) const WHO: Role = Role::Orchestrator;

/// What the agent of a request sees.
pub(super) struct Asked {
    id: PermissionId,
    decision: Receiver<Decision>,
}

impl Asked {
    pub(super) fn with(tool: &str, details: &str) -> (PermissionRequest, Self) {
        let (reply, decision) = sync_channel(1);
        let request = PermissionRequest::new(tool.to_owned(), details.to_owned(), reply);
        let id = request.id;
        (request, Self { id, decision })
    }

    pub(super) fn id(&self) -> PermissionId {
        self.id
    }

    /// `None` while the agent waits.
    pub(super) fn answer(&self) -> Option<Decision> {
        self.decision.try_recv().ok()
    }

    #[track_caller]
    pub(super) fn assert_waits(&self) {
        assert_eq!(self.decision.try_recv(), Err(TryRecvError::Empty));
    }

    #[track_caller]
    pub(super) fn assert_received(&self, decision: Decision) {
        assert_eq!(self.decision.try_recv(), Ok(decision));
    }
}

pub(super) fn running() -> DrawnWindow {
    let mut window = TestWindow::new(0);
    window.office().change_reduce_motion(true);
    window.start();
    DrawnWindow::new(window)
}

pub(super) fn long_details() -> String {
    let lines: Vec<String> = (1..=200).map(|line| format!("line {line};")).collect();
    lines.join("\n")
}

impl DrawnWindow {
    /// The agent asks, and nothing is drawn yet.
    pub(super) fn ask(&mut self, role: Role, tool: &str, details: &str) -> Asked {
        let (request, asked) = Asked::with(tool, details);
        self.receive(role, AgentEvent::Permission(request));
        asked
    }

    pub(super) fn receive(&mut self, role: Role, event: AgentEvent) {
        let event = BridgeEvent::Run(RunEvent::Agent { role, event });
        self.window.office().receive(event);
    }

    /// The request is on the screen, and its time began.
    pub(super) fn show(&mut self) {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
    }

    pub(super) fn wait(&mut self) {
        thread::sleep(LEAST_TIME_ON_SCREEN + Duration::from_millis(20));
        self.frame(Vec::new());
    }

    /// A request that the user could allow with one click now.
    pub(super) fn ask_and_wait(&mut self) -> Asked {
        let asked = self.ask(WHO, "Bash", "rm a.txt");
        self.show();
        self.wait();
        assert!(self.is_enabled());
        asked
    }

    /// What an accessibility tool, and so also the color, says about the button.
    pub(super) fn is_enabled(&self) -> bool {
        let (_, node) = self.drawn.node(texts::ALLOW).unwrap();
        !node.is_disabled()
    }

    pub(super) fn mouse(&mut self, place: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerMoved(place), primary(place, pressed)]);
    }

    pub(super) fn click_at(&mut self, place: Pos2) {
        self.mouse(place, true);
        self.mouse(place, false);
    }

    fn has_the_focus(&self, button: &str) -> bool {
        let place = self.drawn.place_of(button);
        let focus = self.screen.place_of_the_focus();
        focus.is_some_and(|focus| place.is_some_and(|place| focus.contains_rect(place)))
    }

    fn sees(&self, words: &str) -> bool {
        self.drawn.place_of(words).is_some()
    }

    fn wheel_over(&mut self, words: &str, points: f32) {
        self.wheel_at(self.place_of(words), points);
    }

    pub(super) fn wheel_at(&mut self, place: Pos2, points: f32) {
        self.frame(vec![
            Event::PointerMoved(place),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, points),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
            },
        ]);
        for _ in 0..60 {
            self.frame(Vec::new());
        }
    }
}

#[test]
fn a_click_allows_only_after_the_time() {
    let mut window = running();
    let asked = window.ask(WHO, "Bash", "rm a.txt");
    window.show();
    for words in [
        "Orquestrador pede permissão",
        "O Claude quer usar:",
        "Bash",
        "rm a.txt",
        texts::END_OF_THE_REQUEST,
    ] {
        assert!(window.sees(words), "{words}");
    }
    assert!(!window.is_enabled());
    let allow = window.place_of(texts::ALLOW);
    window.click_at(allow);
    asked.assert_waits();

    window.wait();
    assert!(window.is_enabled());
    window.click_at(allow);
    asked.assert_received(Decision::Allow);
    window.show();
    assert!(!window.sees(texts::ALLOW));
}

/// The user pressed something that said no.
#[test]
fn a_press_on_the_disabled_button_does_not_count_later() {
    let mut window = running();
    let asked = window.ask(WHO, "Bash", "rm a.txt");
    window.show();
    let allow = window.place_of(texts::ALLOW);
    // The frame with the press is late, and in it the button is already enabled.
    thread::sleep(LEAST_TIME_ON_SCREEN);
    window.mouse(allow, true);
    assert!(window.is_enabled());
    window.mouse(allow, false);
    asked.assert_waits();
    window.click_at(allow);
    asked.assert_received(Decision::Allow);
}

/// The first frame only puts it on the screen, however long that frame takes.
#[test]
fn the_time_starts_in_the_second_frame() {
    let mut window = running();
    let _asked = window.ask(WHO, "Bash", "rm a.txt");
    // As in a real frame, where the window is looked at before anything is drawn.
    window.window.frame();
    let when = |window: &mut DrawnWindow| window.window.office().when_to_allow(Instant::now());
    window.frame(Vec::new());
    assert!(window.sees(texts::ALLOW));
    assert_eq!(when(&mut window), Some(WhenToAllow::WhenVisible));
    window.frame(Vec::new());
    assert!(matches!(when(&mut window), Some(WhenToAllow::At(_))));

    // Also when it comes back.
    for tab in [PersonTab::Adjustments, PersonTab::Messages] {
        window.frame(Vec::new());
        window.window.act(UserAction::OpenTab(WHO, tab));
    }
    window.window.frame();
    window.frame(Vec::new());
    assert!(window.sees(texts::ALLOW));
    assert_eq!(when(&mut window), Some(WhenToAllow::WhenVisible));
}

#[test]
fn a_slow_frame_with_the_whole_click_allows() {
    let mut window = running();
    let asked = window.ask_and_wait();
    let allow = window.place_of(texts::ALLOW);
    window.frame(vec![
        Event::PointerMoved(allow),
        primary(allow, true),
        primary(allow, false),
    ]);
    asked.assert_received(Decision::Allow);
}

#[test]
fn a_click_needs_both_halves_on_the_button() {
    let mut window = running();
    let asked = window.ask_and_wait();
    let allow = window.place_of(texts::ALLOW);
    let other = window.place_of("quer usar:");
    for (press, release) in [(other, allow), (allow, other)] {
        window.mouse(press, true);
        window.mouse(release, false);
        window.frame(vec![primary(press, true), primary(release, false)]);
    }
    // The one that was cancelled is over.
    window.mouse(allow, false);
    asked.assert_waits();
}

#[test]
fn the_keyboard_never_allows() {
    let mut window = running();
    let asked = window.ask_and_wait();
    let allow = window.drawn.place_of(texts::ALLOW).unwrap();
    // The mouse rests on it.
    window.frame(vec![Event::PointerMoved(allow.center())]);
    for key in [Key::Enter, Key::Space] {
        window.press(key);
    }
    let mut was_on_deny = false;
    for _ in 0..40 {
        window.press(Key::Tab);
        let focus = window.screen.place_of_the_focus().unwrap_or(Rect::NOTHING);
        assert!(!focus.intersects(allow), "the focus is on it");
        was_on_deny |= focus.contains(window.place_of(texts::DENY));
    }
    assert!(was_on_deny);
    asked.assert_waits();
}

#[test]
fn an_accessibility_tool_can_only_deny() {
    let mut window = running();
    let asked = window.ask_and_wait();
    let click = |window: &DrawnWindow, name| {
        let (target_node, node) = window.drawn.node(name).unwrap();
        let request = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node,
            data: None,
        };
        let can_click = node.supports_action(Action::Click);
        (can_click, Event::AccessKitActionRequest(request))
    };
    let (can_click, event) = click(&window, texts::ALLOW);
    assert!(!can_click);
    window.frame(vec![event]);
    window.frame(Vec::new());
    asked.assert_waits();

    let (can_click, event) = click(&window, texts::DENY);
    assert!(can_click);
    window.frame(vec![event]);
    asked.assert_received(Decision::Deny);
}

#[test]
fn a_touch_never_allows() {
    let mut window = running();
    let asked = window.ask_and_wait();
    let allow = window.place_of(texts::ALLOW);
    for (phase, pressed) in [(TouchPhase::Start, true), (TouchPhase::End, false)] {
        let touch = Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(1),
            phase,
            pos: allow,
            force: None,
        };
        window.frame(vec![
            touch,
            Event::PointerMoved(allow),
            primary(allow, pressed),
        ]);
    }
    asked.assert_waits();
}

#[test]
fn deny_accepts_the_mouse_enter_and_space_at_any_time() {
    for key in [None, Some(Key::Enter), Some(Key::Space)] {
        let mut window = running();
        let asked = window.ask(WHO, "Bash", &long_details());
        window.show();
        if let Some(key) = key {
            tab_until(&mut window, texts::DENY);
            window.frame(vec![key_event(key, true)]);
        } else {
            let deny = window.place_of(texts::DENY);
            window.click_at(deny);
        }
        asked.assert_received(Decision::Deny);
    }
}

/// The user was holding it for something else.
#[test]
fn a_key_that_is_held_does_not_deny() {
    let mut window = running();
    let asked = window.ask(WHO, "Bash", "rm a.txt");
    window.show();
    window.frame(vec![key_event(Key::Enter, true)]);
    tab_until(&mut window, texts::DENY);
    for _ in 0..3 {
        window.frame(vec![key_event(Key::Enter, true)]);
    }
    asked.assert_waits();
    window.frame(vec![key_event(Key::Enter, false)]);
    window.frame(vec![key_event(Key::Enter, true)]);
    asked.assert_received(Decision::Deny);
}

#[test]
fn a_double_click_decides_only_the_first_request() {
    for button in [texts::ALLOW, texts::DENY] {
        let mut window = running();
        let first = window.ask_and_wait();
        let second = window.ask(WHO, "Write", "b.txt");
        window.frame(Vec::new());
        assert!(window.sees("1 de 2"));
        let place = window.place_of(button);
        window.click_at(place);
        window.click_at(place);
        assert!(first.decision.try_recv().is_ok());
        second.assert_waits();
        assert!(window.sees("b.txt"));
        assert!(!window.sees("1 de"));
        assert!(!window.is_enabled());
    }
}

/// The time, the end of the text, the place in the text and the focus are all of the first one.
#[test]
fn the_second_request_inherits_nothing() {
    let mut window = running();
    let first = window.ask(WHO, "Bash", &long_details());
    let second = window.ask(WHO, "Bash", &long_details());
    window.show();
    window.wheel_over("line 1;", -9_000.0);
    assert!(window.sees("line 200;"));
    window.wait();
    assert!(window.is_enabled());
    tab_until(&mut window, texts::DENY);
    window.press(Key::Enter);
    first.assert_received(Decision::Deny);

    window.show();
    window.wait();
    assert!(window.sees("line 1;"));
    assert!(!window.is_enabled());
    assert_eq!(
        window.window.office().when_to_allow(Instant::now()),
        Some(WhenToAllow::AfterItsEnd)
    );
    window.press(Key::Enter);
    window.press(Key::Space);
    second.assert_waits();
}

#[test]
fn a_request_that_expires_in_the_middle_of_a_click_allows_nothing() {
    let mut window = running();
    let first = window.ask_and_wait();
    let second = window.ask(WHO, "Write", "b.txt");
    window.frame(Vec::new());
    let allow = window.place_of(texts::ALLOW);
    window.mouse(allow, true);
    window.receive(WHO, AgentEvent::PermissionEnded(first.id));
    // This frame already has the second one, in the same place.
    window.mouse(allow, false);
    window.show();
    second.assert_waits();
    assert!(window.sees("b.txt"));
    assert!(window.sees("não espera mais uma resposta"));
    window.receive(WHO, AgentEvent::PermissionEnded(second.id));
    window.mouse(allow, true);
    window.mouse(allow, false);
    assert!(!window.sees(texts::ALLOW));
}

/// The press was on the first one, and the frame of the release already has the second.
#[test]
fn a_press_on_deny_never_reaches_the_next_request() {
    let mut window = running();
    let first = window.ask_and_wait();
    let second = window.ask(WHO, "Write", "b.txt");
    window.frame(Vec::new());
    let deny = window.place_of(texts::DENY);
    window.mouse(deny, true);
    window.receive(WHO, AgentEvent::PermissionEnded(first.id));
    window.mouse(deny, false);
    window.show();
    second.assert_waits();
}

#[test]
fn the_end_of_the_text_has_to_be_on_the_screen() {
    let mut window = running();
    let asked = window.ask(WHO, "Bash", &long_details());
    window.show();
    window.wait();
    assert!(!window.is_enabled());
    assert!(window.sees("linhas abaixo. Vá até o fim para permitir."));
    let allow = window.place_of(texts::ALLOW);
    window.click_at(allow);
    window.wheel_over("line 1;", -300.0);
    assert!(!window.sees("line 1;") && !window.sees("line 200;"));
    assert!(!window.is_enabled());
    window.click_at(allow);
    asked.assert_waits();

    let middle = window.place_of("quer usar:") + vec2(0.0, 100.0);
    window.wheel_at(middle, -9_000.0);
    assert!(window.sees("line 200;"));
    assert!(window.is_enabled());
}

#[test]
fn the_keyboard_goes_to_the_end_of_the_text() {
    let mut window = running();
    let asked = window.ask(WHO, "Bash", &long_details());
    window.show();
    let text = window.place_of("line 2;");
    for _ in 0..40 {
        window.press(Key::Tab);
        let focus = window.screen.place_of_the_focus();
        if focus.is_some_and(|focus| focus.contains(text) && focus.height() < 400.0) {
            break;
        }
    }
    window.press(Key::ArrowDown);
    assert!(!window.sees("line 1;"));
    window.press(Key::PageDown);
    assert!(!window.sees("line 200;"));
    window.press(Key::End);
    assert!(window.sees("line 200;"));
    window.wait();
    assert!(window.is_enabled());
    // Once is enough.
    window.press(Key::Home);
    assert!(window.sees("line 1;"));
    assert!(window.is_enabled());
    assert!(!window.sees("Vá até o fim"));
    let allow = window.place_of(texts::ALLOW);
    window.click_at(allow);
    asked.assert_received(Decision::Allow);
}

/// Each one also forgets a press that began before it.
#[test]
fn it_loses_the_time_when_the_user_may_not_see_it() {
    type Change = fn(&mut DrawnWindow);
    let changes: [(&str, Change, Change); 4] = [
        (
            "focus",
            |window| window.window.focus(false),
            |window| window.window.focus(true),
        ),
        (
            "minimized",
            |window| window.window.minimize(true),
            |window| window.window.minimize(false),
        ),
        (
            "dialog",
            |window| window.window.click_on_the_x(),
            |window| window.window.act(UserAction::DismissDialog),
        ),
        (
            "tab",
            |window| {
                window
                    .window
                    .act(UserAction::OpenTab(WHO, PersonTab::Adjustments));
            },
            |window| {
                window
                    .window
                    .act(UserAction::OpenTab(WHO, PersonTab::Messages));
            },
        ),
    ];
    for (name, hide, show) in changes {
        let mut window = running();
        let asked = window.ask_and_wait();
        let allow = window.place_of(texts::ALLOW);
        window.mouse(allow, true);
        hide(&mut window);
        window.frame(Vec::new());
        window.frame(Vec::new());
        show(&mut window);
        window.mouse(allow, false);
        assert!(asked.decision.try_recv().is_err(), "{name}");
        window.show();
        assert!(!window.is_enabled(), "{name}");
        window.wait();
        assert!(window.is_enabled(), "{name}");
        window.click_at(allow);
        asked.assert_received(Decision::Allow);
    }
}

/// Nobody touches the mouse or the keyboard while the time passes.
#[test]
fn the_window_wakes_when_the_button_can_be_enabled() {
    let mut window = running();
    // Who waits has one now and then, and each one is a frame.
    window.window.act(UserAction::ShowBalloons(false));
    window.window.settle();
    let scene = window.window.next_frame();
    assert!(
        scene.is_none_or(|next| next > DEADLINE),
        "only the card wakes it"
    );
    // The start of the run also wakes it.
    window.wait();
    let _asked = window.ask(WHO, "Bash", "rm a.txt");
    window.show();
    window.window.wakes.store(0, Ordering::SeqCst);
    let start = Instant::now();
    let mut frames = 0;
    while !window.is_enabled() {
        assert!(start.elapsed() < DEADLINE, "nothing woke the window");
        if window.window.wakes.swap(0, Ordering::SeqCst) > 0 {
            window.frame(Vec::new());
            frames += 1;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(frames <= 2, "{frames}");
}

#[test]
fn a_request_of_one_megabyte_is_whole_and_only_a_part_is_drawn() {
    let mut window = running();
    let details = format!("first {} last", "0123456789".repeat(100_000));
    let asked = window.ask(WHO, "Bash", &details);
    window.show();
    let letters: usize = window.drawn.texts.iter().map(|(text, _)| text.len()).sum();
    assert!(letters < 5_000, "{letters}");
    let nodes = window.drawn.nodes.iter();
    let read: usize = nodes.map(|(words, _, _)| words.len()).sum();
    assert!(read < 5_000, "{read}");
    window.wait();
    assert!(window.sees("first 0123"));
    assert!(!window.is_enabled());
    window.wheel_over("first 0123", -9_000_000.0);
    assert!(window.sees(" last"));
    window.wait();
    let allow = window.place_of(texts::ALLOW);
    window.click_at(allow);
    asked.assert_received(Decision::Allow);
}

fn with_a_large_team() -> DrawnWindow {
    running_with(8, "")
}

/// With so many more of each role than at the start, and more words of the user in the request.
fn running_with(more_people: usize, more_words: &str) -> DrawnWindow {
    let mut window = window_with(more_people);
    window.office().request_mut().unwrap().push_str(more_words);
    window.start();
    DrawnWindow::new(window)
}

/// The same in the run of a correction, where both the first request and what to correct have these words.
fn correcting_with(more_people: usize, more_words: &str) -> DrawnWindow {
    let mut window = window_with(more_people);
    let office = window.office();
    office.accept_notice();
    office.request_mut().unwrap().push_str("add a greeting");
    office.request_mut().unwrap().push_str(more_words);
    assert!(office.start().is_ok());
    let mut window = DrawnWindow::new(window);
    super::correction::reject(&mut window, more_words);
    window.click(texts::CORRECT);
    window.settle();
    assert!(window.sees(texts::FIRST_REQUEST));
    assert!(window.window.office().start().is_ok());
    window.settle();
    window
}

fn window_with(more_people: usize) -> TestWindow {
    let mut window = TestWindow::new(0);
    window.office().change_reduce_motion(true);
    for _ in 0..more_people {
        assert!(window.office().add_reviewer());
        assert!(window.office().add_implementer());
    }
    // One more thing in the bar at the top.
    assert!(window.office().change_connectors(true));
    window
}

/// The smallest window with everything that takes height: a notice, a large team, codes, a long name, the sentence
/// about Gemini and another request that waits.
#[test]
fn the_buttons_and_the_text_are_always_in_the_window() {
    let mut window = with_a_large_team();
    let who = Role::Reviewer(1);
    let gone = window.ask(WHO, "Bash", "x");
    window.show();
    window.receive(WHO, AgentEvent::PermissionEnded(gone.id));
    let details = format!("echo \u{202e} {}", "word ".repeat(200));
    let tools = [
        "mcp__a_server_with_a_name__and_a_tool_with_a_long_name",
        "x",
    ];
    let _asked: Vec<Asked> = tools
        .iter()
        .map(|tool| window.ask(who, &tool.repeat(3), &details))
        .collect();
    window.show();
    assert!(window.sees("não espera mais uma resposta"));
    assert!(window.sees(texts::GEMINI_STOPS_AT_A_DENIAL));
    assert!(window.sees(texts::REQUEST_HAS_CODES));
    assert!(window.sees("Nome comprido"));
    let whole = Rect::from_min_size(Pos2::ZERO, LEAST_WINDOW);
    let request_bar = window.drawn.place_of(texts::REQUEST_IS_LOCKED);
    let request_bar = request_bar.unwrap().top();
    for button in [texts::ALLOW, texts::DENY] {
        let place = window.drawn.place_of(button).unwrap();
        assert!(whole.contains_rect(place) && place.height() >= 10.0);
        assert!(
            place.bottom() + 10.0 < request_bar,
            "{button} is behind the bar"
        );
    }
    let title = window.drawn.place_of("pede permissão").unwrap();
    let tabs = window.drawn.place_of(texts::MESSAGES).unwrap();
    assert!(title.top() > tabs.bottom(), "the title is over the tabs");
}

/// The smallest window with everything that takes height and that an agent can cause: the longest notice, a name of a
/// tool with two rows, broken rows, codes and the sentence about Gemini.
pub(super) fn crowded() -> (DrawnWindow, Asked) {
    let mut window = with_a_large_team();
    let gone = window.ask(WHO, &"tool_of_the_notice_".repeat(60), "x");
    window.show();
    window.receive(WHO, AgentEvent::PermissionEnded(gone.id));
    let tool = "mcp__a_server_with_a_name__and_a_tool_with_a_long_name";
    let details = format!("echo \u{202e} {}", "word ".repeat(12));
    let asked = window.ask(Role::Reviewer(1), tool, &details);
    window.show();
    (window, asked)
}

/// What the user has to read before allowing, and the two buttons.
const PARTS_OF_THE_CARD: [&str; 9] = [
    "Revisor 1 pede permissão",
    "O Gemini quer usar:",
    "mcp__a_server",
    "echo ",
    texts::END_OF_THE_REQUEST,
    texts::REQUEST_HAS_CODES,
    texts::GEMINI_STOPS_AT_A_DENIAL,
    texts::ALLOW,
    texts::DENY,
];

/// Almost one row of the text of an agent.
const LEAST_SLACK: f32 = 14.0;

/// The card of [`crowded`] fits, and with a notice it does not.
const ZOOM_WITHOUT_SPACE_FOR_A_NOTICE: f32 = 1.15;

impl DrawnWindow {
    /// Nobody saw it, and a notice tells that.
    fn end_a_request_of_another_agent(&mut self, tool: &str) {
        let gone = self.ask(WHO, tool, "x");
        self.receive(WHO, AgentEvent::PermissionEnded(gone.id));
    }

    fn dismiss_every_notice(&mut self) {
        while self.window.office().notice().is_some() {
            self.window.act(UserAction::DismissNotice);
        }
    }

    fn zoom(&mut self, factor: f32) {
        self.screen.zoom(factor);
        self.show();
    }

    /// The part of the card that is missing or not whole.
    fn cut_part(&self) -> Option<&'static str> {
        self.cut_part_of(&PARTS_OF_THE_CARD)
    }

    fn cut_part_of(&self, parts: &[&'static str]) -> Option<&'static str> {
        let tabs = self.drawn.place_of(texts::MESSAGES).unwrap();
        parts.iter().copied().find(|part| {
            let is_cut = self
                .drawn
                .cut_texts
                .iter()
                .any(|(text, _)| text.contains(part));
            let place = self.drawn.place_of(part);
            is_cut || place.is_none_or(|place| place.top() < tabs.bottom())
        })
    }
}

#[test]
fn the_most_crowded_card_is_whole_in_the_smallest_window() {
    let (mut window, asked) = crowded();
    window.wait();
    assert_eq!(window.cut_part(), None);
    assert!(window.is_enabled());
    let allow = window.place_of(texts::ALLOW);
    window.click_at(allow);
    asked.assert_received(Decision::Allow);
}

/// An agent, or a long request of the user, could otherwise make a request that can only be denied.
#[test]
fn every_card_is_whole_in_the_smallest_window_without_zoom() {
    let long_request = "One more thing to do.\n".repeat(40);
    let long_name = "mcp__a_server_with_a_name__and_a_tool_with_a_long_name";
    let who = Role::Reviewer(1);
    let mut failures = Vec::new();
    let no_request = "";
    for (begin, people, request) in [
        (
            running_with as fn(usize, &str) -> DrawnWindow,
            0,
            no_request,
        ),
        (running_with, 0, &long_request),
        (running_with, 8, no_request),
        (running_with, 8, &long_request),
        (correcting_with, 0, &long_request),
        (correcting_with, 8, &long_request),
    ] {
        let mut window = begin(people, request);
        // The card has some space left.
        window.screen.window.y = LEAST_WINDOW.y - LEAST_SLACK;
        for notice in ["", "Bash", &"tool_of_the_notice_".repeat(60)] {
            for tool in ["Bash", long_name, &long_name.repeat(3)] {
                for lines in [2, 3, 60] {
                    let details = format!("echo \u{202e}{}", "\nline".repeat(lines - 1));
                    if !notice.is_empty() {
                        window.end_a_request_of_another_agent(notice);
                    }
                    let asked = window.ask(who, tool, &details);
                    window.show();
                    let case = format!(
                        "{people} more, {} letters of request, {} of notice, {} of tool, {lines} lines",
                        request.len(),
                        notice.len(),
                        tool.len()
                    );
                    if window.sees("O pedido não cabe") {
                        failures.push(case);
                    } else {
                        let cut = window.cut_part_of(&[
                            "Revisor 1 pede permissão",
                            "O Gemini quer usar:",
                            texts::REQUEST_HAS_CODES,
                            texts::GEMINI_STOPS_AT_A_DENIAL,
                            texts::ALLOW,
                            texts::DENY,
                        ]);
                        assert_eq!(cut, None, "{case}");
                    }
                    window.receive(who, AgentEvent::PermissionEnded(asked.id));
                    window.dismiss_every_notice();
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The words of the agent do not tell it, so the program has to, and the buttons still have their place.
#[test]
fn a_command_that_may_run_unprotected_tells_it_before_the_click() {
    let who = Role::Implementer(1);
    let mut window = window_with(8);
    assert!(window.office().change_agent(who, AgentKind::Codex));
    window.start();
    let mut window = DrawnWindow::new(window);
    window.screen.window.y = LEAST_WINDOW.y - LEAST_SLACK;
    window.end_a_request_of_another_agent(&"tool_of_the_notice_".repeat(60));
    for may_run_unprotected in [true, false] {
        let details = format!("echo \u{202e}{}", "\nline".repeat(60));
        let (request, asked) = Asked::with("commandExecution", &details);
        let request = request.with_unprotected_run(may_run_unprotected);
        window.receive(who, AgentEvent::Permission(request));
        window.show();

        let is_told = window.sees(texts::MAY_RUN_UNPROTECTED);
        assert_eq!(is_told, may_run_unprotected);
        let mut parts = vec![
            "Implementador 1 pede permissão",
            texts::REQUEST_HAS_CODES,
            texts::ALLOW,
            texts::DENY,
        ];
        parts.extend(may_run_unprotected.then_some(texts::MAY_RUN_UNPROTECTED));
        assert_eq!(window.cut_part_of(&parts), None);
        window.receive(who, AgentEvent::PermissionEnded(asked.id));
    }
}

/// The bar at the bottom gives its height to the card for the whole run, so nothing moves when an agent asks.
#[test]
fn a_long_request_of_the_user_can_still_be_read_during_a_run() {
    let short = running();
    let place = short.drawn.place_of(texts::REQUEST_IS_LOCKED).unwrap();
    let mut long = running_with(0, &"One more thing to do.\n".repeat(40));
    assert_eq!(long.drawn.place_of(texts::REQUEST_IS_LOCKED), Some(place));

    let _asked = long.ask(WHO, "Bash", "rm a.txt");
    long.show();
    assert_eq!(long.drawn.place_of(texts::REQUEST_IS_LOCKED), Some(place));
    let field = |window: &DrawnWindow| window.drawn.whole_place_of("One more thing").unwrap();
    let before = field(&long);
    long.wheel_at(pos2(200.0, place.center().y), -9_000.0);
    let after = field(&long);
    assert!(after.top() < before.top());
    assert!(after.bottom() <= LEAST_WINDOW.y, "{after}");
}

/// It was in two short lines in the corner, higher than the field.
#[test]
fn why_the_request_is_locked_is_one_line_in_the_middle_of_the_field() {
    let window = running_with(0, "One more thing to do.");
    let words = window.drawn.place_of(texts::REQUEST_IS_LOCKED).unwrap();
    assert!(words.height() < 20.0, "{words}");
    let field = window.drawn.boxes.iter().filter(|area| {
        area.left() < 20.0 && area.width() < LEAST_WINDOW.x - 30.0 && area.top() > 500.0
    });
    let field = field.copied().reduce(Rect::union).unwrap();
    let away = words.center().y - field.center().y;
    assert!(away.abs() < 2.0, "{away}");
    assert!(field.right() < words.left(), "{field} and {words}");
}

/// Without the title nobody knows who asks, and without the name of the tool, what for.
#[test]
fn a_card_that_does_not_fit_allows_nothing_and_can_be_denied() {
    for zoom in [1.3, 1.4] {
        let (mut window, asked) = crowded();
        window.zoom(zoom);
        window.wait();
        window.wait();
        assert!(window.cut_part().is_some(), "{zoom}");
        assert!(!window.is_enabled(), "{zoom}");
        let allow = window.place_of(texts::ALLOW);
        window.click_at(allow);
        window.frame(vec![primary(allow, true), primary(allow, false)]);
        asked.assert_waits();
        assert!(window.sees("O pedido não cabe na janela."), "{zoom}");
        assert_eq!(
            window.window.office().when_to_allow(Instant::now()),
            Some(WhenToAllow::WhenItFits)
        );
        let deny = window.place_of(texts::DENY);
        window.click_at(deny);
        asked.assert_received(Decision::Deny);
    }
}

/// Whatever the zoom is, what can be allowed can be read.
#[test]
fn it_is_only_enabled_when_every_part_is_on_the_screen() {
    let (mut window, _asked) = crowded();
    let mut enabled = 0;
    for tenths in 5_u8..=14 {
        window.zoom(f32::from(tenths) / 10.0);
        window.wait();
        assert_eq!(
            window.is_enabled(),
            window.cut_part().is_none(),
            "{tenths}: {:?}",
            window.cut_part()
        );
        enabled += u8::from(window.is_enabled());
    }
    assert!((6..10).contains(&enabled), "{enabled}");
}

/// The queue remembers that the end was seen, and that is not enough. Each change also comes in the middle of a click.
#[test]
fn a_card_that_stops_fitting_loses_its_time_and_the_click() {
    type Change = fn(&mut DrawnWindow);
    let changes: [(&str, Change, Change, Change); 3] = [
        (
            "notice",
            |window| {
                window.window.act(UserAction::DismissNotice);
                window.zoom(ZOOM_WITHOUT_SPACE_FOR_A_NOTICE);
            },
            |window| window.end_a_request_of_another_agent("Bash"),
            |window| window.window.act(UserAction::DismissNotice),
        ),
        (
            "zoom",
            |_| {},
            |window| window.screen.zoom(1.4),
            |window| window.screen.zoom(1.0),
        ),
        (
            "window",
            |window| {
                window.screen.window = LEAST_WINDOW * 1.4;
                window.zoom(1.4);
            },
            |window| window.screen.window = LEAST_WINDOW,
            |window| window.screen.window = LEAST_WINDOW * 1.4,
        ),
    ];
    for (name, prepare, cut, restore) in changes {
        let (mut window, asked) = crowded();
        prepare(&mut window);
        window.wait();
        assert!(window.is_enabled(), "{name}");
        let allow = window.place_of(texts::ALLOW);
        window.mouse(allow, true);
        cut(&mut window);
        // The same frame that cuts it has the end of the click.
        window.mouse(allow, false);
        window.show();
        asked.assert_waits();
        assert!(!window.is_enabled(), "{name}");
        assert!(window.sees("diminua o zoom"), "{name}");
        assert!(window.sees("feche o aviso do alto"), "{name}");

        restore(&mut window);
        window.show();
        assert!(!window.is_enabled(), "{name}: the time starts again");
        window.mouse(allow, false);
        asked.assert_waits();
        window.wait();
        assert!(window.is_enabled(), "{name}");

        // The user holds the button while it is cut and until it could be allowed again.
        window.mouse(allow, true);
        cut(&mut window);
        window.show();
        assert!(window.sees("O pedido não cabe"), "{name}");
        restore(&mut window);
        window.show();
        window.wait();
        assert!(window.is_enabled(), "{name}");
        window.mouse(allow, false);
        asked.assert_waits();
        window.click_at(allow);
        asked.assert_received(Decision::Allow);
    }
}

/// "Negar" is the same button in the whole card and in the short one, and another one for each request.
#[test]
fn the_focus_and_a_click_on_deny_cross_the_two_cards() {
    for starts_whole in [true, false] {
        // Here the notice decides whether the card fits, and "Negar" stays where it is.
        let (mut window, asked) = crowded();
        window.zoom(ZOOM_WITHOUT_SPACE_FOR_A_NOTICE);
        if starts_whole {
            window.window.act(UserAction::DismissNotice);
            window.show();
        }
        let swap = |window: &mut DrawnWindow, to_whole: bool| {
            if to_whole {
                window.window.act(UserAction::DismissNotice);
            } else {
                window.end_a_request_of_another_agent("Bash");
            }
            window.show();
            assert_eq!(window.sees("O pedido não cabe"), !to_whole);
        };
        assert_eq!(window.sees("O pedido não cabe"), !starts_whole);
        for _ in 0..60 {
            if window.has_the_focus(texts::DENY) {
                break;
            }
            window.press(Key::Tab);
        }
        assert!(window.has_the_focus(texts::DENY));
        swap(&mut window, !starts_whole);
        assert!(window.has_the_focus(texts::DENY), "{starts_whole}");

        let deny = window.place_of(texts::DENY);
        window.mouse(deny, true);
        swap(&mut window, starts_whole);
        asked.assert_waits();
        let next = window.ask(WHO, "Bash", "rm a.txt");
        window.mouse(deny, false);
        asked.assert_received(Decision::Deny);

        window.show();
        assert!(window.sees("Orquestrador pede permissão"));
        assert!(!window.has_the_focus(texts::DENY));
        window.press(Key::Enter);
        next.assert_waits();
    }
}

/// The two signs of the program have two explanations, each one only when it is needed.
#[test]
fn a_broken_row_and_a_code_are_explained_apart() {
    for (details, is_broken, has_codes) in [
        ("rm a.txt".to_owned(), false, false),
        ("word ".repeat(20), true, false),
        // An agent cannot write the sign of a broken row.
        ("a ↩ b".to_owned(), false, true),
        (format!("\u{202e}{}", "word ".repeat(20)), true, true),
    ] {
        let mut window = running();
        let _asked = window.ask(WHO, "Bash", &details);
        window.show();
        let marks = window.drawn.texts.iter();
        let marks = marks.filter(|(text, _)| text == texts::BROKEN_ROW).count();
        assert_eq!(marks > 0, is_broken, "{details}");
        assert_eq!(window.sees(texts::WHAT_A_BROKEN_ROW_IS), is_broken);
        assert_eq!(window.sees(texts::REQUEST_HAS_CODES), has_codes);
    }
}

/// It can read what is on the screen, and it can still only deny.
#[test]
fn an_accessibility_tool_reads_the_request() {
    let words = |window: &DrawnWindow| -> Vec<String> {
        let nodes = window.drawn.nodes.iter();
        nodes.map(|(words, _, _)| words.clone()).collect()
    };
    let mut window = running();
    let long_line = "word ".repeat(20);
    let details = format!("{long_line}\n{}", long_details());
    let asked = window.ask(WHO, "Bash", &details);
    window.show();
    let read = words(&window);
    for expected in [
        "✋ Orquestrador pede permissão",
        "O Claude quer usar:",
        "Bash",
    ] {
        assert!(read.iter().any(|words| words == expected), "{expected}");
    }
    // As the agent wrote it, without the marks of the screen.
    let start = format!("{}: {long_line}\nline 1;\nline 2;", texts::REQUEST_DETAILS);
    let of_the_request = |read: &[String]| {
        let found = read.iter().find(|words| words.contains(";\nline "));
        found.cloned().unwrap()
    };
    assert!(of_the_request(&read).starts_with(&start));
    assert!(!of_the_request(&read).contains("line 200;"));

    window.wheel_over("line 1;", -9_000.0);
    let read = words(&window);
    assert!(of_the_request(&read).ends_with("line 200;"));
    assert!(!of_the_request(&read).contains("line 1;"));
    for (words, _, node) in &window.drawn.nodes {
        let is_of_the_request = words == "Bash" || words.contains("line 200;");
        assert!(!is_of_the_request || !node.supports_action(Action::Click));
    }
    asked.assert_waits();
}

/// Such as a window of egui: the user clicks on what is seen.
#[test]
fn what_is_over_the_button_gets_the_click() {
    let mut window = running();
    let asked = window.ask_and_wait();
    let allow = window.drawn.place_of(texts::ALLOW).unwrap();
    window.cover = Some(allow.expand(10.0));
    window.show();
    assert!(window.is_enabled());
    window.click_at(allow.center());
    asked.assert_waits();
    window.cover = None;
    window.show();
    window.click_at(allow.center());
    asked.assert_received(Decision::Allow);
}

/// A row that passes the edge of its box would hide its end.
#[test]
fn every_row_fits_in_its_box() {
    let mut window = running();
    let _asked = window.ask(WHO, "Bash", &"W".repeat(2_000));
    window.show();
    let rows: Vec<Rect> = window
        .drawn
        .texts
        .iter()
        .filter(|(text, _)| text.starts_with("WWW") || text == texts::BROKEN_ROW)
        .map(|(_, place)| *place)
        .collect();
    assert!(rows.len() > 6);
    let marks = || {
        window
            .drawn
            .texts
            .iter()
            .filter(|(text, _)| text == texts::BROKEN_ROW)
    };
    assert!(marks().count() > 3);
    for (_, mark) in marks() {
        let is_covered = |row: &&Rect| row.right() > mark.left() + 0.5 && row.width() > 20.0;
        assert_eq!(rows.iter().find(is_covered), None);
    }
    for row in rows {
        let is_inside = |area: &Rect| area.shrink(4.0).contains_rect(row) && area.width() < 450.0;
        assert!(window.drawn.boxes.iter().any(is_inside), "{row:?}");
    }
}

/// The question comes to the user, but not to what the user is typing.
#[test]
fn a_new_request_takes_no_focus() {
    let mut window = running();
    window.window.act(UserAction::OpenPerson(WHO));
    window.show();
    tab_until(&mut window, texts::ADJUSTMENTS);
    let asked = window.ask(Role::Reviewer(1), "Bash", "rm a.txt");
    window.show();
    assert!(window.sees("Revisor 1 pede permissão"));
    let card = window.place_of("pede permissão").y;
    let focus = window.screen.place_of_the_focus();
    assert!(focus.is_none_or(|focus| focus.bottom() < card));
    window.press(Key::Space);
    asked.assert_waits();
}
