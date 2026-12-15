# Filter

The completeness gate runs before F0-F6 and before any archive, index, or ledger write. The filter then runs before a ledger row is written. It lives in this skill, not in the vault. No full raw fetch is committed to Git. Credentials stay in your harness, never in the vault.

A source is a source, whether it needs a login or not.

## Completeness gate

The completeness gate runs on every item, on every source, on every Create and every Refresh. The agent proves the text is whole by requesting that source's full-text field. For X the field is `note_tweet.text`. For a quote it is the author's own full text, not the quoted post. A source with no full-text field is never assumed whole. The agent re-reads the item by id or opens its URL. If that still cannot prove the text is whole, the item is a gap.

Any sign of a cut counts as cut. These signs include, at least:

- the text ends with an ellipsis or with trailing t.co links
- its length is at or near a platform limit
- length is measured the way the platform counts it. On X, leading @mentions and trailing links do not count toward the 280 limit
- the display range is shorter than the text
- a full-text field is present but unused
- a full-text field can drop parts of the text. On X, `note_tweet.text` omits the reply's leading @mentions. Keep them
- a collapsed body, a "read more" control, or a teaser is a cut. Open the post page. Store only a whole read

When in doubt, re-read by id. An unneeded re-read costs one call, and a stored cut is lost data.

A fixed character cap is not the only test. The 320-character cap that stored quotes of 322-337 characters is the failure this gate replaces. A cap may be one sign. It must not be the only sign.

A cut item is re-read in full by id. When the re-read is whole, the item goes to the filter. When the re-read cannot be completed, write a gap line in [LEDGER-FORMAT.md](LEDGER-FORMAT.md). Never filter, archive, or cite a cut read.

B1. A quote of about 330 characters that was read as about 280 characters plus two links is cut. Re-read it by id. Store it only when the re-read is complete. Do not archive or cite the cut text.
B2. A re-read that cannot be completed is a gap, not a ledger row. The next Refresh retries that gap first.
B3. A short post with no sign of a cut passes through untouched to the filter.
B4. A full-text field present on the payload but unused is a cut. Re-read or use the full-text field. Do not store the short text.
B5. A fixed character cap is not the only test.

## F0

Keep only an item that, read on its own, shows how they think. Read it as its text plus the descriptions of its images. That is a view, reasoning, a plan, a prediction, a test, a rule, a distinction, or an update.

## F1

Drop every repost.

## F2

Keep an original only if it passes F0. Drop greetings, mood, promos, engagement bait, and link-only or media-only posts. Media-only means audio, or a video with no transcript in the read, or an image that, once described, shows no view. A video whose transcript is the body is a text item, not media-only: F0 reads the transcript plus any frame descriptions, and a transcript that shows a view is kept. The skill does not transcribe. A post with an image and little or no text whose description shows a view passes F0 and is kept.

For a new item the order is fetch, then optimize and describe its images ([IMAGES-FORMAT.md](IMAGES-FORMAT.md)), then the F0/F2 filter on its text plus those descriptions, then store. For a video, the text is the transcript and the images are its key frames. A dropped new item writes nothing: no archive file, no stored image, no description anywhere. After new items, a separate pass handles stored items with open image work; it never re-filters a stored item.

## F3

Keep a quote when their own text stands as a view. The quoted post is context only. Drop reactions.

## F4

Drop a reply by default. Keep it when it explains their view and reads on its own. The parent is context.

## F5

A thread of their self-replies is one item. Use the root id and list every part. Never split the thread.

## F6

Long form that the completeness gate proved whole is kept whole and verbatim. A truncated read never reaches F6. The gate already refused it.
