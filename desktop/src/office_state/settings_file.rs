//! What the user has to know about the file of the settings, and the settings that arrive late from it.
//!
//! The file is read and written by the [`SettingsKeeper`](crate::settings_keeper::SettingsKeeper), in other threads.

use std::io;
use std::path::PathBuf;

use botbullpen::agents::AgentMode;
use botbullpen::orchestration::Role;

use super::{NoticeAction, OfficeState, Panel};
use crate::clean_text::{CleanMessage, CleanText};
use crate::texts;
use crate::user_settings::UserSettings;

/// What went wrong with the file. The ones that end in `WhileOpen` are of a window where the user already chose something:
/// what is in it goes on. In the others the window opens with the default settings, but for `NotSaved`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsTrouble {
    /// The file was damaged, and is not used anymore.
    Broken {
        copy: Option<PathBuf>,
    },
    /// Nobody knows what the file has, so nothing is written over it.
    Unreadable,
    /// The file belongs to a newer version of the program, and is never replaced.
    NewerVersion,
    /// The system did not tell where the data of the user is.
    NoDataFolder,
    /// The file that could not be read does not exist anymore.
    GoneWhileOpen,
    BrokenWhileOpen {
        copy: Option<PathBuf>,
    },
    NewerVersionWhileOpen,
    NotSaved(io::ErrorKind),
}

/// Whether what the user changes is still there the next time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsKeeping {
    #[default]
    Kept,
    /// Not before the file can be read.
    WaitingForTheFile,
    NotKept,
}

impl OfficeState {
    #[must_use]
    pub fn settings_keeping(&self) -> SettingsKeeping {
        self.settings_keeping
    }

    /// It stays on the screen until the user acts, also when a run starts.
    pub fn tell_about_settings(&mut self, trouble: SettingsTrouble) {
        self.settings_keeping = match trouble {
            SettingsTrouble::Broken { .. }
            | SettingsTrouble::BrokenWhileOpen { .. }
            | SettingsTrouble::GoneWhileOpen
            | SettingsTrouble::NotSaved(_) => SettingsKeeping::Kept,
            SettingsTrouble::Unreadable => SettingsKeeping::WaitingForTheFile,
            SettingsTrouble::NewerVersion
            | SettingsTrouble::NewerVersionWhileOpen
            | SettingsTrouble::NoDataFolder => SettingsKeeping::NotKept,
        };
        let action = match trouble {
            SettingsTrouble::Unreadable => Some(NoticeAction::ReadSettingsAgain),
            SettingsTrouble::NotSaved(_) => Some(NoticeAction::SaveAgain),
            _ => None,
        };
        // What an older one offered was about how the file was before.
        self.notices.forget_action(&NoticeAction::SaveAgain);
        self.notices.forget_action(&NoticeAction::ReadSettingsAgain);
        self.notices.tell_about_settings(message(trouble), action);
    }

    /// The newest settings are in the file, so an older failure does not matter anymore.
    pub fn settings_were_saved(&mut self) {
        self.notices.forget_action(&NoticeAction::SaveAgain);
    }

    /// The file could be read at last. What it says takes the place of what was changed meanwhile, as the notice told.
    /// The project that was chosen meanwhile stays, with the acceptance of its notice. The manual mode also stays: it is not
    /// the default, so the user chose it now, and no file gives the agents more than that.
    ///
    /// The caller waits for the end of a run: what the run uses never changes.
    pub fn use_settings_of_the_file(&mut self, mut settings: UserSettings) {
        if self.is_running() {
            return;
        }
        if let Some(project) = self.project() {
            settings.remember_project(project.to_owned());
        } else if let Some(newest) = settings.recent_projects.first() {
            self.project = Some(super::Folder::new(newest.clone()));
        }
        for project in &self.settings.informed_projects {
            settings.remember_informed_project(project.clone());
        }
        if self.settings.team.mode == AgentMode::Manual {
            settings.team.mode = AgentMode::Manual;
        }
        self.settings = settings;
        self.settings_keeping = SettingsKeeping::Kept;
        self.notices.forget_action(&NoticeAction::ReadSettingsAgain);
        self.checks.forget_all();
        self.forget_the_roles_that_left();
    }

    fn forget_the_roles_that_left(&mut self) {
        let roles = self.roles();
        let still_there = |role: Role| roles.contains(&role).then_some(role);
        self.desks.renumber(still_there);
        if let Panel::Person { role, .. } = self.panel
            && still_there(role).is_none()
        {
            self.close_panel();
        }
    }
}

fn message(trouble: SettingsTrouble) -> CleanMessage {
    match trouble {
        SettingsTrouble::Broken { copy: Some(copy) } => {
            CleanMessage::quoting(texts::SETTINGS_WERE_BROKEN, CleanText::of_path(&copy))
        }
        SettingsTrouble::Broken { copy: None } => {
            CleanMessage::program(texts::SETTINGS_WERE_BROKEN_WITHOUT_A_COPY)
        }
        SettingsTrouble::Unreadable => CleanMessage::program(texts::SETTINGS_ARE_UNREADABLE),
        SettingsTrouble::NewerVersion => {
            CleanMessage::program(texts::SETTINGS_ARE_OF_A_NEWER_VERSION)
        }
        SettingsTrouble::GoneWhileOpen => CleanMessage::program(texts::SETTINGS_ARE_GONE),
        SettingsTrouble::BrokenWhileOpen { copy: Some(copy) } => {
            CleanMessage::quoting(texts::SETTINGS_BROKE_WHILE_OPEN, CleanText::of_path(&copy))
        }
        SettingsTrouble::BrokenWhileOpen { copy: None } => {
            CleanMessage::program(texts::SETTINGS_BROKE_WHILE_OPEN_WITHOUT_A_COPY)
        }
        SettingsTrouble::NewerVersionWhileOpen => {
            CleanMessage::program(texts::SETTINGS_ARE_OF_A_NEWER_VERSION_NOW)
        }
        SettingsTrouble::NoDataFolder => CleanMessage::program(texts::NO_DATA_FOLDER),
        SettingsTrouble::NotSaved(reason) => CleanMessage::quoting(
            texts::SETTINGS_WERE_NOT_SAVED,
            CleanText::name(&reason.to_string()),
        ),
    }
}
