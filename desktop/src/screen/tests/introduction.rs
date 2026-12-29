//! The introduction as the user goes through it, with an invented computer: nothing is installed, no login opens and no
//! page either.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;

use bevy_egui::egui;
use botbullpen::agent_installation::{
    Account, FoundIn, InstallFailure, InstallationEnd, ProgramFile, SetupCheck, SetupProgram,
    SignInFailure, recipe_of,
};
use botbullpen::agents::AgentKind;

use super::*;
use crate::office_state::{InstallOrder, InstallProgress, InstallTask, IntroductionStep, SetupRow};
use crate::screen::introduction_jobs::IntroductionJobs;
use crate::screen::theme::{ActualTheme, tokens};
use crate::texts::introduction as words;

/// A click right after a step changed does not count.
const TIME_TO_SEE: Duration = Duration::from_millis(520);

/// What an installation leaves when it stops in the middle.
const HALF: &str = "C:\\Users\\Pessoa\\AppData\\Local\\agy\\bin\\agy.exe";

fn half() -> ProgramFile {
    ProgramFile {
        path: HALF.into(),
        written: Some((1_000, std::time::SystemTime::UNIX_EPOCH)),
    }
}

#[derive(Default, PartialEq, Eq)]
enum Login {
    #[default]
    Works,
    ClosedWithoutSession,
    HasNoWindow,
}

/// What was asked to the computer, and what is in it.
#[derive(Default)]
struct Computer {
    found: Mutex<HashMap<SetupProgram, SetupCheck>>,
    asked: Mutex<Vec<String>>,
    /// Without one, an installation works.
    failures: Mutex<VecDeque<InstallFailure>>,
    /// The check of these does not end, unless it is cancelled.
    held_checks: Mutex<HashSet<SetupProgram>>,
    /// An installation, or a login, only ends when it is cancelled, or when it fails.
    is_slow: bool,
    /// An installation writes only a part of the program.
    leaves_half: bool,
    login: Login,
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
            version: "1.2.3".to_owned(),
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

    fn install(&self, order: &InstallOrder, cancel: &CancelToken) -> InstallationEnd {
        let program = order.setup.program;
        self.note(match &order.task {
            InstallTask::Install => format!("install {program:?}"),
            InstallTask::Update => format!("update {program:?}"),
            InstallTask::Replace(file) => format!("replace {}", file.path.display()),
        });
        let failure = self.failures.lock().unwrap().pop_front();
        while self.is_slow && failure.is_none() && !cancel.is_cancelled() {
            thread::sleep(Duration::from_millis(1));
        }
        if self.leaves_half && order.task == InstallTask::Install {
            let check = SetupCheck::DoesNotAnswer {
                file: half(),
                found_in: FoundIn::TheFolderOfItsScript,
            };
            self.found.lock().unwrap().insert(program, check);
            return InstallationEnd {
                result: Err(InstallFailure::DiskIsFull),
                details: String::new(),
                left: Some(half()),
            };
        }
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
            left: None,
        }
    }

    fn holds(&self, program: SetupProgram) -> bool {
        self.held_checks.lock().unwrap().contains(&program)
    }

    fn check(&self, program: SetupProgram, cancel: &CancelToken) -> SetupCheck {
        if self.holds(program) {
            self.note(format!("check {program:?}"));
        }
        while self.holds(program) {
            if cancel.is_cancelled() {
                self.note(format!("give up on {program:?}"));
                return SetupCheck::NoAnswerYet;
            }
            thread::sleep(Duration::from_millis(1));
        }
        self.found.lock().unwrap()[&program].clone()
    }

    fn source(self: &Arc<Self>) -> SetupSource {
        let [to_check, to_install, to_sign_in, to_open] = [(); 4].map(|()| Arc::clone(self));
        SetupSource {
            check: Arc::new(move |order, cancel| to_check.check(order.program, cancel)),
            install: Arc::new(move |order, cancel| to_install.install(order, cancel)),
            sign_in: Arc::new(move |order, cancel| {
                to_sign_in.note(format!("sign in {:?}", order.program));
                while to_sign_in.is_slow && !cancel.is_cancelled() {
                    thread::sleep(Duration::from_millis(1));
                }
                if to_sign_in.login == Login::HasNoWindow {
                    return Err(SignInFailure::NoProgram);
                }
                if to_sign_in.login == Login::Works {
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
fn place_of_the_button(window: &DrawnWindow, name: &str) -> Rect {
    let mut nodes = window.drawn.nodes.iter();
    let (.., node) = nodes.find(|(label, ..)| label == name).expect(name);
    let place = node.bounds().expect(name);
    Rect::from_min_max(
        Pos2::new(place.x0 as f32, place.y0 as f32),
        Pos2::new(place.x1 as f32, place.y1 as f32),
    )
}

pub(super) fn click_the_button(window: &mut DrawnWindow, name: &str) {
    let center = place_of_the_button(window, name).center();
    window.frame(vec![Event::PointerMoved(center)]);
    window.frame(vec![primary(center, true)]);
    window.frame(vec![primary(center, false)]);
    window.frame(Vec::new());
}

fn sees_part(window: &DrawnWindow, part: &str) -> bool {
    let mut texts = window.drawn.texts.iter();
    texts.any(|(text, area)| text.contains(part) && area.is_positive())
}

/// Goes on with the Tab key until this button.
fn focus_on(window: &mut DrawnWindow, name: &str) {
    for _ in 0..60 {
        if has_the_focus(window, name) {
            return;
        }
        window.press(Key::Tab);
    }
    panic!("the keyboard does not get to {name}");
}

/// By the place of the button itself: a link of the list may be at the same point, hidden behind the footer.
fn has_the_focus(window: &DrawnWindow, name: &str) -> bool {
    let center = place_of_the_button(window, name).center();
    let focus = window.screen.place_of_the_focus();
    focus.is_some_and(|focus| focus.center().distance(center) < 1.0)
}

/// Enter on the button of the step before never gets to the one that installs.
#[test]
fn the_button_that_installs_never_begins_with_the_focus() {
    let computer = Arc::new(Computer::empty());
    let mut window = window_with(&computer);
    window.window.office().begin_introduction(Instant::now());
    settle(&mut window);
    focus_on(&mut window, words::BEGIN);
    window.press(Key::Enter);
    settle(&mut window);
    assert_eq!(step(&mut window), IntroductionStep::Programs);
    assert!(!has_the_focus(&window, words::INSTALL_ALL));
    window.press(Key::Enter);
    window.press(Key::Space);
    settle(&mut window);
    assert_eq!(computer.asked(), [""; 0]);

    focus_on(&mut window, words::INSTALL_ALL);
    window.press(Key::Enter);
    settle(&mut window);
    assert_eq!(computer.asked().len(), 4, "it is a button as any other");
}

fn old_claude() -> SetupCheck {
    let version = "2.0.0".to_owned();
    SetupCheck::TooOld { version }
}

fn everything_ready_but(program: SetupProgram, check: SetupCheck) -> Computer {
    let computer = Computer::empty();
    for program in SetupProgram::ALL {
        computer.put(program, Account::SignedIn);
    }
    computer.found.lock().unwrap().insert(program, check);
    computer
}

#[test]
fn an_old_claude_is_updated_without_a_terminal() {
    let computer = Arc::new(everything_ready_but(SetupProgram::Claude, old_claude()));
    let mut window = at_the_programs(&computer);
    assert!(!sees_part(&window, "terminal"));
    assert_eq!(window.drawn.cut_texts, []);
    click_the_button(&mut window, "Atualizar: Claude Code");
    settle(&mut window);
    assert_eq!(computer.asked(), ["update Claude"]);
    assert!(sees_part(&window, words::UPDATED));
    assert!(!sees_part(&window, "tudo instalado"), "it only updated one");
}

#[test]
fn a_login_that_does_not_open_offers_a_button_and_only_then_the_command() {
    let signed_out = SetupCheck::Installed {
        version: "1.2.3".to_owned(),
        account: Account::SignedOut,
    };
    let computer = Arc::new(Computer {
        login: Login::HasNoWindow,
        ..everything_ready_but(SetupProgram::Claude, signed_out)
    });
    let mut window = at_the_programs(&computer);
    window.click(words::CONTINUE);
    settle(&mut window);
    click_the_button(&mut window, "Entrar: Claude Code");
    settle(&mut window);
    assert!(sees(&window, words::WINDOW_DID_NOT_OPEN));
    assert!(!sees_part(&window, "claude auth login"));

    click_the_button(&mut window, "Tentar de novo: Claude Code");
    settle(&mut window);
    assert!(sees(&window, "claude auth login"));
    assert!(!sees_part(&window, "terminal"));
    assert_eq!(window.drawn.cut_texts, []);
}

/// The disk filled in the middle. The way out names the file, and nothing else removes it.
#[test]
fn half_of_a_program_is_told_and_its_button_names_the_file() {
    let missing = SetupCheck::NotInstalled;
    let computer = Arc::new(Computer {
        leaves_half: true,
        ..everything_ready_but(SetupProgram::Antigravity, missing)
    });
    let mut window = at_the_programs(&computer);
    window.click(words::INSTALL_ALL);
    settle(&mut window);
    assert!(sees_part(&window, "O disco está cheio"));
    assert!(sees_part(&window, HALF));
    assert!(!sees_part(&window, words::INSTALLED));
    assert_eq!(window.drawn.cut_texts, []);

    let button = "Apagar agy.exe e instalar de novo: Antigravity";
    click_the_button(&mut window, button);
    settle(&mut window);
    assert_eq!(
        computer.asked(),
        ["install Antigravity".to_owned(), format!("replace {HALF}")]
    );
    assert!(sees_part(&window, words::INSTALLED));
}

/// Of an installation of another day, so nobody knows who left it.
#[test]
fn a_broken_program_of_before_is_only_shown() {
    let check = SetupCheck::DoesNotAnswer {
        file: half(),
        found_in: FoundIn::TheFolderOfItsScript,
    };
    let computer = Arc::new(everything_ready_but(SetupProgram::Antigravity, check));
    let mut window = at_the_programs(&computer);
    assert!(sees_part(&window, words::DOES_NOT_ANSWER));
    assert!(sees_part(&window, HALF));
    assert!(!sees_part(&window, "Apagar"));
    assert_eq!(window.drawn.cut_texts, []);

    let opened = Arc::new(Mutex::new(Vec::new()));
    let note = Arc::clone(&opened);
    let app = &mut window.window.app;
    let mut folders = app.world_mut().non_send_mut::<FolderOpening>();
    folders.opens_with(move |folder| {
        note.lock().unwrap().push(folder.to_owned());
        Ok(())
    });
    click_the_button(&mut window, "Abrir a pasta: Antigravity");
    window
        .window
        .run_until(|_| !opened.lock().unwrap().is_empty());
    let folder = Path::new(HALF).parent().unwrap().to_owned();
    assert_eq!(*opened.lock().unwrap(), [folder]);
    assert_eq!(computer.asked(), [""; 0]);
}

/// The official page would not help: only the path in the settings counts.
#[test]
fn a_configured_program_that_does_not_open_leads_to_the_settings() {
    let check = SetupCheck::DoesNotAnswer {
        file: half(),
        found_in: FoundIn::TheSettings,
    };
    let computer = Arc::new(everything_ready_but(SetupProgram::Antigravity, check));
    let mut window = window_with(&computer);
    let office = window.window.office();
    office.change_program_path(AgentKind::Gemini, Some(HALF.into()));
    window.window.act(UserAction::PreparePrograms);
    settle(&mut window);
    assert!(sees_part(&window, HALF));
    assert!(!sees(&window, words::OFFICIAL_PAGE));
    assert_eq!(window.drawn.cut_texts, []);
    window.click(texts::OPEN_THE_SETTINGS);
    assert_eq!(window.window.office().panel(), Panel::Settings);
}

#[test]
fn a_version_that_nobody_can_read_is_told_and_still_offers_the_login() {
    let account = Account::SignedOut;
    let unknown = SetupCheck::UnknownVersion { account };
    let computer = Arc::new(everything_ready_but(SetupProgram::Codex, unknown));
    let mut window = at_the_programs(&computer);
    assert!(sees_part(&window, texts::COULD_NOT_CHECK));
    assert!(sees(&window, words::UNKNOWN_VERSION_EXPLAINED));
    assert!(!sees_part(&window, words::DOES_NOT_ANSWER) && !sees_part(&window, "Apagar"));
    assert_eq!(window.drawn.cut_texts, []);

    window.click(words::CONTINUE);
    settle(&mut window);
    assert!(sees_part(&window, words::WITHOUT_SESSION));
    click_the_button(&mut window, "Entrar: Codex");
    settle(&mut window);
    assert_eq!(computer.asked(), ["sign in Codex"]);
}

/// It opens and has a session, so nothing is missing: at the end, who reads knows that it is possible to begin.
#[test]
fn an_unknown_version_does_not_stop_anybody_at_the_end() {
    let account = Account::SignedIn;
    let unknown = SetupCheck::UnknownVersion { account };
    let can_begin = "Dá para começar, mesmo com uma versão que eu não conheço.";
    for programs in [&SetupProgram::ALL[..1], &SetupProgram::ALL] {
        let computer = everything_ready_but(programs[0], unknown.clone());
        for program in programs {
            let mut found = computer.found.lock().unwrap();
            found.insert(*program, unknown.clone());
        }
        let mut window = at_the_programs(&Arc::new(computer));
        window.click(words::CONTINUE);
        settle(&mut window);
        assert_eq!(step(&mut window), IntroductionStep::End);
        assert!(sees(&window, words::UNKNOWN_VERSION_EXPLAINED));
        assert!(sees(&window, can_begin));
        assert!(!sees(&window, words::LATER_IN_THE_SETTINGS));
        assert_eq!(window.drawn.cut_texts, []);
    }
}

/// The gear leads to the settings, and they lead to the introduction.
#[test]
fn escape_leaves_the_introduction_and_the_focus_goes_to_the_settings() {
    let computer = Arc::new(Computer::empty());
    let mut window = at_the_programs(&computer);
    window.press(Key::Escape);
    window.frame(Vec::new());
    assert_eq!(window.window.office().panel(), Panel::Closed);
    let focus = window.screen.place_of_the_focus().unwrap();
    assert!(focus.contains(window.place_of("⚙")));
    assert_eq!(computer.asked(), [""; 0]);
}

/// Git works alone, but it is not an agent.
#[test]
fn without_an_agent_nobody_says_that_the_user_can_begin() {
    let computer = Computer::empty();
    computer.put(SetupProgram::Git, Account::NotNeeded);
    let mut window = at_the_programs(&Arc::new(computer));
    window.window.act(UserAction::ContinueIntroduction);
    settle(&mut window);
    assert_eq!(step(&mut window), IntroductionStep::End);
    assert!(sees(&window, words::speech::NOTHING_READY));
}

#[test]
fn a_long_installation_is_told() {
    let computer = Arc::new(Computer::empty());
    let mut window = at_the_programs(&computer);
    let office = window.window.office();
    office.install_marked_programs(Instant::now());
    let long_ago = Instant::now().checked_sub(Duration::from_mins(6)).unwrap();
    // Nobody runs it.
    assert!(office.next_installation(long_ago).is_some());
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(sees(&window, words::TAKES_LONG));
    assert!(sees(&window, texts::CANCEL));
    assert_eq!(window.drawn.cut_texts, []);
}

/// Also while the checks run, which used to disable it.
#[test]
fn checking_again_keeps_the_focus_of_the_keyboard() {
    let computer = Arc::new(Computer::empty());
    let mut window = at_the_programs(&computer);
    focus_on(&mut window, texts::CHECK_AGAIN);
    window.press(Key::Enter);
    let mut nodes = window.drawn.nodes.iter();
    if nodes.any(|(name, ..)| name == texts::CHECKING) {
        assert!(has_the_focus(&window, texts::CHECKING));
    }
    settle(&mut window);
    assert!(has_the_focus(&window, texts::CHECK_AGAIN));
}

/// What the click does has to be the same before and after the checks.
#[test]
fn no_other_button_takes_the_place_of_the_one_that_installs() {
    let computer = Arc::new(Computer::empty());
    let mut window = window_with(&computer);
    window.window.act(UserAction::PreparePrograms);
    window.frame(Vec::new());
    let during = place_of_the_button(&window, words::INSTALL_ALL);
    settle(&mut window);
    assert_eq!(during, place_of_the_button(&window, words::INSTALL_ALL));
    window.click("Codex");
    let with_another_text = place_of_the_button(&window, words::INSTALL_MARKED);
    assert_eq!(during, with_another_text);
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

/// Claude was installed, nothing else will be, and its check does not end.
fn at_the_check_after_an_installation(computer: &Arc<Computer>) -> DrawnWindow {
    let mut window = at_the_programs(computer);
    computer
        .held_checks
        .lock()
        .unwrap()
        .insert(SetupProgram::Claude);
    window.click(words::INSTALL_ALL);
    let begun = ["install Claude", "check Claude"];
    window.window.run_until(|_| computer.asked() == begun);
    window.frame(Vec::new());
    assert!(window.window.office().is_installing());
    window
}

/// The program is in the computer, so it is neither a failure nor a success: nobody looked.
#[test]
fn a_cancel_ends_the_check_after_an_installation() {
    let computer = Arc::new(Computer::empty());
    let mut window = at_the_check_after_an_installation(&computer);
    window.click(texts::CANCEL);
    settle(&mut window);
    let asked = ["install Claude", "check Claude", "give up on Claude"];
    assert_eq!(computer.asked(), asked, "and it does not begin again");
    assert!(!window.window.office().is_installing());
    assert!(sees_part(&window, words::NOT_CHECKED));
    assert!(!sees_part(&window, words::NOT_INSTALLED));
    assert!(sees(&window, words::speech::CANCELLED));
    assert_eq!(window.drawn.cut_texts, []);

    computer.held_checks.lock().unwrap().clear();
    window.click(words::CONTINUE);
    settle(&mut window);
    assert_eq!(step(&mut window), IntroductionStep::SignIn);
    assert!(sees_part(&window, words::NOT_CHECKED));
    assert!(sees(&window, words::CHECK_CANCELLED_EXPLAINED));
    window.click(texts::CHECK_AGAIN);
    settle(&mut window);
    let rows = window.window.office().introduction().unwrap().rows();
    assert!(is_installed(&rows[0]));
    assert!(sees(&window, words::SIGN_IN));
}

#[test]
fn closing_ends_the_check_after_an_installation() {
    let computer = Arc::new(Computer::empty());
    let mut window = at_the_check_after_an_installation(&computer);
    window.window.click_on_the_x();
    window.frame(Vec::new());
    window.frame(Vec::new());
    assert!(sees(&window, words::CLOSE_TITLE));
    window.click(words::CANCEL_AND_CLOSE);
    window.window.run_until(|window| window.exits());
    let asked = ["install Claude", "check Claude", "give up on Claude"];
    assert_eq!(computer.asked(), asked);
}

/// It holds nobody, and what it finds is still of use.
#[test]
fn a_cancel_does_not_end_a_check_that_is_of_no_installation() {
    let computer = Arc::new(Computer {
        is_slow: true,
        ..Computer::empty()
    });
    let mut window = at_the_programs(&computer);
    let failure = InstallFailure::NoInternet;
    computer.failures.lock().unwrap().push_back(failure);
    computer
        .held_checks
        .lock()
        .unwrap()
        .insert(SetupProgram::Claude);
    window.click(words::INSTALL_ALL);
    window.window.run_until(|_| computer.asked().len() == 3);
    let asked = computer.asked();
    assert!(asked.contains(&"check Claude".to_owned()));
    assert!(asked.contains(&"install Antigravity".to_owned()));
    window.frame(Vec::new());

    window.click(texts::CANCEL);
    let is_free = |window: &mut TestWindow| !window.office().is_installing();
    window.window.run_until(is_free);
    window.frame(Vec::new());
    let rows = window.window.office().introduction().unwrap().rows();
    assert!(rows[0].is_being_checked());
    computer.held_checks.lock().unwrap().clear();
    settle(&mut window);
    assert_eq!(computer.asked(), asked, "nobody gave up on it");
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
        login: Login::ClosedWithoutSession,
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

/// It was at the left, with half of the window empty and the main button in the far corner.
#[test]
fn in_a_large_window_a_step_stays_together_in_the_middle() {
    let mut window = at_the_programs(&Arc::new(Computer::empty()));
    for size in [egui::vec2(1920.0, 1010.0), egui::vec2(2560.0, 1369.0)] {
        window.screen.window = size;
        settle(&mut window);
        let whole = size / window.screen.zoom_factor();
        let below_the_bar = |area: &&Rect| area.top() > 100.0 && area.width() < whole.x * 0.9;
        let boxes = window.drawn.boxes.iter().filter(below_the_bar);
        let step = boxes.copied().reduce(Rect::union).unwrap();
        let (left, right) = (step.left(), whole.x - step.right());
        assert!((left - right).abs() < 12.0, "{size}: {left} and {right}");
        assert!(left > 100.0, "{size}: {left}");

        let list = window.drawn.place_of("Git").unwrap();
        let button = window.drawn.place_of(words::INSTALL_ALL).unwrap();
        let away = button.top() - list.bottom();
        assert!((0.0..260.0).contains(&away), "{size}: {away}");
    }
}

/// It takes the place of the whole office, and there would be nothing behind a movement.
#[test]
fn it_does_not_come_from_the_side() {
    let mut window = window_with(&Arc::new(Computer::empty()));
    window.window.office().show_panel(Panel::Closed);
    window.screen.tokens = tokens(ActualTheme::Light, false);
    settle(&mut window);
    window.window.act(UserAction::PreparePrograms);
    window.frame(Vec::new());
    let first = window.drawn.whole_place_of(words::LATER).unwrap();
    settle(&mut window);
    let last = window.drawn.whole_place_of(words::LATER).unwrap();
    assert!(
        (first.left() - last.left()).abs() < 0.01,
        "{first} and {last}"
    );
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
