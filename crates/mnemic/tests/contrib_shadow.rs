mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn contrib() -> PathBuf {
    repo().join("contrib/types/shadow")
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

fn run(dir: &Path, args: &[&str]) -> Output {
    let mut command = common::mnemic();
    command.current_dir(dir);
    command.args(args).output().expect("run mnemic")
}

fn json_value(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("json stdout")
}

fn code(output: &Output) -> String {
    json_value(output)["error"]["code"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

fn init_vault() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp");
    let output = run(dir.path(), &["init", "--json", "--as", "sylver"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    dir
}

#[test]
fn b1_new_shadow_writes_profile_and_links_the_person() {
    let dir = init_vault();
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::copy(
        contrib().join("shadow.toml"),
        dir.path().join("types/shadow.toml"),
    )
    .expect("copy shadow type");
    let person = run(
        dir.path(),
        &["new", "person", "Ada Example", "--as", "sylver", "--json"],
    );
    assert_eq!(person.status.code(), Some(0), "{person:?}");
    let created = run(
        dir.path(),
        &[
            "new",
            "shadow",
            "Ada Example",
            "--as",
            "sylver",
            "--field",
            "person=people/ada-example",
            "--json",
        ],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    let created_body = json_value(&created);
    assert_eq!(
        created_body["data"]["path"],
        "shadows/ada-example/PROFILE.md"
    );
    let profile =
        fs::read_to_string(dir.path().join("shadows/ada-example/PROFILE.md")).expect("profile");
    for heading in [
        "## Frame",
        "## Questions",
        "## Checks",
        "## Refusals",
        "## Distinctions",
        "## Updates",
        "## Claims",
    ] {
        assert!(
            profile.contains(heading),
            "{heading} missing from {profile}"
        );
    }
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    assert_eq!(json_value(&check)["ok"], true);
    let links = run(dir.path(), &["links", "people/ada-example", "--json"]);
    assert_eq!(links.status.code(), Some(0), "{links:?}");
    let shadow_id = created_body["data"]["id"].as_str().expect("id");
    let backlinks = json_value(&links)["data"]["backlinks"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        backlinks
            .iter()
            .any(|edge| { edge["kind"] == "frontmatter:person" && edge["source"] == shadow_id }),
        "{backlinks:?}"
    );
}

#[test]
fn b2_fixture_check_ignores_sibling_data_and_get_returns_profile() {
    let dir = tempfile::tempdir().expect("temp");
    copy_tree(&contrib().join("fixtures/vault"), dir.path());
    let shipped = fs::read(contrib().join("shadow.toml")).expect("shipped type");
    let copied = fs::read(dir.path().join("types/shadow.toml")).expect("fixture type");
    assert_eq!(
        shipped, copied,
        "fixture type file drifted from shadow.toml"
    );

    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    assert_eq!(json_value(&check)["ok"], true);

    let search = run(
        dir.path(),
        &["search", "shadow-ledger-only-needle", "--json"],
    );
    assert_eq!(search.status.code(), Some(0), "{search:?}");
    let hits = json_value(&search)["data"]["hits"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(hits.is_empty(), "{hits:?}");

    let got = run(dir.path(), &["get", "shadows/ada-example", "--json"]);
    assert_eq!(got.status.code(), Some(0), "{got:?}");
    assert_eq!(
        json_value(&got)["data"]["path"],
        "shadows/ada-example/PROFILE.md"
    );
}

#[test]
fn images_fixture_missing_asset_is_broken_link_on_the_archive_file() {
    let dir = tempfile::tempdir().expect("temp");
    copy_tree(&contrib().join("fixtures/vault"), dir.path());
    fs::remove_file(dir.path().join("shadows/ada-example/assets/item-1-1.webp"))
        .expect("delete asset");
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(2), "{check:?}");
    let body = json_value(&check);
    assert_eq!(body["error"]["code"], "CHECK_FAILED");
    let found = body["data"]["errors"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["code"], "BROKEN_LINK");
    assert_eq!(found[0]["path"], "shadows/ada-example/archive/item-1.md");
}

#[test]
fn b4_init_does_not_copy_shadow_and_new_is_unknown_type() {
    let dir = init_vault();
    assert!(!dir.path().join("types/shadow.toml").exists());
    assert!(!dir.path().join("types").exists());
    let unknown = run(
        dir.path(),
        &["new", "shadow", "Ada Example", "--as", "sylver", "--json"],
    );
    assert_eq!(unknown.status.code(), Some(2), "{unknown:?}");
    assert_eq!(code(&unknown), "UNKNOWN_TYPE");
    assert!(!dir.path().join("shadows").exists());
}
