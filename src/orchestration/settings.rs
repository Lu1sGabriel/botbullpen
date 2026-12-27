//! Who does what in a run.

use serde::{Deserialize, Serialize};

use crate::agents::{AgentKind, AgentMode};

const ORCHESTRATOR_INSTRUCTIONS: &str = "Você é o orquestrador. Sem alterar nenhum arquivo, \
    transforme o pedido do usuário em um plano de trabalho curto e claro para quem vai implementar.";

const IMPLEMENTER_INSTRUCTIONS: &str = "Você é o implementador. Execute o plano no projeto, \
    altere somente o que o pedido exige e, ao terminar, resuma o que fez.";

const REVIEWER_INSTRUCTIONS: &str = "Você é o revisor. Sem alterar nenhum arquivo, confira se o \
    diff atende ao pedido e aponte os problemas.";

/// The agent chosen for one role and what it is told to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleAssignment {
    pub agent: AgentKind,
    /// `None` uses the model already configured in the agent.
    pub model: Option<String>,
    pub instructions: String,
}

impl RoleAssignment {
    fn new(agent: AgentKind, instructions: &str) -> Self {
        Self {
            agent,
            model: None,
            instructions: instructions.to_owned(),
        }
    }
}

/// The choices the user makes before starting a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredRunSettings")]
pub struct RunSettings {
    pub orchestrator: RoleAssignment,
    pub implementers: Vec<RoleAssignment>,
    pub reviewers: Vec<RoleAssignment>,
    /// Applies to the implementers only; orchestrator and reviewers are always read-only.
    pub mode: AgentMode,
    /// Whether the implementers load the MCP servers (connectors) that the user configured in the
    /// agent. Off by default: they make each run spend far more quota, and in automatic mode the
    /// agent could reach external services. Orchestrator and reviewers never load them.
    pub implementers_use_mcp_servers: bool,
}

fn default_orchestrator() -> RoleAssignment {
    RoleAssignment::new(AgentKind::Claude, ORCHESTRATOR_INSTRUCTIONS)
}

fn default_implementer() -> RoleAssignment {
    RoleAssignment::new(AgentKind::Claude, IMPLEMENTER_INSTRUCTIONS)
}

fn default_reviewer() -> RoleAssignment {
    RoleAssignment::new(AgentKind::Gemini, REVIEWER_INSTRUCTIONS)
}

impl Default for RunSettings {
    fn default() -> Self {
        Self {
            orchestrator: default_orchestrator(),
            implementers: vec![default_implementer()],
            reviewers: vec![default_reviewer()],
            mode: AgentMode::default(),
            implementers_use_mcp_servers: false,
        }
    }
}

/// [`RunSettings`] as they were written, maybe by an older version of the program or by hand. What is
/// missing gets the default, which for an agent and its instructions depends on the role.
#[derive(Default, Deserialize)]
#[serde(default)]
struct StoredRunSettings {
    orchestrator: StoredRole,
    /// `None` when they are missing. An empty list was written like this, and stays empty.
    implementers: Option<Vec<StoredRole>>,
    reviewers: Option<Vec<StoredRole>>,
    mode: AgentMode,
    implementers_use_mcp_servers: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct StoredRole {
    agent: Option<AgentKind>,
    model: Option<String>,
    instructions: Option<String>,
}

impl StoredRole {
    fn or(self, default: RoleAssignment) -> RoleAssignment {
        RoleAssignment {
            agent: self.agent.unwrap_or(default.agent),
            model: self.model,
            instructions: self.instructions.unwrap_or(default.instructions),
        }
    }
}

impl From<StoredRunSettings> for RunSettings {
    fn from(stored: StoredRunSettings) -> Self {
        let complete = |roles: Option<Vec<StoredRole>>, default: fn() -> RoleAssignment| {
            roles
                .unwrap_or_else(|| vec![StoredRole::default()])
                .into_iter()
                .map(|role| role.or(default()))
                .collect()
        };
        Self {
            orchestrator: stored.orchestrator.or(default_orchestrator()),
            implementers: complete(stored.implementers, default_implementer),
            reviewers: complete(stored.reviewers, default_reviewer),
            mode: stored.mode,
            implementers_use_mcp_servers: stored.implementers_use_mcp_servers,
        }
    }
}

impl RunSettings {
    /// Checks that the sequence can run with these settings.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError`] when there is no implementer or no reviewer, or when the name of a
    /// model would not reach the agent as a name.
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.implementers.is_empty() {
            return Err(SettingsError::NoImplementer);
        }
        if self.reviewers.is_empty() {
            return Err(SettingsError::NoReviewer);
        }
        let roles = [&self.orchestrator]
            .into_iter()
            .chain(&self.implementers)
            .chain(&self.reviewers);
        for model in roles.filter_map(|role| role.model.as_ref()) {
            // The agents get it in their command line, where a dash starts an option.
            if model.trim().is_empty() || model.trim_start().starts_with('-') {
                return Err(SettingsError::InvalidModel(model.clone()));
            }
        }
        Ok(())
    }
}

/// Why a run cannot start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    #[error("at least one implementer is required")]
    NoImplementer,
    #[error("at least one reviewer is required")]
    NoReviewer,
    #[error("not the name of a model: {0:?}")]
    InvalidModel(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{AgentKind, AgentMode};

    #[test]
    fn default_uses_claude_to_build_and_gemini_to_review() {
        let settings = RunSettings::default();

        assert_eq!(settings.orchestrator.agent, AgentKind::Claude);
        assert_eq!(agents_of(&settings.implementers), [AgentKind::Claude]);
        assert_eq!(agents_of(&settings.reviewers), [AgentKind::Gemini]);
        assert_eq!(settings.validate(), Ok(()));
    }

    #[test]
    fn default_mode_is_automatic() {
        assert_eq!(RunSettings::default().mode, AgentMode::Automatic);
        assert_eq!(AgentMode::default(), AgentMode::Automatic);
    }

    #[test]
    fn default_keeps_mcp_servers_off() {
        assert!(!RunSettings::default().implementers_use_mcp_servers);
    }

    #[test]
    fn rejects_empty_implementers() {
        let settings = RunSettings {
            implementers: Vec::new(),
            ..RunSettings::default()
        };

        assert_eq!(settings.validate(), Err(SettingsError::NoImplementer));
    }

    #[test]
    fn rejects_empty_reviewers() {
        let settings = RunSettings {
            reviewers: Vec::new(),
            ..RunSettings::default()
        };

        assert_eq!(settings.validate(), Err(SettingsError::NoReviewer));
    }

    #[test]
    fn rejects_a_model_that_is_not_a_name() {
        for model in ["", "  ", "--dangerously-skip-permissions", " -p"] {
            let invalid = RoleAssignment {
                model: Some(model.to_owned()),
                ..RoleAssignment::new(AgentKind::Claude, "Instruções.")
            };
            let settings = RunSettings::default;
            for settings in [
                RunSettings {
                    orchestrator: invalid.clone(),
                    ..settings()
                },
                RunSettings {
                    implementers: vec![invalid.clone()],
                    ..settings()
                },
                RunSettings {
                    reviewers: vec![invalid.clone()],
                    ..settings()
                },
            ] {
                assert_eq!(
                    settings.validate(),
                    Err(SettingsError::InvalidModel(model.to_owned()))
                );
            }
        }
    }

    #[test]
    fn survives_json_round_trip() {
        let mut settings = RunSettings {
            mode: AgentMode::Manual,
            implementers_use_mcp_servers: true,
            ..RunSettings::default()
        };
        settings.orchestrator.model = Some("opus".to_owned());

        let json = serde_json::to_string(&settings).unwrap();
        let restored: RunSettings = serde_json::from_str(&json).unwrap();

        assert_eq!(restored, settings);
    }

    #[test]
    fn a_missing_field_has_the_default_of_its_role() {
        let restored: RunSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(restored, RunSettings::default());

        let restored: RunSettings = serde_json::from_str(
            r#"{"orchestrator": {}, "implementers": [{}, {}], "reviewers": [{"model": "pro"}]}"#,
        )
        .unwrap();

        let default = RunSettings::default();
        assert_eq!(restored.orchestrator, default.orchestrator);
        let implementer = &default.implementers[0];
        assert_eq!(
            restored.implementers,
            [implementer.clone(), implementer.clone()]
        );
        let reviewer = RoleAssignment {
            model: Some("pro".to_owned()),
            ..default.reviewers[0].clone()
        };
        assert_eq!(restored.reviewers, [reviewer]);
    }

    #[test]
    fn an_empty_team_or_an_unknown_name_is_not_replaced_by_the_default() {
        let restored: RunSettings = serde_json::from_str(r#"{"reviewers": []}"#).unwrap();
        assert_eq!(restored.validate(), Err(SettingsError::NoReviewer));

        for unknown in [
            r#"{"orchestrator": {"agent": "Cursor"}}"#,
            r#"{"mode": "BypassPermissions"}"#,
        ] {
            assert!(serde_json::from_str::<RunSettings>(unknown).is_err());
        }
    }

    fn agents_of(roles: &[RoleAssignment]) -> Vec<AgentKind> {
        roles.iter().map(|role| role.agent).collect()
    }
}
