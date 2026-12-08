use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;
use thiserror::Error;

use crate::write::{with_write_lock, DEFAULT_LOCK_TIMEOUT};
use crate::{core_pack, parse_vault_config, Error as CoreError, VaultError};

const GITIGNORE_LINE: &[u8] = b".mnemic/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitRequest<'a> {
    pub target: &'a Path,
    pub actor: Option<&'a str>,
    pub readme_template: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitReport {
    pub vault: PathBuf,
    pub created: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct InitSuccess {
    pub ok: bool,
    pub data: InitData,
    pub error: Option<crate::ErrorObject>,
}

#[derive(Debug, Serialize)]
pub struct InitData {
    pub vault: String,
    pub created: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Debug, Error)]
pub enum InitError {
    #[error("{0}")]
    Usage(String),
    #[error("{0}")]
    Io(String),
    #[error("lock held by pid {pid} since {}", since_secs(.since))]
    LockHeld { pid: u32, since: SystemTime },
    #[error("target is inside a vault at {}", .0.display())]
    NestedVault(PathBuf),
    #[error("vault schema_version {found} is newer than this CLI ({supported})")]
    Unsupported { found: i64, supported: u32 },
    #[error("{0}")]
    BadConfig(String),
}

fn since_secs(since: &SystemTime) -> u64 {
    since
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

enum Step {
    Done(InitReport),
    Failed(InitError),
}

pub fn init_vault(request: InitRequest<'_>) -> Result<InitReport, InitError> {
    if let Some(actor) = request.actor {
        quote_toml(actor)?;
    }
    let target = prepare_target(request.target)?;
    if let Some(parent) = enclosing_vault(&target)? {
        return Err(InitError::NestedVault(parent));
    }
    classify_config(&target.join("mnemic.toml"))?;

    let template = request.readme_template.to_string();
    let toml_body = toml_bytes(request.actor)?;
    let folders = type_folders()?;
    // Refuse a symlink append before the lock, which creates `.mnemic/`.
    plan_gitignore(&target.join(".gitignore"))?;
    refuse_symlinked_folders(&target, &folders)?;
    let step = with_write_lock(&target, DEFAULT_LOCK_TIMEOUT, |txn| {
        if let Err(err) = classify_config(&target.join("mnemic.toml")) {
            return Ok(Step::Failed(err));
        }
        let gitignore = match plan_gitignore(&target.join(".gitignore")) {
            Ok(plan) => plan,
            Err(err) => return Ok(Step::Failed(err)),
        };
        if let Err(err) = refuse_symlinked_folders(&target, &folders) {
            return Ok(Step::Failed(err));
        }
        let mut created = Vec::new();
        let mut skipped = Vec::new();
        let toml_path = target.join("mnemic.toml");
        if path_present(&toml_path)? {
            skipped.push("mnemic.toml".to_string());
        } else {
            txn.atomic_write(&toml_path, &toml_body)?;
            created.push("mnemic.toml".to_string());
        }
        write_if_absent(
            txn,
            &target.join("README.md"),
            template.as_bytes(),
            "README.md",
            &mut created,
            &mut skipped,
        )?;
        apply_gitignore(
            txn,
            &target.join(".gitignore"),
            gitignore,
            &mut created,
            &mut skipped,
        )?;
        for folder in &folders {
            let dir = target.join(folder);
            if let Err(err) = refuse_symlinked_folder(&dir, folder) {
                return Ok(Step::Failed(err));
            }
            fs::create_dir_all(&dir)?;
            let keep = dir.join(".gitkeep");
            let rel = format!("{folder}/.gitkeep");
            if path_present(&keep)? {
                skipped.push(rel);
                continue;
            }
            if directory_has_entries(&dir)? {
                continue;
            }
            txn.atomic_write(&keep, b"")?;
            created.push(rel);
        }
        created.sort();
        skipped.sort();
        Ok(Step::Done(InitReport {
            vault: target.clone(),
            created,
            skipped,
        }))
    })
    .map_err(write_to_init)?;
    match step {
        Step::Done(report) => Ok(report),
        Step::Failed(err) => Err(err),
    }
}

fn prepare_target(target: &Path) -> Result<PathBuf, InitError> {
    if target.exists() {
        if !target.is_dir() {
            return Err(InitError::Usage(format!(
                "{} is not a directory",
                target.display()
            )));
        }
        return fs::canonicalize(target).map_err(io_err);
    }
    if let Some(parent) = enclosing_vault_for_missing(target)? {
        return Err(InitError::NestedVault(parent));
    }
    fs::create_dir(target).map_err(io_err)?;
    fs::canonicalize(target).map_err(io_err)
}

fn enclosing_vault(target: &Path) -> Result<Option<PathBuf>, InitError> {
    let mut cursor = target.parent().map(Path::to_path_buf);
    while let Some(dir) = cursor {
        if dir.join("mnemic.toml").is_file() {
            return Ok(Some(dir));
        }
        cursor = dir.parent().map(Path::to_path_buf);
    }
    Ok(None)
}

fn enclosing_vault_for_missing(target: &Path) -> Result<Option<PathBuf>, InitError> {
    let mut cursor = target.to_path_buf();
    while !cursor.exists() {
        if !cursor.pop() {
            return Ok(None);
        }
    }
    let existing = fs::canonicalize(&cursor).map_err(io_err)?;
    if existing.join("mnemic.toml").is_file() {
        return Ok(Some(existing));
    }
    enclosing_vault(&existing)
}

fn classify_config(path: &Path) -> Result<(), InitError> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(io_err(err)),
    };
    if !meta.file_type().is_file() {
        return Err(InitError::Io(
            "refusing to replace non-regular mnemic.toml".to_string(),
        ));
    }
    let text = fs::read_to_string(path).map_err(io_err)?;
    match parse_vault_config(&text) {
        Ok(_) => Ok(()),
        Err(VaultError::BadConfig(message)) => Err(InitError::BadConfig(message)),
        Err(VaultError::Unsupported { found, supported }) => {
            Err(InitError::Unsupported { found, supported })
        }
        Err(VaultError::NotFound) => Ok(()),
        Err(VaultError::Io(message)) => Err(InitError::Io(message)),
    }
}

fn toml_bytes(actor: Option<&str>) -> Result<Vec<u8>, InitError> {
    let mut text = String::from("schema_version = 1\n");
    if let Some(actor) = actor {
        text.push_str("actor = ");
        text.push_str(&quote_toml(actor)?);
        text.push('\n');
    }
    Ok(text.into_bytes())
}

fn quote_toml(value: &str) -> Result<String, InitError> {
    if value.is_empty() || value.chars().any(|c| matches!(c, '\n' | '\r' | '\0')) {
        return Err(InitError::Usage(
            "actor must be a single-line non-empty string".to_string(),
        ));
    }
    let mut out = String::from("\"");
    for ch in value.chars() {
        if ch == '\\' || ch == '"' {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    Ok(out)
}

fn path_present(path: &Path) -> Result<bool, CoreError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err.into()),
    }
}

fn write_if_absent(
    txn: &crate::write::WriteTxn,
    path: &Path,
    bytes: &[u8],
    rel: &str,
    created: &mut Vec<String>,
    skipped: &mut Vec<String>,
) -> Result<(), CoreError> {
    if path_present(path)? {
        skipped.push(rel.to_string());
        return Ok(());
    }
    txn.atomic_write(path, bytes)?;
    created.push(rel.to_string());
    Ok(())
}

enum GitignorePlan {
    Create,
    Skip,
    Append(Vec<u8>),
}

fn refuse_symlinked_folders(target: &Path, folders: &[String]) -> Result<(), InitError> {
    for folder in folders {
        refuse_symlinked_folder(&target.join(folder), folder)?;
    }
    Ok(())
}

fn refuse_symlinked_folder(dir: &Path, folder: &str) -> Result<(), InitError> {
    match fs::symlink_metadata(dir) {
        Ok(meta) if meta.file_type().is_symlink() => Err(InitError::Io(format!(
            "refusing to write through symlinked {folder}"
        ))),
        Ok(_) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(io_err(err)),
    }
}

fn plan_gitignore(path: &Path) -> Result<GitignorePlan, InitError> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(GitignorePlan::Create);
        }
        Err(err) => return Err(io_err(err)),
    };
    if meta.file_type().is_symlink() {
        return match fs::read(path) {
            Ok(bytes) if gitignore_has_line(&bytes) => Ok(GitignorePlan::Skip),
            _ => Err(InitError::Io(
                "refusing to append to symlinked .gitignore".to_string(),
            )),
        };
    }
    let bytes = fs::read(path).map_err(io_err)?;
    if gitignore_has_line(&bytes) {
        return Ok(GitignorePlan::Skip);
    }
    Ok(GitignorePlan::Append(with_mnemic_line(bytes)))
}

fn apply_gitignore(
    txn: &crate::write::WriteTxn,
    path: &Path,
    plan: GitignorePlan,
    created: &mut Vec<String>,
    skipped: &mut Vec<String>,
) -> Result<(), CoreError> {
    match plan {
        GitignorePlan::Skip => skipped.push(".gitignore".to_string()),
        GitignorePlan::Create => {
            txn.atomic_write(path, b".mnemic/\n")?;
            created.push(".gitignore".to_string());
        }
        GitignorePlan::Append(bytes) => {
            txn.atomic_write(path, &bytes)?;
            created.push(".gitignore".to_string());
        }
    }
    Ok(())
}

fn with_mnemic_line(mut bytes: Vec<u8>) -> Vec<u8> {
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(b".mnemic/\n");
    bytes
}

fn gitignore_has_line(bytes: &[u8]) -> bool {
    bytes.split(|byte| *byte == b'\n').any(|line| {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        trim_ascii(line) == GITIGNORE_LINE
    })
}

fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map(|index| index + 1)
        .unwrap_or(start);
    &bytes[start..end]
}

fn directory_has_entries(path: &Path) -> Result<bool, CoreError> {
    Ok(fs::read_dir(path)?.next().is_some())
}

fn type_folders() -> Result<Vec<String>, InitError> {
    let pack = core_pack().map_err(|err| InitError::Io(err.to_string()))?;
    let mut folders = Vec::new();
    for name in pack.names() {
        let Some(def) = pack.get(name) else {
            continue;
        };
        for folder in &def.folders {
            if !folders.contains(folder) {
                folders.push(folder.clone());
            }
        }
    }
    folders.sort();
    Ok(folders)
}

fn io_err(err: std::io::Error) -> InitError {
    InitError::Io(err.to_string())
}

fn write_to_init(err: CoreError) -> InitError {
    match err {
        CoreError::LockHeld { pid, since } => InitError::LockHeld { pid, since },
        CoreError::Io(err) => InitError::Io(err.to_string()),
        CoreError::Empty(label) => InitError::Io(format!("{label} is empty")),
    }
}
