//! Read a git package without checking out a work tree.
//!
//! Every user-controlled value is passed after `--end-of-options`. The process
//! environment is cleared and then set to the four git variables this command
//! allows, plus `PATH`. Nothing here runs `clone`, `checkout`, `switch`, or `pull`.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

const SKILL_BLOB_MAX: u64 = 1024 * 1024;

pub struct Fetched {
    pub commit: String,
    pub entries: Vec<FetchedEntry>,
}

pub struct FetchedEntry {
    pub path: String,
    pub body: FetchedBody,
}

pub enum FetchedBody {
    File(Vec<u8>),
    NotAFile,
}

pub enum FetchError {
    NotInstalled,
    NoRef { stderr: String },
    Failed { stderr: String },
}

pub fn fetch_package(
    url: &str,
    git_ref: &str,
    subpath: &str,
    vault: &Path,
) -> Result<Fetched, FetchError> {
    let dir = temp_dir(vault)?;
    let _guard = TempDir(dir.clone());
    run(&mut git(&dir, &["init", "--quiet"]))?;
    let fetch = run(&mut git(
        &dir,
        &fetch_args(url, git_ref)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    ))?;
    if !fetch.status.success() {
        let stderr = redact(&String::from_utf8_lossy(&fetch.stderr));
        if is_missing_ref(&stderr) {
            return Err(FetchError::NoRef { stderr });
        }
        return Err(FetchError::Failed { stderr });
    }
    let parsed = run(&mut git(
        &dir,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            "FETCH_HEAD^{commit}",
        ],
    ))?;
    if !parsed.status.success() {
        return Err(FetchError::Failed {
            stderr: redact(&String::from_utf8_lossy(&parsed.stderr)),
        });
    }
    let commit = String::from_utf8_lossy(&parsed.stdout)
        .trim()
        .to_ascii_lowercase();
    if !is_commit(&commit) {
        return Err(FetchError::Failed {
            stderr: "git rev-parse did not return a commit".to_string(),
        });
    }
    let mut list_args = vec![
        "ls-tree".to_string(),
        "-r".to_string(),
        "-z".to_string(),
        "--end-of-options".to_string(),
        commit.clone(),
    ];
    if !subpath.is_empty() {
        list_args.push("--".to_string());
        list_args.push(subpath.to_string());
    }
    let listed = run(&mut git(
        &dir,
        &list_args.iter().map(String::as_str).collect::<Vec<_>>(),
    ))?;
    if !listed.status.success() {
        return Err(FetchError::Failed {
            stderr: redact(&String::from_utf8_lossy(&listed.stderr)),
        });
    }
    let entries = read_entries(&dir, subpath, &listed.stdout)?;
    Ok(Fetched { commit, entries })
}

fn fetch_args(url: &str, git_ref: &str) -> Vec<String> {
    [
        "fetch",
        "--depth",
        "1",
        "--no-recurse-submodules",
        "--end-of-options",
        url,
        git_ref,
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

fn read_entries(dir: &Path, subpath: &str, stdout: &[u8]) -> Result<Vec<FetchedEntry>, FetchError> {
    let mut entries = Vec::new();
    for record in stdout.split(|byte| *byte == 0) {
        if record.is_empty() {
            continue;
        }
        let record = String::from_utf8_lossy(record);
        let Some((meta, full_path)) = record.split_once('\t') else {
            continue;
        };
        let mut parts = meta.split(' ');
        let Some(mode) = parts.next() else { continue };
        let Some(kind) = parts.next() else { continue };
        let Some(oid) = parts.next() else { continue };
        let Some(path) = strip_subpath(full_path, subpath) else {
            continue;
        };
        if path.is_empty() || !keep_entry(path) {
            continue;
        }
        let body = if kind == "blob" && (mode == "100644" || mode == "100755") {
            FetchedBody::File(read_blob(dir, oid, path)?)
        } else {
            FetchedBody::NotAFile
        };
        entries.push(FetchedEntry {
            path: path.to_string(),
            body,
        });
    }
    Ok(entries)
}

fn keep_entry(path: &str) -> bool {
    if path.ends_with(".toml") && !path.contains('/') {
        return true;
    }
    path == "skill" || path.starts_with("skill/")
}

fn strip_subpath<'a>(full: &'a str, subpath: &str) -> Option<&'a str> {
    if subpath.is_empty() {
        return Some(full);
    }
    let rest = full.strip_prefix(subpath)?;
    rest.strip_prefix('/')
}

fn read_blob(dir: &Path, oid: &str, path: &str) -> Result<Vec<u8>, FetchError> {
    let sized = run(&mut git(dir, &["cat-file", "-s", "--end-of-options", oid]))?;
    if !sized.status.success() {
        return Err(FetchError::Failed {
            stderr: redact(&String::from_utf8_lossy(&sized.stderr)),
        });
    }
    let size: u64 = String::from_utf8_lossy(&sized.stdout)
        .trim()
        .parse()
        .map_err(|_| FetchError::Failed {
            stderr: format!("{path}: git cat-file did not return a size"),
        })?;
    if size > SKILL_BLOB_MAX {
        return Err(FetchError::Failed {
            stderr: format!("{path}: file is {size} bytes; the limit is {SKILL_BLOB_MAX}"),
        });
    }
    let blob = run(&mut git(
        dir,
        &["cat-file", "blob", "--end-of-options", oid],
    ))?;
    if !blob.status.success() {
        return Err(FetchError::Failed {
            stderr: redact(&String::from_utf8_lossy(&blob.stderr)),
        });
    }
    Ok(blob.stdout)
}

fn git(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command.env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    command.env("GIT_TERMINAL_PROMPT", "0");
    command.env("GIT_ALLOW_PROTOCOL", "https:ssh:file");
    command.env("GIT_CONFIG_NOSYSTEM", "1");
    command.env("GIT_CONFIG_GLOBAL", "/dev/null");
    command.current_dir(dir);
    command.args(args);
    command
}

fn run(command: &mut Command) -> Result<Output, FetchError> {
    match command.output() {
        Ok(output) => Ok(output),
        Err(err) if err.kind() == ErrorKind::NotFound => Err(FetchError::NotInstalled),
        Err(err) => Err(FetchError::Failed {
            stderr: err.to_string(),
        }),
    }
}

fn is_missing_ref(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    lower.contains("couldn't find remote ref")
        || lower.contains("could not find remote ref")
        || lower.contains("unable to find")
        || lower.contains("not our ref")
        || (lower.contains("remote branch") && lower.contains("not found"))
}

fn is_commit(value: &str) -> bool {
    value.len() == 40
        && value
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase())
}

pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find("://") {
        out.push_str(&rest[..index + 3]);
        rest = &rest[index + 3..];
        let end = rest
            .find(|ch: char| ch == '/' || ch.is_whitespace())
            .unwrap_or(rest.len());
        let authority = &rest[..end];
        if let Some((userinfo, host)) = authority.rsplit_once('@') {
            if userinfo.contains(':') {
                out.push_str(host);
                rest = &rest[end..];
                continue;
            }
        } else if let Some((left, right)) = authority.rsplit_once(':') {
            // `scheme://user:secret` has no host. A numeric suffix is a port.
            if !left.is_empty() && !right.is_empty() && !right.chars().all(|ch| ch.is_ascii_digit())
            {
                rest = &rest[end..];
                continue;
            }
        }
        out.push_str(authority);
        rest = &rest[end..];
    }
    out.push_str(rest);
    if out.len() > 4096 {
        out.truncate(4096);
    }
    out
}

fn temp_dir(vault: &Path) -> Result<PathBuf, FetchError> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let parent = temp_parent(vault);
    if is_inside(&parent, vault) {
        return Err(FetchError::Failed {
            stderr: "temporary directory is inside the vault".to_string(),
        });
    }
    let dir = parent.join(format!("mnemic-git-{}-{nanos}", std::process::id()));
    std::fs::create_dir(&dir).map_err(|err| FetchError::Failed {
        stderr: err.to_string(),
    })?;
    Ok(dir)
}

/// `TMPDIR` inside the vault would put the fetch repository in the vault.
/// Fall back to `/tmp` when the resolved temp directory is inside `vault`.
fn temp_parent(vault: &Path) -> PathBuf {
    let resolved = std::env::temp_dir();
    if !is_inside(&resolved, vault) {
        return resolved;
    }
    PathBuf::from("/tmp")
}

fn is_inside(path: &Path, root: &Path) -> bool {
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    let Ok(root) = root.canonicalize() else {
        return false;
    };
    path.starts_with(&root)
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    #[test]
    fn user_values_follow_end_of_options() {
        let args = fetch_args("-u", "--upload-pack=evil");
        let pos = args
            .iter()
            .position(|arg| arg == "--end-of-options")
            .expect("terminator");
        assert_eq!(args[pos + 1], "-u");
        assert_eq!(args[pos + 2], "--upload-pack=evil");
        assert!(!args[..pos].iter().any(|arg| arg.starts_with("-u")));
    }

    #[test]
    fn redact_drops_userinfo_passwords() {
        let text = "fatal: https://user:secret@host/r.git denied";
        let redacted = redact(text);
        assert!(!redacted.contains("secret"));
        assert!(redacted.contains("https://host/r.git"));
        let bare = redact("fatal: https://user:secret");
        assert!(!bare.contains("secret"));
        assert!(bare.contains("https://"));
        let port = redact("fatal: https://example.com:443/r.git");
        assert!(port.contains("example.com:443"));
    }

    #[test]
    fn git_command_sets_the_required_environment() {
        let dir = std::env::temp_dir();
        let command = git(&dir, &["--version"]);
        let vars: Vec<(OsString, Option<OsString>)> = command
            .get_envs()
            .map(|(key, value)| (key.to_os_string(), value.map(|v| v.to_os_string())))
            .collect();
        let get = |name: &str| {
            vars.iter()
                .find(|(key, _)| key == name)
                .and_then(|(_, value)| value.clone())
        };
        assert_eq!(get("GIT_TERMINAL_PROMPT").unwrap(), "0");
        assert_eq!(get("GIT_ALLOW_PROTOCOL").unwrap(), "https:ssh:file");
        assert_eq!(get("GIT_CONFIG_NOSYSTEM").unwrap(), "1");
        assert_eq!(get("GIT_CONFIG_GLOBAL").unwrap(), "/dev/null");
        assert!(get("HOME").is_none());
        assert!(get("GIT_DIR").is_none());
    }

    #[test]
    fn temp_parent_leaves_the_vault_when_tmpdir_is_inside_it() {
        let vault = tempfile::tempdir().expect("vault");
        let previous = std::env::var_os("TMPDIR");
        std::env::set_var("TMPDIR", vault.path());
        let parent = temp_parent(vault.path());
        match previous {
            Some(value) => std::env::set_var("TMPDIR", value),
            None => std::env::remove_var("TMPDIR"),
        }
        assert!(!is_inside(&parent, vault.path()));
    }
}
