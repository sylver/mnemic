# Archive

One file per ledger row: `archive/<id>.md`. Sanitize the id for a filename. The ledger stores that path. These files are sibling data. They have no note frontmatter.

```markdown
# <title or first line>

- id: <platform id>
- source: <source name>
- url: <canonical url>
- published_at: <ISO-8601>
- domains: <domain>, <domain>
- kind: post | thread | long-form
- context: <quoted post or parent, or omit>
- parts: <root id and every self-reply id, or omit>
- summary: <a few sentences from this item alone>

<verbatim text>
```

The body is the post, the transcript, or the article. Write the text the read returned. The summary and the domains come from this item alone. A short post uses its own text as the summary.

`kind` is `thread` when the item is their self-replies kept as one file. `parts` lists the root id and every part. `context` holds a quoted post or a parent that is not itself a stored item. Omit `context` and `parts` when they do not apply.

A later fetch that changes the hash rewrites this file and updates the ledger hash and the index lines for that id. The id stays.

Done when the file's id, source, and url match its ledger row.
