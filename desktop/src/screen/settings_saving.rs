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
    let is_the_first_use = settings == LoadedSettings::Missing;
    let (keeper, settings, trouble) = SettingsKeeper::new(data_folder, settings, wake);
    let mut office = OfficeState::new(settings);
    if let Some(trouble) = trouble {
        office.tell_about_settings(trouble);
    }
    // The user sees what is ready before the first request.
    if is_the_first_use {
        office.show_panel(Panel::Check);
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
        if matches!(event, KeeperEvent::Saved) {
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
        KeeperEvent::Saved => office.settings_were_saved(),
        KeeperEvent::Read { settings, trouble } => {
            office.use_settings_of_the_file(*settings);
            if let Some(trouble) = trouble {
                office.tell_about_settings(trouble);
            }
        }
        KeeperEvent::Trouble(trouble) => office.tell_about_settings(trouble),
    }
}
