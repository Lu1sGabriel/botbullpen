//! The files of a snapshot, and how they get into the private repository.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::num::NonZero;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::{fs, thread};

use super::SnapshotError;
use super::git_command::GitRunner;
use super::private_repository::{LARGEST_TEXT_BYTES, PrivateRepository};

/// How many bytes git looks at to find out whether a file is binary.
const BYTES_THAT_TELL_A_BINARY_FILE: usize = 8000;

/// More threads do not help: at most this many files are read at the same time.
const MOST_READERS: usize = 16;

/// What git stores for a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FileKind {
    Regular,
    #[cfg(unix)]
    Executable,
    /// Its content is the path of the target.
    Link,
}

impl FileKind {
    pub(super) fn git_mode(self) -> &'static str {
        match self {
            Self::Regular => "100644",
            #[cfg(unix)]
            Self::Executable => "100755",
            Self::Link => "120000",
        }
    }
}

/// The object of an empty file (SHA-1 and SHA-256).
pub(super) const EMPTY_FILE_IDS: &[&str] = &[
    "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391",
    "473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813",
];

/// A file of a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SnapshotFile {
    pub(super) kind: FileKind,
    /// The object with the content of the disk.
    pub(super) id: String,
    /// The object with each CRLF as LF. `None` when they are the same, and in a binary file.
    pub(super) id_with_unix_lines: Option<String>,
    /// Some lines end in CRLF and others in LF.
    pub(super) has_mixed_lines: bool,
    pub(super) is_binary: bool,
}

impl SnapshotFile {
    /// Whether it has a text that a binary file could hide. An empty file has none.
    pub(super) fn has_text(&self) -> bool {
        !self.is_binary && !EMPTY_FILE_IDS.contains(&self.id.as_str())
    }
}

/// By the path from the root, with `/`.
pub(super) type SnapshotFiles = BTreeMap<String, SnapshotFile>;

/// What a reader found on disk.
enum Content {
    /// `with_unix_lines` is `None` when it would be the same.
    Text {
        exact: Vec<u8>,
        with_unix_lines: Option<Vec<u8>>,
    },
    Binary(Vec<u8>),
    /// A binary file that does not go through the memory.
    Large(fs::File),
}

/// Stores what the files have now, and returns the tree for the diff and the list of the files.
///
/// The tree has the texts with Unix line endings, so a file that only gets other ones does not fill the
/// diff.
pub(super) fn store_files(
    found: &BTreeMap<String, FileKind>,
    root: &Path,
    repository: &PrivateRepository,
    runner: &GitRunner,
) -> Result<(String, SnapshotFiles), SnapshotError> {
    let list: Vec<(&str, FileKind)> = found
        .iter()
        .map(|(path, kind)| (path.as_str(), *kind))
        .collect();
    let mut stored = Vec::new();
    let output = repository.import(|git| {
        read_files(&list, root, runner, |number, content| {
            let (content, large_id) = match content {
                Content::Large(file) => {
                    let id = repository.id_of(file)?;
                    // The diff only needs a binary content that is another one when the file changes.
                    (Content::Binary(format!("\0{id}").into_bytes()), Some(id))
                }
                other => (other, None),
            };
            let file = store(git, number, &content)
                .map_err(|error| SnapshotError::from_io("send a file to git", &error))?;
            stored.push(StoredFile { large_id, ..file });
            Ok(())
        })?;
        // The readers finish in any order.
        stored.sort_unstable_by_key(|file| file.number);
        write_tree(git, &list, &stored)
            .map_err(|error| SnapshotError::from_io("send the files to git", &error))
    })?;
    parse_answer(&output, &list, &stored).ok_or_else(|| SnapshotError::GitFailed {
        detail: "unexpected answer about the stored files".to_owned(),
    })
}

/// Reads the files with several threads and gives each content to `take`, in any order. A file that
/// was deleted since the list was made is only absent.
///
/// The first time that a program reads a file, an antivirus can take milliseconds to look at it: with
/// one thread, that is minutes in a large project.
fn read_files(
    list: &[(&str, FileKind)],
    root: &Path,
    runner: &GitRunner,
    mut take: impl FnMut(usize, Content) -> Result<(), SnapshotError>,
) -> Result<(), SnapshotError> {
    let readers = thread::available_parallelism().map_or(1, NonZero::get);
    let readers = readers.min(MOST_READERS);
    let next = &AtomicUsize::new(0);
    thread::scope(|scope| {
        let (sender, contents) = sync_channel(readers);
        for _ in 0..readers {
            let sender = sender.clone();
            thread::Builder::new()
                .spawn_scoped(scope, move || read_next_files(list, root, next, &sender))
                .map_err(|error| SnapshotError::from_io("start a thread", &error))?;
        }
        drop(sender);
        for (number, content) in contents {
            runner.stop_if_cancelled()?;
            match content {
                Ok(content) => take(number, content)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(_) => {
                    return Err(SnapshotError::NotReadable {
                        path: list[number].0.to_owned(),
                    });
                }
            }
        }
        Ok(())
    })
}

/// Ends when the list ends, or when nobody wants the contents anymore.
fn read_next_files(
    list: &[(&str, FileKind)],
    root: &Path,
    next: &AtomicUsize,
    contents: &SyncSender<(usize, io::Result<Content>)>,
) {
    loop {
        let number = next.fetch_add(1, Ordering::Relaxed);
        let Some((path, kind)) = list.get(number) else {
            return;
        };
        let content = read_content(&root.join(path), *kind);
        if contents.send((number, content)).is_err() {
            return;
        }
    }
}

fn read_content(file: &Path, kind: FileKind) -> io::Result<Content> {
    if kind == FileKind::Link {
        let target = fs::read_link(file)?;
        return Ok(Content::Text {
            exact: target.to_string_lossy().into_owned().into_bytes(),
            with_unix_lines: None,
        });
    }
    let mut file = fs::File::open(file)?;
    if file.metadata()?.len() > LARGEST_TEXT_BYTES {
        return Ok(Content::Large(file));
    }
    let mut exact = Vec::new();
    file.read_to_end(&mut exact)?;
    let with_unix_lines = with_unix_lines(&exact);
    let text = with_unix_lines.as_ref().unwrap_or(&exact);
    let start = &text[..text.len().min(BYTES_THAT_TELL_A_BINARY_FILE)];
    Ok(if start.contains(&0) {
        Content::Binary(exact)
    } else {
        Content::Text {
            exact,
            with_unix_lines,
        }
    })
}

/// The text with each CRLF as LF, or `None` when it has no CRLF.
fn with_unix_lines(text: &[u8]) -> Option<Vec<u8>> {
    if !text.windows(2).any(|pair| pair == b"\r\n") {
        return None;
    }
    let mut unix = Vec::with_capacity(text.len());
    for (position, byte) in text.iter().enumerate() {
        if *byte != b'\r' || text.get(position + 1) != Some(&b'\n') {
            unix.push(*byte);
        }
    }
    Some(unix)
}

/// A file that git already has.
struct StoredFile {
    /// Its position in the list.
    number: usize,
    is_binary: bool,
    has_unix_lines_apart: bool,
    has_mixed_lines: bool,
    /// The id of a file whose content git does not have.
    large_id: Option<String>,
}

impl StoredFile {
    /// The number of the object with the exact content. In `git fast-import` they start at 1.
    fn mark(&self) -> usize {
        2 * self.number + 1
    }

    /// The number of the object with Unix line endings.
    fn mark_with_unix_lines(&self) -> usize {
        self.mark() + 1
    }
}

/// Sends one file to git.
fn store(git: &mut dyn Write, number: usize, content: &Content) -> io::Result<StoredFile> {
    let mut stored = StoredFile {
        number,
        is_binary: true,
        has_unix_lines_apart: false,
        has_mixed_lines: false,
        large_id: None,
    };
    match content {
        Content::Text {
            exact,
            with_unix_lines,
        } => {
            stored.is_binary = false;
            write_object(git, stored.mark(), exact)?;
            if let Some(text) = with_unix_lines {
                stored.has_unix_lines_apart = true;
                let windows_lines = exact.len() - text.len();
                let lines = text.split(|byte| *byte == b'\n').count() - 1;
                stored.has_mixed_lines = lines > windows_lines;
                write_object(git, stored.mark_with_unix_lines(), text)?;
            }
        }
        Content::Binary(exact) => write_object(git, stored.mark(), exact)?,
        Content::Large(_) => {}
    }
    Ok(stored)
}

fn write_object(git: &mut dyn Write, mark: usize, content: &[u8]) -> io::Result<()> {
    write!(git, "blob\nmark :{mark}\ndata {}\n", content.len())?;
    git.write_all(content)?;
    writeln!(git)
}

/// Makes the tree, and asks for the ids of everything.
fn write_tree(
    git: &mut dyn Write,
    list: &[(&str, FileKind)],
    stored: &[StoredFile],
) -> io::Result<()> {
    let commit = 2 * list.len() + 1;
    write!(
        git,
        "commit refs/heads/snapshot\nmark :{commit}\ncommitter <> 0 +0000\ndata 0\n\n"
    )?;
    for file in stored {
        let (path, kind) = list[file.number];
        let mark = if file.has_unix_lines_apart {
            file.mark_with_unix_lines()
        } else {
            file.mark()
        };
        let path = path
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n");
        writeln!(git, "M {} :{mark} \"{path}\"", kind.git_mode())?;
    }
    // The empty line ends the commit.
    writeln!(git, "\nls :{commit} \"\"")?;
    for file in stored {
        writeln!(git, "get-mark :{}", file.mark())?;
        if file.has_unix_lines_apart {
            writeln!(git, "get-mark :{}", file.mark_with_unix_lines())?;
        }
    }
    writeln!(git, "done")
}

/// Reads the answers to [`write_tree`]: `040000 tree <id>`, a tab and an empty path, and then one id
/// in each line.
fn parse_answer(
    output: &[u8],
    list: &[(&str, FileKind)],
    stored: &[StoredFile],
) -> Option<(String, SnapshotFiles)> {
    let mut lines = str::from_utf8(output).ok()?.lines();
    let tree_id = lines.next()?.split_whitespace().nth(2)?.to_owned();
    let mut files = SnapshotFiles::new();
    for file in stored {
        let (path, kind) = list[file.number];
        let id = lines.next()?;
        let id_with_unix_lines = if file.has_unix_lines_apart {
            Some(lines.next()?.to_owned())
        } else {
            None
        };
        files.insert(
            path.to_owned(),
            SnapshotFile {
                kind,
                id: file.large_id.as_deref().unwrap_or(id).to_owned(),
                id_with_unix_lines,
                has_mixed_lines: file.has_mixed_lines,
                is_binary: file.is_binary,
            },
        );
    }
    Some((tree_id, files))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_line_endings_of_windows_change() {
        assert_eq!(with_unix_lines(b"a\nb\rc\r"), None);
        assert_eq!(
            with_unix_lines(b"a\r\nb\r\r\nc\r").as_deref(),
            Some(b"a\nb\r\nc\r".as_slice())
        );
    }
}
