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

fn row<'a>(value: &'a Value, name: &str) -> &'a Value {
    value["data"]["types"]
        .as_array()
        .expect("types")
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {value}"))
}

fn install(vault: &Path, repo: &Path) -> String {
    let url = file_url(repo);
    let output = add(vault, &["type", "add", &url, "--trust", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    url
}

fn list_row(vault: &Path, remote: bool, name: &str) -> Value {
    let mut args = vec!["type", "list", "--json"];
    if remote {
        args.push("--remote");
    }
    let output = run(vault, &args);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    row(&json_value(&output), name).clone()
}

#[test]
fn remote_list_reports_newer_until_update() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    install(&vault, &repo);
    fs::write(repo.join("skill/SKILL.md"), "# Quest\n\nchanged\n").expect("edit upstream");
    commit_all(&repo, "skill");
    let new_commit = head(&repo);

    let offline = list_row(&vault, false, "quest");
    assert_eq!(offline["status"], "up-to-date");
    assert_eq!(offline["upstream"], "unknown");

    let remote = list_row(&vault, true, "quest");
    assert_eq!(remote["status"], "outdated");
    assert_eq!(remote["upstream"], "newer");

    fs::write(
        vault.join("types/quest/skill/SKILL.md"),
        "# Quest\n\nlocal\n",
    )
    .expect("local edit");
    let edited = list_row(&vault, true, "quest");
    assert_eq!(edited["status"], "edited");
    assert_eq!(edited["upstream"], "newer");
    fs::write(vault.join("types/quest/skill/SKILL.md"), "# Quest\n").expect("restore");

    let before = snapshot(&vault);
    let refused = add(&vault, &["type", "update", "quest", "--json"]);
    assert_eq!(refused.status.code(), Some(2), "{refused:?}");
    let refused = json_value(&refused);
    assert!(refused["data"].is_null());
    assert_eq!(refused["error"]["code"], "TRUST_REQUIRED");
    assert_eq!(refused["error"]["details"]["commit"], new_commit);
    assert_eq!(before, snapshot(&vault));

    let updated = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(updated.status.code(), Some(0), "{updated:?}");
    let updated = json_value(&updated);
    assert_eq!(updated["data"]["changed"], true);
    assert_eq!(updated["data"]["source"]["commit"], new_commit);
    assert_eq!(updated["data"]["previous"]["commit"], offline["commit"]);
    assert_eq!(
        fs::read(vault.join("types/quest/skill/SKILL.md")).expect("skill"),
        fs::read(repo.join("skill/SKILL.md")).expect("upstream skill")
    );
    let package = fs::read_to_string(vault.join("types/quest/package.toml")).expect("package");
    assert!(package.contains(&new_commit));
    let after = list_row(&vault, false, "quest");
    assert_eq!(after["status"], "up-to-date");
    let check = run(&vault, &["check", "--json"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
}

#[test]
fn update_refuses_local_edits_until_force() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    install(&vault, &repo);
    let skill = vault.join("types/quest/skill/SKILL.md");
    fs::write(&skill, "# Quest\n\nlocal\n").expect("edit");
    fs::write(vault.join("types/quest/skill/LOCAL.md"), "local only\n").expect("extra");
    fs::write(vault.join("types/quest/keep.txt"), "keep\n").expect("keep");
    let before = snapshot(&vault);
    let output = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let value = json_value(&output);
    assert!(value["data"].is_null());
    assert_eq!(value["error"]["code"], "LOCAL_EDITS");
    let paths = value["error"]["details"]["paths"]
        .as_array()
        .expect("paths");
    assert!(paths
        .iter()
        .any(|path| path == "types/quest/skill/SKILL.md"));
    assert!(paths
        .iter()
        .any(|path| path == "types/quest/skill/LOCAL.md"));
    assert_eq!(before, snapshot(&vault));

    fs::write(repo.join("skill/SKILL.md"), "# Quest\n\nupstream\n").expect("upstream");
    commit_all(&repo, "skill");
    let forced = add(
        &vault,
        &["type", "update", "quest", "--trust", "--force", "--json"],
    );
    assert_eq!(forced.status.code(), Some(0), "{forced:?}");
    assert_eq!(
        fs::read(vault.join("types/quest/skill/SKILL.md")).expect("skill"),
        fs::read(repo.join("skill/SKILL.md")).expect("upstream")
    );
    assert!(!vault.join("types/quest/skill/LOCAL.md").exists());
    assert_eq!(
        fs::read(vault.join("types/quest/keep.txt")).expect("keep"),
        b"keep\n"
    );
}

#[test]
fn update_removes_unedited_skill_file_and_keeps_edited_one() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    fs::write(repo.join("skill/EXTRA.md"), "extra\n").expect("extra");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    install(&vault, &repo);
    fs::remove_file(repo.join("skill/EXTRA.md")).expect("drop");
    commit_all(&repo, "drop extra");

    fs::write(vault.join("types/quest/skill/EXTRA.md"), "edited extra\n").expect("edit");
    let before = snapshot(&vault);
    let blocked = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(blocked.status.code(), Some(2), "{blocked:?}");
    assert_eq!(code(&blocked), "LOCAL_EDITS");
    assert_eq!(before, snapshot(&vault));

    fs::write(vault.join("types/quest/skill/EXTRA.md"), "extra\n").expect("restore");
    let removed = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(removed.status.code(), Some(0), "{removed:?}");
    let removed = json_value(&removed);
    assert!(removed["data"]["removed"]
        .as_array()
        .expect("removed")
        .iter()
        .any(|path| path == "types/quest/skill/EXTRA.md"));
    assert!(!vault.join("types/quest/skill/EXTRA.md").exists());
    assert!(vault.join("types/quest/skill/SKILL.md").is_file());

    fs::write(repo.join("skill/NOTES.md"), "notes\n").expect("notes");
    commit_all(&repo, "notes");
    let again = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(again.status.code(), Some(0), "{again:?}");
    fs::write(vault.join("types/quest/skill/NOTES.md"), "local notes\n").expect("edit notes");
    fs::remove_file(repo.join("skill/NOTES.md")).expect("drop notes");
    commit_all(&repo, "drop notes");
    let forced = add(
        &vault,
        &["type", "update", "quest", "--trust", "--force", "--json"],
    );
    assert_eq!(forced.status.code(), Some(0), "{forced:?}");
    assert!(!vault.join("types/quest/skill/NOTES.md").exists());
    let forced = json_value(&forced);
    assert!(forced["data"]["removed"]
        .as_array()
        .expect("removed")
        .iter()
        .any(|path| path == "types/quest/skill/NOTES.md"));
}

#[test]
fn current_package_is_unchanged_and_commit_only_rewrites_provenance() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let old = head(&repo);
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    install(&vault, &repo);
    let before = snapshot(&vault);
    let same = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(same.status.code(), Some(0), "{same:?}");
    let same = json_value(&same);
    assert_eq!(same["data"]["changed"], false);
    assert_eq!(before, snapshot(&vault));

    git_ok(&repo, &["commit", "-q", "--allow-empty", "-m", "move"]);
    let new_commit = head(&repo);
    assert_ne!(old, new_commit);
    let moved = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(moved.status.code(), Some(0), "{moved:?}");
    let moved = json_value(&moved);
    assert_eq!(moved["data"]["changed"], true);
    assert_eq!(moved["data"]["source"]["commit"], new_commit);
    assert_eq!(moved["data"]["previous"]["commit"], old);
    assert_eq!(moved["data"]["provenance"], "written");
    for file in moved["data"]["files"].as_array().expect("files") {
        let path = file["path"].as_str().unwrap_or("");
        if path.ends_with("package.toml") {
            assert_eq!(file["action"], "written");
        } else {
            assert_eq!(file["action"], "unchanged");
        }
    }
    let package = fs::read_to_string(vault.join("types/quest/package.toml")).expect("package");
    assert!(package.contains(&new_commit));
}

#[test]
fn official_update_refreshes_an_older_snapshot_and_keeps_local_edits() {
    let root = tempfile::tempdir().expect("temp");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let added = run(&vault, &["type", "add", "shadow", "--json"]);
    assert_eq!(added.status.code(), Some(0), "{added:?}");
    let skill = vault.join("types/shadow/skill/SKILL.md");
    let original = fs::read(&skill).expect("skill");
    let older = b"older skill\n";
    fs::write(&skill, older).expect("age");
    let text = fs::read_to_string(vault.join("types/shadow/package.toml")).expect("package");
    let mut provenance = mnemic_core::parse_provenance(&text).expect("parse");
    for file in &mut provenance.files {
        if file.path.ends_with("skill/SKILL.md") {
            file.sha256 = mnemic_core::sha256_hex(older);
        }
    }
    fs::write(
        vault.join("types/shadow/package.toml"),
        mnemic_core::render_provenance(&provenance),
    )
    .expect("rewrite");
    let outdated = list_row(&vault, false, "shadow");
    assert_eq!(outdated["status"], "outdated");
    let updated = run(&vault, &["type", "update", "shadow", "--json"]);
    assert_eq!(updated.status.code(), Some(0), "{updated:?}");
    let updated = json_value(&updated);
    assert_eq!(updated["data"]["changed"], true);
    assert!(updated["data"]["previous"]["mnemic_version"].is_string());
    assert_eq!(fs::read(&skill).expect("skill"), original);
    assert_eq!(list_row(&vault, true, "shadow")["status"], "up-to-date");

    fs::write(&skill, b"local skill\n").expect("edit");
    let before = snapshot(&vault);
    let blocked = run(&vault, &["type", "update", "shadow", "--json"]);
    assert_eq!(blocked.status.code(), Some(2), "{blocked:?}");
    assert_eq!(code(&blocked), "LOCAL_EDITS");
    assert_eq!(before, snapshot(&vault));
    let forced = run(&vault, &["type", "update", "shadow", "--force", "--json"]);
    assert_eq!(forced.status.code(), Some(0), "{forced:?}");
    assert_eq!(fs::read(&skill).expect("skill"), original);
    let trusted = run(&vault, &["type", "update", "shadow", "--trust", "--json"]);
    assert_eq!(trusted.status.code(), Some(0), "{trusted:?}");
    assert_eq!(json_value(&trusted)["data"]["changed"], false);
}

#[test]
fn update_not_found_distinguishes_unmanaged_and_missing() {
    let root = tempfile::tempdir().expect("temp");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    fs::create_dir_all(vault.join("types")).expect("types");
    fs::write(vault.join("types/quest.toml"), decl("one\\n")).expect("decl");
    let unmanaged = run(&vault, &["type", "update", "quest", "--json"]);
    assert_eq!(unmanaged.status.code(), Some(2), "{unmanaged:?}");
    let unmanaged = json_value(&unmanaged);
    assert_eq!(unmanaged["error"]["code"], "NOT_FOUND");
    assert_eq!(unmanaged["error"]["details"]["reason"], "unmanaged");
    assert!(unmanaged["data"].is_null());
    let missing = run(&vault, &["type", "update", "nope", "--json"]);
    assert_eq!(missing.status.code(), Some(2), "{missing:?}");
    let missing = json_value(&missing);
    assert_eq!(missing["error"]["code"], "NOT_FOUND");
    assert_eq!(missing["error"]["details"]["reason"], "not_installed");
}

#[test]
fn pinned_commit_skips_fetch_and_unreachable_update_writes_nothing() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    let other = root.path().join("other");
    fs::create_dir(&repo).expect("repo");
    fs::create_dir(&other).expect("other");
    init_repo(&repo);
    init_repo(&other);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let commit = head(&repo);
    fs::write(
        other.join("relic.toml"),
        decl("two\\n").replace("quest", "relic"),
    )
    .expect("relic");
    fs::create_dir_all(other.join("skill")).expect("skill");
    fs::write(other.join("skill/SKILL.md"), "# Relic\n").expect("skill");
    commit_all(&other, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    let pinned = format!("{}@{commit}", file_url(&repo));
    let output = add(&vault, &["type", "add", &pinned, "--trust", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    install(&vault, &other);
    fs::remove_dir_all(&repo).expect("drop repo");

    let remote = list_row(&vault, true, "quest");
    assert_eq!(remote["upstream"], "same");
    assert_eq!(remote["status"], "up-to-date");
    assert!(remote.get("message").is_none() || remote["message"].is_null());
    let relic = list_row(&vault, true, "relic");
    assert_eq!(relic["upstream"], "same");

    let before = snapshot(&vault);
    let update = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(update.status.code(), Some(0), "{update:?}");
    assert_eq!(json_value(&update)["data"]["changed"], false);
    assert_eq!(before, snapshot(&vault));

    fs::remove_dir_all(&other).expect("drop other");
    let listed = run(&vault, &["type", "list", "--remote", "--json"]);
    assert_eq!(listed.status.code(), Some(0), "{listed:?}");
    let listed = json_value(&listed);
    let relic = row(&listed, "relic");
    assert_eq!(relic["upstream"], "unknown");
    assert!(relic["message"].is_string());
    assert_eq!(row(&listed, "quest")["upstream"], "same");
    assert!(listed["data"]["types"].as_array().expect("types").len() >= 2);

    let before = snapshot(&vault);
    let failed = add(&vault, &["type", "update", "relic", "--trust", "--json"]);
    assert_eq!(failed.status.code(), Some(1), "{failed:?}");
    assert_eq!(code(&failed), "IO");
    assert!(json_value(&failed)["data"].is_null());
    assert_eq!(before, snapshot(&vault));
}

#[test]
fn update_rejects_a_folder_clash_and_a_held_lock() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    install(&vault, &repo);
    let added = run(&vault, &["type", "add", "shadow", "--json"]);
    assert_eq!(added.status.code(), Some(0), "{added:?}");
    let decl_path = repo.join("quest.toml");
    let text = fs::read_to_string(&decl_path).expect("decl");
    fs::write(&decl_path, text.replace("quests", "people")).expect("clash");
    commit_all(&repo, "clash");
    let before = snapshot(&vault);
    let clash = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(clash.status.code(), Some(2), "{clash:?}");
    let clash = json_value(&clash);
    assert_eq!(clash["error"]["code"], "INVALID_PACKAGE");
    assert!(clash["data"].is_null());
    assert_eq!(before, snapshot(&vault));

    let lock = vault.join(".mnemic/write.lock");
    let mut child = Command::new("python3")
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
    let output = run(&vault, &["type", "update", "shadow", "--json"]);
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(output.status.code(), Some(75), "{output:?}");
    assert_eq!(code(&output), "LOCK_HELD");
    assert!(json_value(&output)["data"].is_null());
}

#[test]
fn nested_skill_updates_with_and_without_force() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    fs::create_dir_all(repo.join("skill/notes")).expect("notes");
    fs::write(repo.join("skill/notes/NOTE.md"), b"note\n").expect("note");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    install(&vault, &repo);

    let same = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(same.status.code(), Some(0), "{same:?}");
    assert_eq!(json_value(&same)["ok"], true);
    assert_eq!(
        fs::read(vault.join("types/quest/skill/notes/NOTE.md")).expect("note"),
        b"note\n"
    );

    fs::write(repo.join("skill/notes/NOTE.md"), b"note changed\n").expect("upstream");
    commit_all(&repo, "note");
    let updated = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(updated.status.code(), Some(0), "{updated:?}");
    assert_eq!(json_value(&updated)["data"]["changed"], true);
    assert_eq!(
        fs::read(vault.join("types/quest/skill/notes/NOTE.md")).expect("note"),
        b"note changed\n"
    );

    fs::write(vault.join("types/quest/skill/notes/LOCAL.md"), b"local\n").expect("local");
    let blocked = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(blocked.status.code(), Some(2), "{blocked:?}");
    assert_eq!(code(&blocked), "LOCAL_EDITS");
    assert_eq!(
        fs::read(vault.join("types/quest/skill/notes/LOCAL.md")).expect("local"),
        b"local\n"
    );

    let forced = add(
        &vault,
        &["type", "update", "quest", "--trust", "--force", "--json"],
    );
    assert_eq!(forced.status.code(), Some(0), "{forced:?}");
    let forced = json_value(&forced);
    assert_eq!(forced["ok"], true);
    assert!(forced["data"]["removed"]
        .as_array()
        .expect("removed")
        .iter()
        .any(|path| path == "types/quest/skill/notes/LOCAL.md"));
    assert!(!vault.join("types/quest/skill/notes/LOCAL.md").exists());
    assert_eq!(
        fs::read(vault.join("types/quest/skill/notes/NOTE.md")).expect("note"),
        fs::read(repo.join("skill/notes/NOTE.md")).expect("upstream")
    );

    let outside = tempfile::tempdir().expect("outside");
    let marker = outside.path().join("marker.txt");
    fs::write(&marker, b"keep\n").expect("marker");
    fs::remove_dir_all(vault.join("types/quest/skill/notes")).expect("drop notes");
    std::os::unix::fs::symlink(outside.path(), vault.join("types/quest/skill/notes"))
        .expect("symlink");
    let escaped = add(
        &vault,
        &["type", "update", "quest", "--trust", "--force", "--json"],
    );
    assert_eq!(escaped.status.code(), Some(2), "{escaped:?}");
    assert_eq!(code(&escaped), "OUTSIDE_VAULT");
    assert_eq!(fs::read(&marker).expect("marker"), b"keep\n");
    assert!(!outside.path().join("NOTE.md").exists());
}

#[test]
fn update_removes_empty_skill_directories_only() {
    let root = tempfile::tempdir().expect("temp");
    let repo = root.path().join("repo");
    fs::create_dir(&repo).expect("repo");
    init_repo(&repo);
    write_package(&repo, "one\\n");
    commit_all(&repo, "init");
    let vault = root.path().join("vault");
    fs::create_dir(&vault).expect("vault");
    init_vault(&vault);
    install(&vault, &repo);
    fs::create_dir(vault.join("types/quest/skill/empty")).expect("empty");
    fs::create_dir(vault.join("types/quest/other-empty")).expect("other");
    let output = add(&vault, &["type", "update", "quest", "--trust", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let value = json_value(&output);
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["changed"], true);
    assert!(!vault.join("types/quest/skill/empty").exists());
    assert!(vault.join("types/quest/other-empty").is_dir());
    assert!(vault.join("types/quest/skill/SKILL.md").is_file());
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
