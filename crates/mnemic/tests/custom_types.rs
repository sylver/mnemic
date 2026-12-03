mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create dest");
    for entry in fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("dir entry");
        let dest = to.join(entry.file_name());
        let kind = entry.file_type().expect("file type");
        if kind.is_dir() {
            copy_tree(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), &dest).expect("copy file");
        }
    }
}

fn overlay_vault() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp");
    copy_tree(&repo().join("fixtures/overlay"), dir.path());
    dir
}

fn run(dir: &Path, args: &[&str]) -> Output {
    let mut command = common::mnemic();
    command.current_dir(dir);
    command.args(args).output().expect("run mnemic")
}

fn json_at(dir: &Path, args: &[&str], code: i32) -> Value {
    let output = run(dir, args);
    assert_eq!(
        output.status.code(),
        Some(code),
        "{args:?} stderr {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("json stdout")
}

fn error_codes(body: &Value) -> Vec<String> {
    body["data"]["errors"]
        .as_array()
        .expect("errors")
        .iter()
        .map(|item| item["code"].as_str().unwrap_or("").to_string())
        .collect()
}

fn paths_for(body: &Value, code: &str) -> Vec<String> {
    body["data"]["errors"]
        .as_array()
        .expect("errors")
        .iter()
        .filter(|item| item["code"] == code)
        .map(|item| item["path"].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn overlay_types_check_clean() {
    let dir = overlay_vault();
    let body = json_at(dir.path(), &["check", "--json"], 0);
    assert_eq!(body["ok"], true);
    assert!(error_codes(&body).is_empty());
}

#[test]
fn removed_target_of_a_typed_field_is_broken_link() {
    let dir = overlay_vault();
    let pack = dir.path().join("types/quest.toml");
    let mut text = fs::read_to_string(&pack).expect("quest pack");
    text.push_str(
        "\n[[field]]\nname = \"bearer\"\ntype = \"string\"\nrequired = false\ntarget = \"person\"\n",
    );
    fs::write(&pack, text).expect("extend quest pack");
    let note = dir.path().join("quests/ring.md");
    let body_text = fs::read_to_string(&note).expect("quest");
    let next = body_text.replace("goal: destroy it\n", "goal: destroy it\nbearer: ada\n");
    assert_ne!(body_text, next, "goal line missing from overlay quest");
    fs::write(&note, next).expect("cite person");
    fs::remove_file(dir.path().join("folks/ada.md")).expect("delete person");
    let body = json_at(dir.path(), &["check", "--json"], 2);
    assert_eq!(body["error"]["code"], "CHECK_FAILED");
    let paths = paths_for(&body, "BROKEN_LINK");
    assert!(
        paths.iter().any(|path| path == "quests/ring.md"),
        "{paths:?}"
    );
}

#[test]
fn overlay_without_types_dir_is_unknown_type() {
    let dir = overlay_vault();
    fs::remove_dir_all(dir.path().join("types")).expect("remove types");
    let body = json_at(dir.path(), &["check", "--json"], 2);
    assert_eq!(body["error"]["code"], "CHECK_FAILED");
    let paths = paths_for(&body, "UNKNOWN_TYPE");
    assert!(
        paths.iter().any(|path| path == "quests/ring.md"),
        "{paths:?}"
    );
}

#[test]
fn set_rewrites_declared_overlay_fields() {
    let dir = overlay_vault();
    let updated = json_at(
        dir.path(),
        &[
            "set",
            "ring",
            "--field",
            "goal=keep it",
            "--field",
            "state=done",
            "--json",
        ],
        0,
    );
    assert_eq!(updated["ok"], true);
    let note = json_at(dir.path(), &["get", "ring", "--json"], 0);
    let front = &note["data"]["frontmatter"];
    assert_eq!(front["goal"], "keep it");
    assert_eq!(front["state"], "done");
    let body = json_at(dir.path(), &["check", "--json"], 0);
    assert_eq!(body["ok"], true);
}

#[test]
fn new_quest_uses_the_template_key() {
    let dir = overlay_vault();
    let created = json_at(
        dir.path(),
        &["new", "quest", "Q", "--field", "goal=bring it", "--json"],
        0,
    );
    assert_eq!(created["data"]["path"], "quests/q.md");
    let text = fs::read_to_string(dir.path().join("quests/q.md")).expect("note");
    assert!(text.contains("A quest worth doing."), "{text}");
    assert!(text.contains("## Goal"), "{text}");
    let check = json_at(dir.path(), &["check", "--json"], 0);
    assert_eq!(check["ok"], true);
}

#[test]
fn leftover_type_markdown_is_invalid_pack_and_writes_nothing() {
    let dir = overlay_vault();
    fs::write(dir.path().join("types/quest.md"), "Old body.\n").expect("leftover");
    let check = json_at(dir.path(), &["check", "--json"], 2);
    assert_eq!(check["error"]["code"], "CHECK_FAILED");
    let messages: Vec<String> = check["data"]["errors"]
        .as_array()
        .expect("errors")
        .iter()
        .map(|item| {
            format!(
                "{} {}",
                item["code"].as_str().unwrap_or(""),
                item["message"].as_str().unwrap_or("")
            )
        })
        .collect();
    assert!(
        messages.iter().any(|message| {
            message.contains("INVALID_PACK")
                && message.contains("types/quest.md")
                && message.contains("template key of types/quest.toml")
        }),
        "{messages:?}"
    );
    let created = run(dir.path(), &["new", "quest", "Q", "--json"]);
    assert_ne!(created.status.code(), Some(0), "new wrote a note");
    assert!(!dir.path().join("quests/q.md").exists());
    let new_out = format!(
        "{}{}",
        String::from_utf8_lossy(&created.stdout),
        String::from_utf8_lossy(&created.stderr)
    );
    assert!(new_out.contains("types/quest.md"), "{new_out}");
    assert!(
        new_out.contains("template key of types/quest.toml"),
        "{new_out}"
    );
}
