mod common;

use std::path::PathBuf;
use std::process::Output;

use clap::CommandFactory;
use mnemic::cli::Cli;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn skill_text() -> String {
    let path = repo_root().join("plugins/mnemic/skills/mnemic/SKILL.md");
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("SKILL.md: {err}"))
}

fn run(args: &[&str]) -> Output {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut command = common::mnemic();
    command.current_dir(dir.path());
    command.args(args).output().expect("run mnemic")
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
