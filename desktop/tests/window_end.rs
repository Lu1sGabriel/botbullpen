//! The hook of the panic belongs to the whole process, so this file has a single test.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use bevy::app::AppExit;
use botbullpen_desktop::failure_log::{FailureLog, start_failure_log};
use botbullpen_desktop::texts;
use botbullpen_desktop::window_end::{VideoStart, run_window};

/// The text for the user, and the lines that the end of the window added to the log.
fn end_of(
    log: &FailureLog,
    open_window: impl FnOnce(VideoStart) -> AppExit,
) -> (AppExit, String, Vec<String>) {
    let lines = || -> Vec<String> {
        fs::read_to_string(log.file())
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    };
    let before = lines().len();
    let mut told = String::new();
    let exit = run_window(Some(log), open_window, |text| text.clone_into(&mut told));
    (exit, told, lines().split_off(before))
}

#[test]
fn the_text_for_the_user_promises_only_what_the_log_has() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("window end");
    // A run that failed in the middle leaves a file in the place of the folder.
    if folder.is_file() {
        fs::remove_file(&folder).unwrap();
    } else if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    let log = Arc::new(FailureLog::new(&folder));
    start_failure_log(&log).unwrap();
    let only_what = texts::PROGRAM_FAILED;
    let with_the_file = format!(
        "{only_what}\n\n{}\n{}",
        texts::WHERE_THE_FAILURE_IS,
        log.file().display()
    );

    // The user closed it.
    let (exit, told, added) = end_of(&log, |_| AppExit::Success);
    assert_eq!((exit, told.as_str()), (AppExit::Success, ""));
    assert!(added.is_empty(), "{added:?}");

    let (exit, told, added) = end_of(&log, |_| AppExit::error());
    assert_eq!((exit, &told), (AppExit::error(), &with_the_file));
    assert_eq!(added.len(), 1, "{added:?}");
    assert!(added[0].ends_with("Z window ended by an error, without a panic"));

    let (exit, told, added) = end_of(&log, |_| panic!("a text of the user"));
    assert_eq!((exit, &told), (AppExit::error(), &with_the_file));
    assert_eq!(added.len(), 1, "{added:?}");
    assert!(added[0].contains("Z panic in thread "), "{added:?}");
    assert!(!added[0].contains("a text of the user"), "{added:?}");

    // Nothing can be written: a file is in the place of the folder.
    fs::remove_dir_all(&folder).unwrap();
    fs::write(&folder, "").unwrap();
    let (exit, told, _) = end_of(&log, |_| AppExit::error());
    assert_eq!((exit, told.as_str()), (AppExit::error(), only_what));
    let (exit, told, _) = end_of(&log, |_| panic!("a text of the user"));
    assert_eq!((exit, told.as_str()), (AppExit::error(), only_what));

    // Without a folder of data there is no log.
    let mut told = String::new();
    run_window(
        None,
        |_| AppExit::error(),
        |text| text.clone_into(&mut told),
    );
    assert_eq!(told, only_what);

    // The problem ended, and an error is written again.
    fs::remove_file(&folder).unwrap();
    let (_, told, added) = end_of(&log, |_| AppExit::error());
    assert_eq!((told, added.len()), (with_the_file, 1));
}
