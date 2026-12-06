mod common;

use std::process::Output;

fn output(args: &[&str]) -> Output {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut command = common::mnemic();
    command.current_dir(dir.path());
    command.args(args).output().expect("run mnemic")
}

#[test]
fn help_exits_zero_and_shows_usage() {
    let output = output(&["--help"]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(!stdout.trim().is_empty());
}

#[test]
fn type_help_describes_the_list_command() {
    let group = output(&["type", "--help"]);
    assert!(group.status.success(), "{group:?}");
    let group_text = String::from_utf8(group.stdout).expect("utf-8");
    assert!(group_text.contains("list"), "{group_text}");
    assert!(
        group_text.to_ascii_lowercase().contains("read-only"),
        "{group_text}"
    );
    assert!(group_text.contains("available"), "{group_text}");
    assert!(group_text.contains("invalid"), "{group_text}");

    let list = output(&["type", "list", "--help"]);
    assert!(list.status.success(), "{list:?}");
    let list_text = String::from_utf8(list.stdout).expect("utf-8");
    assert!(list_text.contains("--json"), "{list_text}");
    assert!(list_text.contains("--vault"), "{list_text}");
    assert!(list_text.contains("up-to-date"), "{list_text}");
    assert!(list_text.contains("edited"), "{list_text}");
    assert!(
        list_text.to_ascii_lowercase().contains("read-only"),
        "{list_text}"
    );
    assert!(list_text.contains("VAULT_NOT_FOUND"), "{list_text}");
}

#[test]
fn version_prints_package_version() {
    let long = output(&["--version"]);
    let short = output(&["-V"]);
    assert!(long.status.success());
    assert!(short.status.success());
    assert_eq!(
        long.stdout,
        format!("mnemic {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
    assert_eq!(short.stdout, long.stdout);
}

#[test]
fn unknown_flag_exits_2() {
    let output = output(&["--not-a-flag"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn mcp_is_not_a_command() {
    let output = output(&["mcp", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).expect("utf-8 stderr");
    assert!(
        stderr.contains("unrecognized subcommand 'mcp'"),
        "stderr was {stderr}"
    );
}
