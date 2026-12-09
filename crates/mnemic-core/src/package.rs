//! Custom type packages: layout, provenance, and status.
//!
//! Callers hand the reader `(path, bytes)` pairs. This module does not open a vault.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};
use thiserror::Error;

const SKILL_FILE_MAX: usize = 256 * 1024;
const SKILL_TOTAL_MAX: usize = 1024 * 1024;
const SKILL_COUNT_MAX: usize = 64;

/// One file offered to the package reader. `path` is package-relative and uses `/`.
pub struct PackageEntry<'a> {
    pub path: &'a str,
    pub body: PackageBody<'a>,
}

pub enum PackageBody<'a> {
    File(&'a [u8]),
    /// A symlink, a submodule, or any other non-file at this path.
    NotAFile,
}

#[derive(Debug)]
pub struct PackageFile<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
    pub sha256: String,
}

#[derive(Debug)]
pub struct Package<'a> {
    pub name: String,
    pub files: Vec<PackageFile<'a>>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PackageError {
    #[error("{path}: {message}")]
    Invalid { path: String, message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    pub name: String,
    pub source: ProvenanceSource,
    pub files: Vec<ProvenanceFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvenanceSource {
    Official {
        mnemic_version: String,
    },
    Git {
        url: String,
        path: String,
        git_ref: Option<String>,
        commit: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenanceFile {
    pub path: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TypeRow {
    pub name: String,
    pub status: TypeStatus,
    pub source: Option<RowSource>,
    pub commit: Option<String>,
    pub has_skill: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream: Option<Upstream>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adoptable: Option<bool>,
    pub edited_files: Vec<EditedFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TypeStatus {
    Available,
    Unmanaged,
    UpToDate,
    Outdated,
    Edited,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum RowSource {
    Official {
        mnemic_version: String,
    },
    Git {
        url: String,
        path: String,
        #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
        git_ref: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Upstream {
    Same,
    Newer,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EditedFile {
    pub path: String,
    pub change: FileChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileChange {
    Modified,
    Missing,
    Added,
}

/// Files of one type as they sit in a vault, already read by the caller.
pub struct VaultSnapshot<'a> {
    pub declaration: Option<&'a [u8]>,
    /// `Ok` when `types/<name>/package.toml` was read. `Err` when it exists and could not be read.
    /// `None` when the file is absent.
    pub package_toml: Option<Result<&'a [u8], String>>,
    /// Other files under `types/<name>/`, vault-relative, except `package.toml`.
    pub siblings: &'a [VaultFile<'a>],
}

pub struct VaultFile<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn read_package<'a>(entries: &'a [PackageEntry<'a>]) -> Result<Package<'a>, PackageError> {
    let mut toml_files: Vec<&PackageEntry<'a>> = Vec::new();
    let mut skill_files: Vec<&PackageEntry<'a>> = Vec::new();
    for entry in entries {
        let kind = classify_path(entry.path)?;
        match kind {
            PathKind::Ignored => {}
            PathKind::Declaration => toml_files.push(entry),
            PathKind::Skill => skill_files.push(entry),
        }
    }
    toml_files.sort_by_key(|entry| entry.path);
    skill_files.sort_by_key(|entry| entry.path);

    let declaration = match toml_files.as_slice() {
        [] => {
            return Err(invalid(
                ".",
                "package needs exactly one top-level toml file",
            ))
        }
        [one] => *one,
        [first, rest @ ..] => {
            let extra = rest.first().unwrap_or(first);
            return Err(invalid(
                extra.path,
                format!(
                    "package has more than one top-level toml file ({})",
                    first.path
                ),
            ));
        }
    };
    let name = declaration
        .path
        .strip_suffix(".toml")
        .filter(|stem| is_type_name(stem))
        .ok_or_else(|| invalid(declaration.path, "type name must match [a-z0-9][a-z0-9_-]*"))?
        .to_string();
    require_file(declaration)?;
    let declaration_bytes = file_bytes(declaration)?;
    require_utf8(declaration.path, declaration_bytes)?;

    if !skill_files.is_empty()
        && !skill_files
            .iter()
            .any(|entry| entry.path == "skill/SKILL.md")
    {
        return Err(invalid("skill", "skill directory needs skill/SKILL.md"));
    }
    if skill_files.len() > SKILL_COUNT_MAX {
        return Err(invalid(
            "skill",
            format!(
                "skill holds {} files; the limit is {SKILL_COUNT_MAX}",
                skill_files.len()
            ),
        ));
    }
    let mut total = 0_usize;
    for entry in &skill_files {
        require_file(entry)?;
        let bytes = file_bytes(entry)?;
        if bytes.len() > SKILL_FILE_MAX {
            return Err(invalid(
                entry.path,
                format!(
                    "skill file is {} bytes; the limit is {SKILL_FILE_MAX}",
                    bytes.len()
                ),
            ));
        }
        total = total.saturating_add(bytes.len());
        if total > SKILL_TOTAL_MAX {
            return Err(invalid(
                entry.path,
                format!("skill files total more than {SKILL_TOTAL_MAX} bytes"),
            ));
        }
        require_utf8(entry.path, bytes)?;
        for component in entry.path.split('/') {
            if !skill_component_ok(component) {
                return Err(invalid(
                    entry.path,
                    "skill path component must match [A-Za-z0-9._-]+ and must not start with '.'",
                ));
            }
        }
    }

    let mut files = Vec::with_capacity(1 + skill_files.len());
    files.push(PackageFile {
        path: declaration.path,
        bytes: declaration_bytes,
        sha256: sha256_hex(declaration_bytes),
    });
    for entry in skill_files {
        let bytes = file_bytes(entry)?;
        files.push(PackageFile {
            path: entry.path,
            bytes,
            sha256: sha256_hex(bytes),
        });
    }
    files.sort_by_key(|file| file.path);
    Ok(Package { name, files })
}

pub fn parse_provenance(text: &str) -> Result<Provenance, String> {
    let value: toml::Value = toml::from_str(text).map_err(|err| err.to_string())?;
    let table = value
        .as_table()
        .ok_or_else(|| "package.toml is not a table".to_string())?;
    require_table_keys(table, &["schema", "name", "source", "file"])?;
    let schema = table
        .get("schema")
        .and_then(toml::Value::as_integer)
        .ok_or_else(|| "schema must be an integer".to_string())?;
    if schema != 1 {
        return Err(format!("schema {schema} is not 1"));
    }
    let name = table
        .get("name")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| "name must be a string".to_string())?
        .to_string();
    if !is_type_name(&name) {
        return Err("name must match [a-z0-9][a-z0-9_-]*".to_string());
    }
    let source_table = table
        .get("source")
        .and_then(toml::Value::as_table)
        .ok_or_else(|| "source must be a table".to_string())?;
    let source = parse_source(source_table)?;
    let file_values = table
        .get("file")
        .and_then(toml::Value::as_array)
        .ok_or_else(|| "file must be an array of tables".to_string())?;
    let mut files = Vec::with_capacity(file_values.len());
    for value in file_values {
        let file = value
            .as_table()
            .ok_or_else(|| "file entry must be a table".to_string())?;
        require_table_keys(file, &["path", "sha256"])?;
        let path = file
            .get("path")
            .and_then(toml::Value::as_str)
            .ok_or_else(|| "file path must be a string".to_string())?
            .to_string();
        let sha256 = file
            .get("sha256")
            .and_then(toml::Value::as_str)
            .ok_or_else(|| "file sha256 must be a string".to_string())?
            .to_string();
        if !is_sha256(&sha256) {
            return Err(format!(
                "{path}: sha256 must be 64 lowercase hex characters"
            ));
        }
        files.push(ProvenanceFile { path, sha256 });
    }
    Ok(Provenance {
        name,
        source,
        files,
    })
}

pub fn render_provenance(provenance: &Provenance) -> String {
    let mut out = format!(
        "schema = 1\nname = \"{}\"\n\n[source]\n",
        escape(&provenance.name)
    );
    match &provenance.source {
        ProvenanceSource::Official { mnemic_version } => {
            out.push_str("kind = \"official\"\n");
            out.push_str(&format!(
                "mnemic_version = \"{}\"\n",
                escape(mnemic_version)
            ));
        }
        ProvenanceSource::Git {
            url,
            path,
            git_ref,
            commit,
        } => {
            out.push_str("kind = \"git\"\n");
            out.push_str(&format!("url = \"{}\"\n", escape(url)));
            out.push_str(&format!("path = \"{}\"\n", escape(path)));
            if let Some(git_ref) = git_ref {
                out.push_str(&format!("ref = \"{}\"\n", escape(git_ref)));
            }
            out.push_str(&format!("commit = \"{}\"\n", escape(commit)));
        }
    }
    out.push('\n');
    for file in &provenance.files {
        out.push_str("[[file]]\n");
        out.push_str(&format!("path = \"{}\"\n", escape(&file.path)));
        out.push_str(&format!("sha256 = \"{}\"\n\n", escape(&file.sha256)));
    }
    out
}

/// Status rules 1 to 4, the official half of 5, and 6.
///
/// Git rows stay `upstream: unknown`. `type list --remote` fills that in
/// after a fetch. This function does not fetch.
pub fn classify(
    name: &str,
    embedded: Option<&Package<'_>>,
    vault: &VaultSnapshot<'_>,
    mnemic_version: &str,
) -> TypeRow {
    let embedded_decl = embedded.and_then(|package| {
        package
            .files
            .iter()
            .find(|file| file.path == format!("{name}.toml"))
            .map(|file| file.bytes)
    });
    if vault.declaration.is_none() && embedded.is_some() {
        return row(
            name,
            TypeStatus::Available,
            Some(RowSource::Official {
                mnemic_version: mnemic_version.to_string(),
            }),
            None,
            embedded_has_skill(embedded),
            None,
            None,
            Vec::new(),
            None,
        );
    }
    let Some(package_toml) = &vault.package_toml else {
        let adoptable = match (vault.declaration, embedded_decl) {
            (Some(got), Some(shipped)) => got == shipped,
            _ => false,
        };
        return row(
            name,
            TypeStatus::Unmanaged,
            None,
            None,
            vault_has_skill(name, vault),
            None,
            Some(adoptable),
            Vec::new(),
            None,
        );
    };
    let text = match package_toml {
        Ok(bytes) => match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => {
                return invalid_row(name, "package.toml is not UTF-8");
            }
        },
        Err(message) => return invalid_row(name, message),
    };
    let provenance = match parse_provenance(text) {
        Ok(parsed) => parsed,
        Err(message) => return invalid_row(name, &format!("package.toml: {message}")),
    };
    if provenance.name != name {
        return invalid_row(
            name,
            &format!(
                "package.toml name is {}, the folder is {name}",
                provenance.name
            ),
        );
    }
    if vault.declaration.is_none() {
        return invalid_row(name, &format!("types/{name}.toml is missing"));
    }
    for file in &provenance.files {
        if !recorded_path_ok(name, &file.path) {
            return invalid_row(
                name,
                &format!(
                    "{} is outside types/{name}.toml and types/{name}/",
                    file.path
                ),
            );
        }
    }
    if !provenance
        .files
        .iter()
        .any(|file| file.path == format!("types/{name}.toml"))
    {
        return invalid_row(
            name,
            &format!("package.toml does not record types/{name}.toml"),
        );
    }

    classify_recorded(name, embedded, vault, &provenance)
}

fn classify_recorded(
    name: &str,
    embedded: Option<&Package<'_>>,
    vault: &VaultSnapshot<'_>,
    provenance: &Provenance,
) -> TypeRow {
    let decl_path = format!("types/{name}.toml");
    let mut on_disk: Vec<(String, &[u8])> = Vec::new();
    if let Some(bytes) = vault.declaration {
        on_disk.push((decl_path.clone(), bytes));
    }
    for sibling in vault.siblings {
        on_disk.push((sibling.path.to_string(), sibling.bytes));
    }
    let mut edited = Vec::new();
    for recorded in &provenance.files {
        match on_disk.iter().find(|(path, _)| path == &recorded.path) {
            None => edited.push(EditedFile {
                path: recorded.path.clone(),
                change: FileChange::Missing,
            }),
            Some((_, bytes)) if sha256_hex(bytes) != recorded.sha256 => edited.push(EditedFile {
                path: recorded.path.clone(),
                change: FileChange::Modified,
            }),
            Some(_) => {}
        }
    }
    let skill_prefix = format!("types/{name}/skill/");
    for (path, _) in &on_disk {
        if path.starts_with(&skill_prefix)
            && !provenance.files.iter().any(|file| &file.path == path)
        {
            edited.push(EditedFile {
                path: path.clone(),
                change: FileChange::Added,
            });
        }
    }
    edited.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then_with(|| change_ord(left.change).cmp(&change_ord(right.change)))
    });

    let (source, commit, upstream) = source_view(provenance, embedded, name);
    let has_skill = on_disk
        .iter()
        .any(|(path, _)| path == &format!("types/{name}/skill/SKILL.md"))
        || provenance
            .files
            .iter()
            .any(|file| file.path == format!("types/{name}/skill/SKILL.md"));
    let status = if !edited.is_empty() {
        TypeStatus::Edited
    } else if upstream == Upstream::Newer {
        TypeStatus::Outdated
    } else {
        TypeStatus::UpToDate
    };
    row(
        name,
        status,
        Some(source),
        commit,
        has_skill,
        Some(upstream),
        None,
        edited,
        None,
    )
}

fn source_view(
    provenance: &Provenance,
    embedded: Option<&Package<'_>>,
    name: &str,
) -> (RowSource, Option<String>, Upstream) {
    match &provenance.source {
        ProvenanceSource::Official { mnemic_version } => {
            let upstream = official_upstream(name, embedded, &provenance.files);
            (
                RowSource::Official {
                    mnemic_version: mnemic_version.clone(),
                },
                None,
                upstream,
            )
        }
        ProvenanceSource::Git {
            url,
            path,
            git_ref,
            commit,
        } => (
            RowSource::Git {
                url: url.clone(),
                path: path.clone(),
                git_ref: git_ref.clone(),
            },
            Some(commit.clone()),
            Upstream::Unknown,
        ),
    }
}

fn official_upstream(
    name: &str,
    embedded: Option<&Package<'_>>,
    recorded: &[ProvenanceFile],
) -> Upstream {
    let Some(package) = embedded else {
        return Upstream::Unknown;
    };
    let mut shipped: BTreeMap<String, &str> = BTreeMap::new();
    for file in &package.files {
        let vault_path = if file.path == format!("{name}.toml") {
            format!("types/{name}.toml")
        } else if let Some(rest) = file.path.strip_prefix("skill/") {
            format!("types/{name}/skill/{rest}")
        } else {
            continue;
        };
        shipped.insert(vault_path, file.sha256.as_str());
    }
    if shipped.len() != recorded.len() {
        return Upstream::Newer;
    }
    for file in recorded {
        match shipped.get(&file.path) {
            Some(hash) if *hash == file.sha256 => {}
            _ => return Upstream::Newer,
        }
    }
    Upstream::Same
}

#[allow(clippy::too_many_arguments)]
fn row(
    name: &str,
    status: TypeStatus,
    source: Option<RowSource>,
    commit: Option<String>,
    has_skill: bool,
    upstream: Option<Upstream>,
    adoptable: Option<bool>,
    edited_files: Vec<EditedFile>,
    message: Option<String>,
) -> TypeRow {
    TypeRow {
        name: name.to_string(),
        status,
        source,
        commit,
        has_skill,
        upstream,
        adoptable,
        edited_files,
        message,
    }
}

fn invalid_row(name: &str, message: &str) -> TypeRow {
    row(
        name,
        TypeStatus::Invalid,
        None,
        None,
        false,
        None,
        None,
        Vec::new(),
        Some(message.to_string()),
    )
}

fn embedded_has_skill(embedded: Option<&Package<'_>>) -> bool {
    embedded
        .map(|package| {
            package
                .files
                .iter()
                .any(|file| file.path == "skill/SKILL.md")
        })
        .unwrap_or(false)
}

fn vault_has_skill(name: &str, vault: &VaultSnapshot<'_>) -> bool {
    let skill = format!("types/{name}/skill/SKILL.md");
    vault.siblings.iter().any(|file| file.path == skill)
}

fn recorded_path_ok(name: &str, path: &str) -> bool {
    if path.contains('\\')
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return false;
    }
    if path == format!("types/{name}.toml") {
        return true;
    }
    let prefix = format!("types/{name}/");
    path.starts_with(&prefix) && path.len() > prefix.len()
}

fn change_ord(change: FileChange) -> u8 {
    match change {
        FileChange::Added => 0,
        FileChange::Missing => 1,
        FileChange::Modified => 2,
    }
}

enum PathKind {
    Declaration,
    Skill,
    Ignored,
}

fn classify_path(path: &str) -> Result<PathKind, PackageError> {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(invalid(path, "path must be a relative file path"));
    }
    if path.ends_with(".toml") && !path.contains('/') {
        return Ok(PathKind::Declaration);
    }
    if path == "skill" || path.starts_with("skill/") {
        return Ok(PathKind::Skill);
    }
    Ok(PathKind::Ignored)
}

fn require_file(entry: &PackageEntry<'_>) -> Result<(), PackageError> {
    match entry.body {
        PackageBody::File(_) => Ok(()),
        PackageBody::NotAFile => Err(invalid(
            entry.path,
            "expected a regular file; a symlink or other entry refuses the package",
        )),
    }
}

fn file_bytes<'a>(entry: &'a PackageEntry<'a>) -> Result<&'a [u8], PackageError> {
    match entry.body {
        PackageBody::File(bytes) => Ok(bytes),
        PackageBody::NotAFile => Err(invalid(entry.path, "expected a regular file")),
    }
}

fn require_utf8(path: &str, bytes: &[u8]) -> Result<(), PackageError> {
    if std::str::from_utf8(bytes).is_err() {
        Err(invalid(path, "file is not UTF-8 text"))
    } else {
        Ok(())
    }
}

fn skill_component_ok(component: &str) -> bool {
    let mut chars = component.chars();
    match chars.next() {
        Some(first)
            if first != '.' && (first.is_ascii_alphanumeric() || first == '_' || first == '-') => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-')
}

pub fn is_type_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-')
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase())
}

fn require_table_keys(
    table: &toml::map::Map<String, toml::Value>,
    allowed: &[&str],
) -> Result<(), String> {
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("unknown key {key}"));
        }
    }
    Ok(())
}

fn parse_source(table: &toml::map::Map<String, toml::Value>) -> Result<ProvenanceSource, String> {
    let kind = table
        .get("kind")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| "source.kind must be a string".to_string())?;
    match kind {
        "official" => {
            require_table_keys(table, &["kind", "mnemic_version"])?;
            let mnemic_version = table
                .get("mnemic_version")
                .and_then(toml::Value::as_str)
                .ok_or_else(|| "source.mnemic_version must be a string".to_string())?
                .to_string();
            Ok(ProvenanceSource::Official { mnemic_version })
        }
        "git" => {
            require_table_keys(table, &["kind", "url", "path", "ref", "commit"])?;
            let url = required_str(table, "url")?;
            let path = required_str(table, "path")?;
            let commit = required_str(table, "commit")?;
            if !is_commit(&commit) {
                return Err("source.commit must be 40 lowercase hex characters".to_string());
            }
            let git_ref = match table.get("ref") {
                None => None,
                Some(toml::Value::String(value)) => Some(value.clone()),
                Some(_) => return Err("source.ref must be a string".to_string()),
            };
            Ok(ProvenanceSource::Git {
                url,
                path,
                git_ref,
                commit,
            })
        }
        other => Err(format!("source.kind {other} is not official or git")),
    }
}

fn required_str(table: &toml::map::Map<String, toml::Value>, key: &str) -> Result<String, String> {
    table
        .get(key)
        .and_then(toml::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("source.{key} must be a string"))
}

fn is_commit(value: &str) -> bool {
    value.len() == 40
        && value
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase())
}

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// One file of an official package embedded in the binary. `path` is package-relative.
pub struct EmbeddedFile<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
}

#[derive(Debug, Error)]
pub enum ListError {
    #[error(transparent)]
    Pack(#[from] crate::pack::PackError),
    #[error("{0}")]
    Io(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AddAction {
    Written,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AddFile {
    pub path: String,
    pub action: AddAction,
}

/// Source object on a successful `type add`. Git includes the resolved commit.
/// `type list` keeps the commit on the row, not inside [`RowSource`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AddSource {
    Official {
        mnemic_version: String,
    },
    Git {
        url: String,
        path: String,
        #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
        git_ref: Option<String>,
        commit: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AddSuccess {
    pub name: String,
    pub source: AddSource,
    pub changed: bool,
    pub adopted: bool,
    pub has_skill: bool,
    pub provenance: AddAction,
    pub files: Vec<AddFile>,
}

#[derive(Debug, Error)]
pub enum AddError {
    #[error(
        "{} differs from the official file. Delete it, or run type update when the type is managed.",
        paths.join(", ")
    )]
    DestExists { paths: Vec<String> },
    #[error("adding {name} would make the pack invalid: {reason}")]
    InvalidPackage { name: String, reason: String },
    #[error("{0}")]
    OutsideVault(String),
    #[error("lock held by pid {pid} since {}", since_secs(.since))]
    LockHeld {
        pid: u32,
        since: std::time::SystemTime,
    },
    #[error("{0}")]
    Io(String),
    #[error(transparent)]
    Pack(#[from] crate::pack::PackError),
}

fn since_secs(since: &std::time::SystemTime) -> u64 {
    since
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Install one embedded official package under the write lock.
///
/// Plans every file, refuses the whole add on any difference, checks that the
/// pack still loads, then writes skill files, the declaration, and `package.toml`.
pub fn add_official_type(
    vault: &Path,
    name: &str,
    embedded: &[EmbeddedFile<'_>],
    mnemic_version: &str,
    lock_timeout: std::time::Duration,
) -> Result<AddSuccess, AddError> {
    let entries: Vec<PackageEntry<'_>> = embedded
        .iter()
        .map(|file| PackageEntry {
            path: file.path,
            body: PackageBody::File(file.bytes),
        })
        .collect();
    let package = read_package(&entries).map_err(|err| AddError::InvalidPackage {
        name: name.to_string(),
        reason: err.to_string(),
    })?;
    if package.name != name {
        return Err(AddError::InvalidPackage {
            name: name.to_string(),
            reason: format!("embedded package is named {}", package.name),
        });
    }
    let source = ProvenanceSource::Official {
        mnemic_version: mnemic_version.to_string(),
    };
    add_package(vault, &package, &source, lock_timeout)
}

/// Install a package that already passed [`read_package`].
///
/// Plans every file, refuses the whole add on any difference, checks that the
/// pack still loads, then writes skill files, the declaration, and `package.toml`.
pub fn add_package(
    vault: &Path,
    package: &Package<'_>,
    source: &ProvenanceSource,
    lock_timeout: std::time::Duration,
) -> Result<AddSuccess, AddError> {
    match crate::write::with_write_lock(vault, lock_timeout, |txn| {
        Ok(add_locked(vault, txn, package, source))
    }) {
        Ok(Ok(result)) => Ok(result),
        Ok(Err(err)) => Err(err),
        Err(err) => Err(add_lock_error(err)),
    }
}

fn add_lock_error(err: crate::Error) -> AddError {
    match err {
        crate::Error::LockHeld { pid, since } => AddError::LockHeld { pid, since },
        crate::Error::Io(err) => AddError::Io(err.to_string()),
        crate::Error::Empty(name) => AddError::Io(format!("{name} is empty")),
    }
}

fn add_locked(
    vault: &Path,
    txn: &crate::write::WriteTxn,
    package: &Package<'_>,
    source: &ProvenanceSource,
) -> Result<AddSuccess, AddError> {
    let name = package.name.as_str();
    guard_type_dirs(vault, name)?;
    let existing = read_types(vault).map_err(|err| AddError::Io(err.to_string()))?;
    let declaration = package
        .files
        .iter()
        .find(|file| file.path == format!("{name}.toml"))
        .ok_or_else(|| AddError::InvalidPackage {
            name: name.to_string(),
            reason: format!("{name}.toml is missing from the embedded package"),
        })?;
    let declaration_text =
        std::str::from_utf8(declaration.bytes).map_err(|_| AddError::InvalidPackage {
            name: name.to_string(),
            reason: format!("{name}.toml is not UTF-8"),
        })?;
    let mut recorded = Vec::new();
    let mut skills = Vec::new();
    let mut declaration_plan = None;
    for file in &package.files {
        let rel = vault_package_path(name, file.path);
        recorded.push(ProvenanceFile {
            path: rel.clone(),
            sha256: file.sha256.clone(),
        });
        let planned = Planned {
            rel,
            bytes: file.bytes,
        };
        if file.path.starts_with("skill/") {
            skills.push(planned);
        } else {
            declaration_plan = Some(planned);
        }
    }
    skills.sort_by(|left, right| left.rel.cmp(&right.rel));
    let mut planned = skills;
    if let Some(declaration_plan) = declaration_plan {
        planned.push(declaration_plan);
    }
    recorded.sort_by(|left, right| left.path.cmp(&right.path));
    let provenance = Provenance {
        name: name.to_string(),
        source: source.clone(),
        files: recorded,
    };
    let provenance_text = render_provenance(&provenance);
    let package_rel = format!("types/{name}/package.toml");
    planned.push(Planned {
        rel: package_rel.clone(),
        bytes: provenance_text.as_bytes(),
    });

    let mut conflicts = Vec::new();
    let mut actions = Vec::new();
    for file in &planned {
        match plan_file(&existing, &file.rel, file.bytes) {
            Plan::Write => actions.push(AddAction::Written),
            Plan::Same => actions.push(AddAction::Unchanged),
            Plan::Conflict => conflicts.push(file.rel.clone()),
        }
    }
    if !conflicts.is_empty() {
        conflicts.sort();
        return Err(AddError::DestExists { paths: conflicts });
    }
    let current = crate::pack::resolve_pack(vault)?;
    let addition = crate::pack::load_pack([(name, declaration_text)]).map_err(|err| {
        AddError::InvalidPackage {
            name: name.to_string(),
            reason: err.to_string(),
        }
    })?;
    current
        .overlay(addition)
        .map_err(|err| AddError::InvalidPackage {
            name: name.to_string(),
            reason: err.to_string(),
        })?;

    let decl_rel = format!("types/{name}.toml");
    let adopted = matches!(
        existing.get(&decl_rel),
        Some(TypeNode::File(bytes)) if bytes.as_slice() == declaration.bytes
    ) && !existing.contains_key(&package_rel);

    for (file, action) in planned.iter().zip(actions.iter()) {
        if *action == AddAction::Written {
            let parent = parent_rel(&file.rel);
            if !parent.is_empty() {
                ensure_dir_inside(vault, parent)?;
            }
            let path = vault.join(&file.rel);
            txn.atomic_write(&path, file.bytes)
                .map_err(add_lock_error)?;
        }
    }

    let files: Vec<AddFile> = planned
        .iter()
        .zip(actions.iter())
        .map(|(file, action)| AddFile {
            path: file.rel.clone(),
            action: action.clone(),
        })
        .collect();
    let provenance_action = files
        .iter()
        .find(|file| file.path == package_rel)
        .map(|file| file.action.clone())
        .unwrap_or(AddAction::Written);
    let changed = actions.contains(&AddAction::Written);
    Ok(AddSuccess {
        name: name.to_string(),
        source: add_source(source),
        changed,
        adopted,
        has_skill: package
            .files
            .iter()
            .any(|file| file.path.starts_with("skill/")),
        provenance: provenance_action,
        files,
    })
}

fn add_source(source: &ProvenanceSource) -> AddSource {
    match source {
        ProvenanceSource::Official { mnemic_version } => AddSource::Official {
            mnemic_version: mnemic_version.clone(),
        },
        ProvenanceSource::Git {
            url,
            path,
            git_ref,
            commit,
        } => AddSource::Git {
            url: url.clone(),
            path: path.clone(),
            git_ref: git_ref.clone(),
            commit: commit.clone(),
        },
    }
}

struct Planned<'a> {
    rel: String,
    bytes: &'a [u8],
}

enum Plan {
    Write,
    Same,
    Conflict,
}

fn plan_file(existing: &BTreeMap<String, TypeNode>, rel: &str, bytes: &[u8]) -> Plan {
    match existing.get(rel) {
        None => Plan::Write,
        Some(TypeNode::File(got)) if got.as_slice() == bytes => Plan::Same,
        Some(_) => Plan::Conflict,
    }
}

fn vault_package_path(name: &str, package_path: &str) -> String {
    if package_path == format!("{name}.toml") {
        format!("types/{package_path}")
    } else {
        format!("types/{name}/{package_path}")
    }
}

fn parent_rel(rel: &str) -> &str {
    match rel.rfind('/') {
        Some(index) => &rel[..index],
        None => "",
    }
}

fn guard_type_dirs(root: &Path, name: &str) -> Result<(), AddError> {
    let types = root.join("types");
    match fs::symlink_metadata(&types) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(AddError::Io(err.to_string())),
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(AddError::OutsideVault("types is a symlink".to_string()));
        }
        Ok(meta) if !meta.is_dir() => {
            return Err(AddError::Io("types is not a directory".to_string()));
        }
        Ok(_) => {
            if crate::vault::canonicalize_within(root, &types).is_err() {
                return Err(AddError::OutsideVault(
                    "types is outside the vault".to_string(),
                ));
            }
        }
    }
    let package_dir = types.join(name);
    match fs::symlink_metadata(&package_dir) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(AddError::Io(err.to_string())),
        Ok(meta) if meta.file_type().is_symlink() => {
            Err(AddError::OutsideVault(format!("types/{name} is a symlink")))
        }
        Ok(meta) if meta.is_dir() => {
            if crate::vault::canonicalize_within(root, &package_dir).is_err() {
                Err(AddError::OutsideVault(format!(
                    "types/{name} is outside the vault"
                )))
            } else {
                Ok(())
            }
        }
        Ok(meta) if meta.is_file() => Err(AddError::DestExists {
            paths: vec![format!("types/{name}")],
        }),
        Ok(_) => Err(AddError::OutsideVault(format!(
            "types/{name} is not a directory"
        ))),
    }
}

fn ensure_dir_inside(root: &Path, rel: &str) -> Result<(), AddError> {
    let mut cursor = root.to_path_buf();
    let mut walked = String::new();
    for component in rel.split('/') {
        if component.is_empty() || component == "." || component == ".." {
            return Err(AddError::OutsideVault(format!(
                "{rel} is outside the vault"
            )));
        }
        if !walked.is_empty() {
            walked.push('/');
        }
        walked.push_str(component);
        cursor.push(component);
        match fs::symlink_metadata(&cursor) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&cursor).map_err(|err| AddError::Io(err.to_string()))?;
            }
            Err(err) => return Err(AddError::Io(err.to_string())),
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(AddError::OutsideVault(format!("{walked} is a symlink")));
            }
            Ok(meta) if meta.is_dir() => {
                if crate::vault::canonicalize_within(root, &cursor).is_err() {
                    return Err(AddError::OutsideVault(format!(
                        "{walked} is outside the vault"
                    )));
                }
            }
            Ok(_) => {
                return Err(AddError::Io(format!("{walked} is not a directory")));
            }
        }
    }
    Ok(())
}

/// Read `types/` and classify every custom type. Does not create or write anything.
pub fn list_types(
    vault: &Path,
    embedded: &[(&str, &[EmbeddedFile<'_>])],
    mnemic_version: &str,
) -> Result<Vec<TypeRow>, ListError> {
    crate::pack::resolve_pack(vault)?;
    let files = read_types(vault)?;
    let mut names: BTreeSet<String> = embedded
        .iter()
        .map(|(name, _)| (*name).to_string())
        .collect();
    for path in files.keys() {
        if let Some(name) = declaration_name(path) {
            names.insert(name.to_string());
        }
        if let Some(name) = package_toml_name(path) {
            names.insert(name.to_string());
        }
    }
    let mut rows = Vec::new();
    for name in names {
        let matched = embedded.iter().find(|(candidate, _)| *candidate == name);
        let entries: Vec<PackageEntry<'_>> = matched
            .map(|(_, files)| {
                files
                    .iter()
                    .map(|file| PackageEntry {
                        path: file.path,
                        body: PackageBody::File(file.bytes),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let embedded_package = if matched.is_some() {
            Some(
                read_package(&entries)
                    .map_err(|err| ListError::Io(format!("embedded {name}: {err}")))?,
            )
        } else {
            None
        };
        rows.push(classify_vault(
            &name,
            embedded_package.as_ref(),
            &files,
            mnemic_version,
        ));
    }
    Ok(rows)
}

fn classify_vault(
    name: &str,
    embedded: Option<&Package<'_>>,
    files: &BTreeMap<String, TypeNode>,
    mnemic_version: &str,
) -> TypeRow {
    let decl_path = format!("types/{name}.toml");
    let pkg_path = format!("types/{name}/package.toml");
    if let Some(TypeNode::Symlink) = files.get(&decl_path) {
        return invalid_row(name, &format!("{decl_path} is not a regular file"));
    }
    let declaration = match files.get(&decl_path) {
        Some(TypeNode::File(bytes)) => Some(bytes.as_slice()),
        _ => None,
    };
    let package_error = match files.get(&pkg_path) {
        Some(TypeNode::Unreadable(message)) => Some(
            message
                .clone()
                .unwrap_or_else(|| format!("{pkg_path} is not a regular file")),
        ),
        Some(TypeNode::Symlink) => Some(format!("{pkg_path} is not a regular file")),
        _ => None,
    };
    let prefix = format!("types/{name}/");
    for (path, node) in files {
        if path.starts_with(&prefix)
            && path != &pkg_path
            && matches!(node, TypeNode::Symlink)
            && path.contains("/skill/")
        {
            return invalid_row(name, &format!("{path} is not a regular file"));
        }
    }
    let owned: Vec<(String, Vec<u8>)> = files
        .iter()
        .filter(|(path, _)| path.starts_with(&prefix) && path.as_str() != pkg_path)
        .filter_map(|(path, node)| match node {
            TypeNode::File(bytes) => Some((path.clone(), bytes.clone())),
            _ => None,
        })
        .collect();
    let siblings: Vec<VaultFile<'_>> = owned
        .iter()
        .map(|(path, bytes)| VaultFile {
            path: path.as_str(),
            bytes: bytes.as_slice(),
        })
        .collect();
    let package_bytes = match files.get(&pkg_path) {
        Some(TypeNode::File(bytes)) => Some(bytes.as_slice()),
        _ => None,
    };
    let package_toml = match (package_bytes, package_error) {
        (_, Some(message)) => Some(Err(message)),
        (Some(bytes), None) => Some(Ok(bytes)),
        (None, None) => None,
    };
    let vault = VaultSnapshot {
        declaration,
        package_toml,
        siblings: &siblings,
    };
    classify(name, embedded, &vault, mnemic_version)
}

enum TypeNode {
    File(Vec<u8>),
    Directory,
    Symlink,
    Unreadable(Option<String>),
}

fn declaration_name(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("types/")?;
    let name = rest.strip_suffix(".toml")?;
    if name.contains('/') {
        None
    } else {
        Some(name)
    }
}

fn package_toml_name(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("types/")?;
    let (name, file) = rest.split_once('/')?;
    if file == "package.toml" && !name.is_empty() {
        Some(name)
    } else {
        None
    }
}

/// One regular file from `types/<type>/skill/`, plus every regular file listed there.
pub struct TypeSkillFile {
    /// Path of the printed file, relative to `skill/`.
    pub relative: String,
    pub bytes: Vec<u8>,
    /// Every regular file below `skill/`, sorted, relative to `skill/`.
    pub references: Vec<String>,
}

#[derive(Debug, Error)]
pub enum SkillReadError {
    #[error("{0}")]
    OutsideVault(String),
    #[error("{0}")]
    Io(String),
    #[error("type {0} is not installed")]
    NotInstalled(String),
    #[error("type {0} has no skill")]
    NoSkill(String),
    #[error("no skill file {reference}")]
    NoReference {
        reference: String,
        references: Vec<String>,
    },
}

/// Read a type skill snapshot from the vault. Does not follow a symlink and does not write.
pub fn read_type_skill(
    vault: &Path,
    name: &str,
    reference: Option<&str>,
) -> Result<TypeSkillFile, SkillReadError> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return Err(SkillReadError::OutsideVault(format!(
            "types/{name} is outside the vault"
        )));
    }
    let files = read_types(vault).map_err(skill_read_error)?;
    let package_dir = format!("types/{name}");
    if matches!(files.get(&package_dir), Some(TypeNode::Symlink)) {
        return Err(SkillReadError::OutsideVault(format!(
            "{package_dir} is a symlink"
        )));
    }
    let declaration = format!("types/{name}.toml");
    if !matches!(files.get(&declaration), Some(TypeNode::File(_))) {
        return Err(SkillReadError::NotInstalled(name.to_string()));
    }
    let prefix = format!("types/{name}/skill/");
    let wanted = reference.unwrap_or("SKILL.md");
    let mut references = Vec::new();
    let mut chosen = None;
    for (path, node) in &files {
        let Some(rel) = path.strip_prefix(&prefix) else {
            continue;
        };
        if rel.is_empty() {
            continue;
        }
        let TypeNode::File(bytes) = node else {
            continue;
        };
        if rel == wanted {
            chosen = Some(bytes.clone());
        }
        references.push(rel.to_string());
    }
    references.sort();
    match chosen {
        Some(bytes) => Ok(TypeSkillFile {
            relative: wanted.to_string(),
            bytes,
            references,
        }),
        None if reference.is_none() => Err(SkillReadError::NoSkill(name.to_string())),
        None => Err(SkillReadError::NoReference {
            reference: wanted.to_string(),
            references,
        }),
    }
}

fn skill_read_error(err: ListError) -> SkillReadError {
    match err {
        ListError::Io(message)
            if message.contains("symlink") || message.contains("outside the vault") =>
        {
            SkillReadError::OutsideVault(message)
        }
        ListError::Io(message) => SkillReadError::Io(message),
        ListError::Pack(err) => SkillReadError::Io(err.to_string()),
    }
}

fn read_types(root: &Path) -> Result<BTreeMap<String, TypeNode>, ListError> {
    let dir = root.join("types");
    match fs::symlink_metadata(&dir) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(err) => return Err(ListError::Io(err.to_string())),
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(ListError::Io("types is a symlink".to_string()))
        }
        Ok(meta) if !meta.is_dir() => return Ok(BTreeMap::new()),
        Ok(_) => {}
    }
    if crate::vault::canonicalize_within(root, &dir).is_err() {
        return Err(ListError::Io("types is outside the vault".to_string()));
    }
    let mut out = BTreeMap::new();
    read_tree(root, &dir, "types", &mut out)?;
    Ok(out)
}

fn read_tree(
    root: &Path,
    dir: &Path,
    prefix: &str,
    out: &mut BTreeMap<String, TypeNode>,
) -> Result<(), ListError> {
    let entries = fs::read_dir(dir).map_err(|err| ListError::Io(err.to_string()))?;
    for entry in entries {
        let entry = entry.map_err(|err| ListError::Io(err.to_string()))?;
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let rel = format!("{prefix}/{name}");
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|err| ListError::Io(err.to_string()))?;
        if file_type.is_symlink() {
            out.insert(rel, TypeNode::Symlink);
            continue;
        }
        if file_type.is_dir() {
            if crate::vault::canonicalize_within(root, &path).is_err() {
                return Err(ListError::Io(format!("{rel} is outside the vault")));
            }
            out.insert(rel.clone(), TypeNode::Directory);
            read_tree(root, &path, &rel, out)?;
            continue;
        }
        if !file_type.is_file() {
            out.insert(rel, TypeNode::Symlink);
            continue;
        }
        if !crate::check::regular_file_inside(root, &path) {
            return Err(ListError::Io(format!("{rel} is outside the vault")));
        }
        match fs::read(&path) {
            Ok(bytes) => {
                out.insert(rel, TypeNode::File(bytes));
            }
            Err(err) if rel.ends_with("/package.toml") => {
                out.insert(rel, TypeNode::Unreadable(Some(err.to_string())));
            }
            Err(err) => return Err(ListError::Io(format!("{rel}: {err}"))),
        }
    }
    Ok(())
}

/// A recorded git `ref` of 40 lowercase hex is a pinned commit.
pub fn pinned_git_ref(git_ref: Option<&str>) -> bool {
    let Some(git_ref) = git_ref else {
        return false;
    };
    git_ref.len() == 40
        && git_ref
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase())
}

/// True when `package` has the same paths and hashes as `recorded`.
pub fn git_matches_recorded(
    name: &str,
    recorded: &[ProvenanceFile],
    package: &Package<'_>,
) -> bool {
    if package.name != name {
        return false;
    }
    let mut shipped: BTreeMap<String, &str> = BTreeMap::new();
    for file in &package.files {
        shipped.insert(vault_package_path(name, file.path), file.sha256.as_str());
    }
    if shipped.len() != recorded.len() {
        return false;
    }
    recorded
        .iter()
        .all(|file| shipped.get(&file.path).copied() == Some(file.sha256.as_str()))
}

/// What `types/<name>` holds, before an update decides to fetch.
pub enum Installed {
    Managed(Provenance),
    NotInstalled,
    Unmanaged,
}

/// Read `package.toml` for `name`. Does not take the write lock and does not write.
pub fn read_installed(vault: &Path, name: &str) -> Result<Installed, UpdateError> {
    if !is_type_name(name) {
        return Ok(Installed::NotInstalled);
    }
    let files = read_types(vault).map_err(update_from_list)?;
    installed_from(&files, name)
}

fn installed_from(
    files: &BTreeMap<String, TypeNode>,
    name: &str,
) -> Result<Installed, UpdateError> {
    let declaration = format!("types/{name}.toml");
    let package_path = format!("types/{name}/package.toml");
    let has_declaration = matches!(files.get(&declaration), Some(TypeNode::File(_)));
    match files.get(&package_path) {
        None if has_declaration => Ok(Installed::Unmanaged),
        None => Ok(Installed::NotInstalled),
        Some(TypeNode::Symlink) => Err(UpdateError::OutsideVault(format!(
            "{package_path} is a symlink"
        ))),
        Some(TypeNode::Directory) | Some(TypeNode::Unreadable(_)) => {
            Err(UpdateError::InvalidPackage {
                name: name.to_string(),
                reason: format!("{package_path} is not a regular file"),
            })
        }
        Some(TypeNode::File(bytes)) => {
            let text = std::str::from_utf8(bytes).map_err(|_| UpdateError::InvalidPackage {
                name: name.to_string(),
                reason: "package.toml is not UTF-8".to_string(),
            })?;
            let provenance =
                parse_provenance(text).map_err(|message| UpdateError::InvalidPackage {
                    name: name.to_string(),
                    reason: format!("package.toml: {message}"),
                })?;
            if provenance.name != name {
                return Err(UpdateError::InvalidPackage {
                    name: name.to_string(),
                    reason: format!("package.toml name is {}", provenance.name),
                });
            }
            if !has_declaration {
                return Err(UpdateError::InvalidPackage {
                    name: name.to_string(),
                    reason: format!("types/{name}.toml is missing"),
                });
            }
            Ok(Installed::Managed(provenance))
        }
    }
}

/// Package-relative path and byte length for each recorded file.
///
/// A missing file is reported with length 0. Used to build `TRUST_REQUIRED`
/// for a pinned commit, which is not fetched.
pub fn recorded_lengths(
    vault: &Path,
    provenance: &Provenance,
) -> Result<Vec<(String, usize)>, UpdateError> {
    let files = read_types(vault).map_err(update_from_list)?;
    let mut out = Vec::new();
    for recorded in &provenance.files {
        let path = package_relative(&provenance.name, &recorded.path)
            .unwrap_or_else(|| recorded.path.clone());
        let len = match files.get(&recorded.path) {
            Some(TypeNode::File(bytes)) => bytes.len(),
            _ => 0,
        };
        out.push((path, len));
    }
    Ok(out)
}

fn package_relative(name: &str, vault_path: &str) -> Option<String> {
    if vault_path == format!("types/{name}.toml") {
        return Some(format!("{name}.toml"));
    }
    let prefix = format!("types/{name}/");
    vault_path.strip_prefix(&prefix).map(str::to_string)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateSuccess {
    pub name: String,
    pub source: AddSource,
    pub changed: bool,
    pub adopted: bool,
    pub has_skill: bool,
    pub provenance: AddAction,
    pub files: Vec<AddFile>,
    pub removed: Vec<String>,
    pub previous: UpdatePrevious,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum UpdatePrevious {
    Commit { commit: String },
    Version { mnemic_version: String },
}

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("type {0} is not installed")]
    NotInstalled(String),
    #[error("{name} has no package.toml. Run type add to adopt it.")]
    Unmanaged { name: String },
    #[error("local edits: {}", paths.join(", "))]
    LocalEdits {
        paths: Vec<String>,
        changes: Vec<EditedFile>,
    },
    #[error("updating {name} would make the pack invalid: {reason}")]
    InvalidPackage { name: String, reason: String },
    #[error("{0}")]
    OutsideVault(String),
    #[error("lock held by pid {pid} since {}", since_secs(.since))]
    LockHeld {
        pid: u32,
        since: std::time::SystemTime,
    },
    #[error("{0}")]
    Io(String),
    #[error(transparent)]
    Pack(#[from] crate::pack::PackError),
}

/// Refresh one installed type under the write lock.
///
/// `incoming` is the package just read from the recorded source. `None` means
/// the recorded ref is a pinned commit: the files already recorded are the
/// package, and the commit is left as it is. `new_commit` replaces the git
/// commit when `incoming` is `Some`. Official provenance keeps its version.
///
/// A refusal returns before any write.
pub fn update_type(
    vault: &Path,
    name: &str,
    incoming: Option<&Package<'_>>,
    new_commit: Option<&str>,
    force: bool,
    lock_timeout: std::time::Duration,
) -> Result<UpdateSuccess, UpdateError> {
    match crate::write::with_write_lock(vault, lock_timeout, |txn| {
        Ok(update_locked(vault, txn, name, incoming, new_commit, force))
    }) {
        Ok(Ok(result)) => Ok(result),
        Ok(Err(err)) => Err(err),
        Err(err) => Err(update_lock(err)),
    }
}

fn update_from_list(err: ListError) -> UpdateError {
    match err {
        ListError::Io(message)
            if message.contains("symlink") || message.contains("outside the vault") =>
        {
            UpdateError::OutsideVault(message)
        }
        ListError::Io(message) => UpdateError::Io(message),
        ListError::Pack(err) => UpdateError::Pack(err),
    }
}

fn update_lock(err: crate::Error) -> UpdateError {
    match err {
        crate::Error::LockHeld { pid, since } => UpdateError::LockHeld { pid, since },
        crate::Error::Io(err) => UpdateError::Io(err.to_string()),
        crate::Error::Empty(name) => UpdateError::Io(format!("{name} is empty")),
    }
}

fn update_locked(
    vault: &Path,
    txn: &crate::write::WriteTxn,
    name: &str,
    incoming: Option<&Package<'_>>,
    new_commit: Option<&str>,
    force: bool,
) -> Result<UpdateSuccess, UpdateError> {
    guard_type_dirs(vault, name).map_err(add_to_update)?;
    let files = read_types(vault).map_err(update_from_list)?;
    let recorded = match installed_from(&files, name)? {
        Installed::Managed(recorded) => recorded,
        Installed::Unmanaged => {
            return Err(UpdateError::Unmanaged {
                name: name.to_string(),
            })
        }
        Installed::NotInstalled => return Err(UpdateError::NotInstalled(name.to_string())),
    };
    if let Some(package) = incoming {
        if package.name != name {
            return Err(UpdateError::InvalidPackage {
                name: name.to_string(),
                reason: format!("package is named {}", package.name),
            });
        }
    }

    let edits = local_edits(name, &files, &recorded);
    if !edits.is_empty() && !force {
        let paths = edits.iter().map(|edit| edit.path.clone()).collect();
        return Err(UpdateError::LocalEdits {
            paths,
            changes: edits,
        });
    }

    let targets = match incoming {
        Some(package) => package_targets(name, package),
        None => recorded_targets(name, &files, &recorded)?,
    };
    let source = refreshed_source(&recorded.source, new_commit);
    let mut recorded_files = Vec::new();
    for (path, bytes) in &targets {
        recorded_files.push(ProvenanceFile {
            path: path.clone(),
            sha256: sha256_hex(bytes),
        });
    }
    recorded_files.sort_by(|left, right| left.path.cmp(&right.path));
    let provenance = Provenance {
        name: name.to_string(),
        source: source.clone(),
        files: recorded_files,
    };
    let provenance_text = render_provenance(&provenance);
    let package_rel = format!("types/{name}/package.toml");

    let mut removed = Vec::new();
    for recorded_file in &recorded.files {
        if !targets.contains_key(&recorded_file.path) && files.contains_key(&recorded_file.path) {
            if !recorded_path_ok(name, &recorded_file.path) {
                return Err(UpdateError::OutsideVault(format!(
                    "{} is outside types/{name}.toml and types/{name}/",
                    recorded_file.path
                )));
            }
            removed.push(recorded_file.path.clone());
        }
    }
    let skill_prefix = format!("types/{name}/skill/");
    for (path, node) in &files {
        if matches!(node, TypeNode::Directory) {
            continue;
        }
        if path.starts_with(&skill_prefix)
            && !targets.contains_key(path)
            && !recorded.files.iter().any(|file| &file.path == path)
        {
            removed.push(path.clone());
        }
    }
    removed.sort();
    removed.dedup();

    let declaration_rel = format!("types/{name}.toml");
    let declaration = targets
        .get(&declaration_rel)
        .ok_or_else(|| UpdateError::InvalidPackage {
            name: name.to_string(),
            reason: format!("{declaration_rel} is missing from the package"),
        })?;
    let declaration_text =
        std::str::from_utf8(declaration).map_err(|_| UpdateError::InvalidPackage {
            name: name.to_string(),
            reason: format!("{name}.toml is not UTF-8"),
        })?;
    refuse_blocked_writes(name, &files, &targets, &package_rel)?;
    confine_skill_dirs(vault, name, &files)?;
    for rel in &removed {
        if matches!(files.get(rel), Some(TypeNode::Directory)) {
            return Err(UpdateError::Io(format!("{rel} is a directory")));
        }
    }
    let current = crate::pack::resolve_pack(vault)?;
    let addition = crate::pack::load_pack([(name, declaration_text)]).map_err(|err| {
        UpdateError::InvalidPackage {
            name: name.to_string(),
            reason: err.to_string(),
        }
    })?;
    current
        .overlay(addition)
        .map_err(|err| UpdateError::InvalidPackage {
            name: name.to_string(),
            reason: err.to_string(),
        })?;

    let mut planned: Vec<Planned<'_>> = Vec::new();
    for (path, bytes) in &targets {
        if path.starts_with(&skill_prefix) {
            planned.push(Planned {
                rel: path.clone(),
                bytes,
            });
        }
    }
    planned.sort_by(|left, right| left.rel.cmp(&right.rel));
    if let Some(bytes) = targets.get(&declaration_rel) {
        planned.push(Planned {
            rel: declaration_rel,
            bytes,
        });
    }
    planned.push(Planned {
        rel: package_rel.clone(),
        bytes: provenance_text.as_bytes(),
    });

    let mut actions = Vec::new();
    for file in &planned {
        let same = match files.get(&file.rel) {
            Some(TypeNode::File(got)) => got.as_slice() == file.bytes,
            _ => false,
        };
        actions.push(if same {
            AddAction::Unchanged
        } else {
            AddAction::Written
        });
    }
    let writing = actions.contains(&AddAction::Written);
    let mut changed = writing || !removed.is_empty();
    if changed {
        for (file, action) in planned.iter().zip(actions.iter()) {
            if *action != AddAction::Written {
                continue;
            }
            if let Some(TypeNode::Symlink) = files.get(&file.rel) {
                let path = vault.join(&file.rel);
                fs::remove_file(&path).map_err(|err| UpdateError::Io(err.to_string()))?;
            }
            let parent = parent_rel(&file.rel);
            if !parent.is_empty() {
                ensure_dir_inside(vault, parent).map_err(add_to_update)?;
            }
            txn.atomic_write(&vault.join(&file.rel), file.bytes)
                .map_err(update_lock)?;
        }
        for rel in &removed {
            let path = vault.join(rel);
            match fs::symlink_metadata(&path) {
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(UpdateError::Io(err.to_string())),
                Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {
                    return Err(UpdateError::Io(format!("{rel} is a directory")));
                }
                Ok(_) => {
                    fs::remove_file(&path).map_err(|err| UpdateError::Io(err.to_string()))?;
                }
            }
        }
    }
    if remove_empty_skill_dirs(vault, name, &files, &removed, &targets)? {
        changed = true;
    }

    let file_rows: Vec<AddFile> = planned
        .iter()
        .zip(actions.iter())
        .map(|(file, action)| AddFile {
            path: file.rel.clone(),
            action: action.clone(),
        })
        .collect();
    let provenance_action = file_rows
        .iter()
        .find(|file| file.path == package_rel)
        .map(|file| file.action.clone())
        .unwrap_or(AddAction::Unchanged);
    let has_skill = targets.keys().any(|path| path.starts_with(&skill_prefix));
    Ok(UpdateSuccess {
        name: name.to_string(),
        source: add_source(&source),
        changed,
        adopted: false,
        has_skill,
        provenance: provenance_action,
        files: file_rows,
        removed: if changed { removed } else { Vec::new() },
        previous: previous_of(&recorded.source),
    })
}

fn previous_of(source: &ProvenanceSource) -> UpdatePrevious {
    match source {
        ProvenanceSource::Official { mnemic_version } => UpdatePrevious::Version {
            mnemic_version: mnemic_version.clone(),
        },
        ProvenanceSource::Git { commit, .. } => UpdatePrevious::Commit {
            commit: commit.clone(),
        },
    }
}

fn refreshed_source(source: &ProvenanceSource, new_commit: Option<&str>) -> ProvenanceSource {
    match source {
        ProvenanceSource::Official { mnemic_version } => ProvenanceSource::Official {
            mnemic_version: mnemic_version.clone(),
        },
        ProvenanceSource::Git {
            url,
            path,
            git_ref,
            commit,
        } => ProvenanceSource::Git {
            url: url.clone(),
            path: path.clone(),
            git_ref: git_ref.clone(),
            commit: new_commit.unwrap_or(commit).to_string(),
        },
    }
}

fn package_targets<'a>(name: &str, package: &'a Package<'a>) -> BTreeMap<String, &'a [u8]> {
    let mut targets = BTreeMap::new();
    for file in &package.files {
        targets.insert(vault_package_path(name, file.path), file.bytes);
    }
    targets
}

fn recorded_targets<'a>(
    name: &str,
    files: &'a BTreeMap<String, TypeNode>,
    recorded: &Provenance,
) -> Result<BTreeMap<String, &'a [u8]>, UpdateError> {
    let mut targets = BTreeMap::new();
    for file in &recorded.files {
        if !recorded_path_ok(name, &file.path) {
            return Err(UpdateError::OutsideVault(format!(
                "{} is outside types/{name}.toml and types/{name}/",
                file.path
            )));
        }
        match files.get(&file.path) {
            Some(TypeNode::File(bytes)) => {
                targets.insert(file.path.clone(), bytes.as_slice());
            }
            _ => {
                return Err(UpdateError::Io(format!(
                    "{} is missing from the pinned package",
                    file.path
                )));
            }
        }
    }
    Ok(targets)
}

fn local_edits(
    name: &str,
    files: &BTreeMap<String, TypeNode>,
    recorded: &Provenance,
) -> Vec<EditedFile> {
    let mut edited = Vec::new();
    for file in &recorded.files {
        match files.get(&file.path) {
            None => edited.push(EditedFile {
                path: file.path.clone(),
                change: FileChange::Missing,
            }),
            Some(TypeNode::File(bytes)) if sha256_hex(bytes) != file.sha256 => {
                edited.push(EditedFile {
                    path: file.path.clone(),
                    change: FileChange::Modified,
                })
            }
            Some(TypeNode::File(_)) => {}
            Some(_) => edited.push(EditedFile {
                path: file.path.clone(),
                change: FileChange::Modified,
            }),
        }
    }
    let skill_prefix = format!("types/{name}/skill/");
    for (path, node) in files {
        if path.starts_with(&skill_prefix)
            && !matches!(node, TypeNode::Directory)
            && !recorded.files.iter().any(|file| &file.path == path)
        {
            edited.push(EditedFile {
                path: path.clone(),
                change: FileChange::Added,
            });
        }
    }
    edited.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then_with(|| change_ord(left.change).cmp(&change_ord(right.change)))
    });
    edited
}

fn refuse_blocked_writes(
    name: &str,
    files: &BTreeMap<String, TypeNode>,
    targets: &BTreeMap<String, &[u8]>,
    package_rel: &str,
) -> Result<(), UpdateError> {
    for path in targets.keys() {
        if !recorded_path_ok(name, path) {
            return Err(UpdateError::OutsideVault(format!(
                "{path} is outside types/{name}.toml and types/{name}/"
            )));
        }
        if matches!(files.get(path), Some(TypeNode::Directory)) {
            return Err(UpdateError::Io(format!("{path} is a directory")));
        }
    }
    if matches!(files.get(package_rel), Some(TypeNode::Directory)) {
        return Err(UpdateError::Io(format!("{package_rel} is a directory")));
    }
    Ok(())
}

fn skill_dir_prefix(name: &str) -> String {
    format!("types/{name}/skill")
}

fn is_skill_dir(name: &str, dir: &str) -> bool {
    let skill = skill_dir_prefix(name);
    dir == skill || dir.starts_with(&format!("{skill}/"))
}

fn confine_skill_dirs(
    vault: &Path,
    name: &str,
    files: &BTreeMap<String, TypeNode>,
) -> Result<(), UpdateError> {
    for (dir, node) in files {
        if !matches!(node, TypeNode::Directory) || !is_skill_dir(name, dir) {
            continue;
        }
        let path = vault.join(dir);
        match fs::symlink_metadata(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(UpdateError::Io(err.to_string())),
            Ok(meta) if meta.file_type().is_symlink() => {}
            Ok(_) => {
                if crate::vault::canonicalize_within(vault, &path).is_err() {
                    return Err(UpdateError::OutsideVault(format!(
                        "{dir} is outside the vault"
                    )));
                }
            }
        }
    }
    Ok(())
}

/// Remove empty directories under `types/<name>/skill/`. Returns whether any
/// directory was removed. A symlink is left in place and is not followed.
fn remove_empty_skill_dirs(
    vault: &Path,
    name: &str,
    files: &BTreeMap<String, TypeNode>,
    removed: &[String],
    targets: &BTreeMap<String, &[u8]>,
) -> Result<bool, UpdateError> {
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    for (path, node) in files {
        if matches!(node, TypeNode::Directory) && is_skill_dir(name, path) {
            dirs.insert(path.clone());
        }
    }
    for path in removed {
        if !path.starts_with(&format!("{}/", skill_dir_prefix(name))) {
            continue;
        }
        let mut cursor = path.as_str();
        while let Some(index) = cursor.rfind('/') {
            cursor = &cursor[..index];
            if !is_skill_dir(name, cursor) {
                break;
            }
            dirs.insert(cursor.to_string());
        }
    }
    let mut ordered: Vec<String> = dirs.into_iter().collect();
    ordered.sort_by_key(|dir| std::cmp::Reverse(dir.len()));
    let mut gone: BTreeSet<String> = BTreeSet::new();
    for dir in &ordered {
        let prefix = format!("{dir}/");
        let has_file = targets.keys().any(|path| path.starts_with(&prefix));
        let has_child = ordered
            .iter()
            .any(|other| other.starts_with(&prefix) && other != dir && !gone.contains(other));
        if has_file || has_child {
            continue;
        }
        let path = vault.join(dir);
        match fs::symlink_metadata(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(UpdateError::Io(err.to_string())),
            Ok(meta) if meta.file_type().is_symlink() => {}
            Ok(meta) if meta.is_dir() => {
                if crate::vault::canonicalize_within(vault, &path).is_err() {
                    return Err(UpdateError::OutsideVault(format!(
                        "{dir} is outside the vault"
                    )));
                }
                fs::remove_dir(&path).map_err(|err| UpdateError::Io(err.to_string()))?;
                gone.insert(dir.clone());
            }
            Ok(_) => {}
        }
    }
    Ok(!gone.is_empty())
}

fn add_to_update(err: AddError) -> UpdateError {
    match err {
        AddError::DestExists { paths } => {
            UpdateError::Io(format!("{} differs from the package", paths.join(", ")))
        }
        AddError::InvalidPackage { name, reason } => UpdateError::InvalidPackage { name, reason },
        AddError::OutsideVault(message) => UpdateError::OutsideVault(message),
        AddError::LockHeld { pid, since } => UpdateError::LockHeld { pid, since },
        AddError::Io(message) => UpdateError::Io(message),
        AddError::Pack(err) => UpdateError::Pack(err),
    }
}

fn invalid(path: &str, message: impl Into<String>) -> PackageError {
    PackageError::Invalid {
        path: path.to_string(),
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file<'a>(path: &'a str, bytes: &'a [u8]) -> PackageEntry<'a> {
        PackageEntry {
            path,
            body: PackageBody::File(bytes),
        }
    }

    fn package<'a>(entries: &'a [PackageEntry<'a>]) -> Package<'a> {
        read_package(entries).expect("package")
    }

    #[test]
    fn reads_a_package_and_ignores_repo_only_files() {
        let entries = [
            file("shadow.toml", b"schema_version = 1\n"),
            file("README.md", b"notes"),
            file("fixtures/sample.md", b"x"),
            file("skill/SKILL.md", b"do the thing"),
        ];
        let package = package(&entries);
        assert_eq!(package.name, "shadow");
        let paths: Vec<_> = package.files.iter().map(|item| item.path).collect();
        assert_eq!(paths, ["shadow.toml", "skill/SKILL.md"]);
        assert_eq!(package.files[1].sha256, sha256_hex(b"do the thing"));
    }

    #[test]
    fn a_second_toml_names_the_file() {
        let entries = [file("shadow.toml", b"a"), file("other.toml", b"b")];
        let err = read_package(&entries).expect_err("two toml");
        let PackageError::Invalid { path, message } = err;
        assert!(
            path == "other.toml" || path == "shadow.toml",
            "{path}: {message}"
        );
    }

    #[test]
    fn a_symlink_in_skill_names_the_file() {
        let entries = [
            file("shadow.toml", b"a"),
            PackageEntry {
                path: "skill/SKILL.md",
                body: PackageBody::NotAFile,
            },
        ];
        let err = read_package(&entries).expect_err("symlink");
        let text = err.to_string();
        assert!(text.contains("skill/SKILL.md"), "{text}");
    }

    #[test]
    fn skill_component_dotfile_names_the_file() {
        let entries = [
            file("shadow.toml", b"a"),
            file("skill/SKILL.md", b"a"),
            file("skill/.secret.md", b"no"),
        ];
        let err = read_package(&entries).expect_err("dot");
        assert!(err.to_string().contains("skill/.secret.md"));
    }

    #[test]
    fn provenance_round_trip_keeps_official_and_git() {
        let official = Provenance {
            name: "shadow".to_string(),
            source: ProvenanceSource::Official {
                mnemic_version: "0.1.2".to_string(),
            },
            files: vec![ProvenanceFile {
                path: "types/shadow.toml".to_string(),
                sha256: "ab".repeat(32),
            }],
        };
        assert_eq!(
            parse_provenance(&render_provenance(&official)).unwrap(),
            official
        );
        let git = Provenance {
            name: "shadow".to_string(),
            source: ProvenanceSource::Git {
                url: "https://example.org/o/r.git".to_string(),
                path: "contrib/types/shadow".to_string(),
                git_ref: Some("v1".to_string()),
                commit: "a".repeat(40),
            },
            files: official.files.clone(),
        };
        assert_eq!(parse_provenance(&render_provenance(&git)).unwrap(), git);
    }

    fn embedded<'a>(entries: &'a [PackageEntry<'a>]) -> Package<'a> {
        package(entries)
    }

    #[test]
    fn status_available_when_the_vault_has_no_declaration() {
        let entries = [
            file("shadow.toml", b"shipped"),
            file("skill/SKILL.md", b"skill"),
        ];
        let package = embedded(&entries);
        let vault = VaultSnapshot {
            declaration: None,
            package_toml: None,
            siblings: &[],
        };
        let row = classify("shadow", Some(&package), &vault, "0.1.2");
        assert_eq!(row.status, TypeStatus::Available);
        assert!(row.has_skill);
        assert!(row.upstream.is_none());
        assert!(matches!(row.source, Some(RowSource::Official { .. })));
    }

    #[test]
    fn status_unmanaged_adoptable_only_when_bytes_match() {
        let entries = [file("shadow.toml", b"shipped")];
        let package = embedded(&entries);
        let same = b"shipped".as_slice();
        let vault = VaultSnapshot {
            declaration: Some(same),
            package_toml: None,
            siblings: &[],
        };
        let row = classify("shadow", Some(&package), &vault, "0.1.2");
        assert_eq!(row.status, TypeStatus::Unmanaged);
        assert_eq!(row.adoptable, Some(true));
        assert!(row.source.is_none());

        let different = b"local".as_slice();
        let vault = VaultSnapshot {
            declaration: Some(different),
            package_toml: None,
            siblings: &[],
        };
        let row = classify("shadow", Some(&package), &vault, "0.1.2");
        assert_eq!(row.adoptable, Some(false));
    }

    #[test]
    fn status_up_to_date_when_hashes_match() {
        let decl = b"shipped";
        let skill = b"skill";
        let entries = [file("shadow.toml", decl), file("skill/SKILL.md", skill)];
        let package = embedded(&entries);
        let provenance = Provenance {
            name: "shadow".to_string(),
            source: ProvenanceSource::Official {
                mnemic_version: "0.1.2".to_string(),
            },
            files: vec![
                ProvenanceFile {
                    path: "types/shadow.toml".to_string(),
                    sha256: sha256_hex(decl),
                },
                ProvenanceFile {
                    path: "types/shadow/skill/SKILL.md".to_string(),
                    sha256: sha256_hex(skill),
                },
            ],
        };
        let text = render_provenance(&provenance);
        let sibling = VaultFile {
            path: "types/shadow/skill/SKILL.md",
            bytes: skill,
        };
        let vault = VaultSnapshot {
            declaration: Some(decl),
            package_toml: Some(Ok(text.as_bytes())),
            siblings: &[sibling],
        };
        let row = classify("shadow", Some(&package), &vault, "0.1.2");
        assert_eq!(row.status, TypeStatus::UpToDate);
        assert_eq!(row.upstream, Some(Upstream::Same));
        assert!(row.edited_files.is_empty());
        assert!(row.commit.is_none());
    }

    #[test]
    fn status_edited_lists_modified_missing_and_added() {
        let decl = b"shipped";
        let skill = b"skill";
        let entries = [
            file("shadow.toml", decl),
            file("skill/SKILL.md", skill),
            file("skill/OTHER.md", b"other"),
        ];
        let package = embedded(&entries);
        let provenance = Provenance {
            name: "shadow".to_string(),
            source: ProvenanceSource::Official {
                mnemic_version: "0.1.2".to_string(),
            },
            files: package
                .files
                .iter()
                .map(|file| ProvenanceFile {
                    path: if file.path == "shadow.toml" {
                        "types/shadow.toml".to_string()
                    } else {
                        format!("types/shadow/{}", file.path)
                    },
                    sha256: file.sha256.clone(),
                })
                .collect(),
        };
        let text = render_provenance(&provenance);
        let siblings = [
            VaultFile {
                path: "types/shadow/skill/SKILL.md",
                bytes: b"changed",
            },
            VaultFile {
                path: "types/shadow/skill/NEW.md",
                bytes: b"new",
            },
        ];
        let vault = VaultSnapshot {
            declaration: Some(decl),
            package_toml: Some(Ok(text.as_bytes())),
            siblings: &siblings,
        };
        let row = classify("shadow", Some(&package), &vault, "0.1.2");
        assert_eq!(row.status, TypeStatus::Edited);
        let changes: Vec<_> = row
            .edited_files
            .iter()
            .map(|file| (file.path.as_str(), file.change))
            .collect();
        assert!(changes.contains(&("types/shadow/skill/SKILL.md", FileChange::Modified)));
        assert!(changes.contains(&("types/shadow/skill/OTHER.md", FileChange::Missing)));
        assert!(changes.contains(&("types/shadow/skill/NEW.md", FileChange::Added)));
    }

    #[test]
    fn status_outdated_when_recorded_hash_is_older_and_the_file_matches_it() {
        let shipped = b"new-official";
        let older = b"old-official";
        let entries = [file("shadow.toml", shipped)];
        let package = embedded(&entries);
        let provenance = Provenance {
            name: "shadow".to_string(),
            source: ProvenanceSource::Official {
                mnemic_version: "0.1.0".to_string(),
            },
            files: vec![ProvenanceFile {
                path: "types/shadow.toml".to_string(),
                sha256: sha256_hex(older),
            }],
        };
        let text = render_provenance(&provenance);
        let vault = VaultSnapshot {
            declaration: Some(older),
            package_toml: Some(Ok(text.as_bytes())),
            siblings: &[],
        };
        let row = classify("shadow", Some(&package), &vault, "0.1.2");
        assert_eq!(row.status, TypeStatus::Outdated);
        assert_eq!(row.upstream, Some(Upstream::Newer));
    }

    #[test]
    fn status_invalid_names_a_bad_package_toml() {
        let entries = [file("shadow.toml", b"shipped")];
        let package = embedded(&entries);
        let bad = b"this is not toml";
        let vault = VaultSnapshot {
            declaration: Some(b"shipped"),
            package_toml: Some(Ok(bad)),
            siblings: &[],
        };
        let row = classify("shadow", Some(&package), &vault, "0.1.2");
        assert_eq!(row.status, TypeStatus::Invalid);
        assert!(row.message.unwrap().contains("package.toml"));

        let provenance = Provenance {
            name: "other".to_string(),
            source: ProvenanceSource::Official {
                mnemic_version: "0.1.2".to_string(),
            },
            files: vec![ProvenanceFile {
                path: "types/shadow.toml".to_string(),
                sha256: sha256_hex(b"shipped"),
            }],
        };
        let text = render_provenance(&provenance);
        let vault = VaultSnapshot {
            declaration: Some(b"shipped"),
            package_toml: Some(Ok(text.as_bytes())),
            siblings: &[],
        };
        let row = classify("shadow", Some(&package), &vault, "0.1.2");
        assert_eq!(row.status, TypeStatus::Invalid);

        let provenance = Provenance {
            name: "shadow".to_string(),
            source: ProvenanceSource::Official {
                mnemic_version: "0.1.2".to_string(),
            },
            files: vec![ProvenanceFile {
                path: "types/../shadow.toml".to_string(),
                sha256: sha256_hex(b"shipped"),
            }],
        };
        let text = render_provenance(&provenance);
        let vault = VaultSnapshot {
            declaration: Some(b"shipped"),
            package_toml: Some(Ok(text.as_bytes())),
            siblings: &[],
        };
        let row = classify("shadow", Some(&package), &vault, "0.1.2");
        assert_eq!(row.status, TypeStatus::Invalid);
        assert!(row.message.unwrap().contains("types/../shadow.toml"));
    }
}
