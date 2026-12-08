mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn copy_vault() -> PathBuf {
    let dir = tempfile::tempdir().expect("temp").keep();
    copy_dir(&repo().join("fixtures/mv"), &dir);
    dir
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("mkdir");
    for entry in fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn run(vault: &Path, args: &[&str]) -> std::process::Output {
    let mut command = common::mnemic();
    command.current_dir(vault);
    command.args(args).output().expect("run")
}

fn run_crash(vault: &Path, point: &str, args: &[&str]) -> std::process::Output {
    let bin = assert_cmd::cargo::cargo_bin("mnemic");
    Command::new(bin)
        .current_dir(vault)
        .env("XDG_CONFIG_HOME", common::config_home())
        .env_remove("HOME")
        .env("MNEMIC_MV_CRASH", point)
        .args(args)
        .output()
        .expect("run")
}

fn json(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("json")
}

fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    walk(root, root, &mut files);
    files.sort();
    files
}

fn walk(root: &Path, dir: &Path, files: &mut Vec<(String, Vec<u8>)>) {
    for entry in fs::read_dir(dir).expect("read") {
        let entry = entry.expect("entry");
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel == ".mnemic/write.lock" {
            continue;
        }
        if path.is_dir() {
            walk(root, &path, files);
        } else {
            files.push((rel, fs::read(&path).expect("read")));
        }
    }
}

#[test]
fn mv_keeps_the_id_adds_the_alias_and_rewrites_incoming_links() {
    let vault = copy_vault();
    let output = run(
        &vault,
        &["mv", "people/old-slug.md", "people/new-slug.md", "--json"],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let body = fs::read_to_string(vault.join("people/new-slug.md")).unwrap();
    assert!(body.contains("id: 01ARZ3NDEKTSV4RRFFQ69G5FB2"));
    assert!(body.contains("old-slug"));
    assert!(!vault.join("people/old-slug.md").exists());
    let referrer = fs::read_to_string(vault.join("notes/referrer.md")).unwrap();
    assert!(referrer.contains("[[new-slug]]"));
    assert!(referrer.contains("[[new-slug|Ada]]"));
    assert!(referrer.contains("[[new-slug#Heading]]"));
    assert!(referrer.contains("![[new-slug]]"));
    assert!(referrer.contains("[[people/new-slug]]"));
    assert!(referrer.contains("[[Kept]]"));
    assert!(referrer.contains("`[[old-slug]]`"));
    assert!(referrer.contains("```\n[[old-slug]]\n```"));
    assert!(body.contains("[[new-slug]]"));
    assert!(body.contains("[[people/new-slug]]"));
    let value = json(&output);
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["id"], "01ARZ3NDEKTSV4RRFFQ69G5FB2");
    assert_eq!(value["data"]["alias_added"], true);
    assert!(value["data"]["rewritten"]
        .as_array()
        .unwrap()
        .iter()
        .any(|path| path == "notes/referrer.md"));
    assert!(value["error"].is_null());
    let got = run(&vault, &["get", "old-slug", "--json"]);
    assert_eq!(got.status.code(), Some(0), "{}", stderr(&got));
    assert_eq!(json(&got)["data"]["id"], "01ARZ3NDEKTSV4RRFFQ69G5FB2");
}

#[test]
fn no_rewrite_keeps_incoming_links_and_folder_only_skips_the_alias() {
    let vault = copy_vault();
    let output = run(
        &vault,
        &[
            "mv",
            "people/old-slug.md",
            "people/new-slug.md",
            "--no-rewrite",
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let referrer = fs::read_to_string(vault.join("notes/referrer.md")).unwrap();
    assert!(referrer.contains("[[old-slug]]"));
    assert!(!referrer.contains("[[new-slug]]"));
    assert_eq!(
        json(&output)["data"]["rewritten"].as_array().unwrap().len(),
        0
    );
    let got = run(&vault, &["get", "old-slug", "--json"]);
    assert_eq!(got.status.code(), Some(0), "{}", stderr(&got));

    let vault = copy_vault();
    let before = fs::read_to_string(vault.join("people/old-slug.md")).unwrap();
    let output = run(
        &vault,
        &["mv", "people/old-slug.md", "notes/old-slug.md", "--json"],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let moved = fs::read_to_string(vault.join("notes/old-slug.md")).unwrap();
    assert!(moved.contains("id: 01ARZ3NDEKTSV4RRFFQ69G5FB2"));
    assert_eq!(alias_block(&before), alias_block(&moved));
    assert_eq!(json(&output)["data"]["alias_added"], false);
    let referrer = fs::read_to_string(vault.join("notes/referrer.md")).unwrap();
    assert!(referrer.contains("[[notes/old-slug]]"));
    assert!(referrer.contains("[[old-slug]]\n"));
}

#[test]
fn refused_moves_change_no_note_bytes() {
    let cases = [
        ("people/old-slug.md", "notes/referrer.md", "DEST_EXISTS"),
        ("people/old-slug.md", "people/nope", "USAGE"),
        ("people/old-slug.md", "../outside.md", "OUTSIDE_VAULT"),
        (
            "people/old-slug.md",
            "sources/raw/old-slug.md",
            "RAW_IMMUTABLE",
        ),
        ("people/old-slug.md", ".mnemic/old-slug.md", "USAGE"),
    ];
    for (note, dest, code) in cases {
        let vault = copy_vault();
        let before = tree(&vault);
        let output = run(&vault, &["mv", note, dest, "--json"]);
        assert_eq!(output.status.code(), Some(2), "{code} {}", stderr(&output));
        assert_eq!(json(&output)["error"]["code"], code);
        assert_eq!(tree(&vault), before, "{code}");
    }

    let vault = copy_vault();
    let path = vault.join("people/old-slug.md");
    let text = fs::read_to_string(&path)
        .unwrap()
        .replace("status: active", "status: archived");
    fs::write(&path, text).unwrap();
    let before = tree(&vault);
    let output = run(
        &vault,
        &["mv", "people/old-slug.md", "people/new-slug.md", "--json"],
    );
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert_eq!(json(&output)["error"]["code"], "NOTE_ARCHIVED");
    assert_eq!(tree(&vault), before);

    let vault = copy_vault();
    fs::write(
        vault.join("notes/other.md"),
        fs::read_to_string(vault.join("notes/referrer.md"))
            .unwrap()
            .replace("01ARZ3NDEKTSV4RRFFQ69G5FB3", "01ARZ3NDEKTSV4RRFFQ69G5FB4")
            .replace("aliases: []", "aliases:\n  - old-slug"),
    )
    .unwrap();
    let before = tree(&vault);
    let output = run(
        &vault,
        &["mv", "people/old-slug.md", "people/new-slug.md", "--json"],
    );
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert_eq!(json(&output)["error"]["code"], "ALIAS_NOT_UNIQUE");
    assert_eq!(tree(&vault), before);

    let vault = copy_vault();
    fs::write(
        vault.join("people/taken.md"),
        fs::read_to_string(vault.join("notes/referrer.md"))
            .unwrap()
            .replace("01ARZ3NDEKTSV4RRFFQ69G5FB3", "01ARZ3NDEKTSV4RRFFQ69G5FB5"),
    )
    .unwrap();
    let before = tree(&vault);
    let output = run(
        &vault,
        &["mv", "people/old-slug.md", "notes/taken.md", "--json"],
    );
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert_eq!(json(&output)["error"]["code"], "SLUG_COLLISION");
    assert_eq!(tree(&vault), before);
}

#[test]
fn crash_after_alias_and_after_rename_converges_on_rerun() {
    let vault = copy_vault();
    let crashed = run_crash(
        &vault,
        "after-alias",
        &["mv", "people/old-slug.md", "people/new-slug.md", "--json"],
    );
    assert_eq!(crashed.status.code(), Some(97));
    assert!(vault.join("people/old-slug.md").exists());
    let aliased = fs::read_to_string(vault.join("people/old-slug.md")).unwrap();
    assert!(aliased.contains("old-slug"));
    let got = run(&vault, &["get", "old-slug", "--json"]);
    assert_eq!(got.status.code(), Some(0), "{}", stderr(&got));

    let vault = copy_vault();
    let crashed = run_crash(
        &vault,
        "after-rename",
        &["mv", "people/old-slug.md", "people/new-slug.md", "--json"],
    );
    assert_eq!(crashed.status.code(), Some(97));
    assert!(vault.join("people/new-slug.md").exists());
    assert!(!vault.join("people/old-slug.md").exists());
    let referrer = fs::read_to_string(vault.join("notes/referrer.md")).unwrap();
    assert!(referrer.contains("[[old-slug]]"));
    let got = run(&vault, &["get", "old-slug", "--json"]);
    assert_eq!(got.status.code(), Some(0), "{}", stderr(&got));
    let again = run(
        &vault,
        &["mv", "people/old-slug.md", "people/new-slug.md", "--json"],
    );
    assert_eq!(again.status.code(), Some(0), "{}", stderr(&again));
    let referrer = fs::read_to_string(vault.join("notes/referrer.md")).unwrap();
    assert!(referrer.contains("[[new-slug]]"));
    assert!(!referrer.contains("[[old-slug]]\n") || referrer.contains("`[[old-slug]]`"));
}

#[test]
fn missing_source_basename_does_not_move_an_unrelated_note() {
    let vault = copy_vault();
    let before = tree(&vault);
    let missing = run(
        &vault,
        &["mv", "people/missing.md", "people/new-slug.md", "--json"],
    );
    assert_eq!(missing.status.code(), Some(2), "{}", stderr(&missing));
    assert_eq!(json(&missing)["error"]["code"], "NOT_FOUND");
    assert_eq!(tree(&vault), before);

    let other = run(
        &vault,
        &["mv", "notes/old-slug.md", "people/elsewhere.md", "--json"],
    );
    assert_eq!(other.status.code(), Some(2), "{}", stderr(&other));
    assert_eq!(json(&other)["error"]["code"], "NOT_FOUND");
    assert_eq!(tree(&vault), before);
    assert!(vault.join("people/old-slug.md").exists());

    fs::create_dir_all(vault.join("orgs")).unwrap();
    fs::write(
        vault.join("orgs/old-slug.md"),
        fs::read_to_string(vault.join("people/old-slug.md"))
            .unwrap()
            .replace("01ARZ3NDEKTSV4RRFFQ69G5FB2", "01ARZ3NDEKTSV4RRFFQ69G5FB6"),
    )
    .unwrap();
    let before = tree(&vault);
    let ambiguous = run(
        &vault,
        &["mv", "missing/old-slug.md", "people/new-slug.md", "--json"],
    );
    assert_eq!(ambiguous.status.code(), Some(2), "{}", stderr(&ambiguous));
    assert_eq!(json(&ambiguous)["error"]["code"], "AMBIGUOUS");
    assert_eq!(tree(&vault), before);
}

#[test]
fn outside_destination_leaves_the_source_and_creates_nothing_outside() {
    let vault = copy_vault();
    let outside = tempfile::tempdir().expect("outside");
    std::os::unix::fs::symlink(outside.path(), vault.join("escape")).expect("symlink");
    let source = vault.join("people/old-slug.md");
    let before = fs::read(&source).expect("source");
    let output = run(
        &vault,
        &["mv", "people/old-slug.md", "escape/new-slug.md", "--json"],
    );
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert_eq!(json(&output)["error"]["code"], "OUTSIDE_VAULT");
    assert_eq!(fs::read(&source).expect("source"), before);
    assert!(fs::read_dir(outside.path())
        .expect("outside")
        .next()
        .is_none());

    let vault = copy_vault();
    let source = vault.join("people/old-slug.md");
    let before = fs::read(&source).expect("source");
    let escaped = vault.join("people/../../escaped.md");
    let output = run(
        &vault,
        &[
            "mv",
            "people/old-slug.md",
            escaped.to_str().expect("utf-8"),
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert_eq!(json(&output)["error"]["code"], "OUTSIDE_VAULT");
    assert_eq!(fs::read(&source).expect("source"), before);
    assert!(!escaped.exists());
}

#[test]
fn slug_change_stamps_updated_when_the_alias_is_already_present() {
    let vault = copy_vault();
    let source = vault.join("people/old-slug.md");
    let text = fs::read_to_string(&source)
        .unwrap()
        .replace("aliases:\n  - Kept", "aliases:\n  - Kept\n  - old-slug");
    fs::write(&source, &text).unwrap();
    let output = run(
        &vault,
        &["mv", "people/old-slug.md", "people/new-slug.md", "--json"],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(json(&output)["data"]["alias_added"], false);
    let moved = fs::read_to_string(vault.join("people/new-slug.md")).unwrap();
    assert_eq!(alias_block(&text), alias_block(&moved));
    let updated = moved
        .lines()
        .find(|line| line.starts_with("updated:"))
        .expect("updated");
    assert_ne!(updated, "updated: 2026-11-23T00:00:00Z");
}

#[test]
fn directory_destination_keeps_the_basename_and_creates_parents() {
    let vault = copy_vault();
    fs::create_dir_all(vault.join("notes")).unwrap();
    let output = run(&vault, &["mv", "people/old-slug.md", "notes/", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(vault.join("notes/old-slug.md").exists());
    assert_eq!(json(&output)["data"]["alias_added"], false);
    assert_eq!(json(&output)["data"]["to"], "notes/old-slug.md");

    let vault = copy_vault();
    let output = run(
        &vault,
        &[
            "mv",
            "people/old-slug.md",
            "people/nested/new-slug.md",
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(vault.join("people/nested/new-slug.md").exists());
    let got = run(&vault, &["get", "old-slug", "--json"]);
    assert_eq!(got.status.code(), Some(0), "{}", stderr(&got));
}

fn shadow_vault() -> PathBuf {
    let dir = tempfile::tempdir().expect("temp").keep();
    let init = run(&dir, &["init", "--json", "--as", "sylver"]);
    assert_eq!(init.status.code(), Some(0), "{}", stderr(&init));
    fs::create_dir_all(dir.join("types")).expect("types");
    fs::copy(
        repo().join("contrib/types/shadow/shadow.toml"),
        dir.join("types/shadow.toml"),
    )
    .expect("shadow type");
    let person = run(&dir, &["new", "person", "Ann", "--as", "sylver", "--json"]);
    assert_eq!(person.status.code(), Some(0), "{}", stderr(&person));
    let shadow = run(
        &dir,
        &[
            "new",
            "shadow",
            "Ann",
            "--as",
            "sylver",
            "--field",
            "person=people/ann",
            "--json",
        ],
    );
    assert_eq!(shadow.status.code(), Some(0), "{}", stderr(&shadow));
    let note = run(&dir, &["new", "note", "Plain", "--as", "sylver", "--json"]);
    assert_eq!(note.status.code(), Some(0), "{}", stderr(&note));
    dir
}

#[test]
fn valid_pack_refuses_an_entry_move_and_still_moves_an_ordinary_note() {
    let vault = shadow_vault();
    let profile = vault.join("shadows/ann/PROFILE.md");
    assert!(profile.is_file());
    let moved = run(
        &vault,
        &["mv", "shadows/ann/PROFILE.md", "notes/p.md", "--json"],
    );
    assert_eq!(moved.status.code(), Some(2), "{}", stderr(&moved));
    assert_eq!(json(&moved)["error"]["code"], "ENTRY_IMMUTABLE");
    assert!(profile.is_file());
    assert!(!vault.join("notes/p.md").exists());

    let search = run(&vault, &["search", "Plain", "--json"]);
    assert_eq!(search.status.code(), Some(0), "{}", stderr(&search));
    assert_eq!(json(&search)["ok"], true);

    let ordinary = run(
        &vault,
        &["mv", "inbox/plain.md", "notes/moved.md", "--json"],
    );
    assert_eq!(ordinary.status.code(), Some(0), "{}", stderr(&ordinary));
    assert!(vault.join("notes/moved.md").is_file());
    assert!(!vault.join("inbox/plain.md").exists());
    assert!(profile.is_file());
}

#[test]
fn invalid_pack_fails_mv_and_search_and_moves_nothing() {
    let vault = shadow_vault();
    fs::write(vault.join("types/bad.toml"), "broken\n").expect("bad type");
    let profile = vault.join("shadows/ann/PROFILE.md");
    let plain = vault.join("inbox/plain.md");
    assert!(profile.is_file());
    assert!(plain.is_file());

    let entry = run(
        &vault,
        &["mv", "shadows/ann/PROFILE.md", "notes/p.md", "--json"],
    );
    assert_eq!(entry.status.code(), Some(1), "{}", stderr(&entry));
    assert_eq!(json(&entry)["error"]["code"], "IO");
    assert!(json(&entry)["data"].is_null());
    assert!(profile.is_file());
    assert!(!vault.join("notes/p.md").exists());

    let ordinary = run(
        &vault,
        &["mv", "inbox/plain.md", "notes/moved.md", "--json"],
    );
    assert_eq!(ordinary.status.code(), Some(1), "{}", stderr(&ordinary));
    assert_eq!(json(&ordinary)["error"]["code"], "IO");
    assert!(json(&ordinary)["data"].is_null());
    assert!(plain.is_file());
    assert!(!vault.join("notes/moved.md").exists());

    let search = run(&vault, &["search", "Plain", "--json"]);
    assert_eq!(search.status.code(), Some(1), "{}", stderr(&search));
    assert_eq!(json(&search)["error"]["code"], "IO");
    assert!(json(&search)["data"].is_null());
    assert!(profile.is_file());
    assert!(plain.is_file());
}

#[test]
fn mv_inserts_updated_when_the_slug_changes_and_the_key_is_absent() {
    let dir = tempfile::tempdir().expect("temp");
    let output = run(dir.path(), &["init", "--as", "t", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let note = dir.path().join("inbox/a.md");
    fs::write(
        &note,
        "\
---\n\
id: \"01ARZ3NDEKTSV4RRFFQ69G5FAV\"\n\
type: note\n\
schema_version: 1\n\
title: A\n\
created: 2026-11-23T00:00:00Z\n\
created_by: \"t\"\n\
status: active\n\
---\n\
\n\
Body\n",
    )
    .unwrap();
    let moved = run(dir.path(), &["mv", "a", "notes/a2.md", "--json"]);
    assert_eq!(moved.status.code(), Some(0), "{}", stderr(&moved));
    let body = json(&moved);
    assert_eq!(body["ok"], true);
    assert_eq!(body["data"]["to"], "notes/a2.md");
    assert_eq!(body["data"]["alias_added"], true);
    let written = fs::read_to_string(dir.path().join("notes/a2.md")).unwrap();
    assert!(written.lines().any(|line| line.starts_with("updated: 20")));
    assert!(written.contains("a"));
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{}", stderr(&check));
}

fn alias_block(text: &str) -> String {
    text.split("---")
        .nth(1)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("aliases:") || line.trim_start().starts_with("- "))
        .collect::<Vec<_>>()
        .join("\n")
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
