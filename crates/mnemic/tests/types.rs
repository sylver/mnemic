mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use mnemic_core::{render_provenance, sha256_hex, Provenance, ProvenanceFile, ProvenanceSource};
use serde_json::Value;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(dir: &Path, args: &[&str]) -> Output {
    let mut command = common::mnemic();
    command.current_dir(dir);
    command.args(args).output().expect("run mnemic")
}

fn json_value(output: &Output) -> Value {
    let stdout = String::from_utf8(output.stdout.clone()).expect("utf-8");
    serde_json::from_str(&stdout).unwrap_or_else(|err| panic!("{err}: {stdout}"))
}

fn init(dir: &Path) {
    let output = run(dir, &["init", "--json", "--as", "tester"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

fn shipped_declaration() -> Vec<u8> {
    fs::read(repo().join("contrib/types/shadow/shadow.toml")).expect("shipped shadow.toml")
}

fn copy_shipped_skill(dest: &Path) {
    let from = repo().join("contrib/types/shadow/skill");
    copy_tree(&from, &dest.join("skill"));
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("dest");
    for entry in fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        let dest = to.join(entry.file_name());
        let kind = entry.file_type().expect("kind");
        if kind.is_dir() {
            copy_tree(&entry.path(), &dest);
        } else if kind.is_file() {
            fs::copy(entry.path(), dest).expect("copy");
        }
    }
}

fn skill_files(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    walk(&root.join("skill"), "skill", &mut out);
    out.sort();
    out
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) {
    if !dir.is_dir() {
        return;
    }
    for entry in fs::read_dir(dir).expect("skill dir") {
        let entry = entry.expect("entry");
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = format!("{prefix}/{name}");
        if entry.file_type().expect("kind").is_dir() {
            walk(&entry.path(), &rel, out);
        } else {
            out.push((rel, fs::read(entry.path()).expect("skill file")));
        }
    }
}

fn write_package(vault: &Path, files: &[ProvenanceFile]) {
    let provenance = Provenance {
        name: "shadow".to_string(),
        source: ProvenanceSource::Official {
            mnemic_version: env!("CARGO_PKG_VERSION").to_string(),
        },
        files: files.to_vec(),
    };
    let dir = vault.join("types/shadow");
    fs::create_dir_all(&dir).expect("package dir");
    fs::write(dir.join("package.toml"), render_provenance(&provenance)).expect("package.toml");
}

fn official_files(declaration: &[u8], skill_root: &Path) -> Vec<ProvenanceFile> {
    let mut files = vec![ProvenanceFile {
        path: "types/shadow.toml".to_string(),
        sha256: sha256_hex(declaration),
    }];
    for (rel, bytes) in skill_files(skill_root) {
        files.push(ProvenanceFile {
            path: format!("types/shadow/{rel}"),
            sha256: sha256_hex(&bytes),
        });
    }
    files
}

fn install_current(vault: &Path) {
    let declaration = shipped_declaration();
    fs::create_dir_all(vault.join("types")).expect("types");
    fs::write(vault.join("types/shadow.toml"), &declaration).expect("decl");
    copy_shipped_skill(&vault.join("types/shadow"));
    let files = official_files(&declaration, &vault.join("types/shadow"));
    write_package(vault, &files);
}

fn row<'a>(value: &'a Value, name: &str) -> &'a Value {
    value["data"]["types"]
        .as_array()
        .expect("types")
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("missing {name} in {value}"))
}

fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    snap_walk(dir, dir, &mut out);
    out.sort();
    out
}

fn snap_walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for entry in fs::read_dir(dir).expect("snap") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if entry.file_type().expect("kind").is_dir() {
            snap_walk(root, &path, out);
        } else if entry.file_type().expect("kind").is_file() {
            let rel = path
                .strip_prefix(root)
                .expect("prefix")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, fs::read(&path).expect("bytes")));
        }
    }
}

#[test]
fn fresh_vault_lists_shadow_available() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    let _ = fs::remove_dir_all(dir.path().join(".mnemic"));
    let before = snapshot(dir.path());
    let output = run(dir.path(), &["type", "list", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["ok"], true);
    assert!(value["error"].is_null());
    let types = value["data"]["types"].as_array().expect("types");
    assert_eq!(types.len(), 1);
    let shadow = &types[0];
    assert_eq!(shadow["name"], "shadow");
    assert_eq!(shadow["status"], "available");
    assert_eq!(shadow["has_skill"], true);
    assert_eq!(shadow["source"]["kind"], "official");
    assert!(shadow["commit"].is_null());
    assert!(shadow.get("upstream").is_none());
    assert!(shadow.get("adoptable").is_none());
    assert_eq!(before, snapshot(dir.path()));
    assert!(!dir.path().join(".mnemic").exists());
    assert!(!dir.path().join(".mnemic/write.lock").exists());
}

#[test]
fn byte_copy_without_provenance_is_adoptable() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(dir.path().join("types/shadow.toml"), shipped_declaration()).expect("copy");
    let output = run(dir.path(), &["type", "list", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    let shadow = row(&value, "shadow");
    assert_eq!(shadow["status"], "unmanaged");
    assert_eq!(shadow["adoptable"], true);
    assert!(shadow["source"].is_null());
}

#[test]
fn differing_copy_without_provenance_is_not_adoptable() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types")).expect("types");
    let mut declaration = shipped_declaration();
    declaration.extend_from_slice(b"\n# local\n");
    fs::write(dir.path().join("types/shadow.toml"), declaration).expect("copy");
    let value = json_value(&run(dir.path(), &["type", "list", "--json"]));
    let shadow = row(&value, "shadow");
    assert_eq!(shadow["status"], "unmanaged");
    assert_eq!(shadow["adoptable"], false);
}

#[test]
fn matching_provenance_is_up_to_date() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    install_current(dir.path());
    let output = run(dir.path(), &["type", "list", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    let shadow = row(&value, "shadow");
    assert_eq!(shadow["status"], "up-to-date");
    assert_eq!(shadow["upstream"], "same");
    assert_eq!(shadow["edited_files"], serde_json::json!([]));
    assert_eq!(shadow["source"]["kind"], "official");
    assert!(shadow["commit"].is_null());
}

#[test]
fn skill_edits_are_modified_missing_and_added() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    install_current(dir.path());
    let skill = dir.path().join("types/shadow/skill");
    let changed = skill.join("SKILL.md");
    let mut bytes = fs::read(&changed).expect("skill");
    bytes.push(b'\n');
    fs::write(&changed, bytes).expect("edit");
    let mut removed = None;
    for (rel, _) in skill_files(&dir.path().join("types/shadow")) {
        if rel != "skill/SKILL.md" {
            removed = Some(rel);
            break;
        }
    }
    let removed = removed.expect("another skill file");
    fs::remove_file(dir.path().join("types/shadow").join(&removed)).expect("delete");
    fs::write(skill.join("ADDED.md"), b"added\n").expect("add");
    let value = json_value(&run(dir.path(), &["type", "list", "--json"]));
    let shadow = row(&value, "shadow");
    assert_eq!(shadow["status"], "edited");
    let changes = shadow["edited_files"].as_array().expect("edited");
    let kinds: Vec<(&str, &str)> = changes
        .iter()
        .map(|file| {
            (
                file["path"].as_str().unwrap(),
                file["change"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(kinds
        .iter()
        .any(|(path, change)| path.ends_with("SKILL.md") && *change == "modified"));
    assert!(kinds.iter().any(|(path, change)| path
        .ends_with(removed.trim_start_matches("skill/"))
        && *change == "missing"));
    assert!(kinds
        .iter()
        .any(|(path, change)| *path == "types/shadow/skill/ADDED.md" && *change == "added"));
}

#[test]
fn older_recorded_hash_is_outdated_when_the_file_matches_it() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    install_current(dir.path());
    let mut older = shipped_declaration();
    older.extend_from_slice(b"\n# recorded\n");
    fs::write(dir.path().join("types/shadow.toml"), &older).expect("older file");
    let files = official_files(&older, &dir.path().join("types/shadow"));
    write_package(dir.path(), &files);
    let value = json_value(&run(dir.path(), &["type", "list", "--json"]));
    let shadow = row(&value, "shadow");
    assert_eq!(shadow["status"], "outdated");
    assert_eq!(shadow["upstream"], "newer");
}

#[test]
fn bad_provenance_is_invalid_and_other_rows_still_print() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types/shadow")).expect("dir");
    fs::write(dir.path().join("types/shadow.toml"), shipped_declaration()).expect("decl");
    fs::write(
        dir.path().join("types/person.toml"),
        b"schema_version = 1\nfolder = \"people\"\ntimeline = false\ntemplate = \"x\"\nfield = []\n[state]\nvalues = [\"current\"]\n",
    )
    .expect("person");
    let cases: [&[u8]; 3] = [
        b"not toml",
        b"schema = 1\nname = \"other\"\n[source]\nkind = \"official\"\nmnemic_version = \"0.1.2\"\n[[file]]\npath = \"types/shadow.toml\"\nsha256 = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n",
        b"schema = 1\nname = \"shadow\"\n[source]\nkind = \"official\"\nmnemic_version = \"0.1.2\"\n[[file]]\npath = \"../shadow.toml\"\nsha256 = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n",
    ];
    for bytes in cases {
        fs::write(dir.path().join("types/shadow/package.toml"), bytes).expect("package");
        let output = run(dir.path(), &["type", "list", "--json"]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let value = json_value(&output);
        let shadow = row(&value, "shadow");
        assert_eq!(shadow["status"], "invalid");
        assert!(!shadow["message"].as_str().unwrap().is_empty());
        let person = row(&value, "person");
        assert_eq!(person["status"], "unmanaged");
    }
}

#[test]
fn package_does_not_change_check_or_search() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    install_current(dir.path());
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    assert_eq!(json_value(&check)["ok"], true);
    let skill = fs::read_to_string(dir.path().join("types/shadow/skill/SKILL.md")).expect("skill");
    let token = skill
        .split_whitespace()
        .find(|word| word.len() > 8)
        .expect("token")
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
    let search = run(dir.path(), &["search", token, "--json"]);
    assert_eq!(search.status.code(), Some(0), "{search:?}");
    let search_body = json_value(&search);
    let hits = search_body["data"]["hits"].as_array().expect("hits");
    assert!(hits.is_empty(), "{hits:?}");

    fs::write(dir.path().join("types/quest.md"), b"not a type\n").expect("md");
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(2), "{check:?}");
    let value = json_value(&check);
    let codes: Vec<&str> = value["data"]["errors"]
        .as_array()
        .expect("errors")
        .iter()
        .map(|finding| finding["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"INVALID_PACK"), "{value}");
}

#[test]
fn builtin_overlay_is_unmanaged() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(
        dir.path().join("types/person.toml"),
        b"schema_version = 1\nfolder = \"people\"\ntimeline = false\ntemplate = \"body\"\nfield = []\n[state]\nvalues = [\"current\"]\n",
    )
    .expect("person");
    let output = run(dir.path(), &["type", "list", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    let person = row(&value, "person");
    assert_eq!(person["status"], "unmanaged");
    let names: Vec<&str> = value["data"]["types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"shadow"));
    assert!(!names.contains(&"note"));
}

#[test]
fn missing_vault_is_vault_not_found() {
    let dir = tempfile::tempdir().expect("temp");
    let output = run(dir.path(), &["type", "list", "--json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["ok"], false);
    assert!(value["data"].is_null());
    assert_eq!(value["error"]["code"], "VAULT_NOT_FOUND");
}

#[test]
fn vault_flag_lists_that_vault_and_writes_nothing() {
    let home = tempfile::tempdir().expect("home");
    let elsewhere = tempfile::tempdir().expect("vault");
    init(elsewhere.path());
    let _ = fs::remove_dir_all(elsewhere.path().join(".mnemic"));
    let before = snapshot(elsewhere.path());
    let output = run(
        home.path(),
        &[
            "type",
            "list",
            "--json",
            "--vault",
            &elsewhere.path().to_string_lossy(),
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    let shadow = row(&value, "shadow");
    assert_eq!(shadow["status"], "available");
    assert_eq!(before, snapshot(elsewhere.path()));
    assert!(!elsewhere.path().join(".mnemic").exists());
}
