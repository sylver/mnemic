use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

/// Top-level `mnemic check --json` document.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CheckEnvelope {
    pub ok: bool,
    pub data: Option<CheckData>,
    pub error: Option<ErrorObject>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CheckData {
    pub errors: Vec<Finding>,
    pub warnings: Vec<Finding>,
    /// Present on `check --fix`. Empty when that run wrote nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<Vec<FixChange>>,
}

/// One key `check --fix` inserted. `old` is null. Existing values are not replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FixChange {
    pub path: String,
    pub field: FixField,
    pub old: Option<String>,
    pub new: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub enum FixField {
    #[serde(rename = "id")]
    Id,
    #[serde(rename = "type")]
    Type,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Finding {
    pub code: FindingCode,
    pub message: String,
    pub path: String,
    /// Wikilink or typed-link text when `code` is `AMBIGUOUS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Sorted candidate paths when `code` is `AMBIGUOUS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matches: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ErrorObject {
    pub code: EnvelopeCode,
    pub message: String,
    pub details: BTreeMap<String, Value>,
}

/// Per-note and later vault-wide check codes. These appear in `data.errors`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
pub enum FindingCode {
    #[serde(rename = "BAD_FRONTMATTER")]
    BadFrontmatter,
    #[serde(rename = "BAD_ID")]
    BadId,
    #[serde(rename = "MISSING_FIELD")]
    MissingField,
    #[serde(rename = "UNKNOWN_TYPE")]
    UnknownType,
    #[serde(rename = "ALIAS_CONTACT")]
    AliasContact,
    #[serde(rename = "SCHEMA_VERSION_AHEAD")]
    SchemaVersionAhead,
    #[serde(rename = "INVALID_PACK")]
    InvalidPack,
    #[serde(rename = "DUPLICATE_ID")]
    DuplicateId,
    #[serde(rename = "ALIAS_NOT_UNIQUE")]
    AliasNotUnique,
    #[serde(rename = "SUPERSEDED_WITHOUT_INCOMING")]
    SupersededWithoutIncoming,
    #[serde(rename = "SUPERSEDES_CYCLE")]
    SupersedesCycle,
    #[serde(rename = "BROKEN_LINK")]
    BrokenLink,
    #[serde(rename = "SHA256_DRIFT")]
    Sha256Drift,
    #[serde(rename = "AMBIGUOUS")]
    Ambiguous,
}

/// One `EnvelopeCode`: variant, JSON name, process exit, and contract-table rank.
///
/// Adding a variant means adding one arm here. The enum, `exit_code`, and
/// `envelope_codes` are all generated from these arms, so a new code cannot
/// compile until it is listed, and it then appears in both renderers.
macro_rules! envelope_code_table {
    ($(($variant:ident, $name:literal, $exit:expr, $rank:expr),)+) => {
        /// Codes on `error.code`. Findings use `CHECK_FAILED`. The rest are fatal.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
        pub enum EnvelopeCode {
            $(
                #[serde(rename = $name)]
                $variant,
            )+
        }

        pub fn exit_code(code: EnvelopeCode) -> i32 {
            match code {
                $(EnvelopeCode::$variant => $exit,)+
            }
        }

        fn envelope_rank(code: EnvelopeCode) -> u8 {
            match code {
                $(EnvelopeCode::$variant => $rank,)+
            }
        }

        fn envelope_codes() -> Vec<EnvelopeCode> {
            let mut codes = vec![$(EnvelopeCode::$variant,)+];
            codes.sort_by_key(|code| envelope_rank(*code));
            codes
        }
    };
}

envelope_code_table! {
    (BadConfig, "BAD_CONFIG", 2, 2),
    (CheckFailed, "CHECK_FAILED", 2, 6),
    (Io, "IO", 1, 4),
    (LockHeld, "LOCK_HELD", 75, 5),
    (UnsupportedVaultVersion, "UNSUPPORTED_VAULT_VERSION", 2, 3),
    (Usage, "USAGE", 2, 0),
    (VaultNotFound, "VAULT_NOT_FOUND", 2, 1),
    (NestedVault, "NESTED_VAULT", 2, 7),
    (NotFound, "NOT_FOUND", 2, 8),
    (Ambiguous, "AMBIGUOUS", 2, 9),
    (TimelineDisabled, "TIMELINE_DISABLED", 2, 10),
    (TimelineHeadingAmbiguous, "TIMELINE_HEADING_AMBIGUOUS", 2, 11),
    (OutsideVault, "OUTSIDE_VAULT", 2, 12),
    (UnknownType, "UNKNOWN_TYPE", 2, 13),
    (BadId, "BAD_ID", 2, 14),
    (IdExists, "ID_EXISTS", 2, 15),
    (SlugCollision, "SLUG_COLLISION", 2, 16),
    (MissingTemplate, "MISSING_TEMPLATE", 2, 17),
    (DestExists, "DEST_EXISTS", 2, 18),
    (NoteArchived, "NOTE_ARCHIVED", 2, 19),
    (AliasNotUnique, "ALIAS_NOT_UNIQUE", 2, 20),
    (RawImmutable, "RAW_IMMUTABLE", 2, 21),
    (EntryImmutable, "ENTRY_IMMUTABLE", 2, 22),
    (InvalidPackage, "INVALID_PACKAGE", 2, 23),
    (TrustRequired, "TRUST_REQUIRED", 2, 24),
    (LocalEdits, "LOCAL_EDITS", 2, 25),
}

pub fn success_envelope() -> CheckEnvelope {
    CheckEnvelope {
        ok: true,
        data: Some(CheckData {
            errors: Vec::new(),
            warnings: Vec::new(),
            changes: None,
        }),
        error: None,
    }
}

pub fn findings_envelope(
    mut errors: Vec<Finding>,
    warnings: Vec<Finding>,
    details: BTreeMap<String, Value>,
) -> CheckEnvelope {
    errors.sort_by(|a, b| (&a.path, &a.code, &a.message).cmp(&(&b.path, &b.code, &b.message)));
    let count = errors.len();
    let label = if count == 1 { "error" } else { "errors" };
    CheckEnvelope {
        ok: false,
        data: Some(CheckData {
            errors,
            warnings,
            changes: None,
        }),
        error: Some(ErrorObject {
            code: EnvelopeCode::CheckFailed,
            message: format!("check found {count} {label}"),
            details,
        }),
    }
}

pub fn fatal_envelope(code: EnvelopeCode, message: impl Into<String>) -> CheckEnvelope {
    fatal_envelope_with(code, message, BTreeMap::new())
}

pub fn fatal_envelope_with(
    code: EnvelopeCode,
    message: impl Into<String>,
    details: BTreeMap<String, Value>,
) -> CheckEnvelope {
    CheckEnvelope {
        ok: false,
        data: None,
        error: Some(ErrorObject {
            code,
            message: message.into(),
            details,
        }),
    }
}

pub fn to_json(envelope: &CheckEnvelope) -> Result<String, serde_json::Error> {
    let mut text = serde_json::to_string_pretty(envelope)?;
    text.push('\n');
    Ok(text)
}

pub fn render_contract() -> Result<(String, String), serde_json::Error> {
    let schema = schemars::schema_for!(CheckEnvelope);
    let mut schema_json = serde_json::to_string_pretty(&schema)?;
    schema_json.push('\n');
    Ok((schema_json, render_markdown()))
}

/// Skill reference for envelope codes, exits, and success `data`.
/// Success-data prose is the `render_markdown()` text, so the two stay one source.
pub fn render_skill_contract() -> String {
    let source = render_markdown();
    let mut out = String::from(
        "# Envelope reference\n\n\
         Generated from `EnvelopeCode`, `exit_code`, and `render_markdown()` in `mnemic-core`. \
         Do not edit this file by hand. Run `cargo run -p mnemic-core --bin mnemic-contract`.\n\n\
         ## Exit codes\n\n\
         | Code | Exit |\n\
         | --- | --- |\n",
    );
    for code in envelope_codes() {
        out.push_str(&format!(
            "| `{}` | {} |\n",
            envelope_name(code),
            exit_code(code)
        ));
    }
    out.push_str(
        "\n## Findings shape\n\n\
         `CHECK_FAILED` means the command ran and reported findings. \
         `ok` is false, `data` is an object, `data.errors` lists the findings, \
         `data.warnings` lists warnings, and `error.code` is `CHECK_FAILED`. Exit 2. \
         On `check --fix`, `data.changes` is still present when findings remain.\n\n\
         ## Fatal shape\n\n\
         Every other code is fatal. `ok` is false, `data` is null, and `error.code` is that code. \
         `IO` exits 1. `LOCK_HELD` exits 75. Every remaining code exits 2. \
         Fatal codes are never entries in `data.errors`.\n\n\
         ## Success data\n\n\
         Per-verb success fields are the `data` lines of `render_markdown()`, copied below, \
         then the full check contract those lines come from.\n\n",
    );
    let source = source.replace(
        "[`check.schema.json`](check.schema.json)",
        "`docs/contract/check.schema.json`",
    );
    for line in source.lines() {
        if line.contains("data") {
            out.push_str(line);
            out.push('\n');
            out.push('\n');
        }
    }
    out.push_str("## Check contract source\n\n");
    out.push_str(&source);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Skill reference for the embedded core pack.
pub fn render_skill_types() -> Result<String, crate::pack::PackError> {
    let pack = crate::pack::core_pack()?;
    let mut out = String::from(
        "# Core types\n\n\
         Generated from the embedded pack `TypeDef` and `FieldDef` values. \
         Do not edit this file by hand. Run `cargo run -p mnemic-core --bin mnemic-contract`.\n\n\
         `folder` in TOML is `folders` here. A string becomes one entry. A list stays a list. \
         `type` in TOML is `kind`: `string`, `strings`, or `date`. \
         `target` is set when the field points at another type.\n\n\
         A file `<vault>/types/<type>.toml` replaces that type declaration whole. \
         Its optional `template` string is the body `new` writes. \
         Its optional `entry` file name makes `<folder>/<dir>/<entry>` the only note in that directory. \
         A `*.md` file directly under `<vault>/types/` is `INVALID_PACK`. \
         Move that body into the `template` key of `types/<stem>.toml`. \
         The same file stem wins over the built-in type.\n\n",
    );
    for name in pack.names() {
        let Some(def) = pack.get(name) else {
            continue;
        };
        out.push_str(&format!("## {name}\n\n"));
        out.push_str(&format!("- folders: {}\n", join_ticks(&def.folders)));
        out.push_str(&format!(
            "- timeline: {}\n",
            if def.timeline { "yes" } else { "no" }
        ));
        out.push_str(&format!("- states: {}\n", join_ticks(&def.states)));
        out.push_str("- fields:\n");
        if def.fields.is_empty() {
            out.push_str("  - (none)\n");
        }
        for field in &def.fields {
            let required = if field.required {
                "required"
            } else {
                "optional"
            };
            let target = match &field.target {
                Some(target) => format!(", target `{target}`"),
                None => String::new(),
            };
            out.push_str(&format!(
                "  - `{}` {} {required}{target}\n",
                field.name,
                field_kind_name(field.kind)
            ));
        }
        out.push('\n');
    }
    Ok(out)
}

fn envelope_name(code: EnvelopeCode) -> String {
    let name = serde_json::to_string(&code).unwrap_or_default();
    name.trim_matches('"').to_string()
}

fn field_kind_name(kind: crate::pack::FieldKind) -> &'static str {
    match kind {
        crate::pack::FieldKind::String => "string",
        crate::pack::FieldKind::Strings => "strings",
        crate::pack::FieldKind::Date => "date",
    }
}

fn join_ticks(values: &[String]) -> String {
    values
        .iter()
        .map(|value| format!("`{value}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn render_markdown() -> String {
    let mut out = String::from(
        "# Check contract\n\n\
         Generated from the `CheckEnvelope` types in `mnemic-core`. \
         Do not edit this file by hand. Run `cargo run -p mnemic-core --bin mnemic-contract`.\n\n\
         ## Envelope\n\n\
         `mnemic check --json` prints one JSON document.\n\n\
         A clean tree is `ok: true`, `data.errors` and `data.warnings` empty, `error: null`, exit 0.\n\n\
         Findings (`BAD_ID`, `MISSING_FIELD`, `BAD_FRONTMATTER`, `UNKNOWN_TYPE`, \
         `ALIAS_CONTACT`, `SCHEMA_VERSION_AHEAD`, `INVALID_PACK`, `DUPLICATE_ID`, \
         `ALIAS_NOT_UNIQUE`, `SUPERSEDED_WITHOUT_INCOMING`, `SUPERSEDES_CYCLE`, \
         `BROKEN_LINK`, `SHA256_DRIFT`, `AMBIGUOUS`) use \
         `ok: false`, `data` with those findings, and `error.code` `CHECK_FAILED`. Exit 2.\n\n\
         Fatal codes use `ok: false`, `data: null`, and `error.code` set to the fatal code. \
         `VAULT_NOT_FOUND`, `USAGE`, `BAD_CONFIG`, `UNSUPPORTED_VAULT_VERSION`, and \
         `NESTED_VAULT` are fatal. They are never entries in `data.errors`. \
         `VAULT_NOT_FOUND` `error.details` includes `searched_from`, the absolute path the walk started from. \
         When a bound default vault was tried and has no `mnemic.toml`, `details` also includes `default` and `config`. \
         `init` returns `NESTED_VAULT` when a parent of the target already has `mnemic.toml`. \
         `get` and `links` return `NOT_FOUND` when the resolver misses, `AMBIGUOUS` when a slug \
         or alias matches more than one note (`error.details.candidates` lists `id` and `path`), \
         and `OUTSIDE_VAULT` when a path escapes the vault. Those three are fatal. A missing id and a \
         missing slug both use `NOT_FOUND`. `mv` adds `DEST_EXISTS`, `NOTE_ARCHIVED`, \
         `ALIAS_NOT_UNIQUE`, `SLUG_COLLISION`, `RAW_IMMUTABLE`, and `ENTRY_IMMUTABLE`. A path that leaves the vault \
         is `OUTSIDE_VAULT`.\n\n\
         ## Exit codes\n\n\
         | Code | Exit |\n\
         | --- | --- |\n",
    );
    for code in envelope_codes() {
        let name = serde_json::to_string(&code).unwrap_or_else(|_| "\"?\"".to_string());
        let name = name.trim_matches('"');
        out.push_str(&format!("| `{name}` | {} |\n", exit_code(code)));
    }
    out.push_str(
        "\n`LOCK_HELD` is exit 75 when `check --fix` waits out the lock timeout. \
         `check` without `--fix` does not take the vault lock. \
         `check` on a path that canonicalizes outside the vault, including a symlink inside the vault that points at an outside file, is `OUTSIDE_VAULT`. \
         That code is fatal, `data` is null, and the exit is 2.\n\n\
         ## `check --fix`\n\n\
         `mnemic check --fix [--json] [--vault <path>] [path]` uses the same discovery as `check`. \
         It inserts a missing `id` (Crockford ULID; the time component comes from the clock, not mtime) \
         and a missing `type` when the note's top-level folder equals exactly one type's `folder` \
         (`folder` is a string or a list; `inbox/` and `notes/` both derive `note`). \
         A file with no frontmatter block gets a new `---` block that holds only those derived keys. \
         A malformed `id`, a folder that maps to no type or to more than one, and every other field \
         stay untouched. `title`, `created`, `updated`, `created_by`, `status`, and the body are not invented. \
         `updated` is not stamped. Root `AGENTS.md` and `README.md` are not notes, so they are not fixed. \
         Bytes outside the inserted lines stay identical.\n\n\
         One write lock covers the vault. Resolve and read happen under that lock. \
         Writes go through `FrontmatterEdit` and `WriteTxn::atomic_write`. \
         A second run on a still-valid result writes nothing. \
         An I/O error after some files were renamed leaves those files fixed. A later run finishes the rest.\n\n\
         `--json` always includes `data.changes` on `--fix`: \
         `{ \"path\", \"field\": \"id\"|\"type\", \"old\": null, \"new\" }`. \
         When findings remain, the shape is `CHECK_FAILED`, exit 2, and `data.changes` still lists what was written. \
         `USAGE`, `VAULT_NOT_FOUND`, `LOCK_HELD`, `IO`, and `OUTSIDE_VAULT` use `data: null`. \
         A path that canonicalizes outside the vault is `OUTSIDE_VAULT` and is not written.\n\n\
         Unexpected I/O uses `IO` and exit 1. Every other fatal code and `CHECK_FAILED` use exit 2.\n\n\
         ## Finding codes\n\n\
         | Code | Meaning |\n\
         | --- | --- |\n\
         | `BAD_ID` | `id` is present and is not a 26-character ULID |\n\
         | `MISSING_FIELD` | A required core field is absent, a source note has neither `path` nor `url`, or a required type field is absent |\n\
         | `BAD_FRONTMATTER` | No frontmatter, a non-mapping, a duplicate YAML key, an unterminated `---` fence, or a present core field with an invalid value |\n\
         | `UNKNOWN_TYPE` | `type` is not in the loaded pack |\n\
         | `ALIAS_CONTACT` | An `aliases` entry is an email address or a phone number |\n\
         | `SCHEMA_VERSION_AHEAD` | The note `schema_version` is newer than the loaded type |\n\
         | `INVALID_PACK` | A type pack file is missing a required key, is not valid TOML, or is a symlink or path outside the vault |\n\
         | `DUPLICATE_ID` | Two notes use one `id` |\n\
         | `ALIAS_NOT_UNIQUE` | One alias, after NFC case-folding, maps to two ids |\n\
         | `SUPERSEDED_WITHOUT_INCOMING` | `status` is `superseded` and no other note points at it with `supersedes` |\n\
         | `SUPERSEDES_CYCLE` | `supersedes` links form a cycle |\n\
         | `BROKEN_LINK` | A wikilink, embed, typed link, or `supersedes` target does not resolve |\n\
         | `SHA256_DRIFT` | A source note `sha256` does not match the raw file at `path`, or `path` is not a regular file inside the vault |\n\
         | `AMBIGUOUS` | A link matches more than one note. `error.details.candidates` lists `path`, `link`, and `matches` |\n\n\
         ## `get` and `links`\n\n\
         `mnemic get --json` success is `ok: true`, `error: null`, and `data` with \
         `id`, `path`, `slug`, `title`, `type`, `status`, `frontmatter`, `body`, \
         `outgoing`, and `backlinks`. Exit 0.\n\n\
         `mnemic links --json` success is `ok: true`, `error: null`, and `data` with \
         `id`, `path`, `outgoing`, `backlinks`, and `broken`. Exit 0, including when \
         `broken` is non-empty. `check` is the command that fails on a broken link.\n\n\
         An edge has `kind` (`wikilink`, `embed`, or `frontmatter:<field>`), `raw` \
         (the link text), `source` (the note id that contains the link), and `target` \
         (the resolved note id, or null when the target is a file or the link did not resolve). \
         Backlinks are computed. They are not written into Markdown.\n\n\
         The JSON Schema for the envelope is [`check.schema.json`](check.schema.json).\n\n\
         ## `mnemic log`\n\n\
         `mnemic log <note> <text> --json` prints one JSON document. `<note>` is a path, id, slug, or alias, resolved inside the write lock.\n\n\
         Success is `ok: true`, `error: null`, exit 0, and `data` with `id`, `path`, `noop`, `line`, and `heading_created`. `line` is the timeline item, including the `- ` marker. `noop` is true when that exact line is already on the page. `heading_created` is true when this call added `## Timeline`.\n\n\
         `NOT_FOUND`, `AMBIGUOUS`, `USAGE`, `TIMELINE_DISABLED`, `TIMELINE_HEADING_AMBIGUOUS`, and `OUTSIDE_VAULT` are fatal for `log`. Exit 2. `LOCK_HELD` is exit 75. `IO` is exit 1. `OUTSIDE_VAULT` is the same code `get` and `links` return: a user path argument contains `..`, is an absolute path outside the vault, or canonicalizes outside the vault, including a symlink to an outside file. `VaultIndex::resolve_argument` is that check for all three. The check finding `AMBIGUOUS` is a different code from the fatal `AMBIGUOUS` on `log`.\n\n\
         ## Search\n\n\
         `mnemic search <query> [--type <type>] [--tag <tag>] [--since <date>] [--limit <n>] [--json]` \
         scans the parsed note-file set. There is no index command and no query language. \
         Tokens are whitespace-separated. Matching is case-insensitive Unicode lowercase with no \
         diacritic folding. Every token must occur in the title, an alias, or the body. \
         `-`, `\"`, and `:` are literal characters.\n\n\
         `--type` is an exact type name. `--tag` matches a `tags` entry that equals the value \
         or starts with `<value>/`, compared case-insensitively after NFC normalization. The stored tag keeps the case that was typed. `--since` keeps notes whose `updated` is that ISO date or \
         datetime, inclusive. A date is midnight UTC. The default `--limit` is 20. \
         `--limit` of zero or less and an empty query are `USAGE`, exit 2. \
         Zero hits is `ok: true`, `hits: []`, exit 0.\n\n\
         Ranking puts a title match ahead of a body or alias match, then a higher token count, \
         then a later `updated`, then `id` ascending. `score` is that order starting at 1. \
         `section` is `truth` or `timeline`. Timeline is the body from a line `## Timeline` onward. \
         `snippet` is the first matching title, alias, or line, cut at 200 characters.\n\n\
         An entry that is not a regular file inside the vault is not a note, so it is not a hit and search does not error. \
         `search` also returns `VAULT_NOT_FOUND` and `IO`. It does not return an FTS syntax error.\n\n\
         `--json` success:\n\n\
         `ok`, `data.query`, `data.hits[]` with `id`, `path`, `title`, `type`, `snippet`, \
         `section`, `score`, and `error: null`.\n\n\
         ## `mnemic new`\n\n\
         `mnemic new <type> <title> [--id <ulid>] [--as <actor>] [--path <path>] [--url <url>] [--field <key=value>]... --json` prints one JSON document.\n\n\
         Success is `ok: true`, `error: null`, exit 0, and `data` with `id`, `path`, and `noop`. `path` is vault-relative. `noop` is true only when that `id` is already the note at that path. The file is not rewritten.\n\n\
         `--field` is `key=value`, split at the first `=`. It writes a declared field of the type, or `state`, `tags`, or `title`, after the core keys. A repeated `--field` builds a `strings` or `tags` list. A second `--field` for any other key is `USAGE`. `--path` together with `--field path=`, and `--url` together with `--field url=`, are `USAGE`. After the fields are applied, a missing `required = true` field is `USAGE` and no file is written.\n\n\
         `UNKNOWN_TYPE`, `BAD_ID`, `ID_EXISTS`, `SLUG_COLLISION`, `MISSING_TEMPLATE`, `USAGE`, and `OUTSIDE_VAULT` are fatal for `new`. Exit 2. `LOCK_HELD` is exit 75. `IO` is exit 1. `BAD_ID` means `--id` is not a 26-character Crockford ULID. `ID_EXISTS` means that id is already a note at a different path. `SLUG_COLLISION` means the new filename slug equals another note's slug or alias after NFC case-folding, or, for an entry type, that `<folder>/<slug>/` already exists. `MISSING_TEMPLATE` means the type has no body template. `USAGE` includes an empty slug, a missing author, a bad field, a missing required field, `--path` or `--url` on a type other than `source`, and a `source` note with neither a non-empty `--path` nor a non-empty `--url` (a `--field` locator counts). The author message names both `--as` and `actor`. A `source` note writes each non-empty locator into frontmatter `path` and `url`.\n\n\
         ## `mnemic set`\n\n\
         `mnemic set <note> (--field <key=value>)... (--add <key=value>)... [--json] [--vault <path>]` prints one JSON document. `<note>` is a path, id, slug, or alias. At least one `--field` or `--add` is required.\n\n\
         Success is `ok: true`, `error: null`, exit 0, and `data` with `id`, `path`, `noop`, and `changed`. `path` is vault-relative. `changed` lists the keys whose bytes changed, in argument order, without `updated`. `noop` is true when nothing changed. The file is not written and `updated` is not stamped.\n\n\
         `--field` writes a declared field, or `state`, `tags`, or `title`. `--add` appends one `strings` or `tags` item. A value already in the list is a no-op. `--field` and `--add` on the same key in one call is `USAGE`. `id`, `type`, `schema_version`, `created`, `created_by`, `updated`, `status`, `aliases`, `supersedes`, and any key the type does not declare are `USAGE`. The message names the key and the type. A note with no frontmatter, and a note under `sources/raw/`, are `USAGE`.\n\n\
         `USAGE`, `NOT_FOUND`, `AMBIGUOUS`, `OUTSIDE_VAULT`, `UNKNOWN_TYPE`, and `VAULT_NOT_FOUND` are fatal for `set`. Exit 2. `LOCK_HELD` is exit 75. `IO` is exit 1. `AMBIGUOUS` lists `error.details.candidates`. `UNKNOWN_TYPE` means the note's type is not in the loaded pack. `IO` includes frontmatter that does not parse.\n\n\
         ## `mnemic init`\n\n\
         `mnemic init [--as <actor>] [--vault <dir>] --json` prints one JSON document. The target is `--vault`, or the current directory. `init` does not walk to a parent vault.\n\n\
         Success is `ok: true`, `error: null`, exit 0, and `data` with `vault`, `created`, and `skipped`. `vault` is the target directory. `created` lists paths this call wrote. `skipped` lists paths left in place because they already existed.\n\n\
         `init` writes `README.md` only when no entry exists at that path. An existing entry is left unchanged and listed in `skipped`. `init` does not write `AGENTS.md`.\n\n\
         `USAGE`, `BAD_CONFIG`, `UNSUPPORTED_VAULT_VERSION`, and `NESTED_VAULT` are fatal for `init`. Exit 2. `LOCK_HELD` is exit 75. `IO` is exit 1. `NESTED_VAULT` means a parent of the target already has `mnemic.toml`.\n\n\
         ## `mnemic mv`\n\n\
         `mnemic mv <note> <dest> [--no-rewrite] [--vault <dir>] --json` prints one JSON document. `<note>` is a path, id, slug, or alias. `<dest>` is a vault-relative file or directory.\n\n\
         Success is `ok: true`, `error: null`, exit 0, and `data` with `id`, `from`, `to`, `alias_added`, and `rewritten`. `from` and `to` are vault-relative paths. `alias_added` is true when this call appended the old slug to `aliases`. `rewritten` lists notes whose incoming wikilinks were updated. `--no-rewrite` leaves those wikilinks unchanged, so `rewritten` is empty.\n\n\
         `USAGE`, `NOT_FOUND`, `AMBIGUOUS`, `OUTSIDE_VAULT`, `DEST_EXISTS`, `NOTE_ARCHIVED`, `ALIAS_NOT_UNIQUE`, `SLUG_COLLISION`, `RAW_IMMUTABLE`, and `ENTRY_IMMUTABLE` are fatal for `mv`. Exit 2. `LOCK_HELD` is exit 75. `IO` is exit 1. `DEST_EXISTS` means the destination file is already present. `NOTE_ARCHIVED` means the note status is archived. `ALIAS_NOT_UNIQUE` means the old slug is already an alias of another note. `SLUG_COLLISION` means the destination slug equals another note's slug or alias. `RAW_IMMUTABLE` means the destination is under `sources/raw`. `ENTRY_IMMUTABLE` means the source is an entry note, or the destination is inside an entry type's folder. Nothing is moved. `AMBIGUOUS` lists `error.details.candidates` with `path`.\n\n\
         ## `mnemic use`\n\n\
         `mnemic use [<path>] [--clear] --json` prints one JSON document. With no argument it writes nothing and reports the vault this directory resolves to. `<path>` binds that vault's canonical root as the default. `--clear` removes the binding.\n\n\
         Success is `ok: true`, `error: null`, exit 0, and `data` with `vault`, `source`, `default`, `config`, and `changed`. `vault` is the resolved root or null. `source` is `cwd`, `default`, or null. `default` is the bound path or null. `config` is the user config path or null. `changed` is true only when this call wrote the file. The show form exits 0 when nothing resolves. It fails only on `BAD_CONFIG` in the user config.\n\n\
         ## `mnemic type list`\n\n\
         `mnemic type list [--remote] [--json] [--vault <dir>]` prints one JSON document. It does not take the write lock and it does not write. Run `mnemic type list --help` for the flags.\n\n\
         Success is `ok: true`, `error: null`, exit 0, and `data.types[]` sorted by name. Each row has `name`, `status` (`available`, `unmanaged`, `up-to-date`, `outdated`, `edited`, `invalid`), `source` (`{kind: \"official\", mnemic_version}` or `{kind: \"git\", url, path, ref}`, null for `unmanaged`), `commit` (null for official), `has_skill`, `upstream` (`same`, `newer`, `unknown`; absent for `available` and `unmanaged`), `adoptable` (`unmanaged` rows only), `edited_files[]` (`path`, `change`: `modified`, `missing`, `added`), and `message` (an `invalid` row, or a git row whose remote comparison failed). Core built-in types are not listed. A built-in name overlaid by `types/<name>.toml` is `unmanaged`.\n\n\
         Without `--remote`, a git row is `up-to-date` and `upstream` `unknown` when nothing local differs. `--remote` fetches each git source's recorded `ref`, or `HEAD` when no ref was recorded, at depth 1 and compares the package hashes at the recorded `path`. Different hashes are `outdated` and `upstream` `newer`. Equal hashes are `up-to-date` and `upstream` `same`. `edited` still wins over `outdated`, and `upstream` is still set. A recorded `ref` of 40 lowercase hex is a pinned commit: `upstream` is `same` and that row is not fetched. A fetch failure sets that row to `upstream` `unknown` with `message` and does not fail the command or the other rows. Official rows are compared offline either way.\n\n\
         An unreadable or malformed `package.toml` is a row with status `invalid`, not a fatal error. `VAULT_NOT_FOUND`, `USAGE`, and `IO` are fatal. The pack failing to load is `CHECK_FAILED` with `INVALID_PACK`, the same shape `check` uses.\n\n\
         ## `mnemic type add`\n\n\
         `mnemic type add <name-or-git-source> [--ref <ref>] [--path <subdir>] [--trust] [--json] [--vault <dir>]` installs one type. A plain name matches `[a-z0-9][a-z0-9_-]*` and installs that embedded official type. Any other argument is a git source. Run `mnemic type add --help` for the flags.\n\n\
         A git source is `https://`, `ssh://`, or scp-style `git@host:path`. A trailing `@ref` is a ref when the text after the last `@` has no `/` and no `:`, so `git@host:o/r.git` and `https://user@host/o/r` have no ref. `--ref` is the explicit form, including a branch that contains `/`. Both forms in one call is `USAGE`. `--path` selects the package directory (default: the repository root). A source or ref that starts with `-` is `USAGE`. A scheme-less source, `http://`, `file://`, `ext::`, and `git://` are `USAGE`. `file://` is accepted only when a debug or test build has `MNEMIC_ALLOW_FILE_SOURCE=1`, which is how tests pass a local fixture. A URL with a password is `USAGE` and the password is not stored or printed. `--path` that is absolute or contains `..` is `USAGE`.\n\n\
         Git is read by one module. It fetches the ref (default `HEAD`) at depth 1 into a temporary repository, resolves the commit, and reads blobs with `ls-tree` and `cat-file`. It does not check out a work tree, so a hook, filter, or submodule from the package does not run. The remote and the ref are passed after `--end-of-options`. The process sets `GIT_TERMINAL_PROMPT=0`, `GIT_ALLOW_PROTOCOL=https:ssh:file`, `GIT_CONFIG_NOSYSTEM=1`, and `GIT_CONFIG_GLOBAL=/dev/null`.\n\n\
         The package is the C1 layout: one top-level `*.toml`, plain name, `skill/SKILL.md` when `skill/` exists, at most 64 UTF-8 files under `skill/`, each at most 256 KiB and 1 MiB in all, relative paths with no `..`. A symlink, submodule, or other non-file at `<name>.toml` or under `skill/` is `INVALID_PACKAGE`. The declaration must parse and the pack with it must load. A failure writes nothing.\n\n\
         Without `--trust` the command writes nothing and exits 2 with `TRUST_REQUIRED` and `data: null`. `error.details` has `url`, `ref` (null when none was requested), `commit` (40 lowercase hex), `path`, `name`, `has_skill`, `files[]` (`path`, `bytes`), and `install_as`. `install_as` is the command that installs that resolved commit: the git URL, `@` plus the commit, `--path` when the package is not at the root, and `--trust`. `--trust` is a plain flag. The pinned commit is the `install_as` command, not a value on the flag.\n\n\
         With `--trust`, or for an official name, the command holds the write lock, resolves the vault pack, and plans `types/<name>.toml`, `types/<name>/skill/**`, and `types/<name>/package.toml`. A missing file is `written`. An identical regular file is `unchanged`. A path that exists and is not that file, including a directory, is a conflict. Any conflict is `DEST_EXISTS` and writes nothing, including no new directory. The vault pack is loaded with `resolve_pack`. A pack that does not load is `CHECK_FAILED` with `INVALID_PACK`, the same shape `check` uses, and writes nothing. The new declaration is then overlaid with `load_pack` and `Pack::overlay`. A result that would not load, including a `folder` already claimed by another type, is `INVALID_PACKAGE` and writes nothing. Files are then written skill files first, then the declaration, then `package.toml`. A crash before `package.toml` is finished by a later run of the same command. An identical install exits 0 with `changed` false.\n\n\
         A `types/<name>.toml` that equals the package declaration and has no `package.toml` is adopted: `adopted` is true, the declaration is `unchanged`, and the other files are `written`. An installed type whose `package.toml` records a different source is `DEST_EXISTS` and names `package.toml`.\n\n\
         Official `package.toml` records `source.kind` `official`, `mnemic_version`, and a sha256 for every installed file except itself. Git `package.toml` records `kind` `git`, `url`, `path`, `commit`, `ref` when one was requested, and those hashes. The url has no password.\n\n\
         Success is `ok: true`, `error: null`, exit 0, and `data` with `name`, `source` (`{kind: \"official\", mnemic_version}` or `{kind: \"git\", url, path, ref, commit}`), `changed`, `adopted`, `has_skill`, `provenance` (`written` or `unchanged`), and `files[]` (`path`, `action`: `written` or `unchanged`). `ref` is omitted when none was requested.\n\n\
         `NOT_FOUND` for an official name lists `error.details.available`. For a git source, `error.details.reason` is `no_ref` when the ref does not exist and `no_package` when the package path has no declaration. `DEST_EXISTS` lists `error.details.paths`. The message names the file to delete or, when the type is managed, `type update`. `INVALID_PACKAGE` has `error.details.name` and `error.details.reason`. `reason` names the first layout or pack violation and its path. `OUTSIDE_VAULT` means `types` or `types/<name>` is a symlink or leaves the vault. `TRUST_REQUIRED` is exit 2. `LOCK_HELD` exits 75. `VAULT_NOT_FOUND` and `USAGE` exit 2. `IO` exits 1 when `git` is missing or a fetch fails for a network or access reason. `error.details.stderr` is git's stderr with credentials removed.\n\n\
         ## `mnemic type update`\n\n\
         `mnemic type update <name> [--force] [--trust] [--json] [--vault <dir>]` refreshes one installed type from the source `package.toml` records. A name is required. Run `mnemic type update --help` for the flags. The command does not change the recorded source. It does not run `check`.\n\n\
         Official types are read from the embedded package. Git types fetch the recorded `url`, `path`, and `ref` (or `HEAD`) at depth 1, using the same reader as `type add`. A recorded `ref` of 40 lowercase hex is a pinned commit. It is not fetched, and the update changes nothing when the files already match. `--force` fetches that commit so edited files can be restored. `--trust` is required on every git update. Without it the command fetches, writes nothing, and exits 2 with `TRUST_REQUIRED` and the same `error.details` as `type add`. `--trust` on an official type is accepted and has no effect.\n\n\
         The command holds the write lock, then plans each file as `written`, `unchanged`, or removed. A file the new package does not contain is removed only when it was recorded and unedited, or when `--force` is set. An empty directory left under `types/<name>/` is removed. `package.toml` is rewritten with the new hashes and, for git, the fetched commit. `url`, `path`, `ref`, and official `mnemic_version` stay as recorded. Nothing is written when anything refuses.\n\n\
         A recorded file that differs from its hash or is missing, or an unrecorded file under `types/<name>/skill/`, is `LOCAL_EDITS`. Exit 2, `data: null`. `error.details.paths` lists the paths. `error.details.changes` lists `path` and `change` (`modified`, `missing`, `added`). `--force` overwrites edited files, rewrites missing files, and removes unrecorded files under `types/<name>/skill/`. Removals stay inside `types/<name>.toml` and `types/<name>/`.\n\n\
         The new declaration is overlaid on the pack before any write. A result that would not load, including a `folder` another type already claims, is `INVALID_PACKAGE` and writes nothing. When the hashes are equal and only the commit moved, `changed` is true, `provenance` is `written`, and every other file is `unchanged`. When the package is already current, `changed` is false and nothing is written.\n\n\
         Success is `ok: true`, `error: null`, exit 0, and `data` with the `type add` fields plus `removed` (vault-relative paths) and `previous` (`{commit}` for git, or `{mnemic_version}` for official). `adopted` is false.\n\n\
         `LOCAL_EDITS` is exit 2. `NOT_FOUND` sets `error.details.reason` to `not_installed` when no such type is installed, or `unmanaged` when `types/<name>.toml` exists and `package.toml` does not. The unmanaged message says to run `type add` to adopt it. `TRUST_REQUIRED`, `INVALID_PACKAGE`, `USAGE`, `VAULT_NOT_FOUND`, and `OUTSIDE_VAULT` exit 2. `LOCK_HELD` exits 75. `IO` exits 1 when `git` is missing or the fetch fails. An unreachable remote writes nothing. `error.details.stderr` is git's stderr with credentials removed.\n\n\
         ## `mnemic skill`\n\n\
         ### mnemic skill\n\n\
         `mnemic skill [<type>] [--reference <name>] [--json] [--vault <dir>]` prints an agent skill.\n\n\
         With no `<type>`, it prints the embedded mnemic skill and does not open a vault. `--vault` is ignored. \
         No `--reference` prints `SKILL.md`. `--reference contract` prints `references/contract.md`. \
         `--reference types` prints `references/types.md`.\n\n\
         Success for that form is `ok: true`, `error: null`, exit 0. Text output is the file bytes. \
         `--json` `data` has `name`, `version`, and `content`. `name` is `SKILL.md` or `references/<name>.md`. \
         `version` is the CLI version. `content` is the file text.\n\n\
         An unknown `--reference` value, when no type is given, is `USAGE`, exit 2, `data: null`.\n\n\
         With `<type>`, it prints the vault snapshot under `types/<type>/skill/`. The read goes through the \
         confined reader. It does not take the write lock and it does not write. `--vault <dir>` selects the vault. \
         Without `--vault`, resolution is the current directory, then parents, then the use default. \
         No `--reference` prints `skill/SKILL.md`. `--reference <name>` prints another file below `skill/`, \
         named by its path relative to `skill/` (for example `FILTER.md`).\n\n\
         Success for that form is `ok: true`, `error: null`, exit 0. Text output is the file bytes. \
         `--json` `data` has `name`, `version`, `content`, `type`, and `references`. `name` is the file's path \
         relative to `skill/`. `version` is the CLI version. `content` is the file text. `type` is the type name. \
         `references` lists every regular file below `skill/`, sorted, as paths relative to `skill/`.\n\n\
         `NOT_FOUND` means there is no `types/<type>.toml` (`error.details.reason` `not_installed`), \
         there is no `skill/SKILL.md` (`error.details.reason` `no_skill`), or `--reference` names no regular file \
         below `skill/` (`error.details.reason` `no_reference`). `no_reference` also sets `error.details.references` \
         to that same sorted list. A symlink under `skill/` is not followed, is not listed, and is `no_reference`. \
         Exit 2.\n\n\
         `USAGE` means `--reference` is absolute, contains a `..` component, or contains an empty component. Exit 2.\n\n\
         `OUTSIDE_VAULT` means `types` or `types/<type>` is a symlink or leaves the vault. Exit 2. \
         `VAULT_NOT_FOUND` exits 2. `IO` exits 1.\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_held_exits_75() {
        assert_eq!(exit_code(EnvelopeCode::LockHeld), 75);
    }

    #[test]
    fn io_exits_1_and_other_fatals_exit_2() {
        assert_eq!(exit_code(EnvelopeCode::Io), 1);
        assert_eq!(exit_code(EnvelopeCode::BadConfig), 2);
        assert_eq!(exit_code(EnvelopeCode::VaultNotFound), 2);
        assert_eq!(exit_code(EnvelopeCode::UnsupportedVaultVersion), 2);
        assert_eq!(exit_code(EnvelopeCode::Usage), 2);
        assert_eq!(exit_code(EnvelopeCode::CheckFailed), 2);
        assert_eq!(exit_code(EnvelopeCode::NestedVault), 2);
        assert_eq!(exit_code(EnvelopeCode::NotFound), 2);
        assert_eq!(exit_code(EnvelopeCode::Ambiguous), 2);
        assert_eq!(exit_code(EnvelopeCode::TimelineDisabled), 2);
        assert_eq!(exit_code(EnvelopeCode::TimelineHeadingAmbiguous), 2);
        assert_eq!(exit_code(EnvelopeCode::OutsideVault), 2);
        assert_eq!(exit_code(EnvelopeCode::DestExists), 2);
        assert_eq!(exit_code(EnvelopeCode::NoteArchived), 2);
        assert_eq!(exit_code(EnvelopeCode::AliasNotUnique), 2);
        assert_eq!(exit_code(EnvelopeCode::SlugCollision), 2);
        assert_eq!(exit_code(EnvelopeCode::RawImmutable), 2);
        assert_eq!(exit_code(EnvelopeCode::EntryImmutable), 2);
        assert_eq!(exit_code(EnvelopeCode::InvalidPackage), 2);
        assert_eq!(exit_code(EnvelopeCode::TrustRequired), 2);
        assert_eq!(exit_code(EnvelopeCode::LocalEdits), 2);
    }
}
