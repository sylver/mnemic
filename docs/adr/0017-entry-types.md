# ADR-0017: A type can own a directory

## Status

Accepted

## Date

2026-12-03

## Context

A type sometimes needs its own files beside the one note mnemic parses. Those files are data. Giving them frontmatter would make `check` and `search` treat them as notes. A hardcoded folder name would bake one product layout into the walker.

The slug index is keyed on the file stem. An entry file named `PROFILE.md` would be slug `PROFILE` for every such note, and `new` would also report `SLUG_COLLISION` when `people/rawl.md` already occupies the slug `rawl`.

## Decision

A type may set `entry` to one `.md` file name. `folder` is then one string. `new <type> "<Title>"` writes `<folder>/<slug>/<entry>` and reports `SLUG_COLLISION` when `<folder>/<slug>/` already exists. It does not consult the global slug index.

Under that folder, the only note is `<folder>/<dir>/<entry>`. `<dir>` is one path component. Other files there are data. The walker learns the folders from the resolved pack once per walk.

The entry note is stored by path, id, and alias. It is not stored under the directory name or under the entry stem. `<folder>/<dir>`, `<folder>/<dir>/`, and `<folder>/<dir>/<entry>` resolve to that note. This amends [ADR-0006](0006-vault-index.md), which keys slugs on the file stem, and [ADR-0010](0010-new-note.md), which treats a taken slug as `SLUG_COLLISION` at create time.

`mv` of an entry note, or of any note into an entry folder, is `ENTRY_IMMUTABLE` and writes nothing.

## Consequences

`people/rawl.md` and `dossiers/rawl/PROFILE.md` can both exist. `get rawl` returns the person. `get dossiers/rawl` returns the dossier. A second entry note does not make `PROFILE` ambiguous. Sibling data files stay out of `check` and `search`. `mv` cannot turn an entry note into an ordinary file, and it cannot drop an ordinary note into an entry folder where it would stop being a note.
