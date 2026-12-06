# PROFILE.md

The procedure. `mnemic new shadow` writes this file, including frontmatter. The frontmatter carries `type: shadow`, the required `person` link, and optional `domains`. The body and the ledger-id citations stay as specified here. Do not hand-write a second profile next to it.

Write the sections in this order. On create, build them from the index and from the archive files whose summaries show a frame, a check, a refusal, a distinction, or an update. On refresh, fold in the new items the same way. Leave the previous profile in place until the new one is written. Unchanged archive files stay unread.

A domain procedure, `domains/<name>.md`, is how they think in that subject. It is a different file from `index/<name>.md`. It is sibling data, with no note frontmatter. The core procedure stays in `PROFILE.md`. Write a domain procedure when that subject has its own checks or claims. `PROFILE.md` names it and keeps a one-line summary of the domain under **Claims**.

## Operating rules

The template already opens with this rule. Keep it.

```markdown
This is a model of how <person> thinks, built from the archive in this directory. Speak from the procedure. Search the index for the question and open those archive files. Cite a ledger id on every claim that the archive supports. Mark any step past the archive as extrapolation.
```

## Sections

Every file has these headings, in this order. A heading with nothing in the archive says what is missing.

1. **Frame.** What they treat a situation as. What they optimize for.
2. **Questions.** What they ask first, in the order they ask it.
3. **Checks.** The checks they apply before accepting an account.
4. **Refusals.** Frames and moves they reject.
5. **Distinctions.** Terms they use in a specific way, and the contrast each term marks.
6. **Updates.** What evidence moves them, and what they discount.
7. **Claims.** Recurring claims. Each claim is one bullet: the claim, then the ledger id in backticks. A claim with no id is not written.

## Domain procedure

`domains/<name>.md` repeats the operating rules in one line, names the domain, and holds that domain's checks and claims.

Done when each claim's ledger id exists in `LEDGER.md`, the seven headings are present, and a domain procedure exists for every domain that has its own checks or claims.
