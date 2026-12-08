mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn run(dir: &Path, args: &[&str]) -> Output {
    let mut command = common::mnemic();
    command.current_dir(dir);
    command.args(args);
    command.output().expect("run mnemic")
}

fn add(dir: &Path, args: &[&str]) -> Output {
    let mut command = common::mnemic();
    command.current_dir(dir);
    command.env("MNEMIC_ALLOW_FILE_SOURCE", "1");
    command.args(args);
    command.output().expect("run mnemic")
}

fn json_value(output: &Output) -> Value {
    let stdout = String::from_utf8(output.stdout.clone()).expect("utf-8 stdout");
    serde_json::from_str(&stdout).unwrap_or_else(|err| {
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!("{err}: stdout={stdout} stderr={stderr}")
    })
}

fn code(output: &Output) -> String {
    json_value(output)["error"]["code"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

fn init_vault(dir: &Path) {
    let output = run(dir, &["init", "--json", "--as", "tester"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

fn git(repo: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .current_dir(repo)
        .args(args)
        .output()
        .expect("git")
}

fn git_ok(repo: &Path, args: &[&str]) {
    let output = git(repo, args);
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn init_repo(dir: &Path) {
    git_ok(dir, &["init", "-q"]);
    git_ok(dir, &["config", "user.name", "mnemic-test"]);
    git_ok(dir, &["config", "user.email", "mnemic-test@example.com"]);
}

fn commit_all(repo: &Path, message: &str) {
    git_ok(repo, &["add", "--", "."]);
    git_ok(repo, &["commit", "-q", "-m", message]);
}

fn head(repo: &Path) -> String {
    let output = git(repo, &["rev-parse", "HEAD"]);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout)
        .expect("utf-8")
        .trim()
        .to_string()
}

fn file_url(path: &Path) -> String {
    format!("file://{}", path.display())
}

fn decl(body: &str) -> String {
    format!(
        "schema_version = 1\nfolder = \"quests\"\ntimeline = false\ntemplate = \"{body}\"\n\n[state]\nvalues = [\"open\", \"done\"]\n\n[[field]]\nname = \"goal\"\ntype = \"string\"\nrequired = false\n"
    )
}

fn write_package(repo: &Path, body: &str) {
    fs::write(repo.join("quest.toml"), decl(body)).expect("decl");
    fs::create_dir_all(repo.join("skill")).expect("skill dir");
    fs::write(repo.join("skill/SKILL.md"), "# Quest\n").expect("skill");
}

fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out.into_iter()
        .filter(|(path, _)| path != ".mnemic/write.lock")
        .collect()
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .expect("prefix")
            .to_string_lossy()
            .replace('\\', "/");
        let kind = entry.file_type().expect("kind");
        if kind.is_dir() {
            walk(root, &path, out);
        } else if kind.is_file() {
            out.push((rel, fs::read(&path).expect("read")));
        } else {
            out.push((rel, Vec::new()));
        }
    }
}

fn write_oversize_skill(repo: &Path) {
    fs::write(repo.join("quest.toml"), decl("one\\n")).unwrap();
    fs::create_dir_all(repo.join("skill")).unwrap();
    fs::write(repo.join("skill/SKILL.md"), vec![b'a'; 256 * 1024 + 1]).unwrap();
}

fn write_non_utf8_skill(repo: &Path) {
    fs::write(repo.join("quest.toml"), decl("one\\n")).unwrap();
    fs::create_dir_all(repo.join("skill")).unwrap();
    fs::write(repo.join("skill/SKILL.md"), [0xff, 0xfe]).unwrap();
}

fn write_skill_without_index(repo: &Path) {
    fs::write(repo.join("quest.toml"), decl("one\\n")).unwrap();
    fs::create_dir_all(repo.join("skill")).unwrap();
    fs::write(repo.join("skill/NOTES.md"), "notes\n").unwrap();
}

fn executable(path: &Path) {
    let mut perms = fs::metadata(path).expect("meta").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).expect("chmod");
}

#[test]
fn b1_preview_writes_nothing() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let commit = head(&repo);
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let before = snapshot(&vault);
    let output = add(&vault, &["type", "add", &file_url(&repo), "--json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert!(value["data"].is_null());
    assert_eq!(value["error"]["code"], "TRUST_REQUIRED");
    assert_eq!(value["error"]["details"]["commit"], commit);
    assert_eq!(commit.len(), 40);
    assert!(value["error"]["details"]["files"].as_array().unwrap().len() >= 2);
    let install_as = value["error"]["details"]["install_as"].as_str().unwrap();
    assert!(install_as.contains(&commit));
    assert!(install_as.contains("--trust"));
    assert_eq!(value["error"]["details"]["name"], "quest");
    assert_eq!(value["error"]["details"]["has_skill"], true);
    assert_eq!(value["error"]["details"]["path"], "");
    assert_eq!(before, snapshot(&vault));
}

#[test]
fn b2_trust_installs_and_check_passes() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let commit = head(&repo);
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let url = file_url(&repo);
    let output = add(&vault, &["type", "add", &url, "--trust", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["source"]["kind"], "git");
    assert_eq!(value["data"]["source"]["commit"], commit);
    assert_eq!(value["data"]["source"]["url"], url);
    assert_eq!(value["data"]["source"]["path"], "");
    assert_eq!(value["data"]["has_skill"], true);
    let check = run(&vault, &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    let listed = run(&vault, &["type", "list", "--json"]);
    assert_eq!(listed.status.code(), Some(0), "{listed:?}");
    let rows = json_value(&listed)["data"]["types"]
        .as_array()
        .unwrap()
        .clone();
    let row = rows.iter().find(|row| row["name"] == "quest").unwrap();
    assert_eq!(row["status"], "up-to-date");
    assert_eq!(row["upstream"], "unknown");
    assert_eq!(row["source"]["kind"], "git");
    assert_eq!(row["commit"], commit);
    let skill = fs::read(vault.join("types/quest/skill/SKILL.md")).expect("skill");
    assert_eq!(skill, b"# Quest\n");
    let printed = run(&vault, &["skill", "quest", "--json"]);
    assert_eq!(printed.status.code(), Some(0), "{printed:?}");
    let printed = json_value(&printed);
    assert_eq!(printed["ok"], true);
    assert_eq!(printed["data"]["content"], "# Quest\n");
    assert_eq!(printed["data"]["type"], "quest");
}

#[test]
fn b3_path_selects_the_package_directory() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    let package = repo.join("pkgs/quest");
    fs::create_dir_all(&package).expect("pkg");
    init_repo(&repo);
    write_package(&package, "nested\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let output = add(
        &vault,
        &[
            "type",
            "add",
            &file_url(&repo),
            "--path",
            "pkgs/quest",
            "--trust",
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(json_value(&output)["data"]["source"]["path"], "pkgs/quest");
    assert!(vault.join("types/quest.toml").is_file());
}

#[test]
fn b4_at_ref_installs_the_tag() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "tagged\\n");
    commit_all(&repo, "v1");
    git_ok(&repo, &["tag", "v1"]);
    let tagged = String::from_utf8(git(&repo, &["rev-parse", "v1^{commit}"]).stdout)
        .unwrap()
        .trim()
        .to_string();
    write_package(&repo, "later\\n");
    commit_all(&repo, "later");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let source = format!("{}@v1", file_url(&repo));
    let output = add(&vault, &["type", "add", &source, "--trust", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["data"]["source"]["ref"], "v1");
    assert_eq!(value["data"]["source"]["commit"], tagged);
    let text = fs::read_to_string(vault.join("types/quest.toml")).unwrap();
    assert!(text.contains("tagged"));
    assert!(!text.contains("later"));
}

#[test]
fn b5_ref_flag_installs_a_branch_with_a_slash() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "main\\n");
    commit_all(&repo, "main");
    git_ok(&repo, &["checkout", "-q", "-b", "feature/x"]);
    write_package(&repo, "branch\\n");
    commit_all(&repo, "branch");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let output = add(
        &vault,
        &[
            "type",
            "add",
            &file_url(&repo),
            "--ref",
            "feature/x",
            "--trust",
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let text = fs::read_to_string(vault.join("types/quest.toml")).unwrap();
    assert!(text.contains("branch"));
    assert_eq!(json_value(&output)["data"]["source"]["ref"], "feature/x");
}

#[test]
fn b6_install_as_pins_the_previewed_commit() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "pinned\\n");
    commit_all(&repo, "first");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let preview = add(&vault, &["type", "add", &file_url(&repo), "--json"]);
    assert_eq!(code(&preview), "TRUST_REQUIRED");
    let value = json_value(&preview);
    let commit = value["error"]["details"]["commit"]
        .as_str()
        .unwrap()
        .to_string();
    let install_as = value["error"]["details"]["install_as"]
        .as_str()
        .unwrap()
        .to_string();
    write_package(&repo, "moved\\n");
    commit_all(&repo, "second");
    assert_ne!(head(&repo), commit);
    let mut parts = install_as.split_whitespace();
    assert_eq!(parts.next(), Some("mnemic"));
    let args: Vec<&str> = parts.collect();
    let mut with_json = args.clone();
    with_json.push("--json");
    let output = add(&vault, &with_json);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(json_value(&output)["data"]["source"]["commit"], commit);
    let text = fs::read_to_string(vault.join("types/quest.toml")).unwrap();
    assert!(text.contains("pinned"));
    assert!(!text.contains("moved"));
}

#[test]
fn b7_missing_ref_is_not_found() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let before = snapshot(&vault);
    let source = format!("{}@nope", file_url(&repo));
    let output = add(&vault, &["type", "add", &source, "--trust", "--json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "NOT_FOUND");
    assert_eq!(value["error"]["details"]["reason"], "no_ref");
    assert!(value["data"].is_null());
    assert_eq!(before, snapshot(&vault));
}

#[test]
fn b8_skill_symlink_is_invalid_package() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    fs::write(repo.join("quest.toml"), decl("one\\n")).unwrap();
    fs::create_dir_all(repo.join("skill")).unwrap();
    fs::write(repo.join("skill/target.md"), "target\n").unwrap();
    std::os::unix::fs::symlink("target.md", repo.join("skill/SKILL.md")).unwrap();
    commit_all(&repo, "link");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let before = snapshot(&vault);
    let output = add(
        &vault,
        &["type", "add", &file_url(&repo), "--trust", "--json"],
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "INVALID_PACKAGE");
    let reason = value["error"]["details"]["reason"].as_str().unwrap();
    assert!(reason.contains("skill/SKILL.md"), "{reason}");
    assert_eq!(before, snapshot(&vault));
}

#[test]
fn b9_two_declarations_or_none() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    fs::write(repo.join("a.toml"), decl("a\\n")).unwrap();
    fs::write(repo.join("b.toml"), decl("b\\n")).unwrap();
    commit_all(&repo, "two");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let before = snapshot(&vault);
    let output = add(
        &vault,
        &["type", "add", &file_url(&repo), "--trust", "--json"],
    );
    assert_eq!(code(&output), "INVALID_PACKAGE", "{output:?}");
    assert_eq!(before, snapshot(&vault));

    let empty = root.path().join("empty");
    fs::create_dir(&empty).unwrap();
    init_repo(&empty);
    fs::write(empty.join("README.md"), "no type\n").unwrap();
    commit_all(&empty, "none");
    let output = add(
        &vault,
        &["type", "add", &file_url(&empty), "--trust", "--json"],
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(json_value(&output)["error"]["code"], "NOT_FOUND");
    assert_eq!(
        json_value(&output)["error"]["details"]["reason"],
        "no_package"
    );
    assert_eq!(before, snapshot(&vault));
}

#[test]
fn b10_skill_limits_refuse_the_package() {
    let cases: [fn(&Path); 3] = [
        write_oversize_skill,
        write_non_utf8_skill,
        write_skill_without_index,
    ];
    for (index, write) in cases.into_iter().enumerate() {
        let root = tempfile::tempdir().expect("temp");
        let repo = root.path().join("repo");
        fs::create_dir(&repo).unwrap();
        init_repo(&repo);
        write(&repo);
        commit_all(&repo, "bad");
        let vault = root.path().join("vault");
        fs::create_dir(&vault).unwrap();
        init_vault(&vault);
        let before = snapshot(&vault);
        let output = add(
            &vault,
            &["type", "add", &file_url(&repo), "--trust", "--json"],
        );
        assert_eq!(code(&output), "INVALID_PACKAGE", "case {index}: {output:?}");
        assert_eq!(before, snapshot(&vault), "case {index}");
    }
}

#[test]
fn b11_parent_path_is_usage() {
    let vault = tempfile::tempdir().expect("temp");
    init_vault(vault.path());
    let before = snapshot(vault.path());
    let output = add(
        vault.path(),
        &[
            "type",
            "add",
            "https://example.com/r.git",
            "--path",
            "../x",
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(code(&output), "USAGE");
    assert_eq!(before, snapshot(vault.path()));
}

#[test]
fn b12_ext_and_git_schemes_are_usage_and_do_not_run() {
    let root = tempfile::tempdir().expect("temp");
    let marker = root.path().join("ran");
    let script = root.path().join("evil.sh");
    fs::write(&script, format!("#!/bin/sh\ntouch {}\n", marker.display())).unwrap();
    executable(&script);
    let vault = root.path().join("vault");
    fs::create_dir(&vault).unwrap();
    init_vault(&vault);
    let source = format!("ext::{}", script.display());
    let output = add(&vault, &["type", "add", &source, "--trust", "--json"]);
    assert_eq!(code(&output), "USAGE", "{output:?}");
    assert!(!marker.exists());
    let output = add(
        &vault,
        &["type", "add", "git://127.0.0.1/r.git", "--trust", "--json"],
    );
    assert_eq!(code(&output), "USAGE", "{output:?}");
    assert!(!marker.exists());
}

#[test]
fn b13_password_is_usage_and_is_not_stored() {
    let sources = [
        "https://user:secret@host/r.git",
        "https://user:secret@example.com",
        "https://user:secret@example.com%2Forg%2Fr.git",
        "ssh://user:secret@example.com",
    ];
    for source in sources {
        let vault = tempfile::tempdir().expect("temp");
        init_vault(vault.path());
        let output = add(vault.path(), &["type", "add", source, "--json"]);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !stdout.contains("secret") && !stderr.contains("secret"),
            "password leaked"
        );
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(code(&output), "USAGE");
        for (_, bytes) in snapshot(vault.path()) {
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.contains("secret"));
        }
    }
}

#[test]
fn b14_missing_git_is_io() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).unwrap();
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).unwrap();
    init_vault(&vault);
    let empty = root.path().join("bin");
    fs::create_dir(&empty).unwrap();
    let mut command = common::mnemic();
    command.current_dir(&vault);
    command.env("MNEMIC_ALLOW_FILE_SOURCE", "1");
    command.env("PATH", &empty);
    command.args(["type", "add", &file_url(&repo), "--trust", "--json"]);
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(code(&output), "IO");
}

#[test]
fn b15_equal_declaration_is_adopted() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).unwrap();
    init_repo(&repo);
    let body = decl("adopt\\n");
    fs::write(repo.join("quest.toml"), &body).unwrap();
    fs::create_dir_all(repo.join("skill")).unwrap();
    fs::write(repo.join("skill/SKILL.md"), "# Quest\n").unwrap();
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).unwrap();
    init_vault(&vault);
    fs::create_dir_all(vault.join("types")).unwrap();
    fs::write(vault.join("types/quest.toml"), &body).unwrap();
    let output = add(
        &vault,
        &["type", "add", &file_url(&repo), "--trust", "--json"],
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["data"]["adopted"], true);
    let files = value["data"]["files"].as_array().unwrap();
    let declaration = files
        .iter()
        .find(|file| file["path"] == "types/quest.toml")
        .unwrap();
    assert_eq!(declaration["action"], "unchanged");
    assert!(vault.join("types/quest/package.toml").is_file());
}

#[test]
fn b16_other_source_is_dest_exists() {
    let root = tempfile::tempdir().expect("temp");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).unwrap();
    init_vault(&vault);
    let official = run(&vault, &["type", "add", "shadow", "--json"]);
    assert_eq!(official.status.code(), Some(0), "{official:?}");
    let before = snapshot(&vault);
    let repo = root.path().join("repo");
    fs::create_dir(&repo).unwrap();
    init_repo(&repo);
    let contrib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contrib/types/shadow");
    fs::copy(contrib.join("shadow.toml"), repo.join("shadow.toml")).unwrap();
    copy_tree(&contrib.join("skill"), &repo.join("skill"));
    commit_all(&repo, "shadow");
    let output = add(
        &vault,
        &["type", "add", &file_url(&repo), "--trust", "--json"],
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["error"]["code"], "DEST_EXISTS");
    let paths = value["error"]["details"]["paths"].as_array().unwrap();
    assert!(paths.iter().any(|path| path == "types/shadow/package.toml"));
    assert_eq!(before, snapshot(&vault));
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &dest);
        } else if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}

#[test]
fn b17_both_ref_forms_are_usage() {
    let vault = tempfile::tempdir().expect("temp");
    init_vault(vault.path());
    let output = add(
        vault.path(),
        &[
            "type",
            "add",
            "https://example.com/r.git@v1",
            "--ref",
            "v1",
            "--json",
        ],
    );
    assert_eq!(code(&output), "USAGE", "{output:?}");
}

#[test]
fn b18_checkout_hook_does_not_run() {
    let root = tempfile::tempdir().expect("temp");
    let marker = root.path().join("hook-ran");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).unwrap();
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let hook = repo.join(".git/hooks/post-checkout");
    fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", marker.display())).unwrap();
    executable(&hook);
    let vault = root.path().join("vault");
    fs::create_dir(&vault).unwrap();
    init_vault(&vault);
    let output = add(
        &vault,
        &["type", "add", &file_url(&repo), "--trust", "--json"],
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!marker.exists());
    assert!(vault.join("types/quest.toml").is_file());
}

#[test]
fn b19_leading_dash_is_usage() {
    let vault = tempfile::tempdir().expect("temp");
    init_vault(vault.path());
    let output = add(vault.path(), &["type", "add", "-u", "--json"]);
    assert_eq!(code(&output), "USAGE", "{output:?}");
    let output = add(
        vault.path(),
        &["type", "add", "--upload-pack=evil", "--json"],
    );
    assert_eq!(code(&output), "USAGE", "{output:?}");
    let output = add(
        vault.path(),
        &[
            "type",
            "add",
            "--ref",
            "--upload-pack=evil",
            "https://example.com/r.git",
            "--json",
        ],
    );
    assert_eq!(code(&output), "USAGE", "{output:?}");
}

#[test]
fn b20_scheme_less_and_http_are_usage() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("x");
    fs::create_dir(&repo).unwrap();
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).unwrap();
    init_vault(&vault);
    let before = snapshot(&vault);
    for source in [
        repo.to_string_lossy().to_string(),
        "./x".to_string(),
        "http://example.org/r.git".to_string(),
    ] {
        let output = add(&vault, &["type", "add", &source, "--json"]);
        assert_eq!(code(&output), "USAGE", "{source}: {output:?}");
    }
    assert_eq!(before, snapshot(&vault));
}

#[test]
fn b21_https_ssh_and_scp_are_accepted() {
    let vault = tempfile::tempdir().expect("temp");
    init_vault(vault.path());
    for source in [
        "https://127.0.0.1:9/r.git",
        "ssh://git@127.0.0.1:9/r.git",
        "git@127.0.0.1:repo.git",
    ] {
        let output = add(vault.path(), &["type", "add", source, "--json"]);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert_eq!(code(&output), "IO", "{source}");
    }
}

#[test]
fn b22_file_url_without_the_hook_is_usage() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).unwrap();
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).unwrap();
    init_vault(&vault);
    let output = run(&vault, &["type", "add", &file_url(&repo), "--json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(code(&output), "USAGE");
}

#[test]
fn install_as_quotes_a_semicolon_in_the_file_url() {
    let root = tempfile::tempdir().expect("temp");
    let marker = root.path().join("payload-ran");
    let repo = root.path().join(format!("pkg;touch {}", marker.display()));
    fs::create_dir_all(&repo).unwrap();
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).unwrap();
    init_vault(&vault);
    let output = add(&vault, &["type", "add", &file_url(&repo), "--json"]);
    assert_eq!(code(&output), "TRUST_REQUIRED", "{output:?}");
    let install_as = json_value(&output)["error"]["details"]["install_as"]
        .as_str()
        .unwrap()
        .to_string();
    let words = posix_words(&install_as);
    assert!(
        words
            .iter()
            .any(|word| word.contains(';') && word.contains("pkg")),
        "{words:?}"
    );
    assert!(!marker.exists());
    let bin = assert_cmd::cargo::cargo_bin("mnemic");
    let command = install_as.replacen("mnemic", &posix_quote(&bin.to_string_lossy()), 1);
    let status = Command::new("sh")
        .arg("-c")
        .arg(&command)
        .current_dir(&vault)
        .env("MNEMIC_ALLOW_FILE_SOURCE", "1")
        .env("XDG_CONFIG_HOME", common::config_home())
        .env_remove("HOME")
        .status()
        .expect("shell");
    assert!(status.success(), "{command}");
    assert!(!marker.exists());
    assert!(vault.join("types/quest.toml").is_file());
}

fn posix_quote(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}

fn posix_words(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut chars = input.chars().peekable();
    let mut in_word = false;
    let mut quote = false;
    while let Some(ch) = chars.next() {
        if quote {
            if ch == '\'' {
                quote = false;
            } else {
                word.push(ch);
                in_word = true;
            }
            continue;
        }
        if ch == '\'' {
            quote = true;
            in_word = true;
            continue;
        }
        if ch == '\\' {
            if let Some(next) = chars.next() {
                word.push(next);
                in_word = true;
            }
            continue;
        }
        if ch.is_whitespace() {
            if in_word {
                out.push(std::mem::take(&mut word));
                in_word = false;
            }
            continue;
        }
        word.push(ch);
        in_word = true;
    }
    if in_word {
        out.push(word);
    }
    out
}
