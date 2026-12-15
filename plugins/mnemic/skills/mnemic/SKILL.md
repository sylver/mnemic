---
name: mnemic
description: >-
  Read, search, create, update, move, and validate notes in a mnemic vault
  (a Git repo of Markdown notes with mnemic.toml at its root) using the mnemic
  CLI. Use whenever you store or recall lasting knowledge in a vault, or the
  repo you are in has mnemic.toml.
license: MIT
compatibility: Requires the mnemic CLI on PATH (macOS arm64 or Linux x86_64) and git.
metadata:
  mnemic-version: "0.1.5" # x-release-please-version
---

# mnemic

Use the `mnemic` CLI for a vault: a Git repo of Markdown notes with `mnemic.toml` at its root. Pass `--json` on every call. Read `ok`, then `error.code`. Codes, exits, and success `data` come from `mnemic skill --reference contract` ([references/contract.md](references/contract.md)). Core types come from `mnemic skill --reference types` ([references/types.md](references/types.md)). Run `mnemic <verb> --help` for usage. Do not restate that contract here.

## Preflight

Run `mnemic --version`. The printed version matches `metadata.mnemic-version` in this skill.

If `mnemic` is missing, install the GitHub release binary and check its SHA-256 before putting it on `PATH`. `ver` is the version above without a leading `v`.

Linux x86_64:

```bash
ver=0.1.1
asset=mnemic-x86_64-unknown-linux-musl
curl -fsSL -O "https://github.com/sylver/mnemic/releases/download/v${ver}/${asset}"
curl -fsSL -O "https://github.com/sylver/mnemic/releases/download/v${ver}/${asset}.sha256"
sha256sum -c "${asset}.sha256"
install -m 755 "$asset" "$HOME/.local/bin/mnemic"
```

macOS arm64 uses `asset=mnemic-aarch64-apple-darwin` and `shasum -a 256 -c "${asset}.sha256"`.

Pass `--vault` on every call. A fleet must not rely on a shared `use` default. Run `mnemic --help` for how a vault is chosen. Git must be available. The CLI does not commit or push.

## Envelope handling

Always pass `--json`. One JSON document is the whole result.

- `ok: true` means success. Read `data` and stop. Exit 0.
- `ok: false` and `error.code` `CHECK_FAILED` means findings. Read `data.errors[]` (and `data.warnings`). Exit 2. The command ran.
- Any other `error.code` is fatal. `data` is null. Do not look for findings.

`IO` exits 1. `LOCK_HELD` exits 75. Every other code exits 2. The code list is in [references/contract.md](references/contract.md).

## Retry rule

Exit 75 is `LOCK_HELD`. The vault write lock is held by another local process. Retry the same command with backoff, about three attempts inside 30 seconds (for example after 2s, then 8s, then 16s). If it still fails, report the holder from `error.details.pid` and `error.details.since` and quote `error.message`.

Never delete `.mnemic/write.lock`. Never retry exit 1 or exit 2. Those are `IO` and usage or findings, not a busy lock.

## Verb guide

Each verb is when and why. Run `mnemic <verb> --help` for usage. Codes, exits, and success `data` are `mnemic skill --reference contract`. Core types are `mnemic skill --reference types`.

### check

Validate a vault or one note before every commit. `check --fix` is only for a missing `id` or a missing `type`. Run `mnemic check --help` for usage.

### init

Scaffold a vault in a directory that is not already a vault. Pass `--as` on every `init`. A new vault gets a static root `README.md` when that file is absent. An existing `README.md` stays in place. `init` does not write a vault `AGENTS.md`. Run `mnemic init --help` for usage.

### log

Append one timeline line. Do not rewrite existing timeline lines by hand. Run `mnemic log --help` for usage.

### search

Search parsed notes before creating a new one. Run `mnemic search --help` for usage.

### get

Read one note when you already have an id, slug, alias, or path. Run `mnemic get --help` for usage.

### links

See what a note points at and what points back. `check` is what fails on a broken link. Run `mnemic links --help` for usage.

### new

Create a note from a type when search did not find the entity. Pass `--as` on every `new`. A `source` note needs a locator. Run `mnemic new --help` for usage.

A type with an entry file creates `<folder>/<slug>/<entry>`. Only that file is a note. Other files under that directory are data. The entry note is not a global slug.

### set

Change declared frontmatter through the CLI. Do not hand-edit YAML. Run `mnemic set --help` for usage.

### mv

Move or rename a note. Do not `git mv`. Run `mnemic mv --help` for usage.

### use

The default vault is for a person at a shell. Agents pass `--vault` and must not rely on a shared `use` default. Run `mnemic use --help` for usage.

### type

List custom types before installing one. `type add` installs a type the user named. When that source is a git repository, pass `--trust` only when the user named that source and said to trust it. Run `mnemic type add --help` for flags and usage.

See which installed types are outdated against the source they were installed from, then refresh one of them from that recorded source. Never overwrite local edits without asking. Run `mnemic type list --help` and `mnemic type update --help`.

### skill

Print this skill, or the generated contract or core types, without opening a vault. Run `mnemic skill --help` for usage. Use `mnemic skill --reference contract` and `mnemic skill --reference types`. A custom type's skill is printed from the vault. See [Custom types](#custom-types).

## Workflows

Capture: `search` first. If a note already holds the fact, `log` the event or edit that note's compiled truth. Otherwise `new`.

Record an event: `log <note> "YYYY-MM-DD | source | summary"`.

Rename or refile: `mv`. Never `git mv`.

Validate: `check` before every commit. `check --fix` only to insert a missing `id` or a missing `type`. It does not invent other fields.

Manual body edit: change compiled truth only. Never rewrite existing timeline lines. Never touch `sources/raw/`. Append timeline lines with `log`.

## Actor and fleet

Pass `--as <actor>` on every `new` and every `init`. There is no actor environment variable. Each bot keeps one stable actor id.

The write lock is local to one machine. Writers on other machines coordinate through Git, not through the lock file.

The CLI does not commit or push. After a successful write, commit with subject `mnemic(<actor>): <verb> <vault-relative path or summary>`.

## Vault rules

Search before creating, and update the existing entity when the search hits.

One file per entity. Put it in that type's folder. When the folder is unclear, use `inbox/`.

On a state change, rewrite the compiled truth and append a timeline line. Do not rewrite older timeline lines.

Never edit `sources/raw/`.

Prefer `mnemic` with `--json` over hand-written YAML frontmatter.

The CLI does not commit or push. Write human corrections into the vault immediately, then commit them yourself.

## Conflicts

On a rebase conflict in a note, keep both sides' timeline lines and sort them by date. Keep the newer compiled truth. Then run `check`.

## Types

One line per built-in type. Folders, fields, timeline, and states are generated in [references/types.md](references/types.md). A vault overlay at `<vault>/types/<type>.toml` replaces that type whole. The `template` string in that file is the body `new` writes.

Custom types are one file, `types/<name>.toml`, with an optional `template` string. A `*.md` file directly under `types/` is `INVALID_PACK`. After `mnemic check` accepts the pack, `mnemic new <name>` creates a note of that type. Steps, field checks, and shipping types from a skill are in [docs/format.md](../../../../docs/format.md).

- `decision` lives in `decisions/`, timeline on, states `proposed`, `accepted`, `superseded`.
- `note` lives in `inbox/` or `notes/`, timeline off, states `open`, `filed`.
- `org` lives in `orgs/`, timeline off, states `active`, `dissolved`.
- `person` lives in `people/`, timeline off, states `current`, `former`.
- `place` lives in `places/`, timeline off, states `current`, `former`.
- `project` lives in `projects/`, timeline off, states `active`, `paused`, `done`.
- `source` lives in `sources/`, timeline off, states `unread`, `read`, `archived`.

## Custom types

Run `mnemic type list --json`. An `available` row is a type that can be installed, including one that is not in the vault yet. For each installed type with `has_skill` true, run `mnemic skill <type>` to print that type's skill from the vault. Run `mnemic type list --help` and `mnemic skill --help` for usage.
