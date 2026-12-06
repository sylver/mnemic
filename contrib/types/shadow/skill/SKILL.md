---
name: shadow
description: Build or consult a shadow, a compiled procedure of how a person thinks, kept current from their sources.
disable-model-invocation: true
argument-hint: "install, create, refresh [name], or consult"
---

# Shadow

PROFILE.md is the one mnemic note. It states how the person thinks. The index finds items by domain. The archive holds one summary per stored item. A domain file states how they think in one subject. sources.md holds cursors. LEDGER.md is the catalog. The archive grows without being loaded whole.

The shadow lives in the vault at `shadows/<slug>/`. The slug is the name the person goes by, in lowercase, words joined by hyphens. A handle on a platform belongs on that source, not in the slug. `mnemic new shadow` writes `shadows/<slug>/PROFILE.md`. Sibling files are data. They are not notes.

One mode per run. The modes are install, create, refresh, and consult. End every run with `mnemic check`. Stop if it does not exit 0. Member-only text stays in a private vault only. Confirm the remote is private before committing. If the remote is public, stop and commit nothing. Then commit the vault.

## Install

Copy `contrib/types/shadow/shadow.toml` into `<vault>/types/shadow.toml` when missing. Leave the vault file when the bytes match. Never overwrite a file that differs. Report that path instead. Commit the copied file with the vault. `mnemic init` never copies from `contrib/`. The mnemic binary never reads that folder and has no command for this copy.

## Create

Ask for the name the shadow goes by, the person note it must link, and every source the user can reach, until all three are named. A source is any place a read can return their items, whether it needs a login or not. Credentials stay in your harness, never in the vault.

Create the person note with `mnemic new person` when it does not exist. Then run `mnemic new shadow "<title>" --field person=people/<slug>`. That writes `shadows/<slug>/PROFILE.md` with the seven procedure headings. Write `sources.md` using [SOURCES-FORMAT.md](SOURCES-FORMAT.md). Fill the ledger, the archive, and the index through Refresh, which applies the completeness gate in [FILTER.md](FILTER.md) before the filter. Use [LEDGER-FORMAT.md](LEDGER-FORMAT.md), [ARCHIVE-FORMAT.md](ARCHIVE-FORMAT.md), and [INDEX-FORMAT.md](INDEX-FORMAT.md). Fill PROFILE.md and any domain procedure using [PROFILE-FORMAT.md](PROFILE-FORMAT.md).

Done when every reachable source has a cursor, every blocked source names the missing read, every stored item has index lines, and PROFILE.md contains every procedure section plus claims that cite ledger ids.

## Refresh

`/shadow refresh [name]` is the keeper. This Refresh section, with the argument-hint, is the whole instruction. Any harness can invoke this section as the complete instruction, with nothing else needed. Runner requirements that apply in any harness are in [RUNNER.md](RUNNER.md).

`/shadow refresh` (no argument) walks every `shadows/*/sources.md` in the vault and refreshes each of those shadows. That folder layout is the registry; do not add a registry file. `/shadow refresh <name>` refreshes only that shadow at `shadows/<slug>/`, where `<name>` is the slug. The others are left untouched. If `<name>` does not name a shadow in the vault, report the unknown name, stop, and commit nothing.

The run, for each shadow being refreshed, retries open gaps first, reads sources, runs the gate and the filter, appends the ledger, the archive and the index, and folds into the profile. After every shadow in this run is refreshed, confirm the remote is private, run `mnemic check`, commit, write the per-shadow report, and apply the rules for flagging a human.

Read `sources.md`. Every Refresh retries open gaps first, every run, until they resolve. A gap resolves when a complete re-read is stored whole, or it stays open. New items come after open gaps. For each source, fetch items newer than its cursor. Run the completeness gate in [FILTER.md](FILTER.md), then the filter, before a ledger row is written. Record fetched, kept, skipped, cut, recovered, and still-open counts for the run. Append the ledger, the archive, and the index for kept items. A first backfill window is a gap line under the ledger table.

File each kept item with [INDEX-FORMAT.md](INDEX-FORMAT.md). Fold kept items into PROFILE.md and into the domain procedures they touch, using [PROFILE-FORMAT.md](PROFILE-FORMAT.md).

A read returns items from that source, paged until the stored id. Which read depends on the source. The same pattern covers a public feed and a source that needs a login. A member-only source uses the signed-in read in [SOURCES-FORMAT.md](SOURCES-FORMAT.md). A summary search never supplies a row. A row is written when the read returned an id, a time, a URL, and text the completeness gate proved whole, and the filter kept the item. With the row, write the archive summary and the index lines. No full raw fetch is committed to Git. Credentials stay in your harness, never in the vault. A missing read blocks that source. The cursor advances only over items stored. Record a gap for a page that did not come back. A blocked gap is retried first on the next Refresh, is never cited, and the cursor never moves over it.

Confirm the remote is private before committing. If the remote is public, the vault remote is not private: stop and commit nothing, and flag a human. Run `mnemic check`. Stop if it does not exit 0. If `mnemic check` fails, stop, do not commit, and flag a human. Then commit the vault.

The short run report is per shadow: fetched, kept, skipped, cut, recovered, still-open, gaps opened, gaps resolved, and blocked sources with reason (`auth`, `paywall`, or `revoked`). The report gives counts and ids only, never post text.

Flag a human, and otherwise stay silent. A clean run stays silent. Flag when any of these happens: the completeness gate leaves a still-open cut (a cut read that could not be completed in this run); a source is blocked, or a post is a `Blocked gap`, with reason `auth`, `paywall`, or `revoked`; a signed-in read's session has expired; the vault remote is not private; or `mnemic check` fails. The flag names the shadow, the source, and the single action the user must take (for an expired session, that action is to sign in again in their harness's reader; never ask for or store a password or code). On `/shadow refresh` with no argument, a blocked source on one shadow is flagged and the other shadows are still refreshed. When a signed-in read's session has expired, the source is `status: blocked`, `blocked: auth`, a human is flagged and asked to sign in again in their harness's reader, and the other shadows are still refreshed.

Cadence belongs to the harness. It may recommend a daily run. Any scheduler can run `/shadow refresh`.

Done when every source has either a cursor moved to the newest stored id or a recorded gap, every new item has index lines, and every claim in PROFILE.md cites an id that exists in LEDGER.md.

## Consult

Answer in this order.

1. Read PROFILE.md. Read `domains/<d>.md` when the question sits in one domain.
2. Run `rg` over `index/*.md` for the question's keywords. Each hit is an id.
3. Open only `archive/<id>.md` for those ids. When the index misses, search the text under `archive/` and open the files that match.
4. Each claim carries a ledger id and its URL. Anything past the archive is marked as extrapolation. A cut gap is not a stored item. Do not cite it.

Leave the rest of the ledger and the archive on disk.

Done when every claim in the answer carries a ledger id or is marked as extrapolation.
