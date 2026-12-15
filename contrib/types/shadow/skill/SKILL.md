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

Run `mnemic type add shadow` when the vault should gain the shadow type: the declaration, the skill snapshot, and the provenance file, under the write lock. A file that already matches is left in place. A file that differs stops the install until that file is deleted. Then `mnemic skill shadow` prints this skill from the vault. Usage is `mnemic type add --help`.

## Create

Ask for the name the shadow goes by, the person note it must link, and every source the user can reach, until all three are named. A source is any place a read can return their items, whether it needs a login or not. Credentials stay in your harness, never in the vault.

Create the person note when it does not exist, then create the shadow linked to that person. That writes `shadows/<slug>/PROFILE.md` with the seven procedure headings. Run `mnemic new --help` for usage. Write `sources.md` using [SOURCES-FORMAT.md](SOURCES-FORMAT.md). Fill the ledger, the archive, and the index through Refresh, which applies the completeness gate in [FILTER.md](FILTER.md) before the filter. Use [LEDGER-FORMAT.md](LEDGER-FORMAT.md), [ARCHIVE-FORMAT.md](ARCHIVE-FORMAT.md), [IMAGES-FORMAT.md](IMAGES-FORMAT.md), and [INDEX-FORMAT.md](INDEX-FORMAT.md). Fill PROFILE.md and any domain procedure using [PROFILE-FORMAT.md](PROFILE-FORMAT.md).

Done when every reachable source has a cursor, every blocked source names the missing read, every stored item has index lines, and PROFILE.md contains every procedure section plus claims that cite ledger ids.

## Refresh

`/shadow refresh [name]` is the keeper. This Refresh section, with the argument-hint, is the whole instruction. Any harness can invoke this section as the complete instruction, with nothing else needed. Runner requirements that apply in any harness are in [RUNNER.md](RUNNER.md).

`/shadow refresh` (no argument) walks every `shadows/*/sources.md` in the vault and refreshes each of those shadows. That folder layout is the registry; do not add a registry file. `/shadow refresh <name>` refreshes only that shadow at `shadows/<slug>/`, where `<name>` is the slug. The others are left untouched. If `<name>` does not name a shadow in the vault, report the unknown name, stop, and commit nothing.

The run, for each shadow being refreshed, retries open gaps first, reads sources, runs the gate and the filter, appends the ledger, the archive and the index, and folds into the profile. After every shadow in this run is refreshed, confirm the remote is private, run `mnemic check`, commit, write the per-shadow report, and apply the rules for flagging a human.

Read `sources.md`. Every Refresh retries open gaps first, every run, until they resolve. A gap resolves when a complete re-read is stored whole, or it stays open. New items come after open gaps. For each source, fetch items newer than its cursor. For a new item, follow the order in [FILTER.md](FILTER.md): fetch, then optimize and describe its images ([IMAGES-FORMAT.md](IMAGES-FORMAT.md)), then the F0/F2 filter on its text plus those descriptions, then store. Store appends the ledger, the archive, and the index for a kept item. Run the completeness gate in [FILTER.md](FILTER.md), then the filter, before a ledger row is written. Record fetched, kept, skipped, cut, recovered, and still-open counts for the run. A dropped new item writes nothing: no archive file, no stored image, no description anywhere. If the item is dropped, the optimized files and descriptions are discarded. A first backfill window is a gap line under the ledger table.

After new items, a separate pass handles stored items with open image work. It never re-filters a stored item. For each stored item with no `images:` line or with open images, reopen the item's URL from the archive header (`- url:`). Look up `- source:` in `sources.md` and read that source's `kind`. When that source's read returns videos and their transcripts ([SOURCES-FORMAT.md](SOURCES-FORMAT.md); `youtube` is the example), the URL is the video and the pass follows the video stored-item steps in [IMAGES-FORMAT.md](IMAGES-FORMAT.md): when `- frames:` is absent, record `- frames:` and `images: <n>` (0 included) from the timed transcript, then capture, store, and describe missing frames. Otherwise the URL is the post page: record `images: <n>` (0 included) and store and describe missing images. The ledger row and cursor are unchanged by image work. If the item's URL can no longer be read (`auth`, `paywall`, `revoked`), the image or the frames stay open and the source follows the existing blocked rules.

File each kept item with [INDEX-FORMAT.md](INDEX-FORMAT.md). Fold kept items into PROFILE.md and into the domain procedures they touch, using [PROFILE-FORMAT.md](PROFILE-FORMAT.md).

A read returns items from that source, paged until the stored id. Which read depends on the source. The same pattern covers a public feed and a source that needs a login. A member-only source uses the signed-in read in [SOURCES-FORMAT.md](SOURCES-FORMAT.md). A summary search never supplies a row. A row is written when the read returned an id, a time, a URL, and text the completeness gate proved whole, and the filter kept the item. With the row, write the archive summary and the index lines. No full raw fetch is committed to Git. Credentials stay in your harness, never in the vault. A missing read blocks that source. The cursor advances only over items stored. Record a gap for a page that did not come back. A blocked gap is retried first on the next Refresh, is never cited, and the cursor never moves over it.

Confirm the remote is private before committing. If the remote is public, the vault remote is not private: stop and commit nothing, and flag a human. Run `mnemic check`. Stop if it does not exit 0. If `mnemic check` fails, stop, do not commit, and flag a human. Then commit the vault.

The short run report is per shadow: fetched, kept, skipped, cut, recovered, still-open, gaps opened, gaps resolved, blocked sources with reason (`auth`, `paywall`, or `revoked`), images stored, images described, and images still open. The report gives counts and ids only, never post text.

Flag a human, and otherwise stay silent. A clean run stays silent. Flag when any of these happens: the completeness gate leaves a still-open cut (a cut read that could not be completed in this run); a source is blocked, or a post is a `Blocked gap`, with reason `auth`, `paywall`, or `revoked`; a signed-in read's session has expired; the vault remote is not private; or `mnemic check` fails. When image work is blocked (no WebP encoder, an unreadable image, no timed transcript, or no way to read a frame at a given second), the flag names the missing capability. A video with no transcript at all in the read is the F2 media-only drop ([FILTER.md](FILTER.md)), not this flag. For a new item, the item is filtered on its text alone and, if kept, stored with its image work left open (no `images:` line) so the stored-item pass finishes it later. A stored item is not re-filtered; the `images:` line stays absent. The flag names the shadow, the source, and the single action the user must take (for an expired session, that action is to sign in again in their harness's reader; never ask for or store a password or code). On `/shadow refresh` with no argument, a blocked source on one shadow is flagged and the other shadows are still refreshed. When a signed-in read's session has expired, the source is `status: blocked`, `blocked: auth`, a human is flagged and asked to sign in again in their harness's reader, and the other shadows are still refreshed.

Cadence belongs to the harness. It may recommend a daily run. Any scheduler can run `/shadow refresh`.

Done when every source has either a cursor moved to the newest stored id or a recorded gap, every new item has index lines, and every claim in PROFILE.md cites an id that exists in LEDGER.md.

## Consult

Answer from the person's point of view. One definitive reply, in their frame. No citations, ledger ids, URLs, or hedging. The reasoning stays in the session.

Reason in this order. The cite and extrapolation rules apply only there.

1. Read PROFILE.md. Read `domains/<d>.md` when the question sits in one domain.
2. Run `rg` over `index/*.md` for the question's keywords. Each hit is an id.
3. Open only `archive/<id>.md` for those ids. Read the image descriptions in that file's `## Images` section. Do not open an image file in `assets/`. When the index misses, search the text under `archive/` and open the files that match.
4. In the session, each claim carries a ledger id and its URL. Mark any step past the archive as extrapolation. A cut gap is not a stored item. Do not cite it, and do not count it as grounding.

When the person's own text states their view, the last line is `Grounded`. A description is the shadow's reading of a picture, not the person's words. When the only support for a view is an image description, the last line is `Inferred`. When their own text does not state the view, reason from the profile procedure (frame, questions, checks, refusals, updates) past what they already said. If any part is inferred, the last line is `Inferred`. When the archive is too thin to infer how they think on the topic, say so plainly, invent no view, and add no marker.

Leave the rest of the ledger and the archive on disk. Consult writes nothing.

Done when the answer is direct, with no citations, ids, URLs, or hedging; its last line is `Grounded` when the person's own text states the view, `Inferred` when the only support for a view is an image description or any part is reasoned from the procedure, or absent when the archive is too thin to infer; consult reads those descriptions and does not open an image file; and the vault is unchanged.
