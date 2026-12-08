mod common;

use std::fs;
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

fn code(output: &Output) -> String {
    json_value(output)["error"]["code"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

fn init_with_dossier() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp");
    let output = run(dir.path(), &["init", "--json", "--as", "sylver"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(
        dir.path().join("types/dossier.toml"),
        r#"schema_version = 1
folder = "dossiers"
entry = "PROFILE.md"
timeline = false
template = '''
A dossier.

## Record
'''

[state]
values = ["open"]

[[field]]
name = "person"
type = "string"
required = false
target = "person"
"#,
    )
    .expect("dossier type");
    dir
}

fn new_person(dir: &Path, title: &str) {
    let output = run(dir, &["new", "person", title, "--as", "sylver", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn b2_sibling_data_is_not_a_note() {
    let dir = init_with_dossier();
    new_person(dir.path(), "Some Person");
    let created = run(
        dir.path(),
        &[
            "new",
            "dossier",
            "Rawl",
            "--as",
            "sylver",
            "--field",
            "person=people/some-person",
            "--json",
        ],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    let body = dir.path().join("dossiers/rawl");
    fs::write(body.join("LEDGER.md"), "verbatim-needle-only-in-ledger\n").expect("ledger");
    fs::create_dir_all(body.join("archive")).expect("archive");
    fs::write(body.join("archive/x.md"), "no frontmatter\n").expect("archive file");

    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");

    let search = run(
        dir.path(),
        &["search", "verbatim-needle-only-in-ledger", "--json"],
    );
    assert_eq!(search.status.code(), Some(0), "{search:?}");
    let hits = json_value(&search)["data"]["hits"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(hits.is_empty(), "{hits:?}");

    let got = run(dir.path(), &["get", "dossiers/rawl", "--json"]);
    assert_eq!(got.status.code(), Some(0), "{got:?}");
    assert_eq!(json_value(&got)["data"]["path"], "dossiers/rawl/PROFILE.md");
}

#[test]
fn b3_person_slug_does_not_block_the_entry_directory() {
    let dir = init_with_dossier();
    new_person(dir.path(), "Rawl");
    let created = run(
        dir.path(),
        &["new", "dossier", "Rawl", "--as", "sylver", "--json"],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    assert_ne!(code(&created), "SLUG_COLLISION");

    let person = run(dir.path(), &["get", "rawl", "--json"]);
    assert_eq!(person.status.code(), Some(0), "{person:?}");
    assert_eq!(json_value(&person)["data"]["type"], "person");
    assert_eq!(json_value(&person)["data"]["path"], "people/rawl.md");

    let dossier = run(dir.path(), &["get", "dossiers/rawl", "--json"]);
    assert_eq!(dossier.status.code(), Some(0), "{dossier:?}");
    assert_eq!(json_value(&dossier)["data"]["type"], "dossier");
    assert_eq!(
        json_value(&dossier)["data"]["path"],
        "dossiers/rawl/PROFILE.md"
    );
}

#[test]
fn b5_bad_entry_shape_is_invalid_pack() {
    let dir = init_with_dossier();
    let shapes = [
        "folder = [\"dossiers\"]\nentry = \"PROFILE.md\"\n",
        "folder = \"dossiers\"\nentry = \"sub/PROFILE.md\"\n",
        "folder = \"dossiers\"\nentry = \"PROFILE\"\n",
    ];
    for shape in shapes {
        fs::write(
            dir.path().join("types/dossier.toml"),
            format!(
                "schema_version = 1\n{shape}timeline = false\ntemplate = \"A dossier.\\n\\nMore.\\n\"\nfield = []\n[state]\nvalues = [\"open\"]\n"
            ),
        )
        .expect("shape");
        let check = run(dir.path(), &["check", "--json"]);
        assert_eq!(check.status.code(), Some(2), "{shape} {check:?}");
        let text = String::from_utf8_lossy(&check.stdout);
        assert!(text.contains("INVALID_PACK"), "{shape} {text}");
        assert!(text.contains("types/dossier.toml"), "{shape} {text}");
    }
}

#[test]
fn b1_new_writes_only_the_entry_note() {
    let dir = init_with_dossier();
    new_person(dir.path(), "Some Person");
    let created = run(
        dir.path(),
        &[
            "new",
            "dossier",
            "Rawl",
            "--as",
            "sylver",
            "--field",
            "person=people/some-person",
            "--json",
        ],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    assert_eq!(
        json_value(&created)["data"]["path"],
        "dossiers/rawl/PROFILE.md"
    );
    assert!(dir.path().join("dossiers/rawl/PROFILE.md").is_file());
    let entries: Vec<_> = fs::read_dir(dir.path().join("dossiers/rawl"))
        .expect("dir")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(entries, vec![std::ffi::OsString::from("PROFILE.md")]);
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
}

#[test]
fn b4_existing_directory_is_slug_collision() {
    let dir = init_with_dossier();
    fs::create_dir_all(dir.path().join("dossiers/rawl")).expect("dir");
    fs::write(dir.path().join("dossiers/rawl/keep.txt"), "keep\n").expect("keep");
    let created = run(
        dir.path(),
        &["new", "dossier", "Rawl", "--as", "sylver", "--json"],
    );
    assert_eq!(created.status.code(), Some(2), "{created:?}");
    assert_eq!(code(&created), "SLUG_COLLISION");
    assert!(!dir.path().join("dossiers/rawl/PROFILE.md").exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("dossiers/rawl/keep.txt")).expect("keep"),
        "keep\n"
    );
}

#[test]
fn b6_and_b8_mv_refuses_entry_notes_and_entry_folders() {
    let dir = init_with_dossier();
    new_person(dir.path(), "Rawl");
    let created = run(
        dir.path(),
        &["new", "dossier", "Rawl", "--as", "sylver", "--json"],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    let id = json_value(&created)["data"]["id"]
        .as_str()
        .expect("id")
        .to_string();

    for note in ["dossiers/rawl", "dossiers/rawl/PROFILE.md", id.as_str()] {
        let moved = run(dir.path(), &["mv", note, "people/elsewhere.md", "--json"]);
        assert_eq!(moved.status.code(), Some(2), "{note} {moved:?}");
        assert_eq!(code(&moved), "ENTRY_IMMUTABLE");
        assert!(dir.path().join("dossiers/rawl/PROFILE.md").is_file());
        assert!(!dir.path().join("people/elsewhere.md").exists());
    }

    let into = run(dir.path(), &["mv", "people/rawl.md", "dossiers/", "--json"]);
    assert_eq!(into.status.code(), Some(2), "{into:?}");
    assert_eq!(code(&into), "ENTRY_IMMUTABLE");
    assert!(dir.path().join("people/rawl.md").is_file());
    assert!(!dir.path().join("dossiers/rawl.md").exists());
}

#[test]
fn b7_links_backlink_uses_the_frontmatter_field() {
    let dir = init_with_dossier();
    new_person(dir.path(), "Some Person");
    let created = run(
        dir.path(),
        &[
            "new",
            "dossier",
            "Rawl",
            "--as",
            "sylver",
            "--field",
            "person=people/some-person",
            "--json",
        ],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    let links = run(dir.path(), &["links", "people/some-person", "--json"]);
    assert_eq!(links.status.code(), Some(0), "{links:?}");
    let backlinks = json_value(&links)["data"]["backlinks"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        backlinks
            .iter()
            .any(|edge| edge["kind"] == "frontmatter:person"),
        "{backlinks:?}"
    );
}

#[test]
fn path_forms_and_alias_resolve_the_entry_note() {
    let dir = init_with_dossier();
    let created = run(
        dir.path(),
        &["new", "dossier", "Rawl", "--as", "sylver", "--json"],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    let profile = dir.path().join("dossiers/rawl/PROFILE.md");
    let text = fs::read_to_string(&profile).expect("profile");
    let text = text.replacen(
        "status: active\n",
        "status: active\naliases:\n  - Rawl Dossier\n",
        1,
    );
    fs::write(&profile, text).expect("alias");
    for query in [
        "dossiers/rawl",
        "dossiers/rawl/",
        "dossiers/rawl/PROFILE.md",
    ] {
        let got = run(dir.path(), &["get", query, "--json"]);
        assert_eq!(got.status.code(), Some(0), "{query} {got:?}");
        assert_eq!(json_value(&got)["data"]["path"], "dossiers/rawl/PROFILE.md");
    }
    let by_alias = run(dir.path(), &["get", "Rawl Dossier", "--json"]);
    assert_eq!(by_alias.status.code(), Some(0), "{by_alias:?}");
    assert_eq!(
        json_value(&by_alias)["data"]["path"],
        "dossiers/rawl/PROFILE.md"
    );
    let bare = run(dir.path(), &["get", "PROFILE", "--json"]);
    assert_eq!(bare.status.code(), Some(2), "{bare:?}");
    assert_eq!(code(&bare), "NOT_FOUND");
}

#[test]
fn ac4_a_thousand_data_files_are_not_notes() {
    let dir = init_with_dossier();
    let created = run(
        dir.path(),
        &["new", "dossier", "Rawl", "--as", "sylver", "--json"],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    let data = dir.path().join("dossiers/rawl/data");
    fs::create_dir_all(&data).expect("data");
    for index in 0..1000 {
        fs::write(data.join(format!("{index}.md")), "bulk-needle\n").expect("file");
    }
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    let search = run(dir.path(), &["search", "bulk-needle", "--json"]);
    assert_eq!(search.status.code(), Some(0), "{search:?}");
    assert_eq!(
        json_value(&search)["data"]["hits"].as_array().map(Vec::len),
        Some(0)
    );
}

#[test]
fn check_fix_derives_the_entry_type_from_the_folder() {
    let dir = init_with_dossier();
    let note = dir.path().join("dossiers/rawl/PROFILE.md");
    fs::create_dir_all(note.parent().expect("parent")).expect("dir");
    fs::write(&note, "# Rawl\n").expect("note");
    let fixed = run(dir.path(), &["check", "--fix", "--json"]);
    assert!(
        String::from_utf8_lossy(&fixed.stdout).contains("\"type\""),
        "{fixed:?}"
    );
    let text = fs::read_to_string(&note).expect("read");
    assert!(text.contains("type: \"dossier\""), "{text}");
}
