# Filter

The filter runs before a ledger row is written. It lives in this skill, not in the vault. Each run records fetched, kept, and skipped counts. No full raw fetch is committed to Git. Credentials stay in the harness, never in the vault.

A source is a source, whether it needs a login or not.

## F0

Keep only an item that, read on its own, shows how they think. That is a view, reasoning, a plan, a prediction, a test, a rule, a distinction, or an update.

## F1

Drop every repost.

## F2

Keep an original only if it passes F0. Drop greetings, mood, promos, engagement bait, and link-only or media-only posts.

## F3

Keep a quote when their own text stands as a view. The quoted post is context only. Drop reactions.

## F4

Drop a reply by default. Keep it when it explains their view and reads on its own. The parent is context.

## F5

A thread of their self-replies is one item. Use the root id and list every part. Never split the thread.

## F6

Long form is kept whole and verbatim. A truncated read is a gap.
