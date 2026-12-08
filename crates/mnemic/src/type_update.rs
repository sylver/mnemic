//! `type update <name>`: refresh one installed type from its recorded source.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use serde::Serialize;
use serde_json::{json, Value};

use crate::git_fetch::{self, FetchedBody};
use crate::type_git;
use mnemic_core::{
    exit_code, fatal_envelope, fatal_envelope_with, findings_envelope, EnvelopeCode, Installed,
    PackageBody, PackageEntry, Provenance, ProvenanceSource, UpdateError,
};

pub fn update(
    name: String,
    force: bool,
    trust: bool,
    json_output: bool,
    vault: Option<PathBuf>,
) -> ExitCode {
    let root = match crate::open_command(vault.as_deref(), true, json_output) {
        Ok(vault) => vault.root,
        Err(code) => return code,
    };
    let installed = match mnemic_core::read_installed(&root, &name) {
        Ok(installed) => installed,
        Err(err) => return update_failure(json_output, err),
    };
    let recorded = match installed {
        Installed::Managed(recorded) => recorded,
        Installed::Unmanaged => {
            return not_found(
                json_output,
                "unmanaged",
                &format!("{name} has no package.toml. Run type add to adopt it."),
            )
        }
        Installed::NotInstalled => {
            return not_found(
                json_output,
                "not_installed",
                &format!("type {name} is not installed"),
            )
        }
    };

    match &recorded.source {
        ProvenanceSource::Official { .. } => {
            let Some(package) = mnemic::embedded::PACKAGES
                .iter()
                .find(|package| package.name == name)
            else {
                return update_failure(
                    json_output,
                    UpdateError::InvalidPackage {
                        name: name.clone(),
                        reason: "official type is not in this binary".to_string(),
                    },
                );
            };
            let entries: Vec<PackageEntry<'_>> = package
                .files
                .iter()
                .map(|file| PackageEntry {
                    path: file.path,
                    body: PackageBody::File(file.bytes),
                })
                .collect();
            let package = match mnemic_core::read_package(&entries) {
                Ok(package) => package,
                Err(err) => {
                    return update_failure(
                        json_output,
                        UpdateError::InvalidPackage {
                            name: name.clone(),
                            reason: err.to_string(),
                        },
                    )
                }
            };
            apply(json_output, &root, &name, Some(&package), None, force)
        }
        ProvenanceSource::Git {
            url, path, git_ref, ..
        } => {
            if mnemic_core::pinned_git_ref(git_ref.as_deref()) && !force {
                if !trust {
                    return pinned_trust(json_output, &root, &recorded);
                }
                return apply(json_output, &root, &name, None, None, false);
            }
            let fetch_ref = git_ref.clone().unwrap_or_else(|| "HEAD".to_string());
            let fetched = match git_fetch::fetch_package(url, &fetch_ref, path, &root) {
                Ok(fetched) => fetched,
                Err(err) => return type_git::fetch_error(json_output, err),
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
                    return update_failure(
                        json_output,
                        UpdateError::InvalidPackage {
                            name: name.clone(),
                            reason: err.to_string(),
                        },
                    )
                }
            };
            let source = ProvenanceSource::Git {
                url: url.clone(),
                path: path.clone(),
                git_ref: git_ref.clone(),
                commit: fetched.commit.clone(),
            };
            if !trust {
                let files: Vec<(String, usize)> = package
                    .files
                    .iter()
                    .map(|file| (file.path.to_string(), file.bytes.len()))
                    .collect();
                let has_skill = package
                    .files
                    .iter()
                    .any(|file| file.path.starts_with("skill/"));
                return type_git::trust_required(
                    json_output,
                    &package.name,
                    has_skill,
                    &files,
                    &source,
                );
            }
            apply(
                json_output,
                &root,
                &name,
                Some(&package),
                Some(fetched.commit.as_str()),
                force,
            )
        }
    }
}

fn pinned_trust(json_output: bool, root: &std::path::Path, recorded: &Provenance) -> ExitCode {
    let files = match mnemic_core::recorded_lengths(root, recorded) {
        Ok(files) => files,
        Err(err) => return update_failure(json_output, err),
    };
    let has_skill = recorded
        .files
        .iter()
        .any(|file| file.path.contains("/skill/"));
    type_git::trust_required(
        json_output,
        &recorded.name,
        has_skill,
        &files,
        &recorded.source,
    )
}

fn apply(
    json_output: bool,
    root: &std::path::Path,
    name: &str,
    package: Option<&mnemic_core::Package<'_>>,
    new_commit: Option<&str>,
    force: bool,
) -> ExitCode {
    match mnemic_core::update_type(
        root,
        name,
        package,
        new_commit,
        force,
        mnemic_core::write::DEFAULT_LOCK_TIMEOUT,
    ) {
        Ok(report) => emit_update(json_output, &report),
        Err(err) => update_failure(json_output, err),
    }
}

fn emit_update(json_output: bool, report: &mnemic_core::UpdateSuccess) -> ExitCode {
    if json_output {
        let envelope = UpdateEnvelope {
            ok: true,
            data: Some(report),
            error: None,
        };
        match serde_json::to_string_pretty(&envelope) {
            Ok(text) => println!("{text}"),
            Err(err) => {
                eprintln!("{err}");
                return ExitCode::from(1);
            }
        }
    } else if report.changed {
        println!("{} changed", report.name);
    } else {
        println!("{} unchanged", report.name);
    }
    ExitCode::SUCCESS
}

#[derive(Serialize)]
struct UpdateEnvelope<'a> {
    ok: bool,
    data: Option<&'a mnemic_core::UpdateSuccess>,
    error: Option<Value>,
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

fn update_failure(json_output: bool, err: UpdateError) -> ExitCode {
    match err {
        UpdateError::NotInstalled(name) => not_found(
            json_output,
            "not_installed",
            &format!("type {name} is not installed"),
        ),
        UpdateError::Unmanaged { name } => not_found(
            json_output,
            "unmanaged",
            &format!("{name} has no package.toml. Run type add to adopt it."),
        ),
        UpdateError::LocalEdits { paths, changes } => {
            let mut details = BTreeMap::new();
            details.insert(
                "paths".to_string(),
                Value::Array(paths.into_iter().map(|path| json!(path)).collect()),
            );
            let changes = changes
                .into_iter()
                .map(|change| json!({ "path": change.path, "change": change.change }))
                .collect();
            details.insert("changes".to_string(), Value::Array(changes));
            crate::emit(
                json_output,
                fatal_envelope_with(
                    EnvelopeCode::LocalEdits,
                    "local edits would be overwritten",
                    details,
                ),
                exit_code(EnvelopeCode::LocalEdits),
            )
        }
        UpdateError::InvalidPackage { name, reason } => {
            let mut details = BTreeMap::new();
            details.insert("name".to_string(), json!(name.clone()));
            details.insert("reason".to_string(), json!(reason.clone()));
            crate::emit(
                json_output,
                fatal_envelope_with(
                    EnvelopeCode::InvalidPackage,
                    format!("updating {name} would make the pack invalid: {reason}"),
                    details,
                ),
                exit_code(EnvelopeCode::InvalidPackage),
            )
        }
        UpdateError::OutsideVault(message) => crate::emit(
            json_output,
            fatal_envelope(EnvelopeCode::OutsideVault, message),
            exit_code(EnvelopeCode::OutsideVault),
        ),
        UpdateError::LockHeld { pid, since } => crate::emit(
            json_output,
            fatal_envelope(
                EnvelopeCode::LockHeld,
                format!(
                    "lock held by pid {pid} since {}",
                    since
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|duration| duration.as_secs())
                        .unwrap_or(0)
                ),
            ),
            exit_code(EnvelopeCode::LockHeld),
        ),
        UpdateError::Io(message) => crate::emit(
            json_output,
            fatal_envelope(EnvelopeCode::Io, message),
            exit_code(EnvelopeCode::Io),
        ),
        UpdateError::Pack(err) => {
            let envelope = findings_envelope(
                vec![mnemic_core::invalid_pack_finding(&err)],
                Vec::new(),
                BTreeMap::new(),
            );
            crate::emit(json_output, envelope, exit_code(EnvelopeCode::CheckFailed))
        }
    }
}
