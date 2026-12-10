# Note format

This is the v1 note format. `mnemic check` reads it. The JSON envelope is in [the check contract](contract/check.md).

## Vault root

A vault is a directory with `mnemic.toml`. Vault verbs other than `init` resolve the root in this order:

1. `--vault <path>` is that directory and does not walk.
2. The current directory and its parents. The first directory that holds `mnemic.toml` wins.
3. The default vault recorded in the user config.
4. Otherwise the command is `VAULT_NOT_FOUND`.

`check <path>` walks from `<path>` and does not consult the default. `init` does not walk and does not consult the default.

The user config file is `$XDG_CONFIG_HOME/mnemic/config.toml` when `XDG_CONFIG_HOME` is set, non-empty, and absolute. Otherwise it is `$HOME/.config/mnemic/config.toml`. A relative or empty `XDG_CONFIG_HOME` is ignored. The file has one key, `vault`, and the value is an absolute path. `mnemic use <path>` writes the canonical root. `mnemic use --clear` removes the binding.

`mnemic.toml` has two keys:

```toml
schema_version = 1
actor = "alice"
```

`schema_version` is an integer. This CLI accepts `1`. A higher value is refused. `actor` is a non-empty name or bot id. `mnemic check` requires `actor`. `mnemic init` writes `actor` only when `--as` is passed, and only when it creates `mnemic.toml`.

## Init

`mnemic init` scaffolds the target directory. `--vault` is that directory and does not walk to a parent. Without `--vault`, the target is the current directory, also with no walk.

The command writes `mnemic.toml`, `README.md` from the binary template, `.gitignore` containing `.mnemic/`, and one `.gitkeep` in each empty type folder from the core pack. It does not copy templates into the vault, and it does not run `git init`. It does not write `AGENTS.md`.

Existing files stay as they are. A second run adds only what is missing. An existing `.gitignore` gains a `.mnemic/` line when that line is absent. The rest of the file is left as it was. If `README.md` already exists at the vault root, `init` does not edit it. `--json` lists that path in `data.skipped` and the command exits 0.

`init` refuses a target whose parent already has `mnemic.toml` (`NESTED_VAULT`). An existing `mnemic.toml` that is malformed (`BAD_CONFIG`) or newer than this CLI (`UNSUPPORTED_VAULT_VERSION`) is left in place.

## Note files

A note is a UTF-8 file whose name ends in `.md`, with these exceptions:

- The file name is `README.md` or `AGENTS.md`.
- Any path component, including the file name, starts with `.`. That covers `.mnemic/` and atomic-write temps such as `.welcome.mnemic-tmp-1`.
- The path is under `sources/raw/`. Those files are immutable raw sources. Tools read them and do not rewrite them.
- The path is under a folder owned by a type with `entry`, and the file is not `<folder>/<dir>/<entry>`. `<dir>` is one path component. `<folder>/PROFILE.md` and `<folder>/<dir>/other.md` are not notes. Files next to the entry note are data, the same way `sources/raw/` is data.

The note-file set is that walk. Each entry is `symlink_metadata` before `canonicalize_within`, and that check runs before `read_dir` or a file read. A directory symlink is not followed. A file symlink is in the set only when its canonical path is a regular file inside the vault. A FIFO, socket, device, or path `canonicalize_within` rejects is not a note. `check` does not report it, and the path is not opened.

Notes live under a folder named by the type pack. `check` does not compare the folder name to `type`.

## `check --fix`

`mnemic check --fix` inserts only what it can derive. A missing `id` becomes a new Crockford ULID. The time component comes from the process clock, not the file mtime. A missing `type` is set from the note's top-level folder when that folder equals exactly one type's `folder`. `folder` is a string or a list of strings. `people/friends/x.md` uses `people`. `inbox/` and `notes/` both derive `note`, because the `note` type lists both. A folder that maps to no type, or to more than one, leaves `type` missing.

A note with no frontmatter block gets a new `---` block that contains only those derived keys. `id` and `type` are written as double-quoted YAML strings, the same way `new` writes them, so a digit-only id or a type name that YAML would read as a boolean, number, or null still reads back as that string. The body bytes stay identical. An existing bare `id` or `type` is left as it is. An `id` that is present but not a ULID is reported and left in place. `title`, `created`, `updated`, `created_by`, `status`, `schema_version`, aliases, and the body are not invented. `updated` is not stamped.

The command considers the note-file set only. Root `AGENTS.md` and `README.md` are not fixed. One lock covers the vault. A second run writes nothing when the first run's inserts are still in place. An I/O error after a rename leaves the earlier files fixed. The next run finishes the rest.

## Frontmatter

A note starts with a YAML mapping between `---` fences. The mapping is the only document. Duplicate keys are rejected. The fence must close.

Required keys:

| Key | Rule |
| --- | --- |
| `id` | 26-character ULID, Crockford base32 |
| `type` | non-empty string |
| `schema_version` | integer greater than or equal to 1 |
| `title` | non-empty string |
| `created` | RFC 3339 datetime with an offset, including `Z` |
| `updated` | RFC 3339 datetime with an offset, including `Z` |
| `created_by` | non-empty actor name or bot id |
| `status` | `active`, `archived`, or `superseded` |

Unknown keys are kept and are not validated. `status` is not a per-type state field.

## Body

Text after the closing fence is the body. A `## Timeline` section is the place for later events. `check` reads the body only for wikilinks.

`mnemic log` appends one timeline item when the note's type has `timeline = true`. The line stored under the heading is a Markdown list item. The grammar is one of:

- `- YYYY-MM-DD | source | summary`
- `- YYYY-MM-DDTHH:MM:SS+01:00 | source | summary`
- `- YYYY-MM-DD | summary`

The date is an ISO calendar date or an RFC 3339 datetime with an offset. `source` may be a wikilink, a path, a URL, or a short actor name, and may be omitted when the line has a single `|`. `summary` is the rest of the line and must not contain `|`. The command accepts the same text with or without the leading `- `, and it always writes the marker.

Lines are inserted in date order, newest first, after the heading and one blank line. The same calendar date keeps insertion order, newest on top. An existing line is not rewritten. The same date, source, and summary is a no-op. A type with `timeline = false` is `TIMELINE_DISABLED` and does not gain a heading. More than one `## Timeline` heading outside a code fence is `TIMELINE_HEADING_AMBIGUOUS`. A heading inside a code fence is ignored. When `timeline = true` and the heading is missing, `log` creates `## Timeline` at the end of the note. `updated` changes only when a line is written, from the clock, through `FrontmatterEdit`. A missing `updated` key is inserted on that write. A path that canonicalizes outside the vault is `OUTSIDE_VAULT`.

## Identity

A note has one `id`. Two files with the same `id` are `DUPLICATE_ID`. `aliases` is a list of strings. The same alias on two ids, compared case-insensitively after NFC normalization, is `ALIAS_NOT_UNIQUE`. An alias is not an email address or a phone number (`ALIAS_CONTACT`).

`supersedes` is a string or a list of strings. Each entry is a link target. `status: superseded` with no other note whose `supersedes` resolves to this note is `SUPERSEDED_WITHOUT_INCOMING`. A cycle in those edges is `SUPERSEDES_CYCLE`. Backlinks are computed from these edges. They are not written into Markdown files.

## Resolver

`VaultIndex::resolve` in `mnemic-core` is the one wikilink resolver. `check` uses it.

`get`, `links`, and `log` pass the user note argument through `VaultIndex::resolve_argument` first. That check refuses `..`, an absolute path outside the vault, and a path whose canonical form leaves the vault, including a symlink to an outside file, with `OUTSIDE_VAULT` and exit 2. It uses `canonicalize_within` and does not open the target. A bare id, slug, or alias skips that refusal and uses the order below.

Resolution order:

1. Vault-relative path, with or without `.md`. For an entry type, `<folder>/<dir>`, `<folder>/<dir>/`, and `<folder>/<dir>/<entry>` are that entry note. The directory name and the entry file stem are not slug keys, so `people/rawl.md` and `dossiers/rawl/PROFILE.md` can both exist. `get rawl` is the person. `get dossiers/rawl` is the dossier. An alias on the entry note is still an alias.
2. Exact `id`. A link to a ULID is valid.
3. Exact filename slug, the basename without `.md`.
4. Exact alias.

Slug and alias matching is case-insensitive after NFC normalization. The resolver does not guess. Two filename slugs such as `people/sam.md` and `orgs/sam.md` may both exist. A bare `[[sam]]` that hits more than one is `AMBIGUOUS`. `error.details.candidates` lists `path`, `link`, and `matches`. `[[people/sam]]` is a path first, then falls through the rest of the order.

A wikilink is `[[target]]`, `[[target|label]]`, `[[target#heading]]`, or an embed `![[target]]`. `[[target#heading]]` does not require the heading to exist. `![[image.png]]` and any link to a non-`.md` file are valid when that file exists, and `BROKEN_LINK` when it does not. Wikilinks inside fenced code or inline code are not links. A `[` preceded by an odd number of backslashes does not open a wikilink, so `\[\[x]]` is not a link.

Typed frontmatter fields with a pack `target`, and `supersedes`, are edges through the same resolver. A target that does not resolve is `BROKEN_LINK`.

## Raw bytes

A `source` note may set `path` to a vault-relative raw file and `sha256` to the hex digest of that file. When both are set, `check` hashes the file. A mismatch, a missing file, or a path that is not a regular file inside the vault is `SHA256_DRIFT`. `check` does not read a file outside the vault. A symlink is hashed only when its canonical path is a regular file inside the vault. `sha256` is not required for a source note to pass.

## Type pack

The core pack is compiled into the CLI. Each type is one TOML file with this shape:

```toml
schema_version = 1
folder = "people"
timeline = false

[state]
values = ["current", "former"]

[[field]]
name = "org"
type = "string"
required = false
target = "org"
```

`folder` is a string or a list of strings. `note` uses `["inbox", "notes"]`. `schema_version` is the highest note `schema_version` this type accepts. A higher note value is `SCHEMA_VERSION_AHEAD`. `timeline` says the body may carry a `## Timeline` section. `state.values` is that type's `state` enum. `state` is not `status`.

`field.type` is `string`, `strings`, or `date`. `required` marks a field `check` rejects with `MISSING_FIELD` when it is absent. `target` names another type a link field points at.

`entry` is optional. When set, it is one file name that ends in `.md`, has no `/` or `\`, and is not `README.md` or `AGENTS.md`. `folder` must be one non-empty string, not a list. Any other shape is `INVALID_PACK` and the finding names `types/<type>.toml`. `new` then writes `<folder>/<slug>/<entry>`. Under that folder the only note is `<folder>/<dir>/<entry>`.

`check_data_embeds` is optional and defaults to false. It is allowed only when `entry` is set. When it is true, `check` reads every other `*.md` file under that folder and resolves each `![[...]]` embed with the same rules as a note. An embed that does not resolve is `BROKEN_LINK`. An embed that matches more than one note is `AMBIGUOUS`. The finding `path` is the data file. Plain `[[...]]` links in those files are not checked. The files stay out of `search`, `get`, `links`, backlinks, and `check --fix`. A missing embed inside fenced or inline code is not a finding. A data file that is not valid UTF-8, or a symlink whose canonical path is not a regular file inside the vault, is skipped. A value that is not a boolean, or the key on a type that does not set `entry`, is `INVALID_PACK` and the finding names `types/<type>.toml`.

A `source` note must have `path` or `url` (`MISSING_FIELD` when both are missing). `source` also has `sha256`, the hex digest of the raw bytes. Drift checks compare that field. It is not required for `check` to pass. An email or phone number in `aliases` is `ALIAS_CONTACT`. A `type` outside the pack is `UNKNOWN_TYPE`. A pack file that is not valid TOML, or that breaks this schema, is `INVALID_PACK`.

The seven types are `person`, `org`, `place`, `project`, `decision`, `source`, and `note`.

A vault that already contains notes of type `idea`, `topic`, or `journal` fails `check` with `UNKNOWN_TYPE` until those notes are recast to a kept type or a custom type of that name is added. This release does not ship a migrator.

## Templates

Each type carries its body in the `template` string of its TOML file. Built-in types keep that string in `pack/core/<name>.toml`. The template is Markdown only. It has no placeholders and no template engine. `new` writes frontmatter itself and appends this body. `init` does not copy templates into the vault. `check` does not read the body and does not require a template.

`MISSING_TEMPLATE` means the type has no `template` key, or the string is empty after trimming. `new` reports it. `check` does not.

## `mnemic new`

`mnemic new <type> <title>` creates one note. The filename slug is `deunicode` transliteration, then lowercase ASCII, with spaces and punctuation turned into `-`, repeated dashes collapsed, and dashes trimmed. A title that slugs to empty is `USAGE`.

The file lands in the type's pack folder. A type with `entry` lands at `<folder>/<slug>/<entry>`, and parent directories are created. The collision check for that type is the directory `<folder>/<slug>/`, not the global slug, so an existing `people/rawl.md` does not block `dossiers/rawl/PROFILE.md`. `SLUG_COLLISION` when that directory already exists, and the command does not overwrite it. A `note` is unfiled, so it lands in `inbox/`. A filed catch-all `note` lives in `notes/`. A declared `date` field is set with `--field date=`.

`id` is a Crockford ULID from the seedable generator, or `--id` when that flag is itself a Crockford ULID. Anything else is `BAD_ID`. `new` writes `id` and `type` as double-quoted YAML strings so every accepted value reads back as the same string. `created` and `updated` are the same RFC 3339 timestamp from the clock. `created_by` is `--as` or `actor` in `mnemic.toml`. With neither, `new` is `USAGE` and the message names both `--as` and `actor`. `status` is `active`. `new` does not write `visibility`.

A `source` note takes `--path` and `--url`. At least one must be non-empty after trimming, and each non-empty value is written as frontmatter `path` or `url`. Other types reject those flags with `USAGE` and write no file. A `source` with neither locator is the same `USAGE` and writes no file.

The same `--id` at the same path is a success no-op and does not rewrite the file. The same `--id` at a different path is `ID_EXISTS`. The new filename slug must not equal any other note's slug or alias, compared case-insensitively after NFC. That is `SLUG_COLLISION`, including a slug in another folder. An entry type skips that slug check and collides only when `<folder>/<slug>/` already exists. Notes that already share a slug stay. `new` does not add another. The create is `O_EXCL` under the vault write lock. A destination that canonicalizes outside the vault is `OUTSIDE_VAULT` and is not written. `sources/raw/` is not a create destination.

## Custom types

1. Write `<vault>/types/<name>.toml` with the type pack schema. Pick a folder no other type uses. Put the body in the `template` string.
2. With no `template`, or an empty one, `new` fails with `MISSING_TEMPLATE`. `check` still accepts the pack.
3. Run `mnemic check`. A bad file is `INVALID_PACK` and names the path. A `*.md` file directly under `types/` is `INVALID_PACK`. Move that body into the `template` key of `types/<stem>.toml`.
4. Create notes with `mnemic new <name> "<title>" --field key=value`. Change fields later with `mnemic set`.
5. Commit `types/` with the vault. Every clone and every bot gets the same types.

`<vault>/types/*.toml` is the only overlay. The file stem is the type name, and that name is one path component. `check` loads that directory from the vault root at the start of a run. Files there are pack files. `check` does not treat them as notes. A symlink at `types/` or at a pack file, and a path that canonicalizes outside the vault, is `INVALID_PACK`. A regular file or symlink whose name ends in `.md` directly under `types/` is the same `INVALID_PACK` and names that path. The finding names the vault-relative path and does not include the other file's text.

A new name adds a custom type. The same name replaces the built-in declaration whole, including `folder`, `schema_version`, `state`, `field`, and `template`. There is no field-by-field merge. The overlay's `schema_version` is the version `SCHEMA_VERSION_AHEAD` uses for that type, including when it is lower than the built-in it replaced. A lower version is not `INVALID_PACK`.

`folder` may change. Two types that claim the same folder string are `INVALID_PACK`, because a later `--fix` could not choose a folder. Malformed overlay TOML is `INVALID_PACK` and the process exits 2. There is no `[packs]` table.

`check` validates custom fields the same way it validates built-in fields. A required field that is absent is `MISSING_FIELD`. A link on a field with `target` that does not resolve is `BROKEN_LINK`. `check` does not validate `state` values, the `date` kind, or that a resolved link target has the named type. Unknown keys are kept.

Optional managed types ship under `contrib/types/<name>/`. The shadow type ships at `contrib/types/shadow/`. They are never installed by default. `init` never copies from `contrib/`. The binary embeds those packages. See [Custom type packages](#custom-type-packages). `mnemic type add <name>` installs one embedded official type into the vault.

## Custom type packages

A package is a folder named after the type:

```
<name>/
  <name>.toml
  skill/SKILL.md
  skill/<reference>
  fixtures/
  README.md
```

`<name>.toml` is required. Its stem is the type name and matches `[a-z0-9][a-z0-9_-]*`. `skill/` is optional and, when present, has `SKILL.md` at its top. It holds at most 64 UTF-8 files, each at most 256 KiB, 1 MiB in all. Every skill path component matches `[A-Za-z0-9._-]+` and does not start with `.`. A symlink or other non-file in `<name>.toml` or under `skill/` refuses the package. `fixtures/` and `README.md` are repository files. They are not installed.

Official packages are embedded from `contrib/types/<name>/`. The embedded files are `<name>.toml` and `skill/**` only.

The vault snapshot is `types/<name>.toml`, `types/<name>/package.toml`, and `types/<name>/skill/**`. `types/<name>/` is reserved for that package. There is no lock file.

`package.toml` is schema 1:

```toml
schema = 1
name = "shadow"

[source]
kind = "official"
mnemic_version = "0.1.2"

[[file]]
path = "types/shadow.toml"
sha256 = "<64 hex>"
```

`kind` is `official` or `git`. Official source has `mnemic_version`. Git source has `url`, `path`, `commit`, and `ref` when one was requested. `[[file]]` lists every installed file, including the declaration, and not `package.toml`. Paths are vault-relative and use `/`. They must be `types/<name>.toml` or a path under `types/<name>/`.

`mnemic type list` is read-only. It does not take the write lock. Status, in order:

1. No `types/<name>.toml`, and the name is an embedded official type: `available`.
2. `types/<name>.toml` exists and there is no `package.toml`: `unmanaged`. `adoptable` is true when those bytes equal the embedded declaration.
3. `package.toml` is unreadable, `name` is not the folder, a `[[file]]` path leaves `types/<name>.toml` and `types/<name>/`, or the declaration is missing: `invalid`, with `message`.
4. A recorded file is missing or its hash differs, or an unrecorded file sits under `types/<name>/skill/`: `edited`, with `edited_files` (`path`, `change` of `modified`, `missing`, or `added`).
5. Official: the embedded hashes differ from the recorded ones: `outdated`. Git, without `--remote`: `up-to-date` and `upstream` `unknown`.
6. Otherwise `up-to-date`.

`edited` wins over `outdated`. `upstream` (`same`, `newer`, `unknown`) is on every installed row. `source` is null for `unmanaged`. `commit` is null for official. Core built-in types are not listed. A built-in name overlaid by `types/<name>.toml` is `unmanaged`.

`mnemic type list --remote` compares each git-sourced type with its recorded source. It fetches the recorded `ref`, or `HEAD` when none was recorded, at depth 1, and reads the package at the recorded `path`. Hashes that differ are `outdated` and `upstream` `newer`. Hashes that match are `up-to-date` and `upstream` `same`. `edited` still wins, and `upstream` is still reported. A recorded `ref` of 40 lowercase hex is a pinned commit: `upstream` is `same` and that row is not fetched. A fetch that fails sets that row's `upstream` to `unknown` and sets `message`. The command still exits 0 and still prints the other rows. Official rows stay on the offline comparison.

A `*.md` file directly under `types/` is still `INVALID_PACK`. Files under `types/<name>/` are not notes. `check` does not report package status. `search` does not return skill text.

`mnemic type add <name-or-git-source> [--ref <ref>] [--path <subdir>] [--trust] [--json] [--vault <dir>]` installs one type. A plain name matches `[a-z0-9][a-z0-9_-]*` and installs that embedded official type. Any other argument is a git source. Run `mnemic type add --help` for the flags.

A git source is `https://`, `ssh://`, or scp-style `git@host:path`. A trailing `@ref` is a ref when the text after the last `@` has no `/` and no `:`. `--ref` is the explicit form, including a branch that contains `/`. Giving both is `USAGE`. `--path` selects the package directory. The default is the repository root, stored as an empty `path`. A source or ref that starts with `-` is `USAGE`. A scheme-less source (`/path`, `./x`), `http://`, `file://`, `ext::`, and `git://` are `USAGE`. `file://` is accepted only when a debug or test build has `MNEMIC_ALLOW_FILE_SOURCE=1`. A URL with a password is `USAGE`. The password is not stored and is not printed. `--path` that is absolute or contains `..` is `USAGE`.

Git is fetched at depth 1 into a temporary repository and the blobs are read at the resolved commit. There is no checkout, so a hook, filter, or submodule does not run. The remote and the ref are passed after `--end-of-options`. The child environment sets `GIT_TERMINAL_PROMPT=0`, `GIT_ALLOW_PROTOCOL=https:ssh:file`, `GIT_CONFIG_NOSYSTEM=1`, and `GIT_CONFIG_GLOBAL=/dev/null`.

The package uses the layout rules above before any write. A symlink, submodule, or other non-file at `<name>.toml` or under `skill/` is `INVALID_PACKAGE`. The declaration must parse and the pack with it must load. A failure writes nothing.

Without `--trust` the command writes nothing and fails with `TRUST_REQUIRED` (exit 2, `data: null`). `error.details` has `url`, `ref` (null when none was requested), `commit`, `path`, `name`, `has_skill`, `files[]` (`path`, `bytes`), and `install_as`. `install_as` repeats the install with the resolved commit as the ref and `--trust`. `--trust` is a plain flag. The commit pin is that command.

With `--trust`, or for an official name, the command holds the write lock and resolves the pack with `resolve_pack`. It plans `types/<name>.toml`, every file under `types/<name>/skill/`, and `types/<name>/package.toml`. A missing file is written. An identical regular file is left unchanged. A path that exists and is not that regular file, including a directory, is `DEST_EXISTS`. One conflict refuses the whole add and writes nothing, including directories that were not already there. A vault pack that does not load is `CHECK_FAILED` with `INVALID_PACK`, the same shape `check` uses, and writes nothing. The new declaration is overlaid with `load_pack` and `Pack::overlay`. A result that would not load is `INVALID_PACKAGE` (`error.details.name`, `error.details.reason`) and writes nothing. `reason` names the first violation and its path. Writes go through `WriteTxn::atomic_write` in this order: skill files, the declaration, `package.toml`. A crash before `package.toml` is completed by running the same command again. An install whose files already match exits 0 with `changed` false.

A `types/<name>.toml` that equals the package declaration and has no `package.toml` is adopted. `adopted` is true, the declaration is `unchanged`, and the skill files and `package.toml` are written. An installed type whose `package.toml` records a different source is `DEST_EXISTS` and names `package.toml`.

Official `package.toml` records `kind` `official` and `mnemic_version`. Git `package.toml` records `kind` `git`, `url`, `path`, `commit`, and `ref` when one was requested. Neither form stores a password.

Success `data` has `name`, `source` (`{kind: "official", mnemic_version}` or `{kind: "git", url, path, ref, commit}`), `changed`, `adopted`, `has_skill`, `provenance` (`written` or `unchanged`), and `files[]` (`path`, `action` of `written` or `unchanged`). `ref` is omitted when none was requested.

`NOT_FOUND` for an official name lists `error.details.available`. For git, `error.details.reason` is `no_ref` or `no_package`. `DEST_EXISTS` lists `error.details.paths`. The message names the file to delete or, for a managed type, `type update`. `OUTSIDE_VAULT` means `types` or `types/<name>` is a symlink or leaves the vault. `TRUST_REQUIRED` exits 2. `LOCK_HELD` exits 75. `VAULT_NOT_FOUND` and `USAGE` exit 2. `IO` exits 1 when `git` is missing or the fetch fails for a network or access reason. `error.details.stderr` is git's stderr with credentials removed. `INVALID_PACKAGE` exits 2.

`mnemic type update <name> [--force] [--trust]` refreshes one installed type from the source `package.toml` already records. A name is required. There is no `--all`. The recorded `url`, `path`, `ref`, and official `mnemic_version` are not changed. Run `mnemic type update --help` for the flags. `update` does not run `check`. Run `mnemic check` after an update that changes a declaration.

Under the write lock the command reads that source again. An official type comes from the embedded package. A git type fetches the recorded `url`, `path`, and `ref` (or `HEAD`) at depth 1, through the same reader as `type add`. A recorded `ref` of 40 lowercase hex stays that commit and is not fetched, so the update changes nothing when the files already match. `--force` fetches that commit so edited files can be restored. The command plans each file as `written`, `unchanged`, or removed. A file the new package no longer has is removed only when it was recorded and unedited, or when `--force` is set. An empty directory left under `types/<name>/` is removed. `package.toml` is then rewritten with the new hashes and, for git, the fetched commit. A refusal writes nothing.

A recorded file whose bytes differ from its hash, a recorded file that is missing, or an unrecorded file under `types/<name>/skill/` is `LOCAL_EDITS` (exit 2, `data: null`). `error.details.paths` lists the paths. `error.details.changes` lists `path` and `change` (`modified`, `missing`, `added`). `--force` overwrites edited files, rewrites missing files, and removes unrecorded files under `types/<name>/skill/`. Removals are only those recorded paths, plus unrecorded skill files when `--force` is set. Nothing outside `types/<name>.toml` and `types/<name>/` is removed.

A git update needs `--trust` every time, because the fetched text is new instructions. Without it the command fetches, writes nothing, and fails with `TRUST_REQUIRED`. `error.details` matches `type add`. `--trust` on an official type is accepted and has no effect.

When the hashes are equal and only the commit moved, `changed` is true, `provenance` is `written`, and every other file is `unchanged`. When the package is already current, `changed` is false and nothing is written.

The new declaration is overlaid on the pack before any write. A declaration that would make the pack invalid, including a `folder` another type already claims, is `INVALID_PACKAGE` and writes nothing.

Success `data` has the `type add` fields plus `removed` (vault-relative paths) and `previous` (`{commit}` or `{mnemic_version}`). `adopted` is false.

`NOT_FOUND` sets `error.details.reason` to `not_installed` when the type is absent, or `unmanaged` when `types/<name>.toml` exists and `package.toml` does not. The unmanaged message says to run `type add` to adopt it. `LOCK_HELD` exits 75. An unreachable git remote is `IO`, exit 1, and writes nothing. `LOCAL_EDITS` exits 2.

`mnemic skill [<type>] [--reference <name>] [--json] [--vault <dir>]` prints an agent skill.

With no `<type>`, it prints the embedded mnemic skill and does not open a vault. `--vault` is ignored. No `--reference` prints `SKILL.md`. `--reference contract` prints the generated contract. `--reference types` prints the core types. Any other `--reference` is `USAGE`.

With `<type>`, it prints the vault snapshot under `types/<type>/skill/` through the confined reader. It does not take the write lock and it does not write. `--vault` and the usual vault resolution apply only in this form. No `--reference` prints `skill/SKILL.md`. `--reference <name>` prints another file below `skill/`, named by its path relative to `skill/` (for example `FILTER.md`). The bytes printed are the vault file, including a file that was edited after install.

`--json` for a type adds `type` and `references` to `name`, `version`, and `content`. `name` is the file's path relative to `skill/`. `version` is the CLI version. `content` is the file text. `references` lists every regular file below `skill/`, sorted, as paths relative to `skill/`.

`NOT_FOUND` means there is no `types/<type>.toml` (`error.details.reason` `not_installed`), there is no `skill/SKILL.md` (`no_skill`), or `--reference` names no regular file below `skill/` (`no_reference`, and `error.details.references` lists the files). A symlink under `skill/` is not followed, is not listed, and is `no_reference`. `USAGE` means `--reference` is absolute, contains `..`, or contains an empty component. `OUTSIDE_VAULT` means `types` or `types/<type>` is a symlink or leaves the vault. `VAULT_NOT_FOUND` and `IO` match the other read verbs.

## Frontmatter edits

`FrontmatterEdit` in `mnemic-core` inserts a top-level key, replaces a top-level key's scalar, appends one list item with `append_sequence_item`, or prepends a block with `create_block`. Insert and replace match column-0 keys of the root mapping. A nested key of the same name is left alone. Replace refuses a value that spans lines (a `|` or `>` block scalar, an indented continuation, or a flow or block collection) with `MultilineValue` and does not rewrite that block. It copies every byte it was not asked to change, including comments, key order, quoting, and the body. A `#` inside a quoted scalar is part of the value. A trailing comment outside quotes stays. `create_block` writes `---\n<keys>\n---\n` in front of a file that has no frontmatter and leaves the rest of the file untouched. The value text is the caller's YAML scalar. The editor does not invent quotes. It does not write files. A later verb passes the bytes to `WriteTxn::atomic_write`. A brand-new file may be written as a fresh block without this editor.

## Setting fields

`mnemic set <note> --field key=value` writes one declared field through `FrontmatterEdit` inside the write lock. `new --field key=value` writes the same kind of field when the note is created, after the core keys. The key is a field the note's type declares, or `state`, `tags`, or `title`. `id`, `type`, `schema_version`, `created`, `created_by`, `updated`, `status`, `aliases`, `supersedes`, and any other key are `USAGE`. The message names the key and the type.

A `string` or `title` is one non-empty single-line value. A second `--field` for that key is `USAGE`. A `strings` field or `tags` accepts repeated `--field` values, in order, collapsed after NFC case-folding, and is written as one flow sequence. `--add key=value` appends one list item. An item already present is left as-is. `--field` and `--add` for the same key in one call is `USAGE`.

A `date` is `YYYY-MM-DD` or an RFC 3339 datetime with an offset, written unquoted. `state` must be one of the type's `[state] values`. Scalars go through `yaml_scalar`, which quotes YAML reserved words and numeric literals so they read back as strings. `new` still quotes `title`, `created_by`, `path`, and `url` the way it always has.

`replace_sequence` replaces a single-line value or a pure block sequence (`- ` items) with that flow line and copies every other byte. A `|` or `>` block scalar, or a nested mapping, is `USAGE` and the file is left unchanged. `replace` still refuses a value that spans lines.

`set` checks every field before it takes the lock, then reads the note again inside the lock. `changed` lists the keys whose bytes changed, in argument order, and does not include `updated`. A write replaces `updated` with the clock stamp, or inserts the key when the note has none. When nothing changed, `set` does not write the file and does not stamp `updated`. `new` refuses a missing `required = true` field and writes no file. `--path` with `--field path=`, and `--url` with `--field url=`, are `USAGE`.

`set` does not unset a key, write `aliases` or `supersedes`, or resolve link targets. `check` remains the broken-link reporter.

## Search

`mnemic search` scans the parsed note-file set from `VaultIndex`. It does not build an index, and it has no `MATCH` expression. The query is whitespace-separated tokens. Every token must match. Case folding is Unicode lowercase. Diacritics stay distinct. `-`, `"`, and `:` are characters in a token.

The scanned text is `title`, `aliases`, and the body, including a `## Timeline` section. Other frontmatter is not scanned. `--tag` reads the `tags` list only. A tag matches when it equals the flag or continues it with `/`, so `work` matches `work/x` and does not match `workspace`. That comparison is case-insensitive after NFC normalization, the same fold `set --add` uses when it treats a tag as a duplicate. The file keeps the case that was typed. Inline `#tag` is ignored. `--type` is the exact `type` string. `--since` compares `updated` and includes that ISO date or datetime. A date starts at midnight UTC.

Hits with a token in the title come first, then hits with more token occurrences, then a later `updated`, then `id`. `score` is that position starting at 1. The default limit is 20. `section` is `truth` before `## Timeline` and `timeline` from that heading on. `snippet` is the first matching title, alias, or line, at most 200 characters.

Deleting a note removes it from the next search. Root `AGENTS.md` and `README.md` are not notes, so a phrase that exists only there is not a hit. An entry that is not a regular file inside the vault is not a note, so it is not a hit and search does not error. A type pack that does not load is `IO` and search returns no hits. The command does not take `--visibility`.

## Read verbs

`mnemic get <id|slug|alias|path>` prints one note. `mnemic links <note>` prints outgoing links, backlinks, and broken links. Both call `VaultIndex::resolve_argument` and `VaultIndex::link_sets`. They do not write files. A path that leaves the vault, including a symlink whose canonical path is outside, is `OUTSIDE_VAULT` and the file is not read. `log` uses the same argument check. `links` exits 0 when `broken` is non-empty. `check` remains the failing validator. An ambiguous slug or alias is `AMBIGUOUS` with `error.details.candidates`. A miss is `NOT_FOUND` for an id and for a slug.

## Move

`mnemic mv <note> <dest>` keeps the note `id`. It resolves `<note>` with `VaultIndex::resolve_argument` inside `with_write_lock`. When the slug changes it appends the old slug to `aliases` and stamps `updated` from the injected clock, inserting the key when it is absent, in one `FrontmatterEdit` write, before the rename. A folder-only move does not add an alias and does not stamp `updated`. The rename uses `renameat2(RENAME_NOREPLACE)` on Linux and `renamex_np(RENAME_EXCL)` on macOS. An existing destination is `DEST_EXISTS`. `status: archived` is `NOTE_ARCHIVED`. An old slug that matches another note's slug or alias is `ALIAS_NOT_UNIQUE` and the file stays put. A destination slug that matches another note's slug or alias is `SLUG_COLLISION`. The note is not compared with itself. `type` does not change when the destination folder changes.

Unless `--no-rewrite` is set, `mv` then rewrites incoming wikilinks one file at a time with `atomic_write`. The match is case-insensitive after NFC. Fenced and inline code stay. A link that names an existing alias, such as `[[Kept]]`, stays. `[[slug]]`, `[[slug|label]]`, `[[slug#heading]]`, `![[slug]]`, and a path-style `[[people/slug]]` replace the target slug. A path-style link also replaces the prefix. The label and heading stay. Self-links in the moved note are included. `--no-rewrite` still adds the alias and renames.

A destination that exists as a directory, or ends in `/`, keeps the source basename. Any other destination must end in `.md` or the command is `USAGE`. The path must stay inside the vault. `sources/raw/` is `RAW_IMMUTABLE`. An entry note, resolved by id, path, alias, or `<folder>/<dir>`, is `ENTRY_IMMUTABLE`. A destination inside an entry type's folder is the same `ENTRY_IMMUTABLE`, because a note placed there that is not `<folder>/<dir>/<entry>` would stop being a note. Nothing is moved. A type pack that does not load is `IO` and nothing is moved. `.mnemic/` is `USAGE`. A path outside the vault is `OUTSIDE_VAULT`. Missing parent directories are created. `mv` does not overwrite a file.

Every crash point leaves a vault where the old slug still resolves. A later `mv` of the same arguments, when the source path is already gone, resolves that basename as a slug or alias. If that note is already at the destination, `mv` finishes the rewrite and exits 0. If the basename resolves to a different path, to nothing, or to more than one note, the command returns `NOT_FOUND` or `AMBIGUOUS` and writes nothing. It does not move an unrelated note. `MNEMIC_MV_CRASH=after-alias` and `MNEMIC_MV_CRASH=after-rename` exit 97 at those two points so recovery tests can stop the process. The env read is compiled only for debug builds, which is how `cargo test` builds the binary. Release builds ignore it. It is not part of normal use.
