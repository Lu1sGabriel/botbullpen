//! Choosing the project with the mouse, up to the dialog of the system, which a test never opens.

use std::sync::mpsc::{Sender, channel};

use super::*;
use crate::office_state::{NoticeAction, ProjectChoice};
use crate::screen::project_picker::ProjectPicker;
use crate::screen::window_rules::has_dialog;

/// The folder that the user "picks", when the test says so. It counts the dialogs that opened.
fn dialog_of_the_test(window: &mut TestWindow) -> (Sender<Option<PathBuf>>, Arc<AtomicUsize>) {
    let (answer, answers) = channel();
    let answers = Mutex::new(answers);
    let count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count);
    let mut picker = window.app.world_mut().non_send_mut::<ProjectPicker>();
    picker.picks_with(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
        answers.lock().unwrap().recv().ok().flatten()
    });
    (answer, count)
}

fn repository() -> TestFolder {
    let folder = TestFolder::new();
    make_repository(folder.path());
    folder
}

fn is_chosen(window: &mut TestWindow, folder: &Path) -> bool {
    window.office().project() == Some(folder)
}

fn is_at_rest(window: &mut TestWindow) -> bool {
    *window.office().project_choice() == ProjectChoice::Nothing
}

/// What `follow_visibility` asks before a request can be allowed.
fn is_under_a_dialog(window: &TestWindow) -> bool {
    let world = window.app.world();
    has_dialog(
        world.resource::<OpenDialog>(),
        &world.resource::<Office>().0,
    )
}

/// A window that checks the folders for real.
fn window() -> TestWindow {
    let mut window = TestWindow::new(0);
    let wakes = Arc::clone(&window.wakes);
    let wake: Wake = Arc::new(move || {
        wakes.fetch_add(1, Ordering::SeqCst);
    });
    let check = Arc::new(botbullpen::orchestration::check_project_folder);
    window.app.insert_non_send(ProjectPicker::new(check, wake));
    window
}

#[test]
fn the_dialog_opens_once_and_what_it_gives_is_checked_and_kept() {
    let another = repository();
    let mut window = window();
    let (answer, count) = dialog_of_the_test(&mut window);
    window.act(UserAction::PickProject);
    window.act(UserAction::PickProject);
    assert_eq!(
        *window.office().project_choice(),
        ProjectChoice::InTheDialog
    );

    answer.send(Some(another.path().to_owned())).unwrap();
    window.run_until(|window| is_chosen(window, another.path()));
    window.settle();
    assert_eq!(count.load(Ordering::SeqCst), 1);
    let LoadedSettings::Found(saved) = crate::user_settings::load(window.data.path()) else {
        panic!("it was not saved");
    };
    assert_eq!(saved.recent_projects[0], another.path());
}

#[test]
fn a_dialog_that_was_cancelled_changes_nothing() {
    let mut window = window();
    let before = window.office().project().unwrap().to_owned();
    let (answer, _) = dialog_of_the_test(&mut window);
    window.act(UserAction::PickProject);
    answer.send(None).unwrap();
    window.run_until(is_at_rest);
    assert!(is_chosen(&mut window, &before));
    assert!(window.office().notice().is_none());
}

#[test]
fn a_dialog_that_fails_is_told_and_can_be_opened_again() {
    let mut window = window();
    let mut picker = window.app.world_mut().non_send_mut::<ProjectPicker>();
    picker.picks_with(|_| panic!("a dialog of the test"));
    window.act(UserAction::PickProject);
    window.run_until(|window| window.office().notice().is_some());
    assert!(is_at_rest(&mut window));
}

/// No permission request can be read behind it, for two reasons: no run starts, and it counts as a dialog.
#[test]
fn the_dialog_of_the_system_hides_the_requests_and_no_run_starts() {
    let mut window = window();
    let (answer, _) = dialog_of_the_test(&mut window);
    assert!(!is_under_a_dialog(&window));

    window.act(UserAction::PickProject);
    assert!(is_under_a_dialog(&window));
    window.office().request_mut().unwrap().push_str("add");
    window.act(UserAction::Start);
    assert!(!window.office().is_running());

    answer.send(None).unwrap();
    window.run_until(is_at_rest);
    assert!(!is_under_a_dialog(&window));
}

/// Closing does not wait for the user to answer the dialog.
#[test]
fn the_window_closes_with_the_dialog_open() {
    let mut window = window();
    let (_answer, count) = dialog_of_the_test(&mut window);
    window.act(UserAction::PickProject);
    window.click_on_the_x();
    window.run_until(|window| window.exits());
    assert!(count.load(Ordering::SeqCst) <= 1);
}

#[test]
fn a_recent_project_that_is_gone_is_told_and_leaves_the_list_only_when_the_user_asks() {
    let gone = PathBuf::from("Z:/this folder is gone");
    let mut window = window();
    let before = window.office().project().unwrap().to_owned();
    window.act(UserAction::ChooseProject(gone.clone()));
    window.run_until(is_at_rest);
    assert!(is_chosen(&mut window, &before));
    // A folder that was never in the list has nothing to leave.
    assert_eq!(window.office().notice_action(), None);
    window.act(UserAction::DismissNotice);

    let of_the_file = UserSettings {
        recent_projects: vec![before, gone.clone()],
        ..UserSettings::default()
    };
    window.office().use_settings_of_the_file(of_the_file);
    let is_listed =
        |window: &mut TestWindow| window.office().settings().recent_projects.contains(&gone);
    window.act(UserAction::ChooseProject(gone.clone()));
    window.run_until(is_at_rest);
    assert!(is_listed(&mut window));
    let forget = NoticeAction::ForgetProject(gone.clone());
    assert_eq!(window.office().notice_action(), Some(&forget));
    window.act(UserAction::ActOnNotice(forget));
    assert!(!is_listed(&mut window));
    assert!(window.office().notice().is_none());
}

/// The same project again: the user repaired something in it.
#[test]
fn every_choice_checks_everything_again() {
    let mut window = window();
    window.frame();
    window.settle();
    let project = window.office().project().unwrap().to_owned();
    let count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count);
    let wakes = Arc::clone(&window.wakes);
    let wake: Wake = Arc::new(move || {
        wakes.fetch_add(1, Ordering::SeqCst);
    });
    let source = CheckSource {
        git: Arc::new(move |_, _| {
            counter.fetch_add(1, Ordering::SeqCst);
            ProgramCheck {
                version: None,
                status: CheckStatus::Ready,
            }
        }),
        ..everything_ready()
    };
    let checks = ProgramChecks::new(source, window.office(), wake);
    window.app.insert_non_send(checks);
    window.act(UserAction::ChooseProject(project));
    window.run_until(|_| count.load(Ordering::SeqCst) > 0);
    window.settle();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

mod with_the_mouse {
    use super::*;

    fn drawn() -> DrawnWindow {
        let mut window = window();
        window.frame();
        window.settle();
        DrawnWindow::new(window)
    }

    fn name_of(folder: &Path) -> String {
        folder.file_name().unwrap().to_string_lossy().into_owned()
    }

    #[test]
    fn the_menu_has_the_last_ones_and_a_click_chooses() {
        let another = repository();
        let mut window = drawn();
        let first = window.window.office().project().unwrap().to_owned();
        window
            .window
            .act(UserAction::ChooseProject(another.path().to_owned()));
        window
            .window
            .run_until(|window| is_chosen(window, another.path()));
        window.frame(Vec::new());

        window.click(&name_of(another.path()));
        window.frame(Vec::new());
        assert!(window.drawn.place_of(texts::CHOOSE_FOLDER).is_some());
        window.click(&name_of(&first));
        window.window.run_until(|window| is_chosen(window, &first));
        window.frame(Vec::new());
        assert!(window.drawn.place_of(texts::CHOOSE_FOLDER).is_none());
    }

    #[test]
    fn during_a_run_it_only_tells_where_the_agents_work() {
        let mut window = drawn();
        let name = name_of(window.window.office().project().unwrap());
        window.window.start();
        window.frame(Vec::new());
        window.click(&name);
        window.frame(Vec::new());
        assert!(window.drawn.place_of(texts::CHOOSE_FOLDER).is_none());
        window.window.act(UserAction::PickProject);
        assert!(is_at_rest(&mut window.window));
    }
}

/// The dialog takes the focus from the window, and it is not another program.
#[test]
fn the_office_moves_behind_the_dialog_of_the_program() {
    let mut window = window();
    window.act(UserAction::StopAnimationsInAnotherProgram(true));
    window.settle();
    let (answer, _count) = dialog_of_the_test(&mut window);
    window.act(UserAction::PickProject);
    window.focus(false);
    window.frame();
    assert!(!window.stands_still());

    answer.send(None).unwrap();
    window.run_until(is_at_rest);
    window.frame();
    assert!(window.stands_still(), "now the user is in another program");
}
