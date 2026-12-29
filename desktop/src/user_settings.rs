//! The choices that the user keeps between two uses of the program, in a JSON file.
//!
//! The file comes from outside: the user, another version of the program or a failing disk may have
//! changed it. What cannot be used never gives an agent more than the default mode, nor the connectors. What
//! the file says about a run is checked again by the core ([`RunSettings::validate`]).

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::{env, fs, mem, process};

use botbullpen::orchestration::RunSettings;
use serde::{Deserialize, Deserializer, Serialize};

use crate::office_style::OfficeStyle;
use crate::pixel_art::TeamLooks;

const FILE_NAME: &str = "settings.json";

/// The format that this program writes. A file of a newer version may have choices that this program
/// does not know, and would lose if it wrote the file.
///
/// In every future version, `version` stays a whole number at the first level of the JSON, and the file
/// stays within [`LARGEST_FILE_BYTES`]. Otherwise an older program takes a good file for a damaged one.
///
/// 2: `full_screen`. 3: `office_style`, `codex_path` and the agent Codex. 4: `show_balloons`,
/// `is_introduction_unfinished` and `stop_animations_in_another_program`. 5: `looks`.
const CURRENT_VERSION: u32 = 5;

/// Far more than any real file, whose largest texts are the instructions of the agents.
const LARGEST_FILE_BYTES: usize = 1024 * 1024;

const MOST_RECENT_PROJECTS: usize = 8;

/// The colors of the window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    /// The one that the user chose for the whole computer.
    #[default]
    System,
    Light,
    Dark,
}

/// What the user chose. It has no password, token or text of a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is a choice of its own in the file, and not a state"
)]
pub struct UserSettings {
    /// The format of the file.
    pub version: u32,
    pub theme: ThemeChoice,
    pub reduce_motion: bool,
    /// While the user works in another program, the office on the screen stands still.
    pub stop_animations_in_another_program: bool,
    /// Over the heads of the people, with what they do and say.
    pub show_balloons: bool,
    /// Without the frame of the window and over the bar of the system. Off, the window opens maximized.
    pub full_screen: bool,
    /// A style that this program does not know is only a look: it never costs the user the other choices.
    #[serde(deserialize_with = "known_style_or_default")]
    pub office_style: OfficeStyle,
    /// The agent of each role, and also the mode and the connectors.
    pub team: RunSettings,
    /// How each one of the team looks. It is read apart, because it needs the team: see [`stored_looks`].
    #[serde(skip_deserializing)]
    pub looks: TeamLooks,
    /// At most 8, the newest first, without repetition: see [`remember_project`](Self::remember_project).
    pub recent_projects: Vec<PathBuf>,
    /// The projects where the user already accepted the notice about what is sent to the agents.
    pub informed_projects: Vec<PathBuf>,
    /// `None` searches for the program.
    pub claude_path: Option<PathBuf>,
    /// `None` searches for the program.
    pub gemini_path: Option<PathBuf>,
    /// `None` searches for the program.
    pub codex_path: Option<PathBuf>,
    /// The program was closed in the middle of the introduction of the first use, so it opens with it again.
    pub is_introduction_unfinished: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            theme: ThemeChoice::default(),
            reduce_motion: false,
            stop_animations_in_another_program: false,
            show_balloons: true,
            full_screen: false,
            office_style: OfficeStyle::default(),
            team: RunSettings::default(),
            looks: TeamLooks::default(),
            recent_projects: Vec::new(),
            informed_projects: Vec::new(),
            claude_path: None,
            gemini_path: None,
            codex_path: None,
            is_introduction_unfinished: false,
        }
    }
}

impl UserSettings {
    /// Puts the project in front of the recent ones. The oldest leaves when there are too many.
    ///
    /// A path that is not valid Unicode is left out: JSON cannot tell it, and it would stop every save.
    pub fn remember_project(&mut self, project: PathBuf) {
        if project.to_str().is_none() {
            return;
        }
        self.recent_projects.retain(|recent| *recent != project);
        self.recent_projects.insert(0, project);
        self.recent_projects.truncate(MOST_RECENT_PROJECTS);
    }

    /// The user asked for it. The notice of the project stays accepted.
    pub fn forget_recent_project(&mut self, project: &Path) {
        self.recent_projects.retain(|recent| recent != project);
    }

    /// Remembers that the user accepted the notice in this project.
    ///
    /// A path that is not valid Unicode is left out, as in [`remember_project`](Self::remember_project). It
    /// is not in `informed_projects` afterwards, so whoever asks has to keep the answer by itself.
    pub fn remember_informed_project(&mut self, project: PathBuf) {
        if project.to_str().is_some() && !self.informed_projects.contains(&project) {
            self.informed_projects.push(project);
        }
    }
}

fn known_style_or_default<'de, D: Deserializer<'de>>(stored: D) -> Result<OfficeStyle, D::Error> {
    let stored = serde_json::Value::deserialize(stored)?;
    Ok(serde_json::from_value(stored).unwrap_or_default())
}

/// What [`load`] found. When the program opens, the defaults apply to everything that is not [`Found`](Self::Found).
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "it is read once when the window opens, and never kept in a list"
)]
pub enum LoadedSettings {
    Found(UserSettings),
    /// The program was never used here.
    Missing,
    /// The file is damaged.
    Broken {
        /// Its new name. `None` when it could not be renamed: [`save`] tries again, and replaces nothing
        /// if it fails.
        copy: Option<PathBuf>,
    },
    /// The file is from a newer version of the program. It stays in its place, and [`save`] refuses to
    /// replace it.
    NewerVersion,
    /// Nobody knows what the file has: another program may only be using it, and it may be good.
    ///
    /// Do not save before a [`load`] that works, and then apply only the change of the user over what was
    /// read. [`save`] cannot know about this failure: with the file free again, it would replace the
    /// choices of the user with the defaults.
    Unreadable(io::ErrorKind),
}

impl LoadedSettings {
    /// The settings that the window opens with.
    #[must_use]
    pub fn usable(&self) -> UserSettings {
        match self {
            Self::Found(settings) => settings.clone(),
            Self::Missing | Self::Broken { .. } | Self::NewerVersion | Self::Unreadable(_) => {
                UserSettings::default()
            }
        }
    }
}

/// Reads the settings in this folder.
///
/// A damaged file (invalid JSON, a value that does not exist, or too large) gets another name, so that
/// the user can recover it and the next start does not find it again.
#[must_use]
pub fn load(folder: &Path) -> LoadedSettings {
    match read_stored_file(folder) {
        Ok(StoredFile::Usable(settings)) => LoadedSettings::Found(*settings),
        Ok(StoredFile::Missing) => LoadedSettings::Missing,
        Ok(StoredFile::Damaged) => LoadedSettings::Broken {
            copy: set_damaged_file_aside(folder).ok(),
        },
        Ok(StoredFile::OfNewerVersion) => LoadedSettings::NewerVersion,
        Err(error) => LoadedSettings::Unreadable(error.kind()),
    }
}

/// Writes the settings in this folder, which is created if it does not exist. The new content is complete
/// on the disk before it takes the place of the old one, so a failure keeps the old file.
///
/// Only one thread at a time may save. After [`LoadedSettings::Unreadable`], nobody saves before a [`load`]
/// that works, and then only the change of the user is applied over what was read.
///
/// # Errors
///
/// Nothing is replaced when:
/// - the file there is from a newer version of the program ([`io::ErrorKind::Unsupported`]);
/// - the settings are larger than what [`load`] accepts ([`io::ErrorKind::FileTooLarge`]);
/// - the file there cannot be read, or the new one cannot be written;
/// - a path is not valid Unicode, which JSON cannot tell.
pub fn save(folder: &Path, settings: &UserSettings) -> io::Result<()> {
    let content = serde_json::to_vec_pretty(settings)?;
    if content.len() > LARGEST_FILE_BYTES {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    match read_stored_file(folder)? {
        StoredFile::Usable(_) | StoredFile::Missing => {}
        StoredFile::Damaged => {
            set_damaged_file_aside(folder)?;
        }
        StoredFile::OfNewerVersion => return Err(io::ErrorKind::Unsupported.into()),
    }

    fs::create_dir_all(folder)?;
    let new_file = new_file_path(folder);
    let saved = write_to_disk(&new_file, &content)
        .and_then(|()| fs::rename(&new_file, folder.join(FILE_NAME)));
    if saved.is_err() {
        // The error of the save is the one to tell. What is left, here or by a program that was killed in
        // the middle, is a small file that nobody reads.
        let _ = fs::remove_file(&new_file);
    }
    saved
}

/// The folder of this program among the data of the user: `%APPDATA%\BotBullpen` on Windows. `None` when
/// the system does not tell it as a full path: a relative one would depend on where the program started.
#[must_use]
pub fn data_folder() -> Option<PathBuf> {
    data_folder_from(|name| env::var_os(name))
}

/// The same as [`data_folder`], without reading the environment.
fn data_folder_from(variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let full_path = |name| {
        variable(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let data_of_the_user = if cfg!(windows) {
        full_path("APPDATA")
    } else if cfg!(target_os = "macos") {
        full_path("HOME").map(|home| home.join("Library").join("Application Support"))
    } else {
        full_path("XDG_DATA_HOME")
            .or_else(|| full_path("HOME").map(|home| home.join(".local").join("share")))
    };
    data_of_the_user.map(|folder| folder.join("BotBullpen"))
}

/// What is in the place of the settings file.
enum StoredFile {
    Usable(Box<UserSettings>),
    Missing,
    Damaged,
    OfNewerVersion,
}

/// The only part of the file that every version of the program understands.
#[derive(Deserialize)]
struct StoredVersion {
    #[serde(default)]
    version: u32,
}

/// An error means that nobody knows what the file has, which is not the same as a damaged file: another
/// program may only be using it.
fn read_stored_file(folder: &Path) -> io::Result<StoredFile> {
    let file = match File::open(folder.join(FILE_NAME)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(StoredFile::Missing),
        Err(error) => return Err(error),
    };
    let mut content = Vec::new();
    file.take(LARGEST_FILE_BYTES as u64 + 1)
        .read_to_end(&mut content)?;
    if content.len() > LARGEST_FILE_BYTES {
        return Ok(StoredFile::Damaged);
    }
    Ok(parse(&content))
}

fn parse(content: &[u8]) -> StoredFile {
    // The version comes first: another format is not a damaged file.
    let Ok(StoredVersion { version }) = serde_json::from_slice(content) else {
        return StoredFile::Damaged;
    };
    if version > CURRENT_VERSION {
        return StoredFile::OfNewerVersion;
    }
    let Ok(mut settings) = serde_json::from_slice::<UserSettings>(content) else {
        return StoredFile::Damaged;
    };
    settings.version = CURRENT_VERSION;
    settings.looks = stored_looks(content, &settings.team);
    // The file may have more projects than the limit, or the same one twice.
    for project in mem::take(&mut settings.recent_projects).into_iter().rev() {
        settings.remember_project(project);
    }
    StoredFile::Usable(Box::new(settings))
}

/// As with the style, a look that this program does not know never costs the user the other choices.
fn stored_looks(content: &[u8], team: &RunSettings) -> TeamLooks {
    #[derive(Deserialize)]
    struct StoredLooks {
        #[serde(default)]
        looks: serde_json::Value,
    }
    serde_json::from_slice::<StoredLooks>(content)
        .map_or_default(|stored| TeamLooks::read(&stored.looks, team))
}

/// Renames the damaged file to `settings.broken.json`, or to the first name with a number that is free: an
/// older one may be the only copy of what the user wrote.
///
/// Two copies of the program that do this at the same moment could choose the same name, and one damaged
/// file would replace the other. It takes two damaged files within an instant, so nothing prevents it.
fn set_damaged_file_aside(folder: &Path) -> io::Result<PathBuf> {
    let mut copy = folder.join("settings.broken.json");
    let mut number = 1_u32;
    while copy.try_exists()? {
        number += 1;
        copy = folder.join(format!("settings.broken.{number}.json"));
    }
    fs::rename(folder.join(FILE_NAME), &copy)?;
    Ok(copy)
}

fn write_to_disk(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(content)?;
    // Without it, a power failure after the rename could leave an empty file.
    file.sync_all()
}

/// The name has the number of the process, because two windows of the program may be open.
fn new_file_path(folder: &Path) -> PathBuf {
    folder.join(format!("settings.new.{}.json", process::id()))
}

#[cfg(test)]
mod tests {
    use botbullpen::agents::{AgentKind, AgentMode};
    use botbullpen::orchestration::{Role, SettingsError};
    use serde_json::{Value, json};

    use super::*;
    use crate::pixel_art::PersonLook;
    use crate::test_folder::TestFolder;

    #[test]
    fn a_missing_file_is_not_a_broken_one() {
        let folder = TestFolder::new();

        assert_eq!(load(folder.path()), LoadedSettings::Missing);
        assert_eq!(
            load(&folder.path().join("never created")),
            LoadedSettings::Missing
        );
    }

    #[test]
    fn what_was_saved_is_found_again() {
        let folder = TestFolder::new();
        let folder = folder.path().join("BotBullpen");
        let mut settings = UserSettings {
            theme: ThemeChoice::Dark,
            reduce_motion: true,
            stop_animations_in_another_program: true,
            show_balloons: false,
            full_screen: true,
            office_style: OfficeStyle::GamerStudio,
            informed_projects: vec![PathBuf::from("C:/projects/ação")],
            claude_path: Some(PathBuf::from("C:/programs/claude.exe")),
            is_introduction_unfinished: true,
            ..UserSettings::default()
        };
        for role in [Role::Orchestrator, Role::Reviewer(1)] {
            settings.looks.choose(role, PersonLook::by_chance(role, 9));
        }
        settings.team.mode = AgentMode::Manual;
        settings.team.implementers_use_mcp_servers = true;
        settings.remember_project(PathBuf::from("C:/projects/ação"));

        save(&folder, &settings).unwrap();
        assert_eq!(load(&folder), LoadedSettings::Found(settings.clone()));

        settings.theme = ThemeChoice::Light;
        save(&folder, &settings).unwrap();
        assert_eq!(load(&folder), LoadedSettings::Found(settings));
        assert_eq!(names_in(&folder), [FILE_NAME]);
    }

    #[test]
    fn a_broken_file_is_kept_with_another_name() {
        for content in [
            &b""[..],
            b"{",
            b"null",
            b"\xff\xfe",
            br#"{"theme": "Purple"}"#,
            br#"{"version": -1}"#,
            br#"{"version": 1, "version": 1}"#,
            br#"{"recent_projects": "C:/projects"}"#,
            br#"{"team": {"mode": "BypassPermissions"}}"#,
            br#"{"team": {"implementers_use_mcp_servers": "yes"}}"#,
        ] {
            let folder = folder_with(content);
            let copy = folder.path().join("settings.broken.json");

            assert_eq!(
                load(folder.path()),
                LoadedSettings::Broken {
                    copy: Some(copy.clone())
                },
                "{}",
                String::from_utf8_lossy(content)
            );
            assert_eq!(fs::read(copy).unwrap(), content);
            assert_eq!(load(folder.path()), LoadedSettings::Missing);
        }
    }

    #[test]
    fn a_file_with_too_many_levels_is_broken() {
        let folder = folder_with("[".repeat(100_000).as_bytes());

        assert!(matches!(
            load(folder.path()),
            LoadedSettings::Broken { copy: Some(_) }
        ));
    }

    #[test]
    fn a_file_that_is_too_large_is_broken() {
        let mut content = b"{}".to_vec();
        content.resize(LARGEST_FILE_BYTES, b' ');
        let folder = folder_with(&content);
        assert!(matches!(load(folder.path()), LoadedSettings::Found(_)));

        content.push(b' ');
        fs::write(folder.path().join(FILE_NAME), content).unwrap();
        assert!(matches!(
            load(folder.path()),
            LoadedSettings::Broken { copy: Some(_) }
        ));
    }

    #[test]
    fn an_older_broken_file_is_not_replaced() {
        let folder = folder_with(b"first");
        assert!(matches!(
            load(folder.path()),
            LoadedSettings::Broken { copy: Some(_) }
        ));
        fs::write(folder.path().join(FILE_NAME), "second").unwrap();

        let copy = folder.path().join("settings.broken.2.json");
        assert_eq!(
            load(folder.path()),
            LoadedSettings::Broken {
                copy: Some(copy.clone())
            }
        );
        assert_eq!(fs::read_to_string(copy).unwrap(), "second");
        let first = folder.path().join("settings.broken.json");
        assert_eq!(fs::read_to_string(first).unwrap(), "first");
    }

    #[test]
    fn an_unknown_agent_is_a_broken_file() {
        for team in [
            json!({"orchestrator": {"agent": "Cursor"}}),
            json!({"implementers": [{"agent": "Cursor", "instructions": "x"}]}),
            json!({"reviewers": [{"agent": "claude"}]}),
        ] {
            assert!(
                matches!(
                    load_json(&json!({"version": 1, "team": team})),
                    LoadedSettings::Broken { copy: Some(_) }
                ),
                "{team}"
            );
        }
    }

    #[test]
    fn a_field_that_is_missing_has_its_default() {
        let complete = serde_json::to_value(UserSettings::default()).unwrap();
        for field in complete.as_object().unwrap().keys() {
            let mut stored = complete.clone();
            stored.as_object_mut().unwrap().remove(field);
            assert_eq!(
                load_json(&stored),
                LoadedSettings::Found(UserSettings::default()),
                "{field}"
            );
        }
        for field in complete["team"].as_object().unwrap().keys() {
            let mut stored = complete.clone();
            stored["team"].as_object_mut().unwrap().remove(field);
            assert_eq!(
                load_json(&stored),
                LoadedSettings::Found(UserSettings::default()),
                "team.{field}"
            );
        }
    }

    #[test]
    fn a_missing_field_does_not_change_the_others() {
        let LoadedSettings::Found(settings) = load_json(&json!({
            "theme": "Dark",
            "team": {"reviewers": [{"agent": "Claude"}], "mode": "Manual"},
        })) else {
            panic!("the file can be used");
        };

        assert_eq!(settings.theme, ThemeChoice::Dark);
        assert_eq!(settings.team.mode, AgentMode::Manual);
        assert_eq!(settings.team.reviewers[0].agent, AgentKind::Claude);
        assert_eq!(
            settings.team.reviewers[0].instructions,
            RunSettings::default().reviewers[0].instructions
        );
    }

    #[test]
    fn a_file_without_the_mode_and_the_connectors_has_the_safe_ones() {
        let LoadedSettings::Found(settings) = load_json(&json!({"team": {}})) else {
            panic!("the file can be used");
        };

        assert_eq!(settings.team.mode, AgentMode::default());
        assert!(!settings.team.implementers_use_mcp_servers);
    }

    /// The core refuses these teams before each run, and the user can correct them in the window.
    #[test]
    fn a_team_that_cannot_run_is_found_and_refused_by_the_core() {
        for (team, error) in [
            (json!({"reviewers": []}), SettingsError::NoReviewer),
            (json!({"implementers": []}), SettingsError::NoImplementer),
            (
                json!({"orchestrator": {"model": "--dangerous"}}),
                SettingsError::InvalidModel("--dangerous".to_owned()),
            ),
        ] {
            let LoadedSettings::Found(settings) = load_json(&json!({"team": team})) else {
                panic!("the file can be used");
            };
            assert_eq!(settings.team.validate(), Err(error));
        }
    }

    #[test]
    fn a_file_of_a_newer_version_stays_as_it_is() {
        // The unknown agent would be a damaged file in the current version.
        let newer = json!({
            "version": CURRENT_VERSION + 1,
            "team": {"orchestrator": {"agent": "Cursor"}},
        })
        .to_string();
        let folder = folder_with(newer.as_bytes());

        assert_eq!(load(folder.path()), LoadedSettings::NewerVersion);
        let error = save(folder.path(), &UserSettings::default()).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert_eq!(stored_text(folder.path()), newer);
        assert_eq!(names_in(folder.path()), [FILE_NAME]);
    }

    #[test]
    fn a_file_of_an_older_version_becomes_a_current_one() {
        assert_eq!(
            load_json(&json!({"version": 0})),
            LoadedSettings::Found(UserSettings::default())
        );
    }

    /// What the program wrote before the balloons and the introduction existed. Who already uses it is not at the first
    /// use, so the introduction does not open.
    #[test]
    fn a_file_without_the_balloons_keeps_everything_and_has_them() {
        let old = json!({
            "version": 3,
            "theme": "Dark",
            "reduce_motion": true,
            "office_style": "GamerStudio",
            "codex_path": "C:/programs/codex.exe",
        });
        let expected = UserSettings {
            theme: ThemeChoice::Dark,
            reduce_motion: true,
            show_balloons: true,
            office_style: OfficeStyle::GamerStudio,
            codex_path: Some("C:/programs/codex.exe".into()),
            is_introduction_unfinished: false,
            ..UserSettings::default()
        };
        assert_eq!(load_json(&old), LoadedSettings::Found(expected));
    }

    /// What the program wrote before the full screen, the styles and Codex existed, when there was only one look.
    #[test]
    fn a_file_of_the_first_version_opens_with_everything_that_it_has() {
        let before = json!({
            "version": 1,
            "theme": "Dark",
            "reduce_motion": true,
            "team": {"mode": "Manual"},
            "recent_projects": ["C:/projects/site"],
            "informed_projects": ["C:/projects/site"],
            "claude_path": "C:/programs/claude.exe",
            "gemini_path": null,
        });
        let project = PathBuf::from("C:/projects/site");
        let mut expected = UserSettings {
            theme: ThemeChoice::Dark,
            reduce_motion: true,
            stop_animations_in_another_program: false,
            full_screen: false,
            office_style: OfficeStyle::Startup,
            recent_projects: vec![project.clone()],
            informed_projects: vec![project],
            claude_path: Some("C:/programs/claude.exe".into()),
            ..UserSettings::default()
        };
        expected.team.mode = AgentMode::Manual;
        assert_eq!(load_json(&before), LoadedSettings::Found(expected));
    }

    /// What the program wrote before the styles and Codex existed.
    #[test]
    fn a_file_of_the_second_version_opens_with_everything_that_it_has() {
        let before = json!({
            "version": 2,
            "theme": "Light",
            "reduce_motion": true,
            "full_screen": true,
            "team": {"mode": "Manual"},
            "recent_projects": ["C:/projects/site"],
            "informed_projects": ["C:/projects/site"],
            "claude_path": null,
            "gemini_path": "C:/programs/agy.exe",
        });
        let project = PathBuf::from("C:/projects/site");
        let mut expected = UserSettings {
            theme: ThemeChoice::Light,
            reduce_motion: true,
            stop_animations_in_another_program: false,
            full_screen: true,
            office_style: OfficeStyle::Startup,
            recent_projects: vec![project.clone()],
            informed_projects: vec![project],
            gemini_path: Some("C:/programs/agy.exe".into()),
            ..UserSettings::default()
        };
        expected.team.mode = AgentMode::Manual;
        assert_eq!(load_json(&before), LoadedSettings::Found(expected));
    }

    /// Only who tested the program between two of its fronts has such a file.
    #[test]
    fn a_file_without_the_stop_in_another_program_keeps_the_rest_of_its_version() {
        let before = json!({
            "version": 4,
            "theme": "Light",
            "reduce_motion": true,
            "show_balloons": false,
            "is_introduction_unfinished": true,
            "gemini_path": "C:/programs/agy.exe",
        });
        let expected = UserSettings {
            theme: ThemeChoice::Light,
            reduce_motion: true,
            stop_animations_in_another_program: false,
            show_balloons: false,
            is_introduction_unfinished: true,
            gemini_path: Some("C:/programs/agy.exe".into()),
            ..UserSettings::default()
        };
        assert_eq!(load_json(&before), LoadedSettings::Found(expected));
    }

    /// What the program wrote before the user could stop the animations in another program.
    #[test]
    fn a_file_of_the_third_version_opens_with_everything_that_it_has() {
        let before = json!({
            "version": 3,
            "theme": "Dark",
            "reduce_motion": false,
            "full_screen": true,
            "office_style": "Corporate",
            "team": {"mode": "Manual"},
            "recent_projects": ["C:/projects/site"],
            "informed_projects": ["C:/projects/site"],
            "claude_path": null,
            "gemini_path": null,
            "codex_path": "C:/programs/codex.exe",
        });
        let project = PathBuf::from("C:/projects/site");
        let mut expected = UserSettings {
            theme: ThemeChoice::Dark,
            stop_animations_in_another_program: false,
            full_screen: true,
            office_style: OfficeStyle::Corporate,
            recent_projects: vec![project.clone()],
            informed_projects: vec![project],
            codex_path: Some("C:/programs/codex.exe".into()),
            ..UserSettings::default()
        };
        expected.team.mode = AgentMode::Manual;
        assert_eq!(load_json(&before), LoadedSettings::Found(expected));
    }

    /// Everybody keeps the look of before.
    #[test]
    fn a_file_of_the_fourth_version_opens_with_everything_that_it_has() {
        let before = json!({
            "version": 4,
            "theme": "Dark",
            "stop_animations_in_another_program": true,
            "show_balloons": false,
            "office_style": "GamerStudio",
            "team": {"mode": "Manual"},
            "recent_projects": ["C:/projects/site"],
            "informed_projects": ["C:/projects/site"],
            "is_introduction_unfinished": true,
        });
        let project = PathBuf::from("C:/projects/site");
        let mut expected = UserSettings {
            theme: ThemeChoice::Dark,
            stop_animations_in_another_program: true,
            show_balloons: false,
            office_style: OfficeStyle::GamerStudio,
            looks: TeamLooks::default(),
            recent_projects: vec![project.clone()],
            informed_projects: vec![project],
            is_introduction_unfinished: true,
            ..UserSettings::default()
        };
        expected.team.mode = AgentMode::Manual;
        assert_eq!(load_json(&before), LoadedSettings::Found(expected));
    }

    #[test]
    fn a_strange_look_costs_the_user_nothing_else() {
        let role = Role::Implementer(1);
        let look = PersonLook::by_chance(role, 4);
        let mut stored = serde_json::to_value(look).unwrap();
        stored["shoes"] = json!("Glass");
        let looks = json!({"implementers": [stored], "reviewers": 3, "robots": [1]});
        let read = load_json(&json!({"version": 5, "theme": "Dark", "looks": looks}));
        let LoadedSettings::Found(settings) = read else {
            panic!("{read:?}");
        };
        assert_eq!(settings.theme, ThemeChoice::Dark);
        let expected = PersonLook {
            shoes: PersonLook::of(role).shoes,
            ..look
        };
        assert_eq!(settings.looks.of(role), expected);
        for looks in [json!(null), json!("all"), json!([[[]]])] {
            let read = load_json(&json!({"version": 5, "theme": "Dark", "looks": looks}));
            let expected = UserSettings {
                theme: ThemeChoice::Dark,
                ..UserSettings::default()
            };
            assert_eq!(read, LoadedSettings::Found(expected));
        }
    }

    /// Only names of options: nothing about the user or the agents.
    #[test]
    fn the_file_tells_a_look_only_with_names_of_options() {
        let role = Role::Orchestrator;
        let mut settings = UserSettings::default();
        settings.looks.choose(role, PersonLook::by_chance(role, 1));
        let stored = serde_json::to_value(&settings).unwrap();
        let look = stored["looks"]["orchestrator"].as_object().unwrap();
        assert_eq!(look.len(), 15);
        assert!(look.values().all(|part| {
            part.is_null()
                || part
                    .as_str()
                    .is_some_and(|name| name.chars().all(char::is_alphabetic))
        }));
    }

    /// So that the program of an older version leaves it alone, as `a_file_of_a_newer_version_stays_as_it_is` shows of
    /// this one: it would lose the newer choices when it writes.
    #[test]
    fn a_file_of_this_program_says_that_it_is_newer_than_the_ones_before() {
        let folder = TestFolder::new();
        save(folder.path(), &UserSettings::default()).unwrap();
        let stored: Value = serde_json::from_str(&stored_text(folder.path())).unwrap();
        assert_eq!(stored["version"], 5);
    }

    #[test]
    fn an_unknown_style_is_the_first_one_and_the_other_choices_stay() {
        for style in [json!("Castle"), json!("startup"), json!(3), json!(null)] {
            let stored = json!({
                "version": CURRENT_VERSION,
                "theme": "Dark",
                "full_screen": true,
                "office_style": style,
                "team": {"mode": "Manual"},
                "recent_projects": ["C:/projects/site"],
            });
            let mut expected = UserSettings {
                theme: ThemeChoice::Dark,
                full_screen: true,
                office_style: OfficeStyle::Startup,
                recent_projects: vec![PathBuf::from("C:/projects/site")],
                ..UserSettings::default()
            };
            expected.team.mode = AgentMode::Manual;
            assert_eq!(
                load_json(&stored),
                LoadedSettings::Found(expected),
                "{style}"
            );
        }
    }

    #[test]
    fn a_team_with_codex_is_found_again() {
        let folder = TestFolder::new();
        let mut settings = UserSettings {
            codex_path: Some(PathBuf::from("C:/programs/codex.exe")),
            ..UserSettings::default()
        };
        settings.team.reviewers[0].agent = AgentKind::Codex;

        save(folder.path(), &settings).unwrap();

        assert_eq!(load(folder.path()), LoadedSettings::Found(settings));
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_replaced() {
        let folder = TestFolder::new();
        // No system reads a folder as a file.
        fs::create_dir(folder.path().join(FILE_NAME)).unwrap();

        assert!(matches!(load(folder.path()), LoadedSettings::Unreadable(_)));
        assert!(save(folder.path(), &UserSettings::default()).is_err());
        assert!(folder.path().join(FILE_NAME).is_dir());
    }

    /// As an antivirus or a backup does for a moment.
    #[cfg(windows)]
    #[test]
    fn a_file_in_use_is_unreadable_and_has_the_same_choices_later() {
        use std::os::windows::fs::OpenOptionsExt;

        let folder = TestFolder::new();
        let mut settings = UserSettings {
            theme: ThemeChoice::Dark,
            ..UserSettings::default()
        };
        settings.team.mode = AgentMode::Manual;
        save(folder.path(), &settings).unwrap();
        let in_use = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(folder.path().join(FILE_NAME))
            .unwrap();

        assert!(matches!(load(folder.path()), LoadedSettings::Unreadable(_)));
        assert!(save(folder.path(), &UserSettings::default()).is_err());

        drop(in_use);
        assert_eq!(load(folder.path()), LoadedSettings::Found(settings));
        assert_eq!(names_in(folder.path()), [FILE_NAME]);
    }

    /// Windows does not replace a read-only file. The other systems look only at the folder.
    #[cfg(windows)]
    #[test]
    fn a_new_file_that_cannot_take_the_place_of_the_old_one_is_deleted() {
        let folder = TestFolder::new();
        save(folder.path(), &UserSettings::default()).unwrap();
        let old = stored_text(folder.path());
        let file = folder.path().join(FILE_NAME);
        let writable = fs::metadata(&file).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        fs::set_permissions(&file, read_only).unwrap();

        let changed = UserSettings {
            theme: ThemeChoice::Dark,
            ..UserSettings::default()
        };
        let error = save(folder.path(), &changed).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(stored_text(folder.path()), old);
        assert_eq!(names_in(folder.path()), [FILE_NAME]);
        fs::set_permissions(&file, writable).unwrap();
    }

    #[test]
    fn a_failed_save_keeps_the_old_file() {
        let folder = TestFolder::new();
        save(folder.path(), &UserSettings::default()).unwrap();
        let old = stored_text(folder.path());
        // The new content has nowhere to go.
        fs::create_dir(new_file_path(folder.path())).unwrap();

        let changed = UserSettings {
            theme: ThemeChoice::Dark,
            ..UserSettings::default()
        };
        assert!(save(folder.path(), &changed).is_err());
        assert_eq!(stored_text(folder.path()), old);
    }

    #[test]
    fn settings_that_would_not_be_read_again_are_not_saved() {
        let folder = TestFolder::new();
        save(folder.path(), &UserSettings::default()).unwrap();
        let old = stored_text(folder.path());

        let mut settings = UserSettings::default();
        settings.team.orchestrator.instructions = "x".repeat(LARGEST_FILE_BYTES);
        let error = save(folder.path(), &settings).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::FileTooLarge);
        assert_eq!(stored_text(folder.path()), old);
    }

    /// The user may have edited the file by hand with the program open.
    #[test]
    fn saving_over_a_broken_file_keeps_it() {
        let folder = folder_with(b"broken");

        save(folder.path(), &UserSettings::default()).unwrap();

        let copy = folder.path().join("settings.broken.json");
        assert_eq!(fs::read_to_string(copy).unwrap(), "broken");
        assert_eq!(
            load(folder.path()),
            LoadedSettings::Found(UserSettings::default())
        );
    }

    #[test]
    fn the_ninth_project_pushes_the_oldest_out() {
        let mut settings = UserSettings::default();
        for number in 1..=9 {
            settings.remember_project(PathBuf::from(format!("project {number}")));
        }

        assert_eq!(
            settings.recent_projects,
            projects(&[9, 8, 7, 6, 5, 4, 3, 2])
        );
    }

    #[test]
    fn a_project_opened_again_goes_to_the_front() {
        let mut settings = UserSettings {
            recent_projects: projects(&[3, 2, 1]),
            ..UserSettings::default()
        };

        settings.remember_project(PathBuf::from("project 1"));

        assert_eq!(settings.recent_projects, projects(&[1, 3, 2]));
    }

    #[test]
    fn an_informed_project_is_remembered_once() {
        let mut settings = UserSettings::default();
        for number in [1, 2, 1] {
            settings.remember_informed_project(PathBuf::from(format!("project {number}")));
        }

        assert_eq!(settings.informed_projects, projects(&[1, 2]));
    }

    /// JSON cannot tell this path, so it would stop every later save.
    #[test]
    fn a_project_whose_path_is_not_unicode_is_left_out() {
        let folder = TestFolder::new();
        let mut settings = UserSettings::default();

        settings.remember_project(path_that_is_not_unicode());
        settings.remember_informed_project(path_that_is_not_unicode());

        assert_eq!(settings, UserSettings::default());
        save(folder.path(), &settings).unwrap();
    }

    #[cfg(windows)]
    fn path_that_is_not_unicode() -> PathBuf {
        use std::os::windows::ffi::OsStringExt;
        OsString::from_wide(&[u16::from(b'a'), 0xd800]).into()
    }

    #[cfg(unix)]
    fn path_that_is_not_unicode() -> PathBuf {
        use std::os::unix::ffi::OsStringExt;
        OsString::from_vec(vec![b'a', 0xff]).into()
    }

    #[test]
    fn the_recent_projects_of_a_file_follow_the_same_rules() {
        let stored = projects(&[1, 2, 1, 3, 4, 5, 6, 7, 8, 9]);
        let LoadedSettings::Found(settings) = load_json(&json!({"recent_projects": stored})) else {
            panic!("the file can be used");
        };

        assert_eq!(
            settings.recent_projects,
            projects(&[1, 2, 3, 4, 5, 6, 7, 8])
        );
    }

    #[test]
    fn the_data_folder_is_inside_the_one_of_the_system() {
        let root = env::temp_dir();
        let (variable, inside) = if cfg!(windows) {
            ("APPDATA", "BotBullpen")
        } else if cfg!(target_os = "macos") {
            ("HOME", "Library/Application Support/BotBullpen")
        } else {
            ("HOME", ".local/share/BotBullpen")
        };

        let folder = data_folder_from(|name| (name == variable).then(|| root.clone().into()));

        assert_eq!(folder, Some(root.join(inside)));
    }

    #[test]
    fn without_a_full_path_there_is_no_data_folder() {
        assert_eq!(data_folder_from(|_| None), None);
        for relative in ["", "data", "./data"] {
            assert_eq!(data_folder_from(|_| Some(relative.into())), None);
        }
    }

    fn projects(numbers: &[u32]) -> Vec<PathBuf> {
        numbers
            .iter()
            .map(|number| PathBuf::from(format!("project {number}")))
            .collect()
    }

    fn folder_with(content: &[u8]) -> TestFolder {
        let folder = TestFolder::new();
        fs::write(folder.path().join(FILE_NAME), content).unwrap();
        folder
    }

    fn load_json(content: &Value) -> LoadedSettings {
        load(folder_with(content.to_string().as_bytes()).path())
    }

    fn stored_text(folder: &Path) -> String {
        fs::read_to_string(folder.join(FILE_NAME)).unwrap()
    }

    fn names_in(folder: &Path) -> Vec<OsString> {
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect()
    }
}
