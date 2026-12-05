# Index

The retrieval layer. One file per domain: `index/<domain>.md`. A domain is a subject the person publishes on, named in lowercase words joined by hyphens (`macro`, `crypto`). Reuse a subject-domain name already in `index/` when the item belongs there. Open a new subject domain only when the item clearly starts that subject.

The index is not the procedure. `domains/<domain>.md` is how they think in that subject. `index/<domain>.md` is how you find the posts.

One line per item. Several domains per item is required. An item that sits in several domains gets one line in each of those files, with the same id. Put those same names on the archive file and in the ledger `domains` cell. Never assign one domain per item.

An item that matches no existing subject domain goes only to `index/unfiled.md`. Put `unfiled` in its archive `domains:` list and in the ledger `domains` cell. It appears in no subject index. `unfiled` is a reserved index bucket, not a subject. Do not write `domains/unfiled.md` unless that bucket later earns its own tests or claims. That is the same rule as [PROFILE-FORMAT.md](PROFILE-FORMAT.md).

A subject domain is never a leftover or a catch-all. Do not file an unmatched item under an existing subject, including a large domain already in `index/`.

A later refresh that can assign a subject domain moves the item out of `unfiled`. Remove its line from `index/unfiled.md`. Drop `unfiled` from the archive list and the ledger cell. Write the subject lines instead.

B1. An item that matches no subject-domain keyword is only in `index/unfiled.md`. It is in no subject index.
B2. An item that belongs to two subject domains has one line in each of those two index files, and both names on the archive file and the ledger. Do not reduce it to one domain.
B3. An item that belongs to one subject domain has one line in that index only. It is not also in `unfiled`.

```markdown
# <domain>

- <published_at> `<id>` <one sentence from this item alone>
```

The sentence says what the item is about. A short post uses its own text as that sentence. Search this file for the question. Open the archive file for a matching id. Leave the rest of the index on disk.

Done when every new item appears as one line in each domain it was given, a no-match item appears only in `index/unfiled.md`, and each line's id has an archive file.
