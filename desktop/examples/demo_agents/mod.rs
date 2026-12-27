//! A project and agents of a demonstration, to try the window by hand without the quota of real agents.
//!
//! The agents follow the script of [`script`]. They run no program, use no network, and work only in the
//! temporary folder of their [`DemoProject`]: they refuse any other project.

pub mod abandoned_folders;
mod conversation;
mod script;

use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, io};

use botbullpen::agents::{
    Agent, AgentError, AgentEvent, AgentKind, AgentTask, CODEX_MINIMUM_VERSION, CancelToken,
};
use botbullpen::orchestration::{RoleAssignment, RunSettings, check_project_folder};
use botbullpen::program_check::{AgentCheck, CheckStatus, ProgramCheck, TESTED_GEMINI_VERSION};
use botbullpen_desktop::agent_factory::AgentFactory;
use botbullpen_desktop::screen::CheckSource;
use botbullpen_desktop::user_settings::UserSettings;

use self::abandoned_folders::{DATA_SUFFIX, NAME_PREFIX};
use self::conversation::Conversation;
pub use self::conversation::Pace;

/// A new Git repository in the temporary folder of the system, and a folder beside it in the place of the data of the
/// user. Both are deleted when this value is dropped.
pub struct DemoProject {
    folder: PathBuf,
    data: PathBuf,
}

impl DemoProject {
    /// Makes the repository with one commit. It needs `git`, and neither reads nor changes what the user
    /// configured: the settings, the ignore list and the attributes.
    pub fn create() -> io::Result<Self> {
        // The time tells it from the folder of a demonstration that was killed.
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = Self::folder_name(time);
        let folder = env::temp_dir().join(&name);
        let data = env::temp_dir().join(format!("{name}{DATA_SUFFIX}"));
        fs::create_dir(&folder)?;
        // From here on, a failure also deletes the folders.
        let project = Self { folder, data };
        fs::create_dir(&project.data)?;
        for (name, content) in script::FIRST_FILES {
            fs::write(project.folder.join(name), content)?;
        }
        project.git(&["init", "--quiet", "--template="])?;
        project.git(&["add", "--all"])?;
        project.git(&["commit", "--quiet", "--message", "Começo da demonstração"])?;
        Ok(project)
    }

    pub fn folder_name(time: u128) -> String {
        // The clock alone may tell the same time to two of them.
        static CREATED: AtomicU64 = AtomicU64::new(0);
        let number = CREATED.fetch_add(1, Ordering::Relaxed);
        format!("{NAME_PREFIX}{}-{time}-{number}", process::id())
    }

    /// The default settings, with this project already chosen and a second reviewer, whose account has no
    /// usage left in the first run. They are not for the settings file of the user.
    pub fn settings(&self) -> UserSettings {
        let mut team = RunSettings::default();
        team.reviewers.push(RoleAssignment {
            agent: AgentKind::Claude,
            model: Some(script::MODEL_WITHOUT_USAGE.to_owned()),
            instructions: "Revise o trabalho da demonstração.".to_owned(),
        });
        UserSettings {
            team,
            recent_projects: vec![self.folder.clone()],
            ..UserSettings::default()
        }
    }

    /// Where the window of the demonstration keeps its settings.
    pub fn data_folder(&self) -> &Path {
        &self.data
    }

    /// The agents for every run in this project.
    pub fn agents(&self, pace: Pace) -> AgentFactory {
        let project = self.folder.clone();
        Arc::new(move |kind| {
            Arc::new(DemoAgent {
                kind,
                project: project.clone(),
                pace,
            })
        })
    }

    fn git(&self, arguments: &[&str]) -> io::Result<()> {
        git_in(&self.folder, arguments)
    }
}

/// Everything is ready, and no program of the user is started. Only the folder is looked at, as the window does.
pub fn checks() -> CheckSource {
    let ready = |version: &str| ProgramCheck {
        version: Some(version.to_owned()),
        status: CheckStatus::Ready,
    };
    CheckSource {
        agent: Arc::new(move |kind, _, _| AgentCheck {
            program: ready(match kind {
                AgentKind::Claude => "2.1.295",
                AgentKind::Gemini => TESTED_GEMINI_VERSION,
                AgentKind::Codex => CODEX_MINIMUM_VERSION,
            }),
            quota: Vec::new(),
        }),
        git: Arc::new(move |_, _| ready("2.54.0")),
        folder: Arc::new(check_project_folder),
    }
}

/// Runs Git in the folder of a demonstration, without what the user configured.
pub fn git_in(folder: &Path, arguments: &[&str]) -> io::Result<()> {
    let mut command = Command::new("git");
    for (name, _) in env::vars_os() {
        // One of these could lead to another repository. Windows ignores the case of the names.
        if name.to_string_lossy().to_uppercase().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let output = command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        // Without a value here, Git reads the lists in the personal folder of the user, whatever the
        // configuration is.
        .args(["-c", "core.excludesFile="])
        .args(["-c", "core.attributesFile="])
        .args(["-c", "user.name=Demonstração"])
        .args(["-c", "user.email=demonstracao@example.invalid"])
        .args(arguments)
        .current_dir(folder)
        .output()?;
    if output.status.success() {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&output.stderr);
    Err(io::Error::other(format!("git {arguments:?}: {reason}")))
}

impl Drop for DemoProject {
    fn drop(&mut self) {
        for folder in [&self.folder, &self.data] {
            if let Err(error) = fs::remove_dir_all(folder) {
                eprintln!(
                    "Não deu para apagar a pasta da demonstração, {}: {error}",
                    folder.display()
                );
            }
        }
    }
}

struct DemoAgent {
    kind: AgentKind,
    project: PathBuf,
    pace: Pace,
}

impl Agent for DemoAgent {
    /// The user can choose another folder in the window, and what the script does there would not be
    /// harmless.
    fn check_project(&self, folder: &Path) -> Result<(), AgentError> {
        if folder == self.project {
            return Ok(());
        }
        Err(AgentError::Agent(
            "Os agentes da demonstração só trabalham na pasta da demonstração.".to_owned(),
        ))
    }

    fn run(
        &self,
        task: &AgentTask,
        events: &SyncSender<AgentEvent>,
        cancel: &CancelToken,
    ) -> Result<String, AgentError> {
        let conversation = Conversation::new(task, events, cancel, self.pace);
        let answer = self
            .check_project(&task.cwd)
            .and_then(|()| script::follow(self.kind, &conversation));
        match &answer {
            Ok(_) => conversation.tell(AgentEvent::Finished)?,
            Err(AgentError::Cancelled) => {}
            Err(error) => conversation.tell(AgentEvent::Failed(error.clone()))?,
        }
        answer
    }
}
