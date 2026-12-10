# ADR-0019: Opted-in types check embeds in data files

## Status

Accepted

## Date

2026-12-10

## Context

[ADR-0017](0017-entry-types.md) keeps sibling data files out of `check` and `search`. That is right for untrusted verbatim text: a stray `[[...]]` must not fail the vault. It is wrong for a type whose data files are an archive of embeds. A missing target is then a lost file, and `check` exits 0.

## Decision

A type that sets `entry` may set `check_data_embeds`. The default is false. When it is true, `check` reads each `*.md` file under that type's folder except the entry note, takes `![[...]]` spans from the existing wikilink scan, and resolves each with `VaultIndex::resolve`. An unresolved embed is `BROKEN_LINK` on the data file. An ambiguous embed is `AMBIGUOUS`, as for a note. Plain `[[...]]` links in data files are not checked.

Data files stay out of the note set. `search`, `get`, `links`, backlinks, and `check --fix` do not read them. This amends ADR-0017 for opted-in types only, and only for embeds.

## Consequences

A type that does not set the key keeps today's behavior: sibling data stays out of `check` and `search`. A type that sets it accepts findings from bracket text in its data files. `check` still does not judge file size, format, or bytes. Image policy stays with the writer that produces the files.
