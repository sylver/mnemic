# Index

The retrieval layer. One file per domain: `index/<domain>.md`. A domain is a subject the person publishes on, named in lowercase words joined by hyphens (`macro`, `crypto`).

Decide the domains from this item's text and its image descriptions. A subject domain matches only when this item is about that subject. A domain name is not a keyword net: a broad name, including one already large in `index/` (for example `market-cycle`), does not match an item that is not about that subject. Do not use other items, the size of an index file, or the fact that the person often publishes on a subject to place this item. File the item under every existing subject domain it is about. If it is about no existing subject domain but clearly starts a new subject, open that subject domain. Otherwise (including an item that only might fit), it is unmatched and goes only to `index/unfiled.md`.

The index is not the procedure. `domains/<domain>.md` is how they think in that subject. `index/<domain>.md` is how you find the posts.

One line per item. When the item is about several subject domains, file every one. Do not reduce several matches to one. An item about exactly one subject domain is filed only under that domain. An item that sits in several domains gets one line in each of those files, with the same id. Put those same names on the archive file and in the ledger `domains` cell.

Put `unfiled` in its archive `domains:` list and in the ledger `domains` cell. It appears in no subject index. `unfiled` is a reserved index bucket, not a subject. Do not write `domains/unfiled.md` unless that bucket later earns its own checks or claims. That is the same rule as [PROFILE-FORMAT.md](PROFILE-FORMAT.md).

A subject domain is never a leftover or a catch-all. Do not file an unmatched item under an existing subject, including a large domain already in `index/`.

When a refresh or re-index re-files an item (an unfiled item that now matches, or any item filed under a domain it is not about), replace its ledger `domains` cell and archive `domains:` list in place, remove the id from every `index/*.md` it no longer belongs to, and write lines for its new domains.

B1. An item that is about no subject domain is only in `index/unfiled.md`. It is in no subject index.
B2. An item that belongs to two subject domains has one line in each of those two index files, and both names on the archive file and the ledger. Do not reduce it to one domain.
B3. An item that belongs to one subject domain has one line in that index only. It is not also in `unfiled`.

```markdown
# <domain>

- <published_at> `<id>` <one sentence from this item's text and its image descriptions>
```

The sentence says what the item is about, from this item's text and its image descriptions. A short post uses its own text plus its image descriptions as that sentence. Search this file for the question. Open the archive file for a matching id. Leave the rest of the index on disk.

Done when every new item appears as one line in each domain it was given, a no-match item appears only in `index/unfiled.md`, and each line's id has an archive file.
