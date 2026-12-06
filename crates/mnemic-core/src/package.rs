//! Custom type packages: layout, provenance, and status.
//!
//! Callers hand the reader `(path, bytes)` pairs. This module does not open a vault.

use std::collections::BTreeMap;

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

/// Status rules 1 to 4, official half of 5, and 6. Git rows keep `upstream: unknown`.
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
