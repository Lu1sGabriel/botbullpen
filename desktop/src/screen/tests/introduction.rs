//! The introduction as the user goes through it, with an invented computer: nothing is installed, no login opens and no
//! page either.

use std::collections::{HashMap, VecDeque};
use std::io;

use botbullpen::agent_installation::{
    Account, InstallFailure, InstallationEnd, SetupCheck, SetupProgram, recipe_of,
};

use super::*;
use crate::office_state::{InstallProgress, IntroductionStep, SetupRow};
use crate::screen::introduction_jobs::IntroductionJobs;
use crate::texts::introduction as words;

/// A click right after a step changed does not count.
const TIME_TO_SEE: Duration = Duration::from_millis(520);

/// What was asked to the computer, and what is in it.
#[derive(Default)]
struct Computer {
    found: Mutex<HashMap<SetupProgram, SetupCheck>>,
    asked: Mutex<Vec<String>>,
    /// Without one, an installation works.
    failures: Mutex<VecDeque<InstallFailure>>,
    /// An installation, or a login, only ends when it is cancelled.
    is_slow: bool,
    /// The login is closed without a session.
    is_shy: bool,
    has_browser: bool,
}

impl Computer {
    fn empty() -> Self {
        let missing = SetupProgram::ALL.map(|program| (program, SetupCheck::NotInstalled));
        Self {
            found: Mutex::new(missing.into()),
            has_browser: true,
            ..Self::default()
        }
    }

    fn put(&self, program: SetupProgram, account: Account) {
        let check = SetupCheck::Installed {
            version: Some("1.2.3".to_owned()),
            account,
        };
        self.found.lock().unwrap().insert(program, check);
    }

    fn note(&self, what: String) {
        self.asked.lock().unwrap().push(what);
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn install(&self, program: SetupProgram, cancel: &CancelToken) -> InstallationEnd {
        self.note(format!("install {program:?}"));
        while self.is_slow && !cancel.is_cancelled() {
            thread::sleep(Duration::from_millis(1));
        }
        let failure = self.failures.lock().unwrap().pop_front();
        let result = if cancel.is_cancelled() {
            Err(InstallFailure::Cancelled)
        } else if let Some(failure) = failure {
            Err(failure)
        } else {
            let account = if program == SetupProgram::Git {
                Account::NotNeeded
            } else {
                Account::SignedOut
            };
            self.put(program, account);
            Ok(())
        };
        InstallationEnd {
            result,
            details: "words of the installer".to_owned(),
        }
    }

    fn source(self: &Arc<Self>) -> SetupSource {
        let [to_check, to_install, to_sign_in, to_open] = [(); 4].map(|()| Arc::clone(self));
        SetupSource {
            check: Arc::new(move |order, _| to_check.found.lock().unwrap()[&order.program].clone()),
            install: Arc::new(move |order, cancel| to_install.install(order.program, cancel)),
            sign_in: Arc::new(move |order, cancel| {
                to_sign_in.note(format!("sign in {:?}", order.program));
                while to_sign_in.is_slow && !cancel.is_cancelled() {
                    thread::sleep(Duration::from_millis(1));
                }
                if !to_sign_in.is_shy {
                    to_sign_in.put(order.program, Account::SignedIn);
                }
                Ok(())
            }),
            open_page: Arc::new(move |address| {
                to_open.note(address.as_str().to_owned());
                if to_open.has_browser {
                    Ok(())
                } else {
                    Err(io::ErrorKind::NotFound.into())
                }
            }),
        }
    }
}

fn window_with(computer: &Arc<Computer>) -> DrawnWindow {
    let mut window = TestWindow::new(0);
    let wakes = Arc::clone(&window.wakes);
    let wake: Wake = Arc::new(move || {
        wakes.fetch_add(1, Ordering::SeqCst);
    });
    let jobs = IntroductionJobs::new(computer.source(), wake);
    window.app.insert_non_send(jobs);
    DrawnWindow::new(window)
}

/// At the step of the programs, with what was found, and seen for long enough.
fn at_the_programs(computer: &Arc<Computer>) -> DrawnWindow {
    let mut window = window_with(computer);
    window.window.act(UserAction::PreparePrograms);
    settle(&mut window);
    window
}

/// Until nothing of the introduction is going on.
fn settle(window: &mut DrawnWindow) {
    window.window.settle();
    thread::sleep(TIME_TO_SEE);
    window.frame(Vec::new());
    window.frame(Vec::new());
}

fn step(window: &mut DrawnWindow) -> IntroductionStep {
    window.window.office().introduction().unwrap().step()
}

fn is_installed(row: &SetupRow) -> bool {
    row.install == InstallProgress::Installed
}

fn sees(window: &DrawnWindow, text: &str) -> bool {
    window.drawn.place_of(text).is_some()
}

#[test]
fn the_whole_way_with_the_mouse() {
    let computer = Arc::new(Computer::empty());
    let mut window = window_with(&computer);
    window.window.office().begin_introduction(Instant::now());
    settle(&mut window);
    assert!(sees(&window, words::WELCOME_TITLE));
    assert_eq!(window.drawn.cut_texts, []);

    window.click(words::BEGIN);
    settle(&mut window);
    assert!(sees(&window, "https://claude.ai/install.ps1") || sees_part(&window, "claude.ai"));
    assert_eq!(computer.asked(), [""; 0], "nothing before the click");

    window.click(words::INSTALL_ALL);
    settle(&mut window);
    let expected = ["Claude", "Antigravity", "Codex", "Git"].map(|name| format!("install {name}"));
    assert_eq!(computer.asked(), expected);
    let rows = window.window.office().introduction().unwrap().rows();
    assert!(rows.iter().all(is_installed));

    window.click(words::CONTINUE);
    settle(&mut window);
    for (program, button) in [
        ("Claude", "Entrar: Claude Code"),
        ("Antigravity", "Entrar: Antigravity"),
        ("Codex", "Entrar: Codex"),
    ] {
        assert_eq!(step(&mut window), IntroductionStep::SignIn);
        click_the_button(&mut window, button);
        settle(&mut window);
        assert_eq!(computer.asked().last(), Some(&format!("sign in {program}")));
    }
    assert_eq!(step(&mut window), IntroductionStep::End);
    assert!(sees(&window, words::speech::ALL_READY));

    window.click(words::TO_THE_OFFICE);
    assert_eq!(window.window.office().panel(), Panel::Closed);
    let settings = window.window.office().settings();
    assert!(!settings.is_introduction_unfinished);
}

/// By the name that a screen reader says: the word on the button is also in the text above it.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a place on the screen is small"
)]
fn click_the_button(window: &mut DrawnWindow, name: &str) {
    let mut nodes = window.drawn.nodes.iter();
    let (.., node) = nodes.find(|(label, ..)| label == name).expect(name);
    let place = node.bounds().expect(name);
    let center = Pos2::new(
        f64::midpoint(place.x0, place.x1) as f32,
        f64::midpoint(place.y0, place.y1) as f32,
    );
    window.frame(vec![Event::PointerMoved(center)]);
    window.frame(vec![primary(center, true)]);
    window.frame(vec![primary(center, false)]);
    window.frame(Vec::new());
}

fn sees_part(window: &DrawnWindow, part: &str) -> bool {
    let mut texts = window.drawn.texts.iter();
    texts.any(|(text, area)| text.contains(part) && area.is_positive())
}

/// Enter on the button of the step before never gets to the one that installs.
#[test]
fn the_button_that_installs_never_begins_with_the_focus() {
    let computer = Arc::new(Computer::empty());
    let mut window = window_with(&computer);
    window.window.office().begin_introduction(Instant::now());
    settle(&mut window);
    let focus_on = |window: &mut DrawnWindow, words: &str| {
        for _ in 0..60 {
            let place = window.drawn.place_of(words).unwrap().center();
            let focus = window.screen.place_of_the_focus();
            if focus.is_some_and(|focus| focus.contains(place)) {
                return;
            }
            window.press(Key::Tab);
        }
        panic!("the keyboard does not get to {words}");
    };
    focus_on(&mut window, words::BEGIN);
    window.press(Key::Enter);
    settle(&mut window);
    assert_eq!(step(&mut window), IntroductionStep::Programs);
    let install = window.place_of(words::INSTALL_ALL);
    let focus = window.screen.place_of_the_focus();
    assert!(focus.is_none_or(|focus| !focus.contains(install)));
    window.press(Key::Enter);
    window.press(Key::Space);
    settle(&mut window);
    assert_eq!(computer.asked(), [""; 0]);

    focus_on(&mut window, words::INSTALL_ALL);
    window.press(Key::Enter);
    settle(&mut window);
    assert_eq!(computer.asked().len(), 4, "it is a button as any other");
}

#[test]
fn a_program_that_is_not_marked_is_not_installed() {
    let computer = Arc::new(Computer::empty());
    let mut window = at_the_programs(&computer);
    window.click("Codex");
    assert!(sees(&window, words::INSTALL_MARKED));
    window.click(words::INSTALL_MARKED);
    settle(&mut window);
    assert!(!computer.asked().contains(&"install Codex".to_owned()));
    assert_eq!(computer.asked().len(), 3);
}

#[test]
fn a_failure_tells_what_to_do_and_only_that_one_is_tried_again() {
    let computer = Arc::new(Computer::empty());
    computer
        .failures
        .lock()
        .unwrap()
        .push_back(InstallFailure::NoInternet);
    let mut window = at_the_programs(&computer);
    window.click(words::INSTALL_ALL);
    settle(&mut window);
    assert!(sees_part(&window, "Confira a internet"));
    assert!(sees(&window, words::speech::HAS_FAILED));
    assert!(
        !sees_part(&window, "words of the installer"),
        "only when asked"
    );
    window.click(words::DETAILS);
    settle(&mut window);
    assert!(sees_part(&window, "words of the installer"));

    window.click(words::OFFICIAL_PAGE);
    settle(&mut window);
    let page = recipe_of(SetupProgram::Claude).page;
    assert_eq!(computer.asked()[4..], [page.as_str()]);

    window.click(texts::TRY_AGAIN);
    settle(&mut window);
    assert_eq!(computer.asked()[5..], ["install Claude"]);
    assert!(sees(&window, words::speech::INSTALLED));
}

#[test]
fn a_failure_does_not_hold_the_user() {
    let computer = Arc::new(Computer::empty());
    computer
        .failures
        .lock()
        .unwrap()
        .push_back(InstallFailure::NoInternet);
    let mut window = at_the_programs(&computer);
    window.click(words::INSTALL_ALL);
    settle(&mut window);

    window.click(words::CONTINUE);
    settle(&mut window);

    assert_eq!(step(&mut window), IntroductionStep::SignIn);
}

#[test]
fn a_link_opens_only_the_address_of_the_recipe() {
    let computer = Arc::new(Computer {
        has_browser: false,
        ..Computer::empty()
    });
    let mut window = at_the_programs(&computer);
    let recipe = recipe_of(SetupProgram::Claude);
    window.click(recipe.terms[0].name);
    settle(&mut window);
    let address = recipe.terms[0].address.as_str();
    assert_eq!(computer.asked(), [address]);
    assert!(sees(&window, words::PAGE_DID_NOT_OPEN) && sees(&window, address));
}

#[test]
fn closing_during_an_installation_asks_and_then_ends_it() {
    let computer = Arc::new(Computer {
        is_slow: true,
        ..Computer::empty()
    });
    let mut window = at_the_programs(&computer);
    window.click(words::INSTALL_ALL);
    window.window.run_until(|_| !computer.asked().is_empty());
    window.window.click_on_the_x();
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(!window.window.exits());
    assert!(sees(&window, words::CLOSE_TITLE));

    window.click(words::CANCEL_AND_CLOSE);
    window.window.run_until(|window| window.exits());
    assert_eq!(computer.asked().len(), 1, "the others did not begin");
}

#[test]
fn the_rest_of_the_window_works_during_an_installation() {
    let computer = Arc::new(Computer {
        is_slow: true,
        ..Computer::empty()
    });
    let mut window = at_the_programs(&computer);
    window.click(words::INSTALL_ALL);
    window.frame(Vec::new());
    window.click(words::TO_THE_OFFICE);
    window.frame(Vec::new());
    assert_eq!(window.window.office().panel(), Panel::Closed);
    window.click(words::SEE_THE_INSTALLATION);
    assert_eq!(window.window.office().panel(), Panel::Introduction);
    assert_eq!(step(&mut window), IntroductionStep::Installation);

    window.click(texts::CANCEL);
    settle(&mut window);
    assert_eq!(computer.asked().len(), 1);
    assert!(!window.window.office().is_installing());
    assert!(sees(&window, words::speech::CANCELLED), "it is no failure");
}

#[test]
fn a_login_closed_without_a_session_is_told_and_can_be_skipped() {
    let computer = Arc::new(Computer {
        is_shy: true,
        ..Computer::empty()
    });
    for program in SetupProgram::ALL {
        computer.put(program, Account::NotNeeded);
    }
    computer.put(SetupProgram::Claude, Account::SignedOut);
    let mut window = at_the_programs(&computer);
    window.click(words::CONTINUE);
    settle(&mut window);
    click_the_button(&mut window, "Entrar: Claude Code");
    settle(&mut window);
    assert!(sees(&window, words::CLOSED_WITHOUT_SESSION));
    window.click(words::SKIP);
    settle(&mut window);
    assert_eq!(step(&mut window), IntroductionStep::End);
}

/// The window of the login belongs to the user: only the wait for it ends.
#[test]
fn closing_with_a_login_open_does_not_wait_for_the_user() {
    let computer = Arc::new(Computer {
        is_slow: true,
        ..Computer::empty()
    });
    computer.put(SetupProgram::Claude, Account::SignedOut);
    let mut window = at_the_programs(&computer);
    window.click(words::WITHOUT_INSTALLING);
    settle(&mut window);
    click_the_button(&mut window, "Entrar: Claude Code");
    window.window.run_until(|_| !computer.asked().is_empty());
    assert!(window.window.office().is_waiting_for_a_sign_in());
    window.window.click_on_the_x();
    window.window.run_until(|window| window.exits());
    assert_eq!(computer.asked(), ["sign in Claude"]);
}

/// A screen reader has to tell one "Entrar" from the other.
#[test]
fn each_button_of_a_row_says_which_program_it_is_about() {
    let computer = Arc::new(Computer::empty());
    for program in SetupProgram::ALL {
        computer.put(program, Account::SignedOut);
    }
    let mut window = at_the_programs(&computer);
    window.click(words::CONTINUE);
    settle(&mut window);
    for name in ["Entrar: Claude Code", "Pular: Antigravity"] {
        assert!(
            window.drawn.nodes.iter().any(|(label, ..)| label == name),
            "{name}"
        );
    }
}

#[test]
fn only_the_first_use_opens_with_it() {
    let folder = TestFolder::new();
    let wake: Wake = Arc::new(|| {});
    let panel_of = |folder: Option<&TestFolder>, loaded| {
        let folder = folder.map(|folder| folder.path().to_owned());
        let (office, _) = open_office(folder, loaded, Arc::clone(&wake));
        office.panel()
    };
    let first = panel_of(Some(&folder), LoadedSettings::Missing);
    assert_eq!(first, Panel::Introduction);
    let interrupted = LoadedSettings::Found(UserSettings {
        is_introduction_unfinished: true,
        ..UserSettings::default()
    });
    assert_eq!(panel_of(Some(&folder), interrupted), Panel::Introduction);
    for later in [
        LoadedSettings::Found(UserSettings::default()),
        LoadedSettings::Broken { copy: None },
        LoadedSettings::NewerVersion,
        LoadedSettings::Unreadable(io::ErrorKind::PermissionDenied),
    ] {
        assert_eq!(panel_of(Some(&folder), later), Panel::Closed);
    }
    // Nothing is ever kept there, so nobody knows which use this is.
    let without_a_folder = panel_of(None, LoadedSettings::Missing);
    assert_eq!(without_a_folder, Panel::Closed);
}
