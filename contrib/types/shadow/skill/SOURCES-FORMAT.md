# sources.md

One entry per source. The cursor is the newest item id stored for that source. `last_run_at` is when this source was last fetched.

A source that cannot be read is blocked. Credentials stay in your harness, never in the vault. A source is a source, whether it needs a login or not.

```markdown
# Sources

## <name>

- kind: <short label for this platform>
- locator: <handle, url, or other id on that platform>
- cursor: <newest stored id, or none>
- last_run_at: <ISO-8601, or none>
- status: ready | blocked
- blocked: <auth | paywall | revoked, or the missing read, or omit when ready>
```

The heading name identifies this source inside the shadow. It can be the handle on that platform. It is not the shadow slug. The name is stable. The ledger uses it in the source column.

`kind` is a short label for the platform (`x`, `youtube`, `reddit`, `blog`). It is not a fixed list. Any place a read can return items is a source.

## Fetch

Read commands only. The command returns items. Page until the stored cursor, then stop. Pick the read your harness has for that kind. On every item, request that source's full-text field, then apply the signs of a cut in the completeness gate in [FILTER.md](FILTER.md). For X the field is `note_tweet.text`. For a quote, request the author's own full text, not the quoted post. A fixed character cap is not the only test.

Examples of the same pattern: a posts read for a short-message platform; videos newer than `cursor` and their transcripts for a video platform; feed entries newer than `cursor` and their bodies for a newsletter. Another kind uses whatever read returns that platform's items. A public source and a source that needs a login use the same rule. The login stays in your harness.

## Signed-in read of a member-only source (example: Patreon)

The user signs in once, themselves, in their harness's reader (typically a browser session), including any second factor. Your harness keeps the session. The agent never handles the sign-in, and never asks for or stores a password, a cookie, a token, or a session file. The reader your harness needs is a signed-in reader that can open a page and return its text.

X stays the primary example of a full-text field. Patreon is an example of this read. Set `kind: patreon`. `locator` is the creator page URL. An item still has an id, a time, a canonical URL, and verbatim text.

List the creator's posts newest first until the cursor. Open each post's own page. Capture the full body verbatim with the post URL, the post id, and the date. A list preview is never the full text. When a post page is captured, also capture that post's images in post order, with the count. The same capture applies to any source whose posts carry images.

A collapsed body, a "read more" control, or a teaser is cut under the completeness gate. Open the post page. Store only a whole read.

Member-only B1. The post page shows the whole body. The gate passes it untouched to the filter.
Member-only B2. The list shows a preview with "read more". The item is cut. Open the post page. Store only a whole read.
Member-only B3. A post the tier cannot read is a blocked gap with `paywall`. Write no ledger row. The next Refresh retries it first. The cursor never moves over that id. A blocked gap is never cited.
Member-only B4. The session expired and the page asks for login. Set `status: blocked` and `blocked: auth`. Write no rows. Leave the cursor unchanged. Never ask for or store a password.
Member-only B5. A post URL that carries a query string or a fragment is stored without them.
Member-only B6. The vault remote is public. Stop before commit and commit nothing.
Member-only B7. A post that is only audio or video is dropped under F2 as media-only. Do not transcribe it.

The blocked reasons on a member-only source are exactly `auth`, `paywall`, and `revoked`. `auth` and `revoked` block the source: `status: blocked` and `blocked: auth` or `blocked: revoked`. Write no rows. Leave the cursor unchanged. `revoked` means the membership is gone. `paywall` on one post is the blocked gap in [LEDGER-FORMAT.md](LEDGER-FORMAT.md), not a ledger row. A missing read still sets `status: blocked` and names that read. Leave `cursor` unchanged.

Strip the query string and the fragment from every stored URL.

Member-only text stays in a private vault only. Confirm the remote is private before committing. If the remote is public, stop and commit nothing.

Set `status: blocked` and name the missing read when that command is not available. Leave `cursor` unchanged. A blocked source is skipped on later refreshes until the read is present.

Set `status: ready` after a fetch that returned, including a fetch that found nothing new. Update `last_run_at` on every fetch that returned. Update `cursor` only when a new row was stored, to that row's id.

Done when every source the user named has an entry, and every ready source has a `last_run_at`.
