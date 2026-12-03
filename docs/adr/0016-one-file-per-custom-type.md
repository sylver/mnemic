# ADR-0016: One file per custom type

## Status

Accepted

## Date

2026-12-03

## Context

ADR-0004 split each type into a TOML declaration and a Markdown body file. Copying a custom type meant copying two files, and a `.md` file under `types/` was not a note. The loader already treats `types/<name>.toml` as the only overlay.

## Decision

A type's body is the optional `template` string in that same TOML file. Built-in types carry their body in `pack/core/<name>.toml`. `new` reads that string. It does not read a Markdown file beside the TOML.

A `*.md` file directly under `<vault>/types/`, regular file or symlink, is `INVALID_PACK`. The finding names that path and says to move the body into the `template` key of `types/<stem>.toml`. `check` still does not require a template. A missing or empty `template` is `MISSING_TEMPLATE` when `new` writes the type.

There is no new parser suffix and no new error code.

## Consequences

Tooling copies one file per custom type. A vault that has no `types/*.md` needs no migration. `init` still does not copy templates into the vault.
