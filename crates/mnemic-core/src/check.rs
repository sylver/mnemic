use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::DateTime;
use serde_json::Value;

use crate::contract::{Finding, FindingCode};
use crate::frontmatter::{self, FrontmatterError, ParsedNote};
use crate::pack::{self, EntryRules, Pack, PackError, TypeDef};
use crate::ulid::is_ulid;
use crate::vault::Vault;

const REQUIRED: &[&str] = &[
    "id",
    "type",
    "schema_version",
    "title",
    "created",
    "updated",
    "created_by",
    "status",
];

const STATUSES: &[&str] = &["active", "archived", "superseded"];

#[derive(Debug, PartialEq, Eq)]
pub enum CheckFatal {
    Usage(String),
    Io(String),
    Outside(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct CheckReport {
    pub findings: Vec<Finding>,
    pub details: BTreeMap<String, Value>,
}

pub fn check_path(vault: &Vault, path: &Path) -> Result<CheckReport, CheckFatal> {
    let (root, _) = match crate::vault::canonicalize_within(&vault.root, path) {
        Ok(confined) => confined,
        Err(crate::vault::ConfineError::Outside(message)) => {
            return Err(CheckFatal::Outside(message))
        }
        Err(crate::vault::ConfineError::Io(message)) => return Err(CheckFatal::Io(message)),
    };
    let pack = match pack::resolve_pack(&root) {
        Ok(pack) => pack,
        Err(err) => {
            return Ok(CheckReport {
                findings: vec![invalid_pack_finding(&err)],
                details: BTreeMap::new(),
            });
        }
    };
    let rules = EntryRules::from_pack(&pack);
    let (root, start, notes, data_files) = match locate_files(&root, path, &rules) {
        Ok(located) => located,
        Err(LocateError::Outside(message)) => return Err(CheckFatal::Outside(message)),
        Err(LocateError::Io(message)) => return Err(CheckFatal::Io(message)),
    };
    let mut findings = Vec::new();
    let mut data_text = Vec::new();
    for (file, embed_data) in notes
        .into_iter()
        .map(|file| (file, false))
        .chain(data_files.into_iter().map(|file| (file, true)))
    {
        let rel = rel_path(&root, &file);
        if !regular_file_inside(&root, &file) {
            continue;
        }
        let text = fs::read(&file).map_err(|err| CheckFatal::Io(err.to_string()))?;
        let source = match String::from_utf8(text) {
            Ok(source) => source,
            Err(_) if embed_data => continue,
            Err(_) => {
                findings.push(finding(
                    FindingCode::BadFrontmatter,
                    "note is not UTF-8",
                    rel,
                ));
                continue;
            }
        };
        if embed_data {
            data_text.push((rel, source));
            continue;
        }
        match frontmatter::parse_note(&source) {
            Ok(note) => {
                let mut note_findings = core_findings(&note, rel.clone());
                note_findings.extend(type_findings(&note, &rel, &pack));
                findings.extend(note_findings);
            }
            Err(err) => findings.push(frontmatter_finding(err, rel)),
        }
    }
    let index = crate::index::index_vault(&root)?;
    let scope = if start == root {
        String::new()
    } else {
        rel_path(&root, &start)
    };
    let scope_is_file = start.is_file();
    let (extra, _) = index.vault_findings(&pack, &scope, scope_is_file);
    findings.extend(extra);
    for (rel, source) in &data_text {
        findings.extend(index.data_embed_findings(rel, source, &scope, scope_is_file));
    }
    let details = crate::index::candidate_details(&findings);
    Ok(CheckReport { findings, details })
}

fn core_findings(note: &ParsedNote, path: String) -> Vec<Finding> {
    let mut findings = Vec::new();
    for field in REQUIRED {
        if !note.values.contains_key(*field) {
            findings.push(finding(
                FindingCode::MissingField,
                format!("missing {field}"),
                path.clone(),
            ));
        }
    }
    if let Some(id) = note.values.get("id").and_then(Value::as_str) {
        if !is_ulid(id) {
            findings.push(finding(
                FindingCode::BadId,
                "id must be a 26-character ULID",
                path.clone(),
            ));
        }
    } else if note.values.contains_key("id") {
        findings.push(finding(
            FindingCode::BadId,
            "id must be a 26-character ULID",
            path.clone(),
        ));
    }
    if let Some(value) = note.values.get("type") {
        if value.as_str().map(str::is_empty).unwrap_or(true) {
            findings.push(finding(
                FindingCode::BadFrontmatter,
                "type must be a non-empty string",
                path.clone(),
            ));
        }
    }
    if let Some(value) = note.values.get("title") {
        if value.as_str().map(str::is_empty).unwrap_or(true) {
            findings.push(finding(
                FindingCode::BadFrontmatter,
                "title must be a non-empty string",
                path.clone(),
            ));
        }
    }
    if let Some(value) = note.values.get("schema_version") {
        match value.as_i64() {
            Some(version) if version >= 1 => {}
            _ => findings.push(finding(
                FindingCode::BadFrontmatter,
                "schema_version must be an integer greater than or equal to 1",
                path.clone(),
            )),
        }
    }
    for field in ["created", "updated"] {
        if let Some(value) = note.values.get(field) {
            if !is_rfc3339(value) {
                findings.push(finding(
                    FindingCode::BadFrontmatter,
                    format!("{field} must be an RFC 3339 datetime with an offset"),
                    path.clone(),
                ));
            }
        }
    }
    if let Some(value) = note.values.get("created_by") {
        if value.as_str().map(str::is_empty).unwrap_or(true) {
            findings.push(finding(
                FindingCode::BadFrontmatter,
                "created_by must be a non-empty actor name or bot id",
                path.clone(),
            ));
        }
    }
    if let Some(value) = note.values.get("status") {
        let ok = value
            .as_str()
            .is_some_and(|status| STATUSES.contains(&status));
        if !ok {
            findings.push(finding(
                FindingCode::BadFrontmatter,
                "status must be active, archived, or superseded",
                path.clone(),
            ));
        }
    }
    findings
}

fn type_findings(note: &ParsedNote, path: &str, pack: &Pack) -> Vec<Finding> {
    let Some(type_name) = note.values.get("type").and_then(Value::as_str) else {
        return Vec::new();
    };
    if type_name.is_empty() {
        return Vec::new();
    }
    let Some(def) = pack.get(type_name) else {
        return vec![finding(
            FindingCode::UnknownType,
            format!("unknown type {type_name}"),
            path.to_string(),
        )];
    };
    let mut findings = Vec::new();
    if let Some(version) = note.values.get("schema_version").and_then(Value::as_i64) {
        if version > i64::try_from(def.schema_version).unwrap_or(i64::MAX) {
            findings.push(finding(
                FindingCode::SchemaVersionAhead,
                format!(
                    "schema_version {version} is ahead of {type_name} {}",
                    def.schema_version
                ),
                path.to_string(),
            ));
        }
    }
    findings.extend(required_type_fields(note, path, def));
    if let Some(message) = contact_alias(note) {
        findings.push(finding(
            FindingCode::AliasContact,
            message,
            path.to_string(),
        ));
    }
    findings
}

fn required_type_fields(note: &ParsedNote, path: &str, def: &TypeDef) -> Vec<Finding> {
    let mut findings = Vec::new();
    if def.name == "source" {
        let path_ok = present_string(note, "path");
        let url_ok = present_string(note, "url");
        if !path_ok && !url_ok {
            findings.push(finding(
                FindingCode::MissingField,
                "missing path or url",
                path.to_string(),
            ));
        }
    }
    for field in &def.fields {
        if field.required && !note.values.contains_key(&field.name) {
            findings.push(finding(
                FindingCode::MissingField,
                format!("missing {}", field.name),
                path.to_string(),
            ));
        }
    }
    findings
}

fn present_string(note: &ParsedNote, key: &str) -> bool {
    note.values
        .get(key)
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty())
}

fn contact_alias(note: &ParsedNote) -> Option<String> {
    let values = match note.values.get("aliases")? {
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect::<Vec<_>>(),
        Value::String(text) => vec![text.clone()],
        _ => return None,
    };
    values.into_iter().find_map(|alias| {
        if is_email(&alias) {
            Some(format!("alias {alias} is an email"))
        } else if is_phone(&alias) {
            Some(format!("alias {alias} is a phone number"))
        } else {
            None
        }
    })
}

fn is_email(value: &str) -> bool {
    let (local, domain) = match value.split_once('@') {
        Some(parts) => parts,
        None => return false,
    };
    !local.is_empty()
        && !domain.is_empty()
        && !local.contains(char::is_whitespace)
        && !domain.contains(char::is_whitespace)
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && value.split('@').nth(2).is_none()
}

fn is_phone(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    if value.contains('+') && !value.starts_with('+') {
        return false;
    }
    if !value
        .chars()
        .all(|ch| ch.is_ascii_digit() || matches!(ch, '+' | '-' | ' ' | '(' | ')' | '.'))
    {
        return false;
    }
    let digits = value.chars().filter(|ch| ch.is_ascii_digit()).count();
    if !(7..=15).contains(&digits) {
        return false;
    }
    let separators: Vec<char> = value
        .chars()
        .filter(|ch| !ch.is_ascii_digit() && *ch != '+')
        .collect();
    value.starts_with('+') || separators.iter().any(|ch| *ch != '.')
}

pub fn invalid_pack_finding(err: &PackError) -> Finding {
    finding(
        FindingCode::InvalidPack,
        err.to_string(),
        "pack".to_string(),
    )
}

fn is_rfc3339(value: &Value) -> bool {
    value
        .as_str()
        .and_then(|text| DateTime::parse_from_rfc3339(text).ok())
        .is_some()
}

fn frontmatter_finding(err: FrontmatterError, path: String) -> Finding {
    finding(FindingCode::BadFrontmatter, err.to_string(), path)
}

fn finding(code: FindingCode, message: impl Into<String>, path: String) -> Finding {
    Finding {
        code,
        message: message.into(),
        path,
        link: None,
        matches: None,
    }
}

pub fn is_note(vault_root: &Path, path: &Path, rules: &EntryRules) -> bool {
    let Ok(rel) = path.strip_prefix(vault_root) else {
        return false;
    };
    let Some(name) = rel.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if !name.ends_with(".md") || name == "README.md" || name == "AGENTS.md" {
        return false;
    }
    if rel
        .components()
        .next()
        .is_some_and(|component| component.as_os_str() == "types")
    {
        return false;
    }
    if rel.components().any(|component| {
        component
            .as_os_str()
            .to_str()
            .is_some_and(|text| text.starts_with('.'))
    }) {
        return false;
    }
    if rel.starts_with(Path::new("sources").join("raw")) {
        return false;
    }
    let rel = rel.to_string_lossy().replace('\\', "/");
    rules.entry_note(&rel).unwrap_or(true)
}

pub(crate) enum LocateError {
    Outside(String),
    Io(String),
}

/// Note files under `path`, using [`collect_notes`] for directories.
/// The start path is confined with `canonicalize_within` before the walk.
pub(crate) fn locate_notes(
    vault_root: &Path,
    path: &Path,
    rules: &EntryRules,
) -> Result<(PathBuf, PathBuf, Vec<PathBuf>), LocateError> {
    let (root, start, notes, _) = locate_files(vault_root, path, rules)?;
    Ok((root, start, notes))
}

fn locate_files(
    vault_root: &Path,
    path: &Path,
    rules: &EntryRules,
) -> Result<(PathBuf, PathBuf, Vec<PathBuf>, Vec<PathBuf>), LocateError> {
    let (root, start) = match crate::vault::canonicalize_within(vault_root, path) {
        Ok(confined) => confined,
        Err(crate::vault::ConfineError::Outside(message)) => {
            return Err(LocateError::Outside(message));
        }
        Err(crate::vault::ConfineError::Io(message)) => return Err(LocateError::Io(message)),
    };
    let mut notes = Vec::new();
    let mut data = Vec::new();
    if start.is_file() {
        if is_note(&root, &start, rules) {
            notes.push(start.clone());
        } else if regular_file_inside(&root, &start)
            && rules.embed_data_file(&rel_path(&root, &start))
        {
            data.push(start.clone());
        }
    } else {
        collect_notes(&root, &start, rules, &mut notes, &mut data).map_err(|err| match err {
            CheckFatal::Io(message) | CheckFatal::Usage(message) => LocateError::Io(message),
            CheckFatal::Outside(message) => LocateError::Outside(message),
        })?;
    }
    notes.sort();
    data.sort();
    Ok((root, start, notes, data))
}

pub(crate) fn collect_notes(
    vault_root: &Path,
    dir: &Path,
    rules: &EntryRules,
    out: &mut Vec<PathBuf>,
    data: &mut Vec<PathBuf>,
) -> Result<(), CheckFatal> {
    let listed = match fs::symlink_metadata(dir) {
        Ok(meta) if meta.file_type().is_symlink() => return Ok(()),
        Ok(_) => match crate::vault::canonicalize_within(vault_root, dir) {
            Ok((_, confined)) => confined,
            Err(crate::vault::ConfineError::Outside(_)) => return Ok(()),
            Err(crate::vault::ConfineError::Io(message)) => {
                return Err(CheckFatal::Io(message));
            }
        },
        Err(err) => return Err(CheckFatal::Io(err.to_string())),
    };
    let entries = fs::read_dir(&listed).map_err(|err| CheckFatal::Io(err.to_string()))?;
    for entry in entries {
        let entry = entry.map_err(|err| CheckFatal::Io(err.to_string()))?;
        let name = entry.file_name();
        let Some(text) = name.to_str() else {
            continue;
        };
        if text.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|err| CheckFatal::Io(err.to_string()))?;
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            let Ok((_, canon)) = crate::vault::canonicalize_within(vault_root, &path) else {
                continue;
            };
            let Ok(canon_meta) = fs::symlink_metadata(&canon) else {
                continue;
            };
            if canon_meta.file_type().is_file() {
                push_listed(vault_root, rules, &path, out, data);
            }
            continue;
        }
        if file_type.is_dir() {
            collect_notes(vault_root, &path, rules, out, data)?;
        } else if file_type.is_file() && regular_file_inside(vault_root, &path) {
            push_listed(vault_root, rules, &path, out, data);
        }
    }
    Ok(())
}

fn push_listed(
    vault_root: &Path,
    rules: &EntryRules,
    path: &Path,
    out: &mut Vec<PathBuf>,
    data: &mut Vec<PathBuf>,
) {
    if is_note(vault_root, path, rules) {
        out.push(path.to_path_buf());
    } else if rules.embed_data_file(&rel_path(vault_root, path)) {
        data.push(path.to_path_buf());
    }
}

/// Canonical regular file inside the vault, or nothing. Does not open the file.
pub(crate) fn regular_file_inside(vault_root: &Path, path: &Path) -> bool {
    let Ok((_, canon)) = crate::vault::canonicalize_within(vault_root, path) else {
        return false;
    };
    fs::symlink_metadata(&canon)
        .map(|meta| meta.file_type().is_file())
        .unwrap_or(false)
}

pub(crate) fn rel_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_set_skips_root_docs_dotfiles_and_raw_sources() {
        let root = Path::new("/vault");
        let rules = EntryRules::default();
        assert!(is_note(root, Path::new("/vault/log/welcome.md"), &rules));
        assert!(!is_note(root, Path::new("/vault/README.md"), &rules));
        assert!(!is_note(root, Path::new("/vault/AGENTS.md"), &rules));
        assert!(!is_note(root, Path::new("/vault/.secret.md"), &rules));
        assert!(!is_note(root, Path::new("/vault/.mnemic/note.md"), &rules));
        assert!(!is_note(
            root,
            Path::new("/vault/log/.welcome.mnemic-tmp-1.md"),
            &rules
        ));
        assert!(!is_note(
            root,
            Path::new("/vault/sources/raw/blob.md"),
            &rules
        ));
        assert!(!is_note(root, Path::new("/vault/types/person.md"), &rules));
    }

    #[test]
    fn entry_folder_keeps_only_the_entry_note() {
        let root = Path::new("/vault");
        let rules = EntryRules::from_pack(
            &crate::pack::load_pack([(
                "dossier",
                "schema_version = 1\nfolder = \"dossiers\"\nentry = \"PROFILE.md\"\ntimeline = false\nfield = []\n[state]\nvalues = [\"open\"]\n",
            )])
            .expect("pack"),
        );
        assert!(is_note(
            root,
            Path::new("/vault/dossiers/rawl/PROFILE.md"),
            &rules
        ));
        assert!(!is_note(
            root,
            Path::new("/vault/dossiers/rawl/LEDGER.md"),
            &rules
        ));
        assert!(!is_note(
            root,
            Path::new("/vault/dossiers/rawl/archive/x.md"),
            &rules
        ));
        assert!(!is_note(
            root,
            Path::new("/vault/dossiers/PROFILE.md"),
            &rules
        ));
        assert!(is_note(root, Path::new("/vault/people/rawl.md"), &rules));
    }

    #[test]
    fn phone_shape_rejects_dotted_numbers_and_email_allows_localhost() {
        assert!(!is_phone("192.168.0.1"));
        assert!(!is_phone("2026.11.25"));
        assert!(!is_phone("order 1234567"));
        assert!(is_phone("+1 415 555 0134"));
        assert!(is_phone("415-555-0134"));
        assert!(is_email("user@localhost"));
        assert!(is_email("ada@example.com"));
        assert!(!is_email("not-an-email@"));
        assert!(!is_email("mention @sylver"));
        assert!(!is_email("order 1234567"));
    }
}
