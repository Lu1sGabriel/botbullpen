//! Ties the [`SettingsKeeper`] to the frames of the window: what the user changed goes to it, and what became of the file
//! comes back to the state.

use std::path::PathBuf;
use std::time::Instant;

use bevy::prelude::*;
use bevy::window::RequestRedraw;

use super::Office;
use super::toasts::{Toast, Toasts};
use super::window_rules::Wake;
use crate::office_state::{OfficeState, Panel};
use crate::settings_keeper::{KeeperEvent, SettingsKeeper};
use crate::user_settings::LoadedSettings;

/// The office with what was read from the file, before the window opens.
pub(super) fn open_office(
    data_folder: Option<PathBuf>,
    settings: LoadedSettings,
    wake: Wake,
) -> (OfficeState, SettingsKeeper) {
    let has_introduction = match &settings {
        // Without a folder the file is always missing, and the introduction would open at every start.
        LoadedSettings::Missing => data_folder.is_some(),
        // The program was closed in the middle of it.
        LoadedSettings::Found(settings) => settings.is_introduction_unfinished,
        LoadedSettings::Broken { .. }
        | LoadedSettings::NewerVersion
        | LoadedSettings::Unreadable(_) => false,
    };
    let (keeper, settings, trouble) = SettingsKeeper::new(data_folder, settings, wake);
    let mut office = OfficeState::new(settings);
    if let Some(trouble) = trouble {
        office.tell_about_settings(trouble);
    }
    // The user sees what is ready, and prepares the rest, before the first request.
    if has_introduction {
        office.begin_introduction(Instant::now());
    }
    (office, keeper)
}

/// Before anything is drawn.
pub(super) fn hear_from_the_keeper(
    mut keeper: NonSendMut<SettingsKeeper>,
    mut office: ResMut<Office>,
    mut toasts: ResMut<Toasts>,
) {
    if let Some(event) = keeper.take_event(office.0.is_running()) {
        // The introduction is remembered since it opens, and the user changed nothing.
        let is_a_change = office.0.panel() != Panel::Introduction;
        if matches!(event, KeeperEvent::Saved) && is_a_change {
            toasts.show(Toast::Saved, Instant::now());
        }
        tell(&mut office.0, event);
    }
}

/// The single way for a change to be saved, whoever made it: it comes after everything that the user can do in a frame.
pub(super) fn keep_the_settings(
    mut keeper: NonSendMut<SettingsKeeper>,
    mut office: ResMut<Office>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let now = Instant::now();
    if office.0.should_close() {
        keeper.begin_closing(now);
    }
    if let Some(event) = keeper.follow(office.0.settings(), now) {
        tell(&mut office.0, event);
        // This frame was drawn before it.
        redraw.write(RequestRedraw);
    }
}

pub(super) fn tell(office: &mut OfficeState, event: KeeperEvent) {
    match event {
        KeeperEvent::Saved | KeeperEvent::NothingToSave => office.settings_were_saved(),
        KeeperEvent::Read(settings) => office.use_settings_of_the_file(*settings),
        KeeperEvent::Trouble(trouble) => office.tell_about_settings(trouble),
    }
}
