//! Runs the program checks with copies of `src/bin/fake_agent.rs` in the place of the CLIs.

use std::path::{Path, PathBuf};
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use botbullpen::agents::{AgentError, AgentKind, CancelToken, QuotaWindow, ResetTime, WindowKind};
use botbullpen::orchestration::{SnapshotError, check_project_folder};
use botbullpen::program_check::{
    AgentCheck, CheckStatus, ProgramCheck, TESTED_GEMINI_VERSION, check_agent, check_agent_within,
    check_git,
};
use serde_json::{Value, json};

#[expect(
    dead_code,
    reason = "the helpers that change a repository are for other test files"
)]
mod common;

use common::{TemporaryFolder, TemporaryRepository};

/// Only stops a test that would hang.
const DEADLINE: Duration = Duration::from_secs(60);
/// Half of the limit of one question and of the life of a fake CLI that hangs, so it proves that something interrupted it,
/// and a busy computer also gets there.
const SOON: Duration = Duration::from_secs(30);

/// Invented account data, in every place where a CLI could tell it.
const ACCOUNT: &str = "someone@example.invalid";

const NOTHING_WAS_ASKED: [&str; 0] = [];

/// A folder with a CLI of its own, whose `check.json` says how it answers each question.
struct FakeCli {
    folder: TemporaryFolder,
}

impl FakeCli {
    fn new(answers: &Value) -> Self {
        let cli = Self {
            folder: TemporaryFolder::new(),
        };
        fs::copy(env!("CARGO_BIN_EXE_fake_agent"), cli.program()).expect("a copy of the fake CLI");
        fs::write(cli.path("check.json"), answers.to_string()).expect("a new file");
        cli
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn program(&self) -> PathBuf {
        self.path(&format!("cli{}", env::consts::EXE_SUFFIX))
    }

    fn check(&self, kind: AgentKind) -> AgentCheck {
        check_agent(kind, Some(&self.program()), None, &CancelToken::new())
    }

    /// The arguments of each question that it got, and the folder where it ran.
    fn questions(&self) -> Vec<(String, PathBuf)> {
        fs::read_to_string(self.path("questions.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let question: Value = serde_json::from_str(line).expect("a JSON line");
                let text = |name: &str| question[name].as_str().expect("a text").to_owned();
                (text("arguments"), PathBuf::from(text("folder")))
            })
            .collect()
    }

    fn asked(&self) -> Vec<String> {
        let questions = self.questions().into_iter();
        questions.map(|(arguments, _)| arguments).collect()
    }
}

fn prints(text: &str) -> Value {
    json!([{ "print_raw": text }])
}

/// The answer of `claude auth status`, in several lines as the real one, with invented data.
fn sign_in(is_logged_in: bool) -> Value {
    let status = json!({
        "loggedIn": is_logged_in,
        "authMethod": "claude.ai",
        "email": ACCOUNT,
        "orgName": format!("{ACCOUNT}'s Organization"),
        "subscriptionType": "max",
    });
    let mut steps = prints(&format!("{status:#}"));
    if !is_logged_in {
        // As the documentation says.
        let steps = steps.as_array_mut().expect("a list");
        steps.push(json!({ "exit_with": 1 }));
    }
    steps
}

fn claude_limits() -> Value {
    json!([{ "print": {
        "type": "assistant",
        "usage_report": { "rate_limits": { "limits": [
            { "kind": "weekly_all", "percent": 42, "resets_at": "2026-12-28T14:25:38Z" },
        ] } },
    } }])
}

fn gemini_limits() -> Value {
    json!([{ "print": { "command": { "data": { "groups": [{
        "name": "Gemini Models",
        "buckets": [{
            "window": "weekly", "remaining_fraction": 0.58, "reset_time": "2026-12-28T14:25:38Z",
        }],
    }] } } } }])
}

fn weekly_limit() -> Vec<QuotaWindow> {
    vec![QuotaWindow {
        kind: WindowKind::Weekly,
        used_percent: 42,
        resets_at: Some(ResetTime::Iso8601("2026-12-28T14:25:38Z".to_owned())),
    }]
}

fn claude(sign_in: &Value) -> FakeCli {
    FakeCli::new(&json!({
        "version": prints("2.1.358 (Claude Code)"),
        "auth": sign_in,
        "usage": claude_limits(),
    }))
}

fn gemini(usage: &Value) -> FakeCli {
    FakeCli::new(&json!({ "version": prints(TESTED_GEMINI_VERSION), "usage": usage }))
}

/// A Codex whose `app-server` answers as the documentation says, except for the methods of `script`.
fn codex(version: &str, script: &Value) -> FakeCli {
    FakeCli::new(&json!({
        "version": prints(&format!("codex-cli {version}")), "app-server": script,
    }))
}

fn without_quota(version: Option<&str>, status: CheckStatus) -> AgentCheck {
    AgentCheck {
        program: ProgramCheck {
            version: version.map(str::to_owned),
            status,
        },
        quota: Vec::new(),
    }
}

fn same_folder(one: &Path, other: &Path) -> bool {
    one.canonicalize().expect("a folder") == other.canonicalize().expect("a folder")
}

#[test]
fn a_claude_that_is_ready_tells_its_version_and_its_limits() {
    let cli = claude(&sign_in(true));

    let check = cli.check(AgentKind::Claude);

    assert_eq!(
        check,
        AgentCheck {
            program: ProgramCheck {
                version: Some("2.1.358".to_owned()),
                status: CheckStatus::Ready,
            },
            quota: weekly_limit(),
        }
    );
    let questions = cli.questions();
    let [(version, first), (auth, second), (usage, third)] = questions.as_slice() else {
        panic!("unexpected questions: {questions:?}");
    };
    assert_eq!(
        (version.as_str(), auth.as_str()),
        ("--version", "auth status")
    );
    assert!(usage.contains("--safe-mode"), "{usage}");
    // Only who can replace the program can write there, so no other settings are loaded.
    assert!(same_folder(first, cli.folder.path()) && same_folder(second, cli.folder.path()));
    assert!(same_folder(third, &env::temp_dir()));
}

#[test]
fn a_gemini_that_tells_its_limits_is_ready() {
    let cli = gemini(&gemini_limits());

    let check = cli.check(AgentKind::Gemini);

    assert_eq!(
        check,
        AgentCheck {
            program: ProgramCheck {
                version: Some("1.6.4".to_owned()),
                status: CheckStatus::Ready,
            },
            quota: weekly_limit(),
        }
    );
    assert_eq!(cli.asked(), ["--version", "usage --json"]);
}

#[test]
fn a_codex_that_is_ready_tells_its_version_and_its_limits() {
    let cli = codex(
        "0.180.0",
        &json!({ "account/rateLimits/read": [{ "result": { "rateLimits": { "primary": {
            "usedPercent": 42, "windowDurationMins": 10_080, "resetsAt": 1_730_947_200,
        } } } }] }),
    );

    let check = cli.check(AgentKind::Codex);

    let quota = vec![QuotaWindow {
        kind: WindowKind::Weekly,
        used_percent: 42,
        resets_at: Some(ResetTime::UnixSeconds(1_730_947_200)),
    }];
    let program = ProgramCheck {
        version: Some("0.180.0".to_owned()),
        status: CheckStatus::Ready,
    };
    assert_eq!(check, AgentCheck { program, quota });
    // No conversation and no prompt, so it spends nothing.
    let received = fs::read_to_string(cli.path("received.jsonl")).expect("the questions");
    for method in ["thread/start", "turn/start"] {
        assert!(!received.contains(method), "{received}");
    }
}

#[test]
fn what_is_missing_in_codex_is_a_problem() {
    let not_supported = |found: &str| AgentError::UnsupportedVersion {
        found: Some(found.to_owned()),
        minimum: "0.180.0",
    };
    let version = |version: &str| {
        json!({ "initialize": [{ "usual_result_with": {
            "userAgent": format!("botbullpen/{version} (x)"),
        } }] })
    };
    let mut cases = vec![
        ("0.179.0", version("0.179.0"), not_supported("0.179.0")),
        (
            "0.181.0-alpha.1",
            version("0.181.0-alpha.1"),
            not_supported("0.181.0-alpha.1"),
        ),
        (
            "0.180.0",
            json!({ "account/read": [
                { "result": { "account": null, "requiresOpenaiAuth": true } },
            ] }),
            AgentError::LoginRequired,
        ),
        // A feature that this version does not know.
        (
            "0.180.0",
            json!({ "experimentalFeature/list": [{ "result": { "data": [], "nextCursor": null } }] }),
            AgentError::OptionNotOff("features.multi_agent=false"),
        ),
    ];
    if cfg!(windows) {
        cases.push((
            "0.180.0",
            json!({ "windowsSandbox/readiness": [{ "result": { "status": "notConfigured" } }] }),
            AgentError::SandboxNotReady,
        ));
    }
    for (version, script, error) in cases {
        let check = codex(version, &script).check(AgentKind::Codex);

        assert_eq!(
            check,
            without_quota(Some(version), CheckStatus::Problem(error))
        );
    }
}

/// An account that pays by API key has no limits.
#[test]
fn a_codex_that_does_not_tell_its_limits_is_ready() {
    let error = json!([{ "error": { "code": -32600, "message": ACCOUNT } }]);
    let cli = codex("0.200.1", &json!({ "account/rateLimits/read": error }));

    let check = cli.check(AgentKind::Codex);

    assert_eq!(check, without_quota(Some("0.200.1"), CheckStatus::Ready));
}

#[test]
fn an_error_of_codex_leaves_the_status_unknown_and_its_words_out() {
    let error = json!([{ "error": { "code": -32600, "message": ACCOUNT } }]);
    let died = json!([{ "exit": true }]);
    for answer in [error, died] {
        let check = codex("0.180.0", &json!({ "account/read": answer })).check(AgentKind::Codex);

        assert!(
            matches!(check.program.status, CheckStatus::Unknown(_)),
            "{check:?}"
        );
        assert!(!format!("{check:?}").contains(ACCOUNT), "{check:?}");
    }
}

/// The limits are only information: Claude tells the sign-in by itself.
#[test]
fn a_claude_that_does_not_tell_its_limits_is_ready() {
    let cli = FakeCli::new(&json!({
        "version": prints("2.1.358 (Claude Code)"), "auth": sign_in(true), "usage": [],
    }));

    let check = cli.check(AgentKind::Claude);

    assert_eq!(check, without_quota(Some("2.1.358"), CheckStatus::Ready));
}

#[test]
fn a_claude_that_is_too_old_is_a_problem() {
    let cli = FakeCli::new(&json!({ "version": prints("2.1.294 (Claude Code)") }));

    let check = cli.check(AgentKind::Claude);

    let error = AgentError::UnsupportedVersion {
        found: Some("2.1.294".to_owned()),
        minimum: "2.1.295",
    };
    assert_eq!(
        check,
        without_quota(Some("2.1.294"), CheckStatus::Problem(error))
    );
    assert_eq!(cli.asked(), ["--version"]);
}

/// Other lines may have numbers, and none of them is the version.
#[test]
fn the_version_is_found_among_other_lines() {
    for line in [
        "3 updates pending",
        "Warning: 2 settings ignored",
        "2026-12-25 notice",
        "1.0.3 is the version of an old plugin",
        "plugin 1.0.3 is old",
    ] {
        let cli = FakeCli::new(&json!({
            "version": prints(&format!("{line}\n2.1.358 (Claude Code)")),
            "auth": sign_in(true),
            "usage": [],
        }));

        let check = cli.check(AgentKind::Claude);

        assert_eq!(
            check,
            without_quota(Some("2.1.358"), CheckStatus::Ready),
            "{line}"
        );
    }
}

/// The run refuses it, but nobody can tell whether it is too old.
#[test]
fn a_claude_version_that_cannot_be_compared_is_not_a_problem() {
    for version in ["2.1.294-beta", "2.1", "2.1.294.1"] {
        let cli = FakeCli::new(&json!({
            "version": prints(&format!("{version} (Claude Code)")),
        }));

        let check = cli.check(AgentKind::Claude);

        assert_eq!(check.program.version.as_deref(), Some(version));
        assert!(
            matches!(
                check.program.status,
                CheckStatus::Unknown(AgentError::Protocol(_))
            ),
            "{check:?}"
        );
    }
}

#[test]
fn a_claude_without_a_sign_in_is_a_problem() {
    let cli = claude(&sign_in(false));

    let check = cli.check(AgentKind::Claude);

    assert_eq!(
        check,
        without_quota(
            Some("2.1.358"),
            CheckStatus::Problem(AgentError::LoginRequired)
        )
    );
    assert_eq!(cli.asked(), ["--version", "auth status"]);
}

/// The text is the one that the documentation gives for a run without a terminal. It was not seen in
/// `agy usage`.
#[test]
fn a_gemini_that_says_that_it_needs_a_sign_in_is_a_problem() {
    let in_the_answer = json!([
        { "print": { "status": "ERROR", "error": "authentication required" } },
        { "exit_with": 1 },
    ]);
    let in_the_errors = |text: &str| json!([{ "complain": text }, { "exit_with": 1 }]);
    for usage in [
        in_the_answer,
        in_the_errors("Error: authentication required"),
        in_the_errors("a warning\n  authentication required  \nSee the documentation."),
    ] {
        let check = gemini(&usage).check(AgentKind::Gemini);

        assert_eq!(
            check,
            without_quota(
                Some("1.6.4"),
                CheckStatus::Problem(AgentError::LoginRequired)
            ),
            "{usage}"
        );
    }
}

/// Something else needs a sign-in, not the account of the user.
#[test]
fn a_gemini_that_only_mentions_a_sign_in_leaves_the_status_unknown() {
    let of_a_server = json!([
        { "complain": "warning: MCP server 'github' skipped: authentication required\n\
                       Error: the network is not reachable" },
        { "exit_with": 1 },
    ]);
    let of_a_proxy = json!([
        { "print": { "error": "proxyconnect tcp: proxy authentication required" } },
        { "exit_with": 1 },
    ]);
    for usage in [of_a_server, of_a_proxy] {
        let check = gemini(&usage).check(AgentKind::Gemini);

        assert!(
            matches!(check.program.status, CheckStatus::Unknown(_)),
            "{check:?}"
        );
    }
}

/// The first limit may be too short for the CLI even to begin, and the check has to say the same. So each limit is longer
/// than the one before, until one gets the CLI while it hangs: that one has to be ended.
#[test]
fn an_account_that_never_answers_leaves_the_status_unknown_and_no_program_behind() {
    for (kind, version) in [
        (AgentKind::Claude, "2.1.358"),
        (AgentKind::Gemini, TESTED_GEMINI_VERSION),
        (AgentKind::Codex, "0.200.1"),
    ] {
        let cli = FakeCli::new(&json!({}));
        let lock = cli.path("lock");
        let hangs = json!([{ "hang_holding": lock }]);
        let answers = json!({
            "version": prints(version), "auth": hangs, "usage": hangs, "app-server": { "initialize": hangs },
        });
        fs::write(cli.path("check.json"), answers.to_string()).expect("the answers");
        let (program, cancel) = (cli.program(), CancelToken::new());

        let mut limit = Duration::from_millis(50);
        // The size, because nobody else reads a file that is locked.
        let was_held = || fs::metadata(&lock).is_ok_and(|file| file.len() > 0);
        while !was_held() {
            assert!(limit < DEADLINE, "{kind:?} was not asked");

            let check = check_agent_within(kind, Some(&program), None, limit, &cancel);

            let unknown = CheckStatus::Unknown(AgentError::NotReadyInTime);
            assert_eq!(check, without_quota(Some(version), unknown), "{kind:?}");
            limit *= 2;
        }
        assert!(is_free(&lock), "{kind:?} is still running");
    }
}

#[test]
fn an_answer_that_cannot_be_read_leaves_the_status_unknown() {
    // Only its length is wrong.
    let too_long = format!("{}{}", json!({ "loggedIn": true }), " ".repeat(64 * 1024));
    for answer in [
        "not JSON",
        "",
        "{}",
        r#"{"loggedIn": "yes"}"#,
        too_long.as_str(),
    ] {
        let check = claude(&prints(answer)).check(AgentKind::Claude);

        assert!(
            matches!(
                check.program.status,
                CheckStatus::Unknown(AgentError::Protocol(_))
            ),
            "{check:?}"
        );
        assert_eq!(check.program.version.as_deref(), Some("2.1.358"));
    }

    for usage in [prints("not JSON"), prints("{}"), json!([])] {
        let check = gemini(&usage).check(AgentKind::Gemini);

        assert!(
            matches!(check.program.status, CheckStatus::Unknown(_)),
            "{check:?}"
        );
    }
}

#[test]
fn a_version_that_cannot_be_read_leaves_the_status_unknown() {
    for (kind, text) in [
        (AgentKind::Claude, "no version here"),
        (AgentKind::Claude, "error 404"),
        (AgentKind::Claude, "2026-12-25 notice"),
        (AgentKind::Claude, "3 updates pending"),
        (AgentKind::Gemini, ""),
        (AgentKind::Gemini, "7\u{1b}[31m"),
    ] {
        let cli = FakeCli::new(&json!({ "version": prints(text) }));

        let check = cli.check(kind);

        assert!(
            matches!(
                check.program,
                ProgramCheck {
                    version: None,
                    status: CheckStatus::Unknown(AgentError::Protocol(_)),
                }
            ),
            "{check:?}"
        );
    }
}

#[test]
fn a_cancel_ends_the_check_at_once() {
    let cli = claude(&json!([]));
    let lock = cli.path("lock");
    for question in ["version", "auth", "usage"] {
        // Left by the question before.
        let _ = fs::remove_file(&lock);
        let mut answers = json!({
            "version": prints("2.1.358 (Claude Code)"), "auth": sign_in(true), "usage": [],
        });
        answers[question] = json!([{ "hang_holding": lock }]);
        fs::write(cli.path("check.json"), answers.to_string()).expect("the answers");
        let cancel = CancelToken::new();
        let (done, result) = sync_channel(1);
        let (program, check_cancel) = (cli.program(), cancel.clone());
        thread::spawn(move || {
            done.send(check_agent(
                AgentKind::Claude,
                Some(&program),
                None,
                &check_cancel,
            ))
        });
        let start = Instant::now();
        while !lock.exists() {
            assert!(start.elapsed() < DEADLINE, "{question} was not asked");
            thread::sleep(Duration::from_millis(10));
        }

        cancel.cancel();

        let check = result.recv_timeout(SOON).expect("the check should end");
        // Nobody asked to know more, but what was already known is still true.
        let expected = if question == "usage" {
            CheckStatus::Ready
        } else {
            CheckStatus::Unknown(AgentError::Cancelled)
        };
        assert_eq!(check.program.status, expected, "{question}");
        assert!(is_free(&lock), "the CLI is still running");
    }
}

#[test]
fn a_check_that_is_already_cancelled_starts_nothing() {
    let cli = claude(&sign_in(true));
    let cancel = CancelToken::new();
    cancel.cancel();

    let check = check_agent(AgentKind::Claude, Some(&cli.program()), None, &cancel);

    let unknown = CheckStatus::Unknown(AgentError::Cancelled);
    assert_eq!(check, without_quota(None, unknown.clone()));
    assert_eq!(check_git(None, &cancel).status, unknown);
    assert_eq!(cli.asked(), [""; 0]);
}

#[test]
fn a_missing_program_is_a_problem() {
    let folder = TemporaryFolder::new();
    let missing = folder.path().join("missing.exe");

    for kind in [AgentKind::Claude, AgentKind::Gemini] {
        let check = check_agent(kind, Some(&missing), None, &CancelToken::new());

        let problem = CheckStatus::Problem(AgentError::ProgramNotFound);
        assert_eq!(check, without_quota(None, problem));
    }
}

/// The agents write in the project, so they would decide what runs with the account of the user. The rest of an outer
/// repository is free: there, the configured path is the only way to a program.
#[test]
fn a_configured_program_inside_the_project_is_not_used() {
    let cli = claude(&sign_in(true));
    let inside = |project: &Path| {
        check_agent(
            AgentKind::Claude,
            Some(&cli.program()),
            Some(project),
            &CancelToken::new(),
        )
    };
    let missing = without_quota(None, CheckStatus::Problem(AgentError::ProgramNotFound));
    assert_eq!(inside(cli.folder.path()), missing);
    assert_eq!(cli.asked(), NOTHING_WAS_ASKED);

    fs::create_dir_all(cli.path(".git")).expect("a new folder");
    fs::write(cli.path(".git/HEAD"), "").expect("a new file");
    let project = cli.path("project");
    fs::create_dir(&project).expect("a new folder");
    assert_eq!(inside(&project).program.status, CheckStatus::Ready);
}

/// An update or an antivirus may hold the file only for a moment, so the reason may already be gone.
#[test]
fn a_program_that_does_not_start_leaves_the_status_unknown() {
    let folder = TemporaryFolder::new();
    let broken = folder.path().join("broken.exe");
    fs::write(&broken, "not a program").expect("a new file");

    for kind in [AgentKind::Claude, AgentKind::Gemini] {
        let check = check_agent(kind, Some(&broken), None, &CancelToken::new());

        assert!(
            matches!(
                check.program,
                ProgramCheck {
                    version: None,
                    status: CheckStatus::Unknown(AgentError::Spawn(_)),
                }
            ),
            "{check:?}"
        );
    }
}

/// Without the folder nobody knows which programs an agent could have written, so none is searched.
#[test]
fn a_project_that_is_gone_is_not_a_missing_program() {
    let folder = TemporaryFolder::new();
    let project = folder.path().join("gone");
    let cancel = CancelToken::new();
    let unknown = CheckStatus::Unknown(AgentError::FolderNotFound);

    let check = check_agent(AgentKind::Claude, None, Some(&project), &cancel);

    assert_eq!(check, without_quota(None, unknown.clone()));
    assert_eq!(check_git(Some(&project), &cancel).status, unknown);
    // The path that the user configured does not depend on the project.
    let cli = claude(&sign_in(true));
    let check = check_agent(
        AgentKind::Claude,
        Some(&cli.program()),
        Some(&project),
        &cancel,
    );
    assert_eq!(check.program.status, CheckStatus::Ready);
}

/// Neither what the CLIs answer nor what they complain about may reach a log or a file.
#[test]
fn the_account_data_does_not_leave_the_check() {
    let claude_answers = [
        sign_in(true),
        sign_in(false),
        prints(ACCOUNT),
        prints(&json!({ "loggedIn": ACCOUNT }).to_string()),
        json!([{ "complain": ACCOUNT }, { "exit_with": 1 }]),
    ];
    for answer in claude_answers {
        let check = format!("{:?}", claude(&answer).check(AgentKind::Claude));
        assert!(!check.contains("someone"), "{check}");
    }

    let gemini_answers = [
        prints(&json!({ "error": ACCOUNT }).to_string()),
        json!([{ "complain": format!("no quota for {ACCOUNT}") }, { "exit_with": 1 }]),
    ];
    for answer in gemini_answers {
        let check = gemini(&answer).check(AgentKind::Gemini);
        assert!(matches!(check.program.status, CheckStatus::Unknown(_)));
        let check = format!("{check:?}");
        assert!(!check.contains("someone"), "{check}");
    }
}

#[test]
fn git_tells_its_version() {
    let repository = TemporaryRepository::new();

    for project in [None, Some(repository.path())] {
        let check = check_git(project, &CancelToken::new());

        assert_eq!(check.status, CheckStatus::Ready);
        let version = check.version.expect("a version");
        assert!(
            version.starts_with(|first: char| first.is_ascii_digit()),
            "{version}"
        );
    }
}

#[test]
fn a_project_folder_must_be_in_a_git_repository() {
    let repository = TemporaryRepository::new();
    repository.write("inside/a.txt", "a");
    let folder = TemporaryFolder::new();
    let check = |project: &Path| check_project_folder(project, &CancelToken::new());

    assert_eq!(check(repository.path()), Ok(()));
    assert_eq!(check(&repository.path().join("inside")), Ok(()));
    assert_eq!(check(folder.path()), Err(SnapshotError::NotAGitRepository));
    assert_eq!(
        check(&folder.path().join("missing")),
        Err(SnapshotError::FolderNotReadable)
    );
    let cancel = CancelToken::new();
    cancel.cancel();
    assert_eq!(
        check_project_folder(repository.path(), &cancel),
        Err(SnapshotError::Cancelled)
    );
}

/// Whether no process holds the lock of the file.
fn is_free(lock: &Path) -> bool {
    fs::File::open(lock).expect("the lock").try_lock().is_ok()
}
