mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use clap::CommandFactory;
use mnemic::cli::Cli;
use serde_json::Value;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn skill_text() -> String {
    let path = repo_root().join("plugins/mnemic/skills/mnemic/SKILL.md");
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("SKILL.md: {err}"))
}

fn run(args: &[&str]) -> Output {
    let dir = tempfile::tempdir().expect("temp dir");
    run_in(dir.path(), args)
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    let mut command = common::mnemic();
    command.current_dir(dir);
    command.args(args).output().expect("run mnemic")
}

fn init(dir: &Path) {
    let output = run_in(dir, &["init", "--json", "--as", "tester"]);
    assert!(output.status.success(), "{output:?}");
}

fn install_shadow(dir: &Path) {
    init(dir);
    let output = run_in(dir, &["type", "add", "shadow", "--json"]);
    assert!(output.status.success(), "{output:?}");
}

fn vault_skill(dir: &Path, rel: &str) -> Vec<u8> {
    fs::read(dir.join("types/shadow/skill").join(rel)).unwrap_or_else(|err| panic!("{rel}: {err}"))
}

fn regular_skill_files(dir: &Path) -> Vec<String> {
    let root = dir.join("types/shadow/skill");
    let mut out = Vec::new();
    walk_regular(&root, &root, &mut out);
    out.sort();
    out
}

fn walk_regular(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("skill dir") {
        let entry = entry.expect("entry");
        let kind = entry.file_type().expect("kind");
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            walk_regular(root, &entry.path(), out);
        } else if kind.is_file() {
            let rel = entry
                .path()
                .strip_prefix(root)
                .expect("prefix")
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
    }
}

fn json_value(output: &Output) -> Value {
    let stdout = String::from_utf8(output.stdout.clone()).expect("utf-8");
    serde_json::from_str(&stdout).unwrap_or_else(|err| panic!("{err}: {stdout}"))
}

fn reference_text(name: &str) -> String {
    let path = repo_root().join("plugins/mnemic/skills/mnemic").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{name}: {err}"))
}

#[test]
fn skill_outside_a_vault_prints_skill_md() {
    let output = run(&["skill"]);
    assert!(output.status.success(), "status {:?}", output.status);
    assert_eq!(output.stdout, skill_text().as_bytes());
}

#[test]
fn skill_reference_types_json_matches_embedded_file() {
    let output = run(&["skill", "--reference", "types", "--json"]);
    assert!(output.status.success(), "status {:?}", output.status);
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(value["ok"], true);
    assert!(value["error"].is_null());
    assert_eq!(value["data"]["name"], "references/types.md");
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(value["data"]["version"], version);
    assert_eq!(
        value["data"]["content"],
        reference_text("references/types.md")
    );
    let redacted = stdout.replace(
        &format!("\"version\": \"{version}\""),
        "\"version\": \"<version>\"",
    );
    insta::assert_snapshot!(redacted);
}

#[test]
fn skill_unknown_reference_is_usage() {
    let output = run(&["skill", "--reference", "nope", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(value["ok"], false);
    assert!(value["data"].is_null());
    assert_eq!(value["error"]["code"], "USAGE");
    insta::assert_snapshot!(stdout);
}

#[test]
fn skill_type_prints_vault_snapshot() {
    let dir = tempfile::tempdir().expect("temp");
    install_shadow(dir.path());
    let output = run_in(dir.path(), &["skill", "shadow"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, vault_skill(dir.path(), "SKILL.md"));
}

#[test]
fn skill_type_reference_prints_that_file() {
    let dir = tempfile::tempdir().expect("temp");
    install_shadow(dir.path());
    let output = run_in(dir.path(), &["skill", "shadow", "--reference", "FILTER.md"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, vault_skill(dir.path(), "FILTER.md"));
}

#[test]
fn skill_type_json_reports_type_name_and_references() {
    let dir = tempfile::tempdir().expect("temp");
    install_shadow(dir.path());
    let output = run_in(dir.path(), &["skill", "shadow", "--json"]);
    assert!(output.status.success(), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["ok"], true);
    assert!(value["error"].is_null());
    assert_eq!(value["data"]["type"], "shadow");
    assert_eq!(value["data"]["name"], "SKILL.md");
    assert_eq!(value["data"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        value["data"]["content"].as_str().expect("content"),
        String::from_utf8(vault_skill(dir.path(), "SKILL.md")).expect("utf-8")
    );
    let references: Vec<String> = value["data"]["references"]
        .as_array()
        .expect("references")
        .iter()
        .map(|item| item.as_str().expect("path").to_string())
        .collect();
    assert_eq!(references, regular_skill_files(dir.path()));
}

#[test]
fn skill_type_prints_edited_vault_bytes() {
    let dir = tempfile::tempdir().expect("temp");
    install_shadow(dir.path());
    let path = dir.path().join("types/shadow/skill/SKILL.md");
    let mut bytes = fs::read(&path).expect("skill");
    bytes.extend_from_slice(b"\nlocal edit\n");
    fs::write(&path, &bytes).expect("edit");
    let output = run_in(dir.path(), &["skill", "shadow"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, bytes);
}

#[test]
fn skill_missing_type_is_not_installed() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    let output = run_in(dir.path(), &["skill", "nope", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let value = json_value(&output);
    assert_eq!(value["ok"], false);
    assert!(value["data"].is_null());
    assert_eq!(value["error"]["code"], "NOT_FOUND");
    assert_eq!(value["error"]["details"]["reason"], "not_installed");
}

#[test]
fn skill_type_without_skill_dir_is_no_skill() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(dir.path().join("types/quest.toml"), b"schema_version = 1\n").expect("decl");
    let output = run_in(dir.path(), &["skill", "quest", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "NOT_FOUND");
    assert_eq!(value["error"]["details"]["reason"], "no_skill");
}

#[test]
fn skill_missing_reference_lists_files() {
    let dir = tempfile::tempdir().expect("temp");
    install_shadow(dir.path());
    let output = run_in(
        dir.path(),
        &["skill", "shadow", "--reference", "nope.md", "--json"],
    );
    assert_eq!(output.status.code(), Some(2));
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "NOT_FOUND");
    assert_eq!(value["error"]["details"]["reason"], "no_reference");
    let references: Vec<String> = value["error"]["details"]["references"]
        .as_array()
        .expect("references")
        .iter()
        .map(|item| item.as_str().expect("path").to_string())
        .collect();
    assert_eq!(references, regular_skill_files(dir.path()));
}

#[test]
fn skill_reference_parent_is_usage() {
    let dir = tempfile::tempdir().expect("temp");
    install_shadow(dir.path());
    let output = run_in(
        dir.path(),
        &["skill", "shadow", "--reference", "../shadow.toml", "--json"],
    );
    assert_eq!(output.status.code(), Some(2));
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "USAGE");
    assert!(value["data"].is_null());
}

#[test]
fn skill_symlink_under_skill_is_not_listed_or_read() {
    let dir = tempfile::tempdir().expect("temp");
    install_shadow(dir.path());
    let outside = tempfile::tempdir().expect("outside");
    let secret = outside.path().join("secret.md");
    let secret_bytes = b"secret-bytes-not-from-the-vault";
    fs::write(&secret, secret_bytes).expect("secret");
    std::os::unix::fs::symlink(&secret, dir.path().join("types/shadow/skill/SECRET.md"))
        .expect("symlink");
    let output = run_in(
        dir.path(),
        &["skill", "shadow", "--reference", "SECRET.md", "--json"],
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "NOT_FOUND");
    assert_eq!(value["error"]["details"]["reason"], "no_reference");
    let references = value["error"]["details"]["references"]
        .as_array()
        .expect("references");
    assert!(references.iter().all(|item| item != "SECRET.md"));
    assert!(!output
        .stdout
        .windows(secret_bytes.len())
        .any(|window| window == secret_bytes));
    assert!(!output
        .stderr
        .windows(secret_bytes.len())
        .any(|window| window == secret_bytes));
    let listed = run_in(dir.path(), &["skill", "shadow", "--json"]);
    assert!(listed.status.success(), "{listed:?}");
    let listed = json_value(&listed);
    assert!(listed["data"]["references"]
        .as_array()
        .expect("references")
        .iter()
        .all(|item| item != "SECRET.md"));
}

#[test]
fn skill_type_from_subdirectory_resolves_the_vault() {
    let dir = tempfile::tempdir().expect("temp");
    install_shadow(dir.path());
    let child = dir.path().join("nested");
    fs::create_dir(&child).expect("child");
    let output = run_in(&child, &["skill", "shadow"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, vault_skill(dir.path(), "SKILL.md"));
}

#[test]
fn skill_reference_types_still_prints_core_types() {
    let dir = tempfile::tempdir().expect("temp");
    install_shadow(dir.path());
    let output = run_in(dir.path(), &["skill", "--reference", "types"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        output.stdout,
        reference_text("references/types.md").as_bytes()
    );
}

#[test]
fn every_verb_help_exits_zero() {
    let mut invocations = vec![vec!["--help".to_string()]];
    for command in Cli::command().get_subcommands() {
        invocations.push(vec![command.get_name().to_string(), "--help".to_string()]);
    }
    assert!(invocations.len() > 1, "no subcommands");
    for args in invocations {
        let owned: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = run(&owned);
        assert!(
            output.status.success(),
            "{owned:?} status {:?}",
            output.status
        );
        let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
        assert!(!stdout.trim().is_empty(), "{owned:?} help was empty");
    }
}

#[test]
fn every_argument_has_help_text() {
    fn walk(command: &clap::Command) {
        for arg in command.get_arguments() {
            let help = arg
                .get_help()
                .map(|text| text.to_string())
                .unwrap_or_default();
            assert!(
                !help.trim().is_empty(),
                "{} {} has no help text",
                command.get_name(),
                arg.get_id()
            );
        }
        for sub in command.get_subcommands() {
            walk(sub);
        }
    }
    walk(&Cli::command());
}
