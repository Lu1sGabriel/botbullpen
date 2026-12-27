//! The hook of the panic belongs to the whole process, so this file has a single test.

use std::path::Path;
use std::sync::{Arc, Barrier};
use std::{fs, thread};

use botbullpen_desktop::failure_log::{FailureLog, start_failure_log};

const SECRET: &str = "a text of the user";
const THREADS: usize = 8;

#[test]
fn every_panic_is_in_the_log_without_its_text() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("failure log");
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }

    start_failure_log(&Arc::new(FailureLog::new(&folder))).unwrap();
    let all_ready = Arc::new(Barrier::new(THREADS));
    let threads: Vec<_> = (0..THREADS)
        .map(|number| {
            let all_ready = Arc::clone(&all_ready);
            thread::Builder::new()
                .name(format!("worker {number}"))
                .spawn(move || {
                    all_ready.wait();
                    panic!("{SECRET}");
                })
                .unwrap()
        })
        .collect();
    for thread in threads {
        assert!(thread.join().is_err());
    }

    let log = fs::read_to_string(folder.join("botbullpen.log")).unwrap();
    let mut lines = log.lines();
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        lines
            .next()
            .unwrap()
            .ends_with(&format!("Z started version {version}"))
    );
    let panics: Vec<_> = lines.collect();
    assert_eq!(panics.len(), THREADS, "{log}");
    for number in 0..THREADS {
        let thread = format!("Z panic in thread \"worker {number}\" at ");
        assert!(
            panics
                .iter()
                .any(|line| line.contains(&thread) && line.contains("failure_log.rs:")),
            "{log}"
        );
    }
    assert!(!log.contains(SECRET), "{log}");
}
