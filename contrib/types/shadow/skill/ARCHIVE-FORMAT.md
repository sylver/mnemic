# Archive

One file per ledger row: `archive/<id>.md`. Sanitize the id for a filename. The ledger stores that path. These files are sibling data. They have no note frontmatter. X files keep `archive/<id>.md`. Prefix the source kind only when ids from different sources could collide, as in `archive/patreon-<id>.md`.

```markdown
# <title or first line>

- id: <platform id>
- source: <source name>
- url: <canonical url, with the query string and the fragment removed>
- published_at: <ISO-8601>
- domains: <domain>, <domain>
- kind: post | thread | long-form
- context: <quoted post or parent, or omit>
- parts: <root id and every self-reply id, or omit>
- summary: <a few sentences from this item's text and its image descriptions>
- images: <n>
- frames: <seconds>, <seconds>

<verbatim text>
```

The body is the post, the transcript, or the article. Write the text the read returned. The summary is from this item's text and its image descriptions. Domains follow [INDEX-FORMAT.md](INDEX-FORMAT.md). A short post uses its own text plus its image descriptions as the summary.

`- images:` is the number of images the item has. On a post, that is the post's images. On a video, it equals the number of timestamps on `- frames:`. It is present on every item that was checked for images, `images: 0` included, and absent only on an item not yet checked. A missing line never means no images. Where the files live, how they are named, how they are optimized, and what a description records is [IMAGES-FORMAT.md](IMAGES-FORMAT.md).

`- frames:` lists whole seconds from the start of the video, ascending, one second per frame. The nth timestamp belongs to image n. Omit the line on a post, and on a video that has no frames. The URL stays free of query string and fragment, so the second is not stored as a `t=` link.

When the item has images, append `## Images` after the verbatim body. Each block is the embed on its own line, then the description on the next line. Omit the section when `images:` is 0.

```markdown
## Images

![[shadows/<slug>/assets/<archive-stem>-<n>.webp]]
<description>
```

`kind` is `thread` when the item is their self-replies kept as one file. `parts` lists the root id and every part. `context` holds a quoted post or a parent that is not itself a stored item. Omit `context` and `parts` when they do not apply.

A later fetch that changes the hash rewrites this file and updates the ledger hash and the index lines for that id. The id stays. Images and descriptions are carried over.

Done when the file's id, source, and url match its ledger row.
