//! Which agents a run uses: the real ones, or the ones that a test or the demonstration gives.

use std::iter;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::SyncSender;

use botbullpen::agents::{
    Agent, AgentError, AgentEvent, AgentKind, AgentTask, CancelToken, ClaudeAgent, CodexAgent,
    GeminiAgent,
};
use botbullpen::orchestration::{Role, RoleAssignment, RunSettings};
use botbullpen::program_check::find_agent_program;

use crate::user_settings::UserSettings;

/// Gives the agent of each kind. It may serve more than one run.
pub type AgentFactory = Arc<dyn Fn(AgentKind) -> Arc<dyn Agent> + Send + Sync>;

/// The agent of the team that cannot work, and why. The reason is the one that the check of the programs
/// tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingAgent {
    pub kind: AgentKind,
    pub error: AgentError,
}

/// Finds the agents of one run, or tells the one that is missing. It may take a while, so it is called in the
/// thread of the run.
pub type FindAgents = Box<dyn FnOnce() -> Result<AgentFactory, MissingAgent> + Send>;

/// The real agents of the team. It searches the disk, so it never runs in the thread of the window.
///
/// A path chosen in the settings is the only place searched for that agent, as in [`find_agent_program`]: when
/// it has no program, another copy is not used in its place. A program from inside the project is
/// never used.
///
/// # Errors
///
/// The first agent of the team whose program was not found, with the reason of [`find_agent_program`]. An
/// agent that is not in the team is not searched.
pub fn real_agents(settings: &UserSettings, project: &Path) -> Result<AgentFactory, MissingAgent> {
    let claude = find_agent(AgentKind::Claude, settings, project)?;
    let gemini = find_agent(AgentKind::Gemini, settings, project)?;
    let codex = find_agent(AgentKind::Codex, settings, project)?;
    Ok(Arc::new(move |kind| match kind {
        AgentKind::Claude => Arc::clone(&claude),
        AgentKind::Gemini => Arc::clone(&gemini),
        AgentKind::Codex => Arc::clone(&codex),
    }))
}

fn find_agent(
    kind: AgentKind,
    settings: &UserSettings,
    project: &Path,
) -> Result<Arc<dyn Agent>, MissingAgent> {
    if !assignments(&settings.team).any(|(_, assignment)| assignment.agent == kind) {
        return Ok(Arc::new(AgentOutOfTheTeam));
    }
    let configured = match kind {
        AgentKind::Claude => settings.claude_path.as_deref(),
        AgentKind::Gemini => settings.gemini_path.as_deref(),
        AgentKind::Codex => settings.codex_path.as_deref(),
    };
    let program = find_agent_program(kind, configured, Some(project))
        .map_err(|error| MissingAgent { kind, error })?;
    let agent: Arc<dyn Agent> = match kind {
        AgentKind::Claude => Arc::new(ClaudeAgent::new(program)),
        AgentKind::Gemini => Arc::new(GeminiAgent::new(program)),
        AgentKind::Codex => Arc::new(CodexAgent::new(program)),
    };
    Ok(agent)
}

/// Each role of the team, in the order in which they work.
pub(crate) fn assignments(team: &RunSettings) -> impl Iterator<Item = (Role, &RoleAssignment)> {
    let implementers = (1..).map(Role::Implementer).zip(&team.implementers);
    let reviewers = (1..).map(Role::Reviewer).zip(&team.reviewers);
    iter::once((Role::Orchestrator, &team.orchestrator))
        .chain(implementers)
        .chain(reviewers)
}

/// Takes the place of an agent whose program was not searched. A run with the same team never asks for it.
struct AgentOutOfTheTeam;

impl Agent for AgentOutOfTheTeam {
    fn check_project(&self, _folder: &Path) -> Result<(), AgentError> {
        Err(AgentError::ProgramNotFound)
    }

    fn run(
        &self,
        _task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        _cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        // Without room for the event, the error that it returns tells the same.
        let _ = events.try_send(AgentEvent::Failed(AgentError::ProgramNotFound));
        Err(AgentError::ProgramNotFound)
    }
}

#[cfg(test)]
mod tests {
    use std::env::consts::EXE_SUFFIX;
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::test_folder::TestFolder;

    /// Settings with a chosen path for each agent. Only the ones in `installed` have a file there.
    fn settings_in(folder: &TestFolder, installed: &[&str]) -> UserSettings {
        let path_of = |name: &str| -> PathBuf {
            let path = folder.path().join(format!("{name}{EXE_SUFFIX}"));
            if installed.contains(&name) {
                fs::write(&path, "").unwrap();
            }
            path
        };
        UserSettings {
            claude_path: Some(path_of("claude")),
            gemini_path: Some(path_of("agy")),
            codex_path: Some(path_of("codex")),
            ..UserSettings::default()
        }
    }

    fn missing_agent(settings: &UserSettings, project: &Path) -> Option<(AgentKind, AgentError)> {
        let missing = real_agents(settings, project).err()?;
        Some((missing.kind, missing.error))
    }

    #[test]
    fn uses_the_chosen_paths() {
        let (programs, project) = (TestFolder::new(), TestFolder::new());
        let settings = settings_in(&programs, &["claude", "agy"]);

        assert_eq!(missing_agent(&settings, project.path()), None);
    }

    /// The agents write in the project, and what is there would run with the account of the user.
    #[test]
    fn a_chosen_path_inside_the_project_is_not_used() {
        let project = TestFolder::new();
        let settings = settings_in(&project, &["claude", "agy"]);

        assert_eq!(
            missing_agent(&settings, project.path()),
            Some((AgentKind::Claude, AgentError::ProgramNotFound))
        );
    }

    #[test]
    fn a_chosen_path_without_a_program_is_missing_even_if_there_is_another_copy() {
        let (programs, project) = (TestFolder::new(), TestFolder::new());

        let settings = settings_in(&programs, &["claude"]);
        assert_eq!(
            missing_agent(&settings, project.path()),
            Some((AgentKind::Gemini, AgentError::ProgramNotFound))
        );

        let settings = settings_in(&TestFolder::new(), &["agy"]);
        assert_eq!(
            missing_agent(&settings, project.path()),
            Some((AgentKind::Claude, AgentError::ProgramNotFound))
        );
    }

    #[test]
    fn an_agent_out_of_the_team_is_not_needed() {
        let (programs, project) = (TestFolder::new(), TestFolder::new());
        let mut settings = settings_in(&programs, &["claude"]);
        settings.team.reviewers[0].agent = AgentKind::Claude;

        let agents = real_agents(&settings, project.path())
            .unwrap_or_else(|missing| panic!("{missing:?} should not be needed"));

        assert_eq!(
            agents(AgentKind::Gemini).check_project(project.path()),
            Err(AgentError::ProgramNotFound)
        );
    }

    #[test]
    fn codex_is_needed_only_when_the_team_has_it() {
        let (programs, project) = (TestFolder::new(), TestFolder::new());
        let mut settings = settings_in(&programs, &["claude", "agy"]);
        assert_eq!(missing_agent(&settings, project.path()), None);

        settings.team.implementers[0].agent = AgentKind::Codex;
        assert_eq!(
            missing_agent(&settings, project.path()),
            Some((AgentKind::Codex, AgentError::ProgramNotFound))
        );

        let settings_with_it = settings_in(&programs, &["claude", "agy", "codex"]);
        let codex_path = settings_with_it.codex_path;
        let settings = UserSettings {
            codex_path,
            ..settings
        };
        assert_eq!(missing_agent(&settings, project.path()), None);
    }

    /// The core finds nothing when it does not know what is inside the project, whatever is installed. It
    /// shows that the project gets there.
    #[test]
    fn the_search_knows_the_project() {
        let folder = TestFolder::new();

        assert_eq!(
            missing_agent(&UserSettings::default(), &folder.path().join("gone")),
            Some((AgentKind::Claude, AgentError::FolderNotFound))
        );
    }
}
