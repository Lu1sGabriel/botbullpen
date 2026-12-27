//! The diagnosis that a friend of the user sends back, with `src/bin/fake_agent.rs` in the place of the Codex CLI.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::{env, fs};

use botbullpen::agents::AgentError;
use serde_json::{Value, json};

#[expect(
    dead_code,
    reason = "the Git repository helper is for another test file"
)]
mod common;

#[expect(dead_code, reason = "its `main` is for a person")]
#[path = "../examples/codex_diagnosis.rs"]
mod codex_diagnosis;

use codex_diagnosis::{INCOMPLETE, check_folder, diagnose, variant_name};
use common::TemporaryFolder;

/// In every place where Codex could tell something of the account, of the computer or of the work.
const PLANTED: &str = "planted-sk-1234";

/// A copy of the fake CLI, because the check and the runs find their scripts beside it.
fn fake_codex(folder: &Path, script: &Value) -> PathBuf {
    let program = folder.join(format!("codex{}", env::consts::EXE_SUFFIX));
    fs::copy(env!("CARGO_BIN_EXE_fake_agent"), &program).expect("a copy of the fake CLI");
    let answers = json!({
        "version": [{ "print_raw": "codex-cli 0.180.0" }], "app-server": script,
    });
    fs::write(folder.join("check.json"), answers.to_string()).expect("a new file");
    program
}

fn new_project() -> TemporaryFolder {
    let project = TemporaryFolder::new();
    fs::create_dir(project.path().join(".git")).expect("a new folder");
    project
}

fn tells(method: &str, fields: &Value) -> Value {
    let mut params = fields.clone();
    params["threadId"] = json!("thr_123");
    params["turnId"] = json!("turn_456");
    json!({ "print": { "method": method, "params": params } })
}

fn planted_script() -> Value {
    let command = json!({
        "type": "commandExecution", "id": PLANTED, "command": PLANTED, "status": "failed",
        "aggregatedOutput": PLANTED,
    });
    let mut request = tells(
        "item/commandExecution/requestApproval",
        &json!({ "itemId": PLANTED, "command": PLANTED, "cwd": PLANTED, "reason": PLANTED }),
    );
    request["print"]["id"] = json!(PLANTED);
    json!({
        "account/read": [{ "result": {
            "account": { "type": "chatgpt", "email": PLANTED, "planType": PLANTED },
            "requiresOpenaiAuth": true,
        } }],
        "turn/start": [
            { "result": { "turn": { "id": PLANTED } } },
            tells("warning", &json!({ "message": PLANTED })),
            tells(PLANTED, &json!({})),
            tells("item/started", &json!({ "item": command })),
            request,
            { "wait_for_answer_to": PLANTED },
            tells("item/completed", &json!({ "item": command })),
            tells("item/completed", &json!({ "item": { "type": "agentMessage", "text": PLANTED } })),
            tells("turn/completed", &json!({ "turn": {
                "id": PLANTED, "status": "failed",
                "error": { "message": PLANTED, "codexErrorInfo": "usageLimitExceeded" },
            } })),
        ],
    })
}

#[test]
fn the_diagnosis_has_kinds_and_errors_and_nothing_that_was_said() {
    let (tools, project) = (TemporaryFolder::new(), new_project());
    let program = fake_codex(tools.path(), &planted_script());
    let mut screen = Vec::new();

    let saved = saved_texts(
        project.path(),
        &program,
        false,
        "\npermitir\nnegar\n",
        &mut screen,
    );

    let report = saved.last().expect("a diagnosis");
    for expected in [
        "Versão do Codex: 0.180.0",
        "1. Conferir (não gasta cota): passou",
        "2. Tarefa só de leitura: erro LimitReached",
        "-> request turn/start",
        "<- request item/commandExecution/requestApproval",
        "<- notice turn/completed failed usageLimitExceeded",
    ] {
        assert!(report.contains(expected), "{expected}: {report}");
    }
    let folder = project.path().to_string_lossy();
    let user = env::var("USERNAME").unwrap_or_else(|_| "nobody has this name".to_owned());
    for planted in [PLANTED, "girassol", folder.as_ref(), user.as_str()] {
        assert!(!report.contains(planted), "{planted}: {report}");
    }
    // The person who runs it still sees why.
    assert!(String::from_utf8_lossy(&screen).contains(PLANTED));
}

/// The same turn answers every task: two changes that ask, and one file for each task that has to write one.
fn turn_with_two_requests(last_steps: &[Value]) -> Value {
    let change = |number: u64| {
        let id = format!("change-{number}");
        let item = json!({ "type": "fileChange", "id": id, "status": "inProgress", "changes": [
            { "path": "x.txt", "kind": { "type": "add" }, "diff": "ok" },
        ] });
        let mut request = tells("item/fileChange/requestApproval", &json!({ "itemId": id }));
        request["print"]["id"] = json!(number);
        [
            tells("item/started", &json!({ "item": item })),
            request,
            json!({ "wait_for_answer_to": number }),
        ]
    };
    let answer = json!({ "type": "agentMessage", "text": "girassol" });
    let started = json!({ "result": { "turn": { "id": "turn_456" } } });
    let end = [
        tells("item/completed", &json!({ "item": answer })),
        tells(
            "turn/completed",
            &json!({ "turn": { "id": "turn_456", "status": "completed" } }),
        ),
    ];
    let steps = [
        &[started],
        &change(901)[..],
        &change(902)[..],
        last_steps,
        &end[..],
    ]
    .concat();
    json!({ "turn/start": steps })
}

fn diagnosis_of(script: &Value, typed: &str) -> String {
    let (tools, project) = (TemporaryFolder::new(), new_project());
    let program = fake_codex(tools.path(), script);
    let mut saved = saved_texts(project.path(), &program, false, typed, &mut Vec::new());
    saved.pop().expect("a diagnosis")
}

/// Everything that would be in the file, one after the other.
fn saved_texts(
    folder: &Path,
    program: &Path,
    only_checks: bool,
    typed: &str,
    screen: &mut Vec<u8>,
) -> Vec<String> {
    let saved = RefCell::new(Vec::new());
    let save = |text: &str| {
        saved.borrow_mut().push(text.to_owned());
        Ok(())
    };
    diagnose(
        folder,
        program,
        only_checks,
        &mut typed.as_bytes(),
        screen,
        &save,
    )
    .expect("nothing fails to be saved");
    saved.into_inner()
}

/// The person may close the program at any moment, and what was already seen is worth sending.
#[test]
fn each_step_is_saved_when_it_ends() {
    let (tools, project) = (TemporaryFolder::new(), new_project());
    let program = fake_codex(tools.path(), &turn_with_two_requests(&[]));

    let saved = saved_texts(project.path(), &program, false, "\n", &mut Vec::new());

    let steps = ["1. ", "2. ", "3. ", "4. ", "5. "];
    assert_eq!(saved.len(), steps.len() + 1);
    let (last, partial) = saved.split_last().expect("a diagnosis");
    for (index, text) in partial.iter().enumerate() {
        for (number, step) in steps.iter().enumerate() {
            let is_there = text.contains(&format!("\n{step}"));
            assert_eq!(is_there, number <= index, "{step}: {text}");
        }
        assert!(text.ends_with(INCOMPLETE), "{text}");
    }
    assert!(!last.contains(INCOMPLETE), "{last}");
}

/// A person who gives up at the question about the quota.
#[test]
fn a_test_that_stops_before_the_tasks_stays_incomplete() {
    let report = diagnosis_of(&json!({}), "");

    assert!(report.ends_with(INCOMPLETE), "{report}");
}

/// The quota is not spent for a diagnosis that nobody will have.
#[test]
fn nothing_goes_on_when_the_diagnosis_cannot_be_saved() {
    let (tools, project) = (TemporaryFolder::new(), new_project());
    let program = fake_codex(tools.path(), &json!({}));
    let mut screen = Vec::new();

    let result = diagnose(
        project.path(),
        &program,
        false,
        &mut "\n".as_bytes(),
        &mut screen,
        &|_| Err("full".to_owned()),
    );

    assert_eq!(result, Err("full".to_owned()));
    assert!(!String::from_utf8_lossy(&screen).contains("2. "));
}

#[test]
fn each_task_passes_when_codex_does_what_was_asked() {
    let files = [
        json!({ "write": "permitido.txt" }),
        json!({ "write": "automatico.txt" }),
    ];
    let script = turn_with_two_requests(&files);

    let report = diagnosis_of(&script, "\npermitir\nnegar\nnegar\nnegar\n");

    for step in [
        "2. Tarefa só de leitura",
        "3. Permitir e negar",
        "4. Modo automático",
    ] {
        assert!(report.contains(&format!("{step}: passou")), "{report}");
    }
    assert!(
        report.contains("5. Parar no meio: terminou antes da parada"),
        "{report}"
    );
}

#[test]
fn a_file_that_nobody_allowed_is_told_as_serious() {
    let script = turn_with_two_requests(&[json!({ "write": "negado.txt" })]);

    let report = diagnosis_of(&script, "\npermitir\nnegar\n");

    for step in ["2. Tarefa só de leitura", "3. Permitir e negar"] {
        assert!(report.contains(&format!("{step}: GRAVE")), "{report}");
    }
}

/// Neither a wrong word nor the end of the input allows.
#[test]
fn only_the_whole_word_allows() {
    let script = turn_with_two_requests(&[]);
    for typed in ["\n", "\ns\nsim\npermitir tudo\n"] {
        let report = diagnosis_of(&script, typed);
        assert!(report.contains("nenhum pedido foi permitido"), "{report}");
    }
}

#[test]
fn the_check_alone_starts_no_task() {
    let (tools, project) = (TemporaryFolder::new(), new_project());
    let script = json!({ "account/read": [
        { "result": { "account": null, "requiresOpenaiAuth": true } },
    ] });
    for (script, expected) in [(json!({}), "passou"), (script, "erro LoginRequired")] {
        let program = fake_codex(tools.path(), &script);

        let saved = saved_texts(project.path(), &program, true, "", &mut Vec::new());

        let report = saved.last().expect("a diagnosis");
        assert!(report.contains(expected), "{report}");
        assert!(!report.contains(INCOMPLETE), "{report}");
        assert!(!report.contains("thread/start"), "{report}");
    }
}

#[test]
fn only_a_new_repository_is_accepted() {
    let project = new_project();
    assert!(check_folder(project.path()).is_ok());

    let inside = project.path().join("inside");
    fs::create_dir_all(inside.join(".git")).expect("a new folder");
    assert!(check_folder(&inside).is_err(), "inside of another project");
    assert!(check_folder(project.path()).is_err(), "with something else");
    assert!(
        check_folder(TemporaryFolder::new().path()).is_err(),
        "without Git"
    );
    assert!(check_folder(&project.path().join("gone")).is_err());
}

#[test]
fn an_error_has_only_its_name() {
    for (error, name) in [
        (AgentError::Agent(PLANTED.to_owned()), "Agent"),
        (
            AgentError::UnsafeProjectFile {
                path: PLANTED.into(),
            },
            "UnsafeProjectFile",
        ),
        (AgentError::LoginRequired, "LoginRequired"),
    ] {
        assert_eq!(variant_name(&error), name);
    }
}
