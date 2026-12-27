//! The hook of the panic belongs to the whole process, so this file has a single test.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, panic, thread};

use botbullpen_desktop::failure_log::{FailureLog, hide_text_of_panics, start_failure_log};

/// The hook that was there before stands for the default one, which prints the text of the panic. Only a
/// development build may call it. To test the final program too:
/// `--config "profile.dev.package.botbullpen-desktop.debug-assertions=false"`.
#[test]
fn the_text_of_a_panic_is_hidden_also_without_a_file() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("failure log without a file");
    if folder.is_dir() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::write(&folder, "a file in the place of the folder").unwrap();
    let texts_printed = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&texts_printed);
    panic::set_hook(Box::new(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
    }));
    let printed_by_a_panic = || {
        let before = texts_printed.load(Ordering::Relaxed);
        assert!(thread::spawn(|| panic!("a text")).join().is_err());
        texts_printed.load(Ordering::Relaxed) - before
    };
    let expected = usize::from(cfg!(debug_assertions));

    hide_text_of_panics();
    assert_eq!(printed_by_a_panic(), expected);

    assert!(start_failure_log(&Arc::new(FailureLog::new(&folder))).is_err());
    assert_eq!(printed_by_a_panic(), expected);

    // The problem of the folder may end while the program is open.
    fs::remove_file(&folder).unwrap();
    assert_eq!(printed_by_a_panic(), expected);
    let log = fs::read_to_string(folder.join("botbullpen.log")).unwrap();
    assert_eq!(log.lines().count(), 1, "{log}");
}
