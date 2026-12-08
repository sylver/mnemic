#![cfg(unix)]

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

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn json_value(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("json stdout")
}

fn init_vault() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp");
    let output = run(dir.path(), &["init", "--as", "me", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    dir
}

fn assert_io(output: &Output) {
    assert_eq!(output.status.code(), Some(1), "{}", stderr(output));
    let body = json_value(output);
    assert_eq!(body["error"]["code"], "IO");
    assert!(body["data"].is_null());
}

fn assert_lock_diagnostics(vault: &Path) {
    let text = fs::read_to_string(vault.join(".mnemic/write.lock")).expect("lock");
    let mut lines = text.lines();
    let pid: u32 = lines
        .next()
        .and_then(|line| line.trim().parse().ok())
        .expect("pid");
    assert!(pid > 0, "{text}");
    let since: u64 = lines
        .next()
        .and_then(|line| line.trim().parse().ok())
        .expect("timestamp");
    assert!(since > 0, "{text}");
}

fn plant_lock(vault: &Path, target: &Path) {
    let lock = vault.join(".mnemic/write.lock");
    let _ = fs::remove_file(&lock);
    symlink(target, &lock).expect("symlink write.lock");
}

#[test]
fn b1_write_commands_succeed_and_lock_holds_pid_and_timestamp() {
    let dir = init_vault();
    assert_lock_diagnostics(dir.path());

    let created = run(
        dir.path(),
        &["new", "decision", "Ship the lock", "--as", "me", "--json"],
    );
    assert_eq!(created.status.code(), Some(0), "{}", stderr(&created));
    assert_lock_diagnostics(dir.path());

    let set = run(
        dir.path(),
        &[
            "set",
            "decisions/ship-the-lock.md",
            "--field",
            "date=2026-12-08",
            "--json",
        ],
    );
    assert_eq!(set.status.code(), Some(0), "{}", stderr(&set));
    assert_lock_diagnostics(dir.path());

    let log = run(
        dir.path(),
        &[
            "log",
            "decisions/ship-the-lock.md",
            "2026-12-08 | test | noted",
            "--json",
        ],
    );
    assert_eq!(log.status.code(), Some(0), "{}", stderr(&log));
    assert_lock_diagnostics(dir.path());

    let moved = run(
        dir.path(),
        &[
            "mv",
            "decisions/ship-the-lock.md",
            "decisions/choice.md",
            "--json",
        ],
    );
    assert_eq!(moved.status.code(), Some(0), "{}", stderr(&moved));
    assert_lock_diagnostics(dir.path());

    let fixed = run(dir.path(), &["check", "--fix", "--json"]);
    assert_eq!(fixed.status.code(), Some(0), "{}", stderr(&fixed));
    assert_lock_diagnostics(dir.path());
}

#[test]
fn b2_new_set_and_init_leave_an_existing_lock_target_unchanged() {
    let dir = init_vault();
    let person = run(
        dir.path(),
        &["new", "person", "Ada", "--as", "me", "--json"],
    );
    assert_eq!(person.status.code(), Some(0), "{}", stderr(&person));
    let victim = dir.path().join("victim.txt");
    fs::write(&victim, b"precious").unwrap();
    plant_lock(dir.path(), &victim);

    let created = run(dir.path(), &["new", "note", "t", "--as", "me", "--json"]);
    assert_io(&created);
    assert_eq!(fs::read(&victim).unwrap(), b"precious");
    assert!(!dir.path().join("inbox/t.md").exists());

    let set = run(
        dir.path(),
        &["set", "people/ada.md", "--field", "email=a@b.c", "--json"],
    );
    assert_io(&set);
    assert_eq!(fs::read(&victim).unwrap(), b"precious");

    let fresh = tempfile::tempdir().expect("temp");
    fs::create_dir_all(fresh.path().join(".mnemic")).unwrap();
    let init_victim = fresh.path().join("victim.txt");
    fs::write(&init_victim, b"precious").unwrap();
    symlink(&init_victim, fresh.path().join(".mnemic/write.lock")).expect("symlink");
    let init = run(fresh.path(), &["init", "--as", "me", "--json"]);
    assert_io(&init);
    assert_eq!(fs::read(&init_victim).unwrap(), b"precious");
}

#[test]
fn b3_new_set_and_init_do_not_create_a_missing_lock_target() {
    let dir = init_vault();
    let person = run(
        dir.path(),
        &["new", "person", "Ada", "--as", "me", "--json"],
    );
    assert_eq!(person.status.code(), Some(0), "{}", stderr(&person));
    let missing = dir.path().join("missing-target.txt");
    plant_lock(dir.path(), &missing);

    let created = run(dir.path(), &["new", "note", "t", "--as", "me", "--json"]);
    assert_io(&created);
    assert!(!missing.exists());
    assert!(!dir.path().join("inbox/t.md").exists());

    let set = run(
        dir.path(),
        &["set", "people/ada.md", "--field", "email=a@b.c", "--json"],
    );
    assert_io(&set);
    assert!(!missing.exists());

    let fresh = tempfile::tempdir().expect("temp");
    fs::create_dir_all(fresh.path().join(".mnemic")).unwrap();
    let init_missing = fresh.path().join("missing-target.txt");
    symlink(&init_missing, fresh.path().join(".mnemic/write.lock")).expect("symlink");
    let init = run(fresh.path(), &["init", "--as", "me", "--json"]);
    assert_io(&init);
    assert!(!init_missing.exists());
}

#[test]
fn b4_new_set_and_init_do_not_create_a_lock_through_a_symlinked_mnemic() {
    let dir = init_vault();
    let outside = tempfile::tempdir().expect("outside");
    let person = run(
        dir.path(),
        &["new", "person", "Ada", "--as", "me", "--json"],
    );
    assert_eq!(person.status.code(), Some(0), "{}", stderr(&person));
    fs::remove_dir_all(dir.path().join(".mnemic")).unwrap();
    symlink(outside.path(), dir.path().join(".mnemic")).expect("symlink .mnemic");

    let created = run(dir.path(), &["new", "note", "t", "--as", "me", "--json"]);
    assert_io(&created);
    assert!(!outside.path().join("write.lock").exists());
    assert!(!dir.path().join("inbox/t.md").exists());

    let set = run(
        dir.path(),
        &["set", "people/ada.md", "--field", "email=a@b.c", "--json"],
    );
    assert_io(&set);
    assert!(!outside.path().join("write.lock").exists());

    let fresh = tempfile::tempdir().expect("temp");
    let init_outside = tempfile::tempdir().expect("outside");
    symlink(init_outside.path(), fresh.path().join(".mnemic")).expect("symlink");
    let init = run(fresh.path(), &["init", "--as", "me", "--json"]);
    assert_io(&init);
    assert!(!init_outside.path().join("write.lock").exists());
}
