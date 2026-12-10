use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use thiserror::Error;
use toml::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    types: BTreeMap<String, TypeDef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeDef {
    pub name: String,
    pub schema_version: u64,
    pub folders: Vec<String>,
    pub timeline: bool,
    pub states: Vec<String>,
    pub fields: Vec<FieldDef>,
    /// Body for `new`. Missing or empty (after trim) is `MISSING_TEMPLATE` at create time.
    pub template: Option<String>,
    /// File name of the one note under `<folder>/<dir>/` when this type owns a directory.
    pub entry: Option<String>,
    /// When true, `check` resolves `![[...]]` embeds in `*.md` data files under `folder`.
    pub check_data_embeds: bool,
}

/// Entry folders from a resolved pack. Built once per walk.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EntryRules {
    by_folder: BTreeMap<String, String>,
    embed_folders: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDef {
    pub name: String,
    pub kind: FieldKind,
    pub required: bool,
    pub target: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    String,
    Strings,
    Date,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PackError {
    #[error("pack {name}: {message}")]
    Invalid { name: String, message: String },
}

impl Pack {
    pub fn get(&self, name: &str) -> Option<&TypeDef> {
        self.types.get(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.types.keys().map(String::as_str)
    }

    /// Same-name entries replace the declaration whole. Folder strings must stay unique.
    pub fn overlay(mut self, overlay: Pack) -> Result<Pack, PackError> {
        for (name, def) in overlay.types {
            self.types.insert(name, def);
        }
        self.ensure_unique_folders()?;
        Ok(self)
    }

    fn ensure_unique_folders(&self) -> Result<(), PackError> {
        let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
        for def in self.types.values() {
            for folder in &def.folders {
                if let Some(other) = seen.insert(folder.as_str(), def.name.as_str()) {
                    let (left, right) = if other <= def.name.as_str() {
                        (other, def.name.as_str())
                    } else {
                        (def.name.as_str(), other)
                    };
                    return Err(invalid(
                        "types",
                        format!("folder {folder} claimed by {left} and {right}"),
                    ));
                }
            }
        }
        Ok(())
    }
}

pub fn core_pack() -> Result<Pack, PackError> {
    load_pack([
        ("decision", include_str!("../pack/core/decision.toml")),
        ("note", include_str!("../pack/core/note.toml")),
        ("org", include_str!("../pack/core/org.toml")),
        ("person", include_str!("../pack/core/person.toml")),
        ("place", include_str!("../pack/core/place.toml")),
        ("project", include_str!("../pack/core/project.toml")),
        ("source", include_str!("../pack/core/source.toml")),
    ])
}

pub fn resolve_pack(vault_root: &Path) -> Result<Pack, PackError> {
    let core = core_pack()?;
    let dir = vault_root.join("types");
    match fs::symlink_metadata(&dir) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(core),
        Err(_) => return Err(confined("types")),
        Ok(meta) if meta.file_type().is_symlink() => return Err(confined("types")),
        Ok(meta) if !meta.is_dir() => return Ok(core),
        Ok(_) => {}
    }
    if crate::vault::canonicalize_within(vault_root, &dir).is_err() {
        return Err(confined("types"));
    }
    core.overlay(load_overlay_dir(vault_root)?)
}

pub fn load_overlay_dir(vault_root: &Path) -> Result<Pack, PackError> {
    let dir = vault_root.join("types");
    let mut paths = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|_| confined("types"))?;
    for entry in entries {
        let entry = entry.map_err(|_| confined("types"))?;
        let name = entry.file_name();
        let Some(file_name) = name.to_str() else {
            continue;
        };
        let Some(type_name) = file_name.strip_suffix(".toml") else {
            if let Some(stem) = file_name.strip_suffix(".md") {
                let rel = format!("types/{file_name}");
                let path = entry.path();
                let meta = fs::symlink_metadata(&path).map_err(|_| confined(&rel))?;
                let kind = meta.file_type();
                if kind.is_symlink() || kind.is_file() {
                    return Err(leftover_markdown(&rel, stem));
                }
            }
            continue;
        };
        let rel = format!("types/{file_name}");
        if !plain_type_name(type_name) {
            return Err(confined(&rel));
        }
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|_| confined(&rel))?;
        if meta.file_type().is_symlink() {
            return Err(confined(&rel));
        }
        if !meta.is_file() {
            continue;
        }
        if crate::vault::canonicalize_within(vault_root, &path).is_err() {
            return Err(confined(&rel));
        }
        paths.push((type_name.to_string(), path, rel));
    }
    paths.sort();
    let mut loaded = Vec::with_capacity(paths.len());
    for (name, path, rel) in paths {
        let text = fs::read_to_string(&path).map_err(|_| confined(&rel))?;
        loaded.push((name, text));
    }
    let files: Vec<(&str, &str)> = loaded
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    load_pack(files)
}

fn leftover_markdown(rel: &str, stem: &str) -> PackError {
    invalid(
        rel,
        format!("move the body into the template key of types/{stem}.toml"),
    )
}

fn plain_type_name(name: &str) -> bool {
    match name.chars().next() {
        Some(first) if first != '.' => {
            !name.contains('/') && !name.contains('\\') && !name.contains("..")
        }
        _ => false,
    }
}

fn confined(rel: &str) -> PackError {
    invalid(rel, rel)
}

pub fn load_pack<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<Pack, PackError> {
    let mut types = BTreeMap::new();
    for (name, text) in files {
        let def = parse_type(name, text)?;
        if types.insert(def.name.clone(), def).is_some() {
            return Err(invalid(name, "duplicate type"));
        }
    }
    let pack = Pack { types };
    pack.ensure_unique_folders()?;
    Ok(pack)
}

fn parse_type(name: &str, text: &str) -> Result<TypeDef, PackError> {
    let value: Value = toml::from_str(text).map_err(|err| invalid(name, err.to_string()))?;
    let Some(table) = value.as_table() else {
        return Err(invalid(name, "type file is not a table"));
    };
    require_keys(
        name,
        table,
        &[
            "schema_version",
            "folder",
            "timeline",
            "state",
            "field",
            "template",
            "entry",
            "check_data_embeds",
        ],
    )?;
    let schema_version = required_int(name, table, "schema_version")?;
    if schema_version < 1 {
        return Err(invalid(name, "schema_version must be >= 1"));
    }
    let schema_version =
        u64::try_from(schema_version).map_err(|_| invalid(name, "schema_version must be >= 1"))?;
    let folders = folders(name, table.get("folder"))?;
    let timeline = table
        .get("timeline")
        .and_then(Value::as_bool)
        .ok_or_else(|| invalid(name, "timeline must be a boolean"))?;
    let states = states(name, table.get("state"))?;
    let fields = fields(name, table.get("field"))?;
    let template = match table.get("template") {
        None => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => return Err(invalid(name, "template must be a string")),
    };
    let entry = entry_name(name, table.get("entry"), table.get("folder"))?;
    let check_data_embeds = match table.get("check_data_embeds") {
        None => false,
        Some(Value::Boolean(flag)) => *flag,
        Some(_) => return Err(entry_invalid(name, "check_data_embeds must be a boolean")),
    };
    if table.contains_key("check_data_embeds") && entry.is_none() {
        return Err(entry_invalid(name, "check_data_embeds requires entry"));
    }
    Ok(TypeDef {
        name: name.to_string(),
        schema_version,
        folders,
        timeline,
        states,
        fields,
        template,
        entry,
        check_data_embeds,
    })
}

fn entry_name(
    name: &str,
    entry: Option<&Value>,
    folder: Option<&Value>,
) -> Result<Option<String>, PackError> {
    let Some(value) = entry else {
        return Ok(None);
    };
    let Some(file_name) = value.as_str() else {
        return Err(entry_invalid(name, "entry must be a string"));
    };
    if !file_name.ends_with(".md")
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name == ".md"
    {
        return Err(entry_invalid(
            name,
            "entry must be one .md file name with no slash",
        ));
    }
    if file_name == "README.md" || file_name == "AGENTS.md" {
        return Err(entry_invalid(
            name,
            "entry must not be README.md or AGENTS.md",
        ));
    }
    match folder {
        Some(Value::String(folder)) if !folder.is_empty() => Ok(Some(file_name.to_string())),
        _ => Err(entry_invalid(
            name,
            "entry requires folder to be one string",
        )),
    }
}

fn entry_invalid(name: &str, message: &str) -> PackError {
    invalid(name, format!("types/{name}.toml: {message}"))
}

impl EntryRules {
    pub fn from_pack(pack: &Pack) -> Self {
        let mut by_folder = BTreeMap::new();
        let mut embed_folders = BTreeSet::new();
        for def in pack.types.values() {
            let Some(entry) = &def.entry else {
                continue;
            };
            let [folder] = def.folders.as_slice() else {
                continue;
            };
            if def.check_data_embeds {
                embed_folders.insert(folder.clone());
            }
            by_folder.insert(folder.clone(), entry.clone());
        }
        Self {
            by_folder,
            embed_folders,
        }
    }

    /// `Some(true)` when `rel` is `<folder>/<dir>/<entry>`.
    /// `Some(false)` when `rel` sits in an entry folder and is not that note.
    pub fn entry_note(&self, rel: &str) -> Option<bool> {
        let mut folders: Vec<_> = self.by_folder.iter().collect();
        folders.sort_by_key(|(folder, _)| std::cmp::Reverse(folder.len()));
        let parts: Vec<&str> = rel.split('/').filter(|part| !part.is_empty()).collect();
        for (folder, entry) in folders {
            let folder_parts: Vec<&str> =
                folder.split('/').filter(|part| !part.is_empty()).collect();
            if parts.len() < folder_parts.len() || parts[..folder_parts.len()] != folder_parts[..] {
                continue;
            }
            let rest = &parts[folder_parts.len()..];
            if rest.len() == 2 && rest[1] == entry.as_str() {
                return Some(true);
            }
            return Some(false);
        }
        None
    }

    /// `*.md` under an opted-in entry folder, other than that folder's entry note.
    pub fn embed_data_file(&self, rel: &str) -> bool {
        if !rel.ends_with(".md") || rel.split('/').any(|part| part.starts_with('.')) {
            return false;
        }
        let parts: Vec<&str> = rel.split('/').filter(|part| !part.is_empty()).collect();
        let mut folders: Vec<_> = self.embed_folders.iter().collect();
        folders.sort_by_key(|folder| std::cmp::Reverse(folder.len()));
        for folder in folders {
            let folder_parts: Vec<&str> =
                folder.split('/').filter(|part| !part.is_empty()).collect();
            if parts.len() <= folder_parts.len() || parts[..folder_parts.len()] != folder_parts[..]
            {
                continue;
            }
            return self.entry_note(rel) != Some(true);
        }
        false
    }

    /// Map `<folder>/<dir>` and `<folder>/<dir>/<entry>` to the entry note path.
    pub fn canonical_note(&self, rel: &str) -> Option<String> {
        let mut folders: Vec<_> = self.by_folder.iter().collect();
        folders.sort_by_key(|(folder, _)| std::cmp::Reverse(folder.len()));
        let parts: Vec<&str> = rel.split('/').filter(|part| !part.is_empty()).collect();
        for (folder, entry) in folders {
            let folder_parts: Vec<&str> =
                folder.split('/').filter(|part| !part.is_empty()).collect();
            if parts.len() < folder_parts.len() || parts[..folder_parts.len()] != folder_parts[..] {
                continue;
            }
            let rest = &parts[folder_parts.len()..];
            if rest.len() == 1 || (rest.len() == 2 && rest[1] == entry.as_str()) {
                return Some(format!("{folder}/{}/{}", rest[0], entry));
            }
            return None;
        }
        None
    }

    pub fn covers(&self, rel: &str) -> bool {
        let rel = rel.trim_end_matches('/');
        self.by_folder
            .keys()
            .any(|folder| rel == folder.as_str() || rel.starts_with(&format!("{folder}/")))
    }
}

fn folders(name: &str, value: Option<&Value>) -> Result<Vec<String>, PackError> {
    match value {
        Some(Value::String(folder)) if !folder.is_empty() => Ok(vec![folder.clone()]),
        Some(Value::Array(items)) if !items.is_empty() => {
            let mut folders = Vec::with_capacity(items.len());
            for item in items {
                match item.as_str() {
                    Some(folder) if !folder.is_empty() => folders.push(folder.to_string()),
                    _ => return Err(invalid(name, "folder entries must be non-empty strings")),
                }
            }
            Ok(folders)
        }
        _ => Err(invalid(
            name,
            "folder must be a string or a list of strings",
        )),
    }
}

fn states(name: &str, value: Option<&Value>) -> Result<Vec<String>, PackError> {
    let Some(table) = value.and_then(Value::as_table) else {
        return Err(invalid(name, "state must be a table"));
    };
    require_keys(name, table, &["values"])?;
    let Some(items) = table.get("values").and_then(Value::as_array) else {
        return Err(invalid(name, "state.values must be a list"));
    };
    if items.is_empty() {
        return Err(invalid(name, "state.values must not be empty"));
    }
    let mut seen = BTreeSet::new();
    let mut states = Vec::with_capacity(items.len());
    for item in items {
        match item.as_str() {
            Some(state) if !state.is_empty() && seen.insert(state.to_string()) => {
                states.push(state.to_string());
            }
            Some(_) => return Err(invalid(name, "state values must be unique and non-empty")),
            None => return Err(invalid(name, "state values must be strings")),
        }
    }
    Ok(states)
}

fn fields(name: &str, value: Option<&Value>) -> Result<Vec<FieldDef>, PackError> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Err(invalid(name, "field must be an array"));
    };
    let mut fields = Vec::with_capacity(items.len());
    let mut seen = BTreeSet::new();
    for item in items {
        let Some(table) = item.as_table() else {
            return Err(invalid(name, "field entry must be a table"));
        };
        require_keys(name, table, &["name", "type", "required", "target"])?;
        if table.contains_key("target") {
            require_keys(name, table, &["name", "type", "required", "target"])?;
        } else {
            require_keys(name, table, &["name", "type", "required"])?;
        }
        let field_name = table
            .get("name")
            .and_then(Value::as_str)
            .filter(|field| !field.is_empty())
            .ok_or_else(|| invalid(name, "field name must be a non-empty string"))?;
        if !seen.insert(field_name.to_string()) {
            return Err(invalid(name, format!("duplicate field {field_name}")));
        }
        let kind = match table.get("type").and_then(Value::as_str) {
            Some("string") => FieldKind::String,
            Some("strings") => FieldKind::Strings,
            Some("date") => FieldKind::Date,
            _ => return Err(invalid(name, "field type must be string, strings, or date")),
        };
        let required = table
            .get("required")
            .and_then(Value::as_bool)
            .ok_or_else(|| invalid(name, "field required must be a boolean"))?;
        let target = match table.get("target") {
            None => None,
            Some(Value::String(target)) if !target.is_empty() => Some(target.clone()),
            _ => return Err(invalid(name, "field target must be a non-empty string")),
        };
        fields.push(FieldDef {
            name: field_name.to_string(),
            kind,
            required,
            target,
        });
    }
    Ok(fields)
}

fn require_keys(
    name: &str,
    table: &toml::map::Map<String, Value>,
    allowed: &[&str],
) -> Result<(), PackError> {
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid(name, format!("unknown key {key}")));
        }
    }
    Ok(())
}

fn required_int(
    name: &str,
    table: &toml::map::Map<String, Value>,
    key: &str,
) -> Result<i64, PackError> {
    table
        .get(key)
        .and_then(Value::as_integer)
        .ok_or_else(|| invalid(name, format!("{key} must be an integer")))
}

fn invalid(name: &str, message: impl Into<String>) -> PackError {
    PackError::Invalid {
        name: name.to_string(),
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_pack_loads_seven_types() {
        let pack = core_pack().expect("core pack");
        let names: Vec<_> = pack.names().collect();
        assert_eq!(
            names,
            ["decision", "note", "org", "person", "place", "project", "source"]
        );
        assert_eq!(pack.get("note").expect("note").folders, ["inbox", "notes"]);
        let source = pack.get("source").expect("source");
        assert!(source.fields.iter().any(|field| {
            field.name == "sha256" && field.kind == FieldKind::String && field.target.is_none()
        }));
        assert!(pack.get("decision").expect("decision").timeline);
        assert_eq!(
            pack.get("person").expect("person").folders,
            ["people".to_string()]
        );
    }

    #[test]
    fn malformed_pack_toml_is_invalid() {
        let err = load_pack([("person", "folder = [")]).expect_err("toml");
        assert!(matches!(err, PackError::Invalid { .. }));
    }

    fn built_in_template<'a>(pack: &'a Pack, name: &str) -> &'a str {
        pack.get(name)
            .and_then(|def| def.template.as_deref())
            .unwrap_or_else(|| panic!("missing template {name}"))
    }

    #[test]
    fn built_in_templates_are_body_only_markdown() {
        let pack = core_pack().expect("core pack");
        for name in pack.names() {
            let body = built_in_template(&pack, name);
            assert!(!body.contains("{{"), "{name}");
            assert!(!body.contains("---"), "{name}");
            assert!(!body.contains("visibility"), "{name}");
        }
    }

    #[test]
    fn every_built_in_template_is_more_than_one_sentence() {
        let pack = core_pack().expect("core pack");
        for name in pack.names() {
            let body = built_in_template(&pack, name);
            let sentences = body
                .chars()
                .filter(|ch| matches!(ch, '.' | '!' | '?'))
                .count();
            assert!(sentences > 1, "{name} template is one sentence: {body:?}");
            assert_ne!(body.trim(), format!("A {name}."));
        }
    }

    #[test]
    fn same_name_overlay_replaces_the_declaration_whole() {
        let base = core_pack().expect("core");
        let overlay = load_pack([(
            "person",
            "schema_version = 1\nfolder = \"folks\"\ntimeline = false\n[state]\nvalues = [\"current\"]\n[[field]]\nname = \"badge\"\ntype = \"string\"\nrequired = true\n",
        )])
        .expect("overlay");
        let custom = load_pack([(
            "quest",
            "schema_version = 1\nfolder = \"quests\"\ntimeline = false\nfield = []\n[state]\nvalues = [\"open\"]\n",
        )])
        .expect("custom");
        let merged = base
            .overlay(overlay)
            .expect("replace")
            .overlay(custom)
            .expect("add");
        let person = merged.get("person").expect("person");
        assert_eq!(person.folders, ["folks"]);
        assert_eq!(person.schema_version, 1);
        assert_eq!(person.fields.len(), 1);
        assert_eq!(person.fields[0].name, "badge");
        assert!(person.fields[0].required);
        assert_eq!(merged.get("quest").expect("quest").folders, ["quests"]);
        assert_eq!(
            merged.get("note").expect("note").folders,
            ["inbox".to_string(), "notes".to_string()]
        );
    }

    #[test]
    fn lower_overlay_schema_version_is_the_loaded_declaration() {
        let base = load_pack([(
            "person",
            "schema_version = 2\nfolder = \"people\"\ntimeline = false\nfield = []\n[state]\nvalues = [\"current\"]\n",
        )])
        .expect("base");
        let overlay = load_pack([(
            "person",
            "schema_version = 1\nfolder = \"people\"\ntimeline = false\nfield = []\n[state]\nvalues = [\"current\"]\n",
        )])
        .expect("overlay");
        let merged = base.overlay(overlay).expect("lower version is valid");
        assert_eq!(merged.get("person").expect("person").schema_version, 1);
    }

    #[test]
    fn good_fixture_bodies_match_shipped_templates() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/good");
        let notes = [
            ("decisions/folder.md", "decision"),
            ("notes/scratch.md", "note"),
            ("orgs/rivendell.md", "org"),
            ("people/ada.md", "person"),
            ("places/shire.md", "place"),
            ("projects/mnemic.md", "project"),
            ("sources/blob.md", "source"),
        ];
        for (rel, type_name) in notes {
            let text = fs::read_to_string(root.join(rel)).expect(rel);
            let note = crate::frontmatter::parse_note(&text).expect(rel);
            assert_eq!(
                note.body,
                built_in_template(&core_pack().expect("core"), type_name),
                "{rel}"
            );
        }
    }

    fn scratch_vault(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mnemic-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("types")).expect("dir");
        dir
    }

    const QUEST_TOML: &str = "schema_version = 1\nfolder = \"quests\"\ntimeline = false\nfield = []\n[state]\nvalues = [\"open\"]\n";

    fn quest_with_template(template: &str) -> String {
        format!("schema_version = 1\nfolder = \"quests\"\ntimeline = false\ntemplate = \"{template}\"\nfield = []\n[state]\nvalues = [\"open\"]\n")
    }

    #[test]
    fn overlay_template_key_is_the_body() {
        let dir = scratch_vault("template-key");
        fs::write(
            dir.join("types/quest.toml"),
            quest_with_template("Bring the ring.\\n"),
        )
        .expect("write");
        let pack = resolve_pack(&dir).expect("pack");
        assert_eq!(
            pack.get("quest").expect("quest").template.as_deref(),
            Some("Bring the ring.\n")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn overlay_without_template_key_still_loads() {
        let dir = scratch_vault("no-template");
        fs::write(dir.join("types/quest.toml"), QUEST_TOML).expect("write");
        let pack = resolve_pack(&dir).expect("pack");
        assert_eq!(pack.get("quest").expect("quest").template, None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_template_string_is_stored_for_new_to_reject() {
        let dir = scratch_vault("empty-template");
        fs::write(dir.join("types/quest.toml"), quest_with_template("   ")).expect("write");
        let pack = resolve_pack(&dir).expect("pack");
        let template = pack.get("quest").expect("quest").template.as_deref();
        assert_eq!(template, Some("   "));
        assert!(template.unwrap_or("").trim().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn leftover_markdown_is_invalid_pack() {
        let dir = scratch_vault("leftover-md");
        fs::write(dir.join("types/quest.toml"), QUEST_TOML).expect("toml");
        fs::write(dir.join("types/quest.md"), "Old body.\n").expect("md");
        let err = resolve_pack(&dir).expect_err("leftover");
        let message = err.to_string();
        assert!(message.contains("types/quest.md"), "{message}");
        assert!(
            message.contains("move the body into the template key of types/quest.toml"),
            "{message}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn orphan_markdown_under_types_is_invalid_pack() {
        let dir = scratch_vault("orphan-md");
        fs::write(dir.join("types/quest.md"), "Old body.\n").expect("md");
        let err = resolve_pack(&dir).expect_err("orphan");
        let message = err.to_string();
        assert!(message.contains("types/quest.md"), "{message}");
        assert!(
            message.contains("template key of types/quest.toml"),
            "{message}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_in_a_types_subdirectory_is_ignored() {
        let dir = scratch_vault("nested-md");
        fs::create_dir_all(dir.join("types/extra")).expect("subdir");
        fs::write(dir.join("types/extra/quest.md"), "Nested.\n").expect("md");
        let pack = resolve_pack(&dir).expect("pack");
        assert!(pack.get("person").is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn folder_clash_is_invalid_pack() {
        let base = core_pack().expect("core");
        let overlay = load_pack([(
            "person",
            "schema_version = 1\nfolder = \"notes\"\ntimeline = false\nfield = []\n[state]\nvalues = [\"current\"]\n",
        )])
        .expect("overlay");
        let err = base.overlay(overlay).expect_err("clash");
        assert!(matches!(err, PackError::Invalid { .. }));
        assert!(err.to_string().contains("notes"));
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_markdown_under_types_is_invalid_pack() {
        use std::os::unix::fs::symlink;

        let root = scratch_vault("template-link");
        let outside = root.join("outside.md");
        fs::write(&outside, "SECRET_TEMPLATE_LINK\n").expect("outside");
        symlink(&outside, root.join("types/quest.md")).expect("symlink");
        let err = resolve_pack(&root).expect_err("symlink");
        let message = err.to_string();
        assert!(message.contains("types/quest.md"), "{message}");
        assert!(
            message.contains("template key of types/quest.toml"),
            "{message}"
        );
        assert!(!message.contains("SECRET_TEMPLATE_LINK"), "{message}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn folder_must_be_string_or_list() {
        let text = "schema_version = 1\nfolder = 1\ntimeline = false\n[state]\nvalues = [\"a\"]\nfield = []\n";
        let err = load_pack([("note", text)]).expect_err("folder");
        assert!(matches!(err, PackError::Invalid { .. }));
    }

    fn dossier(extra: &str) -> String {
        format!(
            "schema_version = 1\n{extra}timeline = false\ntemplate = \"A dossier.\\n\\nMore.\\n\"\nfield = []\n[state]\nvalues = [\"open\"]\n"
        )
    }

    #[test]
    fn entry_requires_one_file_name_and_one_folder_string() {
        let shapes = [
            "folder = [\"dossiers\"]\nentry = \"PROFILE.md\"\n",
            "folder = \"dossiers\"\nentry = \"sub/PROFILE.md\"\n",
            "folder = \"dossiers\"\nentry = \"PROFILE\"\n",
            "folder = \"dossiers\"\nentry = \"README.md\"\n",
        ];
        for shape in shapes {
            let text = dossier(shape);
            let err = load_pack([("dossier", text.as_str())]).expect_err(shape);
            let message = err.to_string();
            assert!(message.contains("types/dossier.toml"), "{shape} {message}");
        }
        let ok_text = dossier("folder = \"dossiers\"\nentry = \"PROFILE.md\"\n");
        let ok = load_pack([("dossier", ok_text.as_str())]).expect("entry");
        assert_eq!(
            ok.get("dossier").expect("dossier").entry.as_deref(),
            Some("PROFILE.md")
        );
    }

    #[test]
    fn two_entry_types_cannot_share_a_folder() {
        let left = dossier("folder = \"dossiers\"\nentry = \"PROFILE.md\"\n");
        let right = "schema_version = 1\nfolder = \"dossiers\"\nentry = \"PAGE.md\"\ntimeline = false\nfield = []\n[state]\nvalues = [\"open\"]\n";
        let err =
            load_pack([("dossier", left.as_str()), ("folio", right)]).expect_err("shared folder");
        assert!(err.to_string().contains("dossiers"), "{err}");
    }

    #[test]
    fn check_data_embeds_defaults_false_and_requires_entry_and_a_boolean() {
        let plain = dossier("folder = \"dossiers\"\nentry = \"PROFILE.md\"\n");
        let pack = load_pack([("dossier", plain.as_str())]).expect("entry");
        assert!(!pack.get("dossier").expect("dossier").check_data_embeds);

        let on =
            dossier("folder = \"dossiers\"\nentry = \"PROFILE.md\"\ncheck_data_embeds = true\n");
        let pack = load_pack([("dossier", on.as_str())]).expect("opt in");
        assert!(pack.get("dossier").expect("dossier").check_data_embeds);

        let off =
            dossier("folder = \"dossiers\"\nentry = \"PROFILE.md\"\ncheck_data_embeds = false\n");
        let pack = load_pack([("dossier", off.as_str())]).expect("opt out");
        assert!(!pack.get("dossier").expect("dossier").check_data_embeds);

        let missing_entry = dossier("folder = \"dossiers\"\ncheck_data_embeds = true\n");
        let err = load_pack([("dossier", missing_entry.as_str())]).expect_err("no entry");
        let message = err.to_string();
        assert!(message.contains("types/dossier.toml"), "{message}");
        assert!(
            message.contains("check_data_embeds requires entry"),
            "{message}"
        );

        let not_bool =
            dossier("folder = \"dossiers\"\nentry = \"PROFILE.md\"\ncheck_data_embeds = \"yes\"\n");
        let err = load_pack([("dossier", not_bool.as_str())]).expect_err("not a boolean");
        let message = err.to_string();
        assert!(message.contains("types/dossier.toml"), "{message}");
        assert!(
            message.contains("check_data_embeds must be a boolean"),
            "{message}"
        );
    }
}
