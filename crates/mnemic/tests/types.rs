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

fn code(output: &Output) -> String {
    json_value(output)["error"]["code"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

fn vault_files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    snapshot(dir)
        .into_iter()
        .filter(|(path, _)| path != ".mnemic/write.lock")
        .collect()
}

fn add(dir: &Path, name: &str) -> Output {
    run(dir, &["type", "add", name, "--json"])
}

#[test]
fn b1_add_shadow_installs_and_check_stays_green() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["ok"], true);
    assert!(value["error"].is_null());
    assert_eq!(value["data"]["name"], "shadow");
    assert_eq!(value["data"]["source"]["kind"], "official");
    assert_eq!(value["data"]["changed"], true);
    assert_eq!(value["data"]["adopted"], false);
    assert_eq!(value["data"]["has_skill"], true);
    assert_eq!(value["data"]["provenance"], "written");
    let declaration = shipped_declaration();
    assert_eq!(
        fs::read(dir.path().join("types/shadow.toml")).expect("decl"),
        declaration
    );
    let shipped_skill = skill_files(&repo().join("contrib/types/shadow"));
    let installed = skill_files(&dir.path().join("types/shadow"));
    assert_eq!(installed, shipped_skill);
    let provenance = fs::read_to_string(dir.path().join("types/shadow/package.toml")).expect("pkg");
    let parsed = mnemic_core::parse_provenance(&provenance).expect("parse");
    assert!(matches!(parsed.source, ProvenanceSource::Official { .. }));
    assert!(parsed
        .files
        .iter()
        .all(|file| file.path != "types/shadow/package.toml"));
    for file in &parsed.files {
        let bytes = fs::read(dir.path().join(&file.path)).expect("installed");
        assert_eq!(file.sha256, sha256_hex(&bytes), "{}", file.path);
    }
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    let listed = json_value(&run(dir.path(), &["type", "list", "--json"]));
    assert_eq!(row(&listed, "shadow")["status"], "up-to-date");
    let person = run(dir.path(), &["new", "person", "Ada", "--json"]);
    assert_eq!(person.status.code(), Some(0), "{person:?}");
    let created = run(
        dir.path(),
        &["new", "shadow", "X", "--field", "person=ada", "--json"],
    );
    assert_eq!(created.status.code(), Some(0), "{created:?}");
    assert!(dir.path().join("shadows/x/PROFILE.md").is_file());
    let check = run(dir.path(), &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
}

#[test]
fn b2_second_add_is_unchanged() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    assert_eq!(add(dir.path(), "shadow").status.code(), Some(0));
    let before = vault_files(dir.path());
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["data"]["changed"], false);
    assert_eq!(value["data"]["adopted"], false);
    let files = value["data"]["files"].as_array().expect("files");
    assert!(files.iter().all(|file| file["action"] == "unchanged"));
    assert_eq!(before, vault_files(dir.path()));
}

#[test]
fn b3_equal_declaration_is_adopted() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(dir.path().join("types/shadow.toml"), shipped_declaration()).expect("copy");
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["data"]["adopted"], true);
    let files = value["data"]["files"].as_array().expect("files");
    let declaration = files
        .iter()
        .find(|file| file["path"] == "types/shadow.toml")
        .expect("declaration");
    assert_eq!(declaration["action"], "unchanged");
    assert!(files.iter().any(|file| {
        file["path"] == "types/shadow/package.toml" && file["action"] == "written"
    }));
    assert!(files.iter().any(|file| {
        file["path"]
            .as_str()
            .unwrap_or("")
            .starts_with("types/shadow/skill/")
            && file["action"] == "written"
    }));
}

#[test]
fn b4_different_declaration_writes_nothing() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types")).expect("types");
    let mut declaration = shipped_declaration();
    declaration.extend_from_slice(b"\n# local\n");
    fs::write(dir.path().join("types/shadow.toml"), &declaration).expect("copy");
    let before = vault_files(dir.path());
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "DEST_EXISTS");
    let paths = value["error"]["details"]["paths"]
        .as_array()
        .expect("paths");
    assert!(paths.iter().any(|path| path == "types/shadow.toml"));
    assert!(!dir.path().join("types/shadow").exists());
    assert_eq!(before, vault_files(dir.path()));
    assert_eq!(
        fs::read(dir.path().join("types/shadow.toml")).expect("decl"),
        declaration
    );
}

#[test]
fn b5_different_skill_file_writes_nothing() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    let skill = dir.path().join("types/shadow/skill/SKILL.md");
    fs::create_dir_all(skill.parent().expect("parent")).expect("skill dir");
    fs::write(&skill, b"local skill\n").expect("skill");
    let before = vault_files(dir.path());
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "DEST_EXISTS");
    let paths = value["error"]["details"]["paths"]
        .as_array()
        .expect("paths");
    assert!(paths
        .iter()
        .any(|path| path == "types/shadow/skill/SKILL.md"));
    assert!(!dir.path().join("types/shadow.toml").exists());
    assert!(!dir.path().join("types/shadow/package.toml").exists());
    assert_eq!(before, vault_files(dir.path()));
}

#[test]
fn b6_unknown_name_lists_available() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    let output = add(dir.path(), "nope");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(code(&output), "NOT_FOUND");
    let available = value["error"]["details"]["available"]
        .as_array()
        .expect("available");
    assert!(available.iter().any(|name| name == "shadow"));
}

#[test]
fn b7_folder_clash_is_invalid_package() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(
        dir.path().join("types/other.toml"),
        "schema_version = 1\nfolder = \"shadows\"\ntimeline = false\ntemplate = \"x\\n\"\nfield = []\n\n[state]\nvalues = [\"active\"]\n",
    )
    .expect("other");
    let before = vault_files(dir.path());
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "INVALID_PACKAGE");
    assert_eq!(value["error"]["details"]["name"], "shadow");
    assert!(value["error"]["details"]["reason"]
        .as_str()
        .unwrap_or("")
        .contains("shadows"));
    assert!(!dir.path().join("types/shadow.toml").exists());
    assert!(!dir.path().join("types/shadow").exists());
    assert_eq!(before, vault_files(dir.path()));
}

#[test]
fn b8_symlinked_types_writes_nothing_outside() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    let outside = tempfile::tempdir().expect("outside");
    let marker = outside.path().join("marker.txt");
    fs::write(&marker, b"keep\n").expect("marker");
    fs::remove_dir_all(dir.path().join("types")).ok();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("types")).expect("symlink");
    let before = fs::read(&marker).expect("marker bytes");
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(code(&output), "OUTSIDE_VAULT");
    assert_eq!(fs::read(&marker).expect("marker after"), before);
    assert!(outside.path().read_dir().expect("outside").count() == 1);
}

#[test]
fn b9_held_lock_exits_75() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    let before = vault_files(dir.path());
    let lock = dir.path().join(".mnemic/write.lock");
    let mut child = std::process::Command::new("python3")
        .arg("-c")
        .arg(
            "import fcntl,time,sys\n\
             f=open(sys.argv[1],'a')\n\
             fcntl.flock(f, fcntl.LOCK_EX)\n\
             print('held', flush=True)\n\
             time.sleep(30)\n",
        )
        .arg(&lock)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("python");
    let mut stdout = child.stdout.take().expect("stdout");
    let mut buf = [0u8; 5];
    std::io::Read::read_exact(&mut stdout, &mut buf).expect("held");
    let output = add(dir.path(), "shadow");
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(output.status.code(), Some(75), "{output:?}");
    assert_eq!(code(&output), "LOCK_HELD");
    assert!(json_value(&output)["data"].is_null());
    assert_eq!(before, vault_files(dir.path()));
}

#[test]
fn b10_http_source_is_usage() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    let before = vault_files(dir.path());
    let output = add(dir.path(), "http://example.org/r.git");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "USAGE");
    assert!(value["data"].is_null());
    assert_eq!(before, vault_files(dir.path()));
}

#[test]
fn b11_missing_vault_is_vault_not_found() {
    let dir = tempfile::tempdir().expect("temp");
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(code(&output), "VAULT_NOT_FOUND");
}

#[test]
fn a_directory_at_a_skill_path_is_dest_exists() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types/shadow/skill/SKILL.md")).expect("dir file");
    let before = vault_files(dir.path());
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "DEST_EXISTS");
    let paths = value["error"]["details"]["paths"]
        .as_array()
        .expect("paths");
    assert!(paths
        .iter()
        .any(|path| path == "types/shadow/skill/SKILL.md"));
    assert!(!dir.path().join("types/shadow.toml").exists());
    assert!(!dir.path().join("types/shadow/package.toml").exists());
    assert_eq!(before, vault_files(dir.path()));
}

#[test]
fn a_directory_at_the_declaration_is_dest_exists() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types/shadow.toml")).expect("dir decl");
    let before = vault_files(dir.path());
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "DEST_EXISTS");
    let paths = value["error"]["details"]["paths"]
        .as_array()
        .expect("paths");
    assert!(paths.iter().any(|path| path == "types/shadow.toml"));
    assert!(!dir.path().join("types/shadow").exists());
    assert_eq!(before, vault_files(dir.path()));
}

#[test]
fn an_orphan_markdown_file_is_invalid_pack_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(dir.path().join("types/orphan.md"), "body\n").expect("orphan");
    let before = vault_files(dir.path());
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "CHECK_FAILED");
    assert_eq!(value["data"]["errors"][0]["code"], "INVALID_PACK");
    assert!(!dir.path().join("types/shadow.toml").exists());
    assert!(!dir.path().join("types/shadow").exists());
    assert_eq!(before, vault_files(dir.path()));
}

#[test]
fn a_bad_declaration_name_is_invalid_pack_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(
        dir.path().join("types/foo..bar.toml"),
        "schema_version = 1\n",
    )
    .expect("bad");
    let before = vault_files(dir.path());
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "CHECK_FAILED");
    assert_eq!(value["data"]["errors"][0]["code"], "INVALID_PACK");
    assert!(!dir.path().join("types/shadow.toml").exists());
    assert!(!dir.path().join("types/shadow").exists());
    assert_eq!(before, vault_files(dir.path()));
}

#[test]
fn b12_interrupted_add_writes_provenance() {
    let dir = tempfile::tempdir().expect("temp");
    init(dir.path());
    let declaration = shipped_declaration();
    fs::create_dir_all(dir.path().join("types")).expect("types");
    fs::write(dir.path().join("types/shadow.toml"), &declaration).expect("decl");
    copy_shipped_skill(&dir.path().join("types/shadow"));
    let before_skill = skill_files(&dir.path().join("types/shadow"));
    let output = add(dir.path(), "shadow");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["data"]["provenance"], "written");
    assert_eq!(value["data"]["changed"], true);
    let files = value["data"]["files"].as_array().expect("files");
    assert!(files
        .iter()
        .filter(|file| file["path"] != "types/shadow/package.toml")
        .all(|file| file["action"] == "unchanged"));
    assert_eq!(
        fs::read(dir.path().join("types/shadow.toml")).expect("decl"),
        declaration
    );
    assert_eq!(skill_files(&dir.path().join("types/shadow")), before_skill);
    let listed = json_value(&run(dir.path(), &["type", "list", "--json"]));
    assert_eq!(row(&listed, "shadow")["status"], "up-to-date");
}
