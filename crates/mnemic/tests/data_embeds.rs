mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Output;

use serde_json::Value;

fn run(dir: &Path, args: &[&str]) -> Output {
    let mut command = common::mnemic();
    command.current_dir(dir);
    command.args(args).output().expect("run mnemic")
}

fn json_value(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("json stdout")
}

fn init_item(opt_in: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp");
    let output = run(dir.path(), &["init", "--json", "--as", "sylver"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    fs::create_dir_all(dir.path().join("types")).expect("types");
    let flag = if opt_in {
        "check_data_embeds = true\n"
    } else {
        ""
    };
    fs::write(
        dir.path().join("types/item.toml"),
        format!(
            r#"schema_version = 1
folder = "items"
entry = "ITEM.md"
{flag}timeline = false
template = '''
An item.

## Record
'''

[state]
values = ["open"]

[[field]]
name = "note"
type = "string"
required = false
"#
        ),
    )
    .expect("item type");
    let created = run(
        dir.path(),
        &["new", "item", "A", "--as", "sylver", "--json"],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    dir
}

fn write_data(dir: &Path, body: &str) {
    fs::write(dir.join("items/a/a.md"), body).expect("data file");
}

fn findings(output: &Output) -> Vec<Value> {
    json_value(output)["data"]["errors"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn assert_clean(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(findings(output).is_empty(), "{output:?}");
}

#[test]
fn b1_existing_embed_target_is_clean() {
    let dir = init_item(true);
    fs::create_dir_all(dir.path().join("items/a/assets")).expect("assets");
    fs::write(dir.path().join("items/a/assets/a-1.webp"), b"webp").expect("webp");
    write_data(dir.path(), "![[items/a/assets/a-1.webp]]\n");
    assert_clean(&run(dir.path(), &["check", "--json"]));
}

#[test]
fn b2_missing_embed_is_broken_link_on_the_data_file() {
    let dir = init_item(true);
    write_data(dir.path(), "![[items/a/assets/a-1.webp]]\n");
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(2), "{check:?}");
    let body = json_value(&check);
    assert_eq!(body["error"]["code"], "CHECK_FAILED");
    let found = findings(&check);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["code"], "BROKEN_LINK");
    assert_eq!(found[0]["path"], "items/a/a.md");
    assert!(found[0].get("link").is_none(), "{found:?}");
    assert_eq!(
        found[0]["message"],
        "embed items/a/assets/a-1.webp does not resolve"
    );
}

#[test]
fn b3_without_the_key_a_missing_embed_is_ignored() {
    let dir = init_item(false);
    write_data(dir.path(), "![[items/a/assets/a-1.webp]]\n");
    assert_clean(&run(dir.path(), &["check", "--json"]));
}

#[test]
fn b4_plain_wikilink_in_a_data_file_is_ignored() {
    let dir = init_item(true);
    write_data(dir.path(), "[[missing]]\n");
    assert_clean(&run(dir.path(), &["check", "--json"]));
}

#[test]
fn b5_embed_inside_code_is_ignored() {
    let dir = init_item(true);
    write_data(
        dir.path(),
        "```\n![[items/a/assets/missing.webp]]\n```\n`![[also-missing.webp]]`\n",
    );
    assert_clean(&run(dir.path(), &["check", "--json"]));
}

#[test]
fn b6_key_without_entry_is_invalid_pack() {
    let dir = tempfile::tempdir().expect("temp");
    let output = run(dir.path(), &["init", "--json", "--as", "sylver"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(
        dir.path().join("types/item.toml"),
        r#"schema_version = 1
folder = "items"
check_data_embeds = true
timeline = false
template = "An item.\n\nMore.\n"
field = []

[state]
values = ["open"]
"#,
    )
    .expect("type");
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(2), "{check:?}");
    let body = json_value(&check);
    assert_eq!(body["error"]["code"], "CHECK_FAILED");
    let found = findings(&check);
    assert!(
        found.iter().any(|item| item["code"] == "INVALID_PACK"),
        "{found:?}"
    );
    let message = found
        .iter()
        .find(|item| item["code"] == "INVALID_PACK")
        .and_then(|item| item["message"].as_str())
        .unwrap_or("");
    assert!(message.contains("types/item.toml"), "{message}");
}

#[test]
fn b7_outside_symlink_and_non_utf8_are_skipped() {
    let dir = init_item(true);
    let outside = tempfile::tempdir().expect("outside");
    let secret = outside.path().join("secret.md");
    fs::write(
        &secret,
        "SECRET_OUTSIDE_EMBED\n![[items/a/assets/missing.webp]]\n",
    )
    .expect("outside");
    symlink(&secret, dir.path().join("items/a/linked.md")).expect("symlink");
    let mut bytes = b"![[items/a/assets/missing.webp]]\n".to_vec();
    bytes.push(0xff);
    fs::write(dir.path().join("items/a/raw.md"), bytes).expect("raw");
    let check = run(dir.path(), &["check", "--json"]);
    assert_clean(&check);
    let leaked = String::from_utf8_lossy(&check.stdout);
    assert!(!leaked.contains("SECRET_OUTSIDE_EMBED"), "{leaked}");

    let inside = init_item(true);
    fs::write(
        inside.path().join("items/a/real.md"),
        "![[items/a/assets/missing.webp]]\n",
    )
    .expect("real");
    symlink(
        inside.path().join("items/a/real.md"),
        inside.path().join("items/a/linked.md"),
    )
    .expect("inside symlink");
    let check = run(inside.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(2), "{check:?}");
    let found = findings(&check);
    assert!(
        found
            .iter()
            .any(|item| { item["code"] == "BROKEN_LINK" && item["path"] == "items/a/linked.md" }),
        "{found:?}"
    );
}

#[test]
fn b8_data_file_text_is_not_searchable() {
    let dir = init_item(true);
    write_data(
        dir.path(),
        "needle-only-in-data-embed-file\n![[items/a/ITEM.md]]\n",
    );
    let search = run(
        dir.path(),
        &["search", "needle-only-in-data-embed-file", "--json"],
    );
    assert_eq!(search.status.code(), Some(0), "{search:?}");
    let hits = json_value(&search)["data"]["hits"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(hits.is_empty(), "{hits:?}");
}

#[test]
fn b9_embed_of_an_existing_note_is_clean() {
    let dir = init_item(true);
    write_data(dir.path(), "![[items/a/ITEM.md]]\n");
    assert_clean(&run(dir.path(), &["check", "--json"]));
}

#[test]
fn b10_missing_embed_outside_the_checked_path_is_silent() {
    let dir = init_item(true);
    write_data(dir.path(), "![[items/a/assets/a-1.webp]]\n");
    assert_clean(&run(dir.path(), &["check", "items/a/ITEM.md", "--json"]));
}

#[test]
fn b11_missing_embed_in_scope_is_reported() {
    let dir = init_item(true);
    write_data(dir.path(), "![[items/a/assets/a-1.webp]]\n");
    for path in ["items/a/a.md", "items/a"] {
        let check = run(dir.path(), &["check", path, "--json"]);
        assert_eq!(check.status.code(), Some(2), "{path} {check:?}");
        assert_eq!(json_value(&check)["error"]["code"], "CHECK_FAILED");
        let found = findings(&check);
        assert_eq!(found.len(), 1, "{path} {found:?}");
        assert_eq!(found[0]["code"], "BROKEN_LINK");
        assert_eq!(found[0]["path"], "items/a/a.md");
        assert!(found[0].get("link").is_none(), "{path} {found:?}");
    }
}

#[test]
fn b12_non_boolean_key_is_invalid_pack() {
    let dir = tempfile::tempdir().expect("temp");
    let output = run(dir.path(), &["init", "--json", "--as", "sylver"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(
        dir.path().join("types/item.toml"),
        r#"schema_version = 1
folder = "items"
entry = "ITEM.md"
check_data_embeds = "yes"
timeline = false
template = "An item.\n\nMore.\n"
field = []

[state]
values = ["open"]
"#,
    )
    .expect("type");
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(2), "{check:?}");
    let body = json_value(&check);
    assert_eq!(body["error"]["code"], "CHECK_FAILED");
    let found = findings(&check);
    assert!(
        found.iter().any(|item| item["code"] == "INVALID_PACK"),
        "{found:?}"
    );
}
