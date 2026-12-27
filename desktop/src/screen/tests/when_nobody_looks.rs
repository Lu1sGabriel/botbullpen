//! When the office moves by itself, and that nothing of a run is lost while it does not.

use super::*;

const A_WHILE: Duration = Duration::from_millis(1_200);

/// What the agent does when the test says so.
#[derive(Clone, Copy)]
enum Order {
    AskForPermission,
    /// This role and the next ones end their work.
    End,
    Fail,
}

struct ObedientAgent {
    orders: Mutex<Receiver<Order>>,
    is_ending: std::sync::atomic::AtomicBool,
}

impl Agent for ObedientAgent {
    fn check_project(&self, _folder: &Path) -> Result<(), AgentError> {
        Ok(())
    }

    fn run(
        &self,
        _task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        // Nobody may be listening after the end of the test.
        let _ = events.send(AgentEvent::Started { model: None });
        let mut decisions = Vec::new();
        while !cancel.is_cancelled() {
            if self.is_ending.load(Ordering::SeqCst) {
                return Ok("done".to_owned());
            }
            let order = self.orders.lock().unwrap().try_recv();
            match order {
                Ok(Order::AskForPermission) => {
                    let (reply, decision) = sync_channel(1);
                    decisions.push(decision);
                    let request = PermissionRequest::new("Bash".to_owned(), "ls".to_owned(), reply);
                    let _ = events.send(AgentEvent::Permission(request));
                }
                Ok(Order::End) => self.is_ending.store(true, Ordering::SeqCst),
                Ok(Order::Fail) => return Err(AgentError::ProgramNotFound),
                Err(_) => thread::sleep(Duration::from_millis(1)),
            }
        }
        Err(AgentError::Cancelled)
    }
}

fn is_working(window: &mut TestWindow) -> bool {
    window.office().status_of(Role::Orchestrator) == DeskStatus::Working
}

/// The orchestrator types, which moves about six times in a second, and nothing else is about to happen.
fn at_work() -> TestWindow {
    let mut window = TestWindow::new(0);
    window.start();
    quiet(&mut window);
    window
}

fn quiet(window: &mut TestWindow) {
    window.run_until(is_working);
    window.settle();
    // "Salvo" also sets the alarm, to leave the screen.
    window.app.insert_resource(Toasts::default());
}

/// How many times the time alone woke the window.
fn wakes_of_the_scene_in(window: &mut TestWindow, time: Duration) -> usize {
    let wakes = window.count_wakes_of_the_alarm();
    window.frame();
    window.wakes_in(time);
    wakes.load(Ordering::SeqCst)
}

/// The user has two monitors, and leaves the office on the other one.
#[test]
fn without_the_focus_the_office_moves_as_before() {
    let mut window = at_work();
    window.focus(false);
    let wakes = wakes_of_the_scene_in(&mut window, A_WHILE);
    assert!((3..=9).contains(&wakes), "{wakes}");
    assert!(!window.stands_still());
}

#[test]
fn under_a_full_screen_the_window_only_looks_whether_it_ended() {
    let mut window = at_work();
    window.focus(false);
    window.cover_with_a_full_screen(true);
    let wakes = wakes_of_the_scene_in(&mut window, Duration::from_millis(2_500));
    // One look in each second: how many fit depends on how long ago the last one was.
    assert!((1..=3).contains(&wakes), "{wakes}");

    // No message of Windows tells that it ended: what wakes the window is its own next look.
    window.cover_with_a_full_screen(false);
    let wakes = window.wakes_in(Duration::from_millis(2_500));
    assert!(wakes >= 5, "{wakes}");
}

/// It is the only thing that wakes the window, also when nobody works: the user may close the full screen at any moment.
#[test]
fn a_covered_office_at_rest_looks_too() {
    let mut window = TestWindow::new(0);
    window.settle();
    window.app.insert_resource(Toasts::default());
    window.focus(false);
    window.cover_with_a_full_screen(true);
    let wakes = wakes_of_the_scene_in(&mut window, Duration::from_millis(2_500));
    assert!((1..=3).contains(&wakes), "{wakes}");
}

/// Nobody drew what happened under the full screen, so the first picture after it may not have anybody on the way: they
/// would jump. And who says goodbye waits until somebody can see it.
#[test]
fn under_a_full_screen_everybody_is_where_they_belong() {
    let mut window = at_work();
    window.focus(false);
    let finishes = |window: &mut TestWindow, role| {
        let event = AgentEvent::Finished;
        window
            .office()
            .receive(BridgeEvent::Run(RunEvent::Agent { role, event }));
        window.frame();
    };
    finishes(&mut window, Role::Orchestrator);
    assert!(somebody_walks(&window), "with the sheet of the plan");

    window.cover_with_a_full_screen(true);
    window.frame();
    assert!(!somebody_walks(&window));
    finishes(&mut window, Role::Implementer(1));
    assert!(!somebody_walks(&window), "also who finishes there");
    assert_eq!(window.next_frame(), None, "for the scene nobody sees it");

    window.cover_with_a_full_screen(false);
    window.frame();
    assert!(!somebody_walks(&window));
    assert!(!window.stands_still());
}

fn somebody_walks(window: &TestWindow) -> bool {
    let living = window.app.world().resource::<LivingOffice>();
    let mut people = living.scene.as_ref().unwrap().characters.iter();
    people.any(|person| person.pose.is_walking())
}

/// The office, the street, the invented office of the introduction and the interface: one decision for all.
#[test]
fn everything_that_moves_follows_the_same_decision() {
    type Change = fn(&mut TestWindow);
    let cases: [(&str, Change, bool); 5] = [
        ("with the focus", |window| window.focus(true), true),
        ("on the other monitor", |_| {}, true),
        (
            "with the setting",
            |window| {
                window
                    .office()
                    .change_stop_animations_in_another_program(true);
            },
            false,
        ),
        (
            "covered",
            |window| window.cover_with_a_full_screen(true),
            false,
        ),
        (
            "less movement",
            |window| window.office().change_reduce_motion(true),
            false,
        ),
    ];
    for has_introduction in [false, true] {
        for (name, change, moves) in cases {
            let mut window = TestWindow::new(0);
            window.settle();
            if has_introduction {
                window.office().begin_introduction(Instant::now());
                assert_eq!(window.office().panel(), Panel::Introduction);
            }
            window.focus(false);
            change(&mut window);
            window.frame();
            let living = window.app.world().resource::<LivingOffice>();
            let shown = living.shown_office().unwrap();
            let a_moment = Duration::from_secs(30);
            let soon = |next: Option<Duration>| next.is_some_and(|next| next < a_moment);
            assert_eq!(soon(shown.scene.next_frame), moves, "{name}: the office");
            assert_eq!(living.has_less_movement, !moves, "{name}: the interface");
            if !has_introduction {
                let street = shown.street.next_frame;
                assert_eq!(street.is_some(), moves, "{name}: the street");
                assert!(moves || shown.street.now.passers.is_empty(), "{name}");
            }
        }
    }
}

#[test]
fn with_the_setting_the_office_stands_still_until_the_user_comes_back() {
    let mut window = at_work();
    window.act(UserAction::StopAnimationsInAnotherProgram(true));
    quiet(&mut window);
    assert!(!window.stands_still(), "the window has the focus");

    window.focus(false);
    assert_eq!(wakes_of_the_scene_in(&mut window, A_WHILE), 0);
    assert!(window.stands_still());

    window.focus(true);
    window.frame();
    assert!(!window.stands_still());
    assert!(window.wakes_in(A_WHILE) >= 3);
}

/// The alarm of the scene does nothing here, so only the run itself can wake the window.
#[test]
fn a_run_wakes_the_window_however_it_sleeps() {
    type Sleep = fn(&mut TestWindow);
    type News = fn(&mut TestWindow) -> bool;
    let sleeps: [(&str, Sleep); 3] = [
        ("minimized", |window| window.minimize(true)),
        ("covered", |window| window.cover_with_a_full_screen(true)),
        ("with the setting", |window| {
            window
                .office()
                .change_stop_animations_in_another_program(true);
        }),
    ];
    let failed: News = |window| {
        let outcome = window.office().outcome_view();
        outcome.is_some_and(|outcome| outcome.kind == OutcomeKind::Failed)
    };
    let news: [(&str, Order, News); 3] = [
        ("a request", Order::AskForPermission, |window| {
            window.office().current_request().is_some()
        }),
        ("the end", Order::End, |window| {
            let outcome = window.office().outcome_view();
            outcome.is_some_and(|outcome| outcome.kind != OutcomeKind::Failed)
        }),
        ("an error", Order::Fail, failed),
    ];
    for (sleep_name, sleep) in sleeps {
        for (news_name, order, has_arrived) in news {
            let (orders, received) = std::sync::mpsc::channel();
            let mut window = TestWindow::with_agent(ObedientAgent {
                orders: Mutex::new(received),
                is_ending: false.into(),
            });
            window.start();
            quiet(&mut window);
            window.focus(false);
            sleep(&mut window);
            let silent: Wake = Arc::new(|| {});
            window
                .app
                .insert_resource(FrameAlarm::start(silent).unwrap());
            window.frame();
            assert!(!has_arrived(&mut window), "{sleep_name}: {news_name}");

            orders.send(order).unwrap();
            window.run_until(has_arrived);
        }
    }
}
