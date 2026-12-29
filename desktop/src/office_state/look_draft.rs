//! The look that the user is putting together for somebody of the team. The office shows it only after "Salvar".
//!
//! It is only a drawing, so it can change in the middle of a run: the team, the agents and the run stay as they are.

use botbullpen::orchestration::Role;

use super::{LookTab, OfficeState, Panel, PersonTab};
use crate::pixel_art::PersonLook;

/// One for each person. It stays when something else takes the panel, as a permission request or the look of another person,
/// and when the panel closes, until the user saves it or gives up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LookDraft {
    role: Role,
    look: PersonLook,
    /// Where the user goes back to: the settings, or the adjustments of the person.
    is_of_the_settings: bool,
}

impl OfficeState {
    /// Opens the panel with the draft of this person, or with how they look now.
    pub fn open_look(&mut self, role: Role) {
        if self.assignment_of(role).is_none() {
            return;
        }
        let is_of_the_settings = self.panel == Panel::Settings;
        if let Some(draft) = self.look_draft_of(role) {
            draft.is_of_the_settings = is_of_the_settings;
        } else {
            self.look_drafts.push(LookDraft {
                role,
                look: self.settings.looks.of(role),
                is_of_the_settings,
            });
        }
        self.show_panel(Panel::Look {
            role,
            tab: LookTab::Body,
        });
    }

    #[must_use]
    pub fn drafted_look(&self, role: Role) -> Option<PersonLook> {
        let mut drafts = self.look_drafts.iter();
        drafts
            .find(|draft| draft.role == role)
            .map(|draft| draft.look)
    }

    fn look_draft_of(&mut self, role: Role) -> Option<&mut LookDraft> {
        let mut drafts = self.look_drafts.iter_mut();
        drafts.find(|draft| draft.role == role)
    }

    /// A look with parts that do not go together is not accepted.
    pub fn draft_look(&mut self, role: Role, look: PersonLook) {
        if let Some(draft) = self.look_draft_of(role)
            && look.clash(role).is_none()
        {
            draft.look = look;
        }
    }

    pub fn save_look(&mut self, role: Role) {
        if let Some(look) = self.drafted_look(role) {
            self.settings.looks.choose(role, look);
            self.leave_the_look(role);
        }
    }

    /// Leaves the draft too.
    pub fn leave_the_look(&mut self, role: Role) {
        let mut drafts = self.look_drafts.iter();
        let Some(index) = drafts.position(|draft| draft.role == role) else {
            return;
        };
        let draft = self.look_drafts.remove(index);
        // The panel may be of a request that came.
        if matches!(self.panel, Panel::Look { role: shown, .. } if shown == role) {
            self.set_panel(if draft.is_of_the_settings {
                Panel::Settings
            } else {
                Panel::Person {
                    role,
                    tab: PersonTab::Adjustments,
                }
            });
        }
    }

    pub(super) fn renumber_the_looks(&mut self, new_number: impl Fn(Role) -> Option<Role>) {
        self.look_drafts.retain_mut(|draft| {
            let role = new_number(draft.role);
            draft.role = role.unwrap_or(draft.role);
            role.is_some()
        });
    }
}
