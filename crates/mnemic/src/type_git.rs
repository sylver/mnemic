//! `type add` for a git source: fetch, validate, then the trust gate or install.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{json, Value};

use crate::git_fetch::{self, FetchError, FetchedBody};
use crate::type_source::GitSource;
use mnemic_core::{
    exit_code, fatal_envelope, fatal_envelope_with, findings_envelope, AddError, EnvelopeCode,
    PackageBody, PackageEntry, ProvenanceSource,
};

/// Fill `upstream` for git rows. One fetch failure stays on that row.
pub fn apply_remote(root: &std::path::Path, rows: &mut [mnemic_core::TypeRow]) {
    for row in rows.iter_mut() {
        let Some(mnemic_core::RowSource::Git { url, path, git_ref }) = row.source.clone() else {
            continue;
        };
        if row.status == mnemic_core::TypeStatus::Invalid {
            continue;
        }
        if mnemic_core::pinned_git_ref(git_ref.as_deref()) {
            row.upstream = Some(mnemic_core::Upstream::Same);
            continue;
        }
        let fetch_ref = git_ref.clone().unwrap_or_else(|| "HEAD".to_string());
        let fetched = match git_fetch::fetch_package(&url, &fetch_ref, &path, root) {
            Ok(fetched) => fetched,
            Err(err) => {
                row.upstream = Some(mnemic_core::Upstream::Unknown);
                row.message = Some(remote_message(err));
                continue;
            }
        };
        let entries: Vec<PackageEntry<'_>> = fetched
            .entries
            .iter()
            .map(|entry| PackageEntry {
                path: entry.path.as_str(),
                body: match &entry.body {
                    FetchedBody::File(bytes) => PackageBody::File(bytes),
                    FetchedBody::NotAFile => PackageBody::NotAFile,
                },
            })
            .collect();
        let package = match mnemic_core::read_package(&entries) {
            Ok(package) => package,
            Err(err) => {
                row.upstream = Some(mnemic_core::Upstream::Unknown);
                row.message = Some(err.to_string());
                continue;
            }
        };
        let recorded = match mnemic_core::read_installed(root, &row.name) {
            Ok(mnemic_core::Installed::Managed(recorded)) => recorded,
            Ok(_) => {
                row.upstream = Some(mnemic_core::Upstream::Unknown);
                row.message = Some(format!("{} has no package.toml", row.name));
                continue;
            }
            Err(err) => {
                row.upstream = Some(mnemic_core::Upstream::Unknown);
                row.message = Some(err.to_string());
                continue;
            }
        };
        if mnemic_core::git_matches_recorded(&row.name, &recorded.files, &package) {
            row.upstream = Some(mnemic_core::Upstream::Same);
            if row.status == mnemic_core::TypeStatus::Outdated {
                row.status = mnemic_core::TypeStatus::UpToDate;
            }
        } else {
            row.upstream = Some(mnemic_core::Upstream::Newer);
            if row.status == mnemic_core::TypeStatus::UpToDate {
                row.status = mnemic_core::TypeStatus::Outdated;
            }
        }
    }
}

fn remote_message(err: FetchError) -> String {
    match err {
        FetchError::NotInstalled => "git is not on PATH".to_string(),
        FetchError::NoRef { stderr } | FetchError::Failed { stderr } => {
            if stderr.is_empty() {
                "git fetch failed".to_string()
            } else {
                stderr
            }
        }
    }
}

pub fn add_git(source: GitSource, json_output: bool, vault: Option<PathBuf>) -> ExitCode {
    let root = match crate::open_command(vault.as_deref(), true, json_output) {
        Ok(vault) => vault.root,
        Err(code) => return code,
    };
    let requested_ref = source.git_ref.clone();
    let fetch_ref = requested_ref.clone().unwrap_or_else(|| "HEAD".to_string());
    let fetched = match git_fetch::fetch_package(&source.url, &fetch_ref, &source.path, &root) {
        Ok(fetched) => fetched,
        Err(err) => return fetch_error(json_output, err),
    };
    let entries: Vec<PackageEntry<'_>> = fetched
        .entries
        .iter()
        .map(|entry| PackageEntry {
            path: entry.path.as_str(),
            body: match &entry.body {
                FetchedBody::File(bytes) => PackageBody::File(bytes),
                FetchedBody::NotAFile => PackageBody::NotAFile,
            },
        })
        .collect();
    let package = match mnemic_core::read_package(&entries) {
        Ok(package) => package,
        Err(err) => {
            if missing_declaration(&err) {
                return not_found(json_output, "no_package", "package path has no declaration");
            }
            return invalid_package(json_output, "package", &err.to_string());
        }
    };
    let declaration = package
        .files
        .iter()
        .find(|file| file.path == format!("{}.toml", package.name));
    let Some(declaration) = declaration else {
        return not_found(json_output, "no_package", "package path has no declaration");
    };
    let declaration_text = match std::str::from_utf8(declaration.bytes) {
        Ok(text) => text,
        Err(_) => {
            return invalid_package(
                json_output,
                &package.name,
                &format!("{}.toml is not UTF-8", package.name),
            );
        }
    };
    if let Err(err) = pack_would_load(&root, &package.name, declaration_text) {
        return add_failure(json_output, err);
    }
    let provenance = ProvenanceSource::Git {
        url: source.url.clone(),
        path: source.path.clone(),
        git_ref: requested_ref.clone(),
        commit: fetched.commit.clone(),
    };
    if !source.trust {
        let files: Vec<(String, usize)> = package
            .files
            .iter()
            .map(|file| (file.path.to_string(), file.bytes.len()))
            .collect();
        let has_skill = package
            .files
            .iter()
            .any(|file| file.path.starts_with("skill/"));
        return trust_required(json_output, &package.name, has_skill, &files, &provenance);
    }
    match mnemic_core::add_package(
        &root,
        &package,
        &provenance,
        mnemic_core::write::DEFAULT_LOCK_TIMEOUT,
    ) {
        Ok(report) => crate::emit_add(json_output, &report),
        Err(err) => add_failure(json_output, err),
    }
}

fn pack_would_load(vault: &std::path::Path, name: &str, declaration: &str) -> Result<(), AddError> {
    let current = mnemic_core::resolve_pack(vault)?;
    let addition =
        mnemic_core::load_pack([(name, declaration)]).map_err(|err| AddError::InvalidPackage {
            name: name.to_string(),
            reason: err.to_string(),
        })?;
    current
        .overlay(addition)
        .map_err(|err| AddError::InvalidPackage {
            name: name.to_string(),
            reason: err.to_string(),
        })?;
    Ok(())
}

fn missing_declaration(err: &mnemic_core::PackageError) -> bool {
    let text = err.to_string();
    text.starts_with(".:") && text.contains("exactly one top-level")
}

pub(crate) fn trust_required(
    json_output: bool,
    name: &str,
    has_skill: bool,
    files: &[(String, usize)],
    source: &ProvenanceSource,
) -> ExitCode {
    let ProvenanceSource::Git {
        url,
        path,
        git_ref,
        commit,
    } = source
    else {
        return crate::emit(
            json_output,
            fatal_envelope(EnvelopeCode::Io, "git source was not a git source"),
            exit_code(EnvelopeCode::Io),
        );
    };
    let files: Vec<Value> = files
        .iter()
        .map(|(path, bytes)| {
            json!({
                "path": path,
                "bytes": bytes,
            })
        })
        .collect();
    let mut details = BTreeMap::new();
    details.insert("url".to_string(), json!(url));
    details.insert("ref".to_string(), json!(git_ref));
    details.insert("commit".to_string(), json!(commit));
    details.insert("path".to_string(), json!(path));
    details.insert("name".to_string(), json!(name));
    details.insert("has_skill".to_string(), json!(has_skill));
    details.insert("files".to_string(), Value::Array(files));
    details.insert(
        "install_as".to_string(),
        json!(install_as(url, commit, path)),
    );
    crate::emit(
        json_output,
        fatal_envelope_with(
            EnvelopeCode::TrustRequired,
            format!("refusing to install {name} from {commit} without --trust"),
            details,
        ),
        exit_code(EnvelopeCode::TrustRequired),
    )
}

fn install_as(url: &str, commit: &str, path: &str) -> String {
    let mut command = format!(
        "mnemic type add {}",
        shell_quote(&format!("{url}@{commit}"))
    );
    if !path.is_empty() {
        command.push_str(" --path ");
        command.push_str(&shell_quote(path));
    }
    command.push_str(" --trust");
    command
}

/// POSIX single quotes for a shell word that is not a safe token.
fn shell_quote(arg: &str) -> String {
    if arg.chars().all(|ch| {
        ch.is_ascii_alphanumeric()
            || matches!(
                ch,
                '-' | '_' | '.' | '/' | ':' | '@' | '%' | '+' | '=' | ','
            )
    }) {
        return arg.to_string();
    }
    let mut out = String::from("'");
    for ch in arg.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

pub(crate) fn fetch_error(json_output: bool, err: FetchError) -> ExitCode {
    match err {
        FetchError::NotInstalled => crate::emit(
            json_output,
            fatal_envelope(EnvelopeCode::Io, "git is not on PATH"),
            exit_code(EnvelopeCode::Io),
        ),
        FetchError::NoRef { stderr } => {
            let mut details = BTreeMap::new();
            details.insert("reason".to_string(), json!("no_ref"));
            details.insert("stderr".to_string(), json!(stderr));
            crate::emit(
                json_output,
                fatal_envelope_with(EnvelopeCode::NotFound, "git ref was not found", details),
                exit_code(EnvelopeCode::NotFound),
            )
        }
        FetchError::Failed { stderr } => {
            let mut details = BTreeMap::new();
            details.insert("stderr".to_string(), json!(stderr));
            crate::emit(
                json_output,
                fatal_envelope_with(EnvelopeCode::Io, "git fetch failed", details),
                exit_code(EnvelopeCode::Io),
            )
        }
    }
}

fn not_found(json_output: bool, reason: &str, message: &str) -> ExitCode {
    let mut details = BTreeMap::new();
    details.insert("reason".to_string(), json!(reason));
    crate::emit(
        json_output,
        fatal_envelope_with(EnvelopeCode::NotFound, message, details),
        exit_code(EnvelopeCode::NotFound),
    )
}

fn invalid_package(json_output: bool, name: &str, reason: &str) -> ExitCode {
    add_failure(
        json_output,
        AddError::InvalidPackage {
            name: name.to_string(),
            reason: reason.to_string(),
        },
    )
}

fn add_failure(json_output: bool, err: AddError) -> ExitCode {
    match err {
        AddError::Pack(pack_err) => {
            let envelope = findings_envelope(
                vec![mnemic_core::invalid_pack_finding(&pack_err)],
                Vec::new(),
                BTreeMap::new(),
            );
            crate::emit(json_output, envelope, exit_code(EnvelopeCode::CheckFailed))
        }
        other => {
            let (code, message, details) = crate::fatal_from_add(other);
            let envelope = if details.is_empty() {
                fatal_envelope(code, message)
            } else {
                fatal_envelope_with(code, message, details)
            };
            crate::emit(json_output, envelope, exit_code(code))
        }
    }
}
