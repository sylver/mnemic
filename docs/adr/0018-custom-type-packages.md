# ADR-0018: Custom type packages and provenance

## Status

Accepted

## Date

2026-12-06

## Context

A custom type was a single `types/<name>.toml` overlay (ADR-0016). Copying one in from `contrib/types/` was a hand step, and nothing recorded where the file came from. A later command could not tell a fresh copy from a local edit, or from a newer official copy. The pack loader already reads only `*.toml` files directly under `types/` and skips directories. `check` does not treat anything under `types/` as a note.

## Decision

A custom type package is a folder named after the type:

```
<name>/
  <name>.toml    the type declaration
  skill/         optional; SKILL.md at the top, plus reference files
  fixtures/      repository only
  README.md      repository only
```

The type name matches `[a-z0-9][a-z0-9_-]*`. Exactly one `*.toml` sits at the top of the package. `skill/`, when present, holds at most 64 UTF-8 files, each at most 256 KiB and 1 MiB in all. Every skill path component matches `[A-Za-z0-9._-]+` and does not start with `.`. A symlink or any other non-file in the declaration or under `skill/` refuses the package. Anything else in the folder is ignored.

Official packages are embedded from `contrib/types/<name>/` by a std-only `build.rs`. It embeds `<name>.toml` and `skill/**` only. The same reader accepts every later source.

The vault snapshot is:

```
types/<name>.toml
types/<name>/package.toml
types/<name>/skill/**
```

`types/<name>/` is reserved for that type's package. `package.toml` is schema 1: `name`, `[source]` (`official` with `mnemic_version`, or `git` with `url`, `path`, optional `ref`, and `commit`), and `[[file]]` entries of vault-relative `path` and `sha256`. The file list does not include `package.toml`. There is no lock file for types.

`mnemic type list` is read-only. Status, in order: `available` when an official type has no `types/<name>.toml`; `unmanaged` when that file exists and `package.toml` does not (`adoptable` when the bytes equal the embedded declaration); `invalid` when `package.toml` cannot be read, `name` is not the folder, a recorded path leaves `types/<name>.toml` and `types/<name>/`, or the declaration is missing; `edited` when a recorded file is missing or its hash differs, or an unrecorded file sits under `types/<name>/skill/`; `outdated` when an official package's embedded hashes differ from the recorded ones; otherwise `up-to-date`. `edited` wins over `outdated`. `upstream` is `same`, `newer`, or `unknown` on installed rows.

The pack rules do not change. A directory under `types/` is still skipped. A `*.md` file directly under `types/` is still `INVALID_PACK`. Skill text under `types/<name>/` is not a note, so it is not checked, indexed, or searched.

## Addendum

`mnemic type add` plans every installed path under the write lock before it creates a directory or writes a byte. A differing file refuses the whole add. Accepted writes use `WriteTxn::atomic_write` in a fixed order: skill files, then `types/<name>.toml`, then `types/<name>/package.toml`. `package.toml` is last, so a crash cannot record a hash for a file that was not written. A later `type add` of the same official type treats matching bytes as unchanged and writes only what is still missing, which finishes an interrupted install. An install that already matches writes nothing and exits 0.

Git packages are read by one module that spawns `git`. It runs `init`, `fetch --depth 1`, `rev-parse`, `ls-tree`, and `cat-file`. It does not check out a work tree, so hooks, smudge filters, and submodule checkouts do not run. The remote and the ref are arguments after `--end-of-options`, so a value that starts with `-` cannot be a flag. The child environment is cleared and then set to `GIT_TERMINAL_PROMPT=0`, `GIT_ALLOW_PROTOCOL=https:ssh:file`, `GIT_CONFIG_NOSYSTEM=1`, and `GIT_CONFIG_GLOBAL=/dev/null`, plus `PATH`. User-facing sources are `https`, `ssh`, and scp-style `git@host:path`. `file://` is rejected unless a debug or test build has `MNEMIC_ALLOW_FILE_SOURCE=1`. A password in the URL is refused and is never stored. Without `--trust` the command writes nothing and returns `TRUST_REQUIRED`. `--trust` is a plain flag. The preview's `install_as` command pins the resolved commit. The skill text is installed as bytes. Nothing from the package is executed.

## Consequences

`type add`, `type update`, and `mnemic skill <type>` can share this layout and this provenance file. `list` can report official types with no network and no write. A git source is stored and read back; comparing it to an upstream repository waits until that command exists. `check` still does not report package status.
