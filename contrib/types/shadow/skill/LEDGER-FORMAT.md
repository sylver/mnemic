# LEDGER.md

One row per stored item. Append. A row already present for the same source and id is never duplicated. When a refresh or re-index re-files that item, replace its `domains` cell in place as [INDEX-FORMAT.md](INDEX-FORMAT.md) states. The filter in [FILTER.md](FILTER.md) runs before a row is written.

```markdown
# Ledger

| id | source | url | published_at | fetched_at | domains | hash | archive |
| --- | --- | --- | --- | --- | --- | --- | --- |
| <platform id> | <source name> | <canonical url> | <ISO-8601> | <ISO-8601> | <domain> <domain> | <content hash> | archive/<file>.md |
```

- **id** is the platform id: post id, video id, or feed guid.
- **source** matches the name in `sources.md`.
- **url** is the canonical URL. Strip the query string and the fragment from every stored URL.
- **domains** matches the domains on the archive file, space-separated. Filing, including a re-file, follows [INDEX-FORMAT.md](INDEX-FORMAT.md). Retrieval uses that index, so the summary stays out of this table.
- **hash** is a hash of the verbatim body only, so a later fetch can show the body changed. Images and descriptions are outside it.
- **archive** is the path of that item's file, relative to the shadow directory.

The ledger is a catalog. Search `index/<domain>.md` to choose items. Read this table to check a cursor, a hash, or that a path exists.

A summary, a search answer, or a row missing an id, a time, a URL, or text is not a row.

## Gap

When a page does not come back, add a line under the table, not a row. A first backfill window is recorded as a gap line. A cut read that cannot be completed is also a gap line, and it names the item id so a later Refresh can retry it by id. Gap lines sit under the table. Consult must not cite a cut gap as if it were a stored item.

```markdown
Gap on <source name> at <ISO-8601>: <what failed>. Cursor left at <id or none>.
Cut gap on <source name> id <platform id> at <ISO-8601>: re-read was not whole.
Blocked gap on <source name> id <platform id> at <ISO-8601>: <reason>.
```

`<reason>` is `auth`, `paywall`, or `revoked`. A blocked gap is not a ledger row. It is never cited. The cursor never moves over it. The next Refresh retries it first.

The cursor in `sources.md` moves to the newest id that has a row. Items older than a gap stay unstored until a later refresh fetches them. Every Refresh retries open gaps first, by id when the line names one, until they resolve.

Done when every archive file has one row and every row points at a file that exists.
