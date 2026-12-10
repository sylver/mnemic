# Images

Images for one shadow live in `shadows/<slug>/assets/`, flat, beside `archive/`. They are not inside `archive/`. One `archive/` per shadow. The format is always `.webp`, lowercase, including a source image that was PNG or JPEG.

The file name is `<archive-stem>-<n>.webp`. The stem is the archive file's name without `.md`. For `archive/patreon-1234567.md` the first image is `assets/patreon-1234567-1.webp`. `n` starts at 1 and follows the order the images appear in the post, which is the order the source reported them. A mapping from a staging name `<post-id>-<n>.<ext>` is a prefix plus a new extension.

Before an image is committed it is optimized: converted to WebP at quality 50, longest side capped at 1200 px, at most 200 KB per file, where 200 KB means 200,000 bytes. If a file is still over 200,000 bytes, quality is lowered until it fits. A source image wider or taller than 1200 px has its longest side scaled to 1200 px and keeps its aspect ratio. A smaller image is not enlarged. Original PNGs never go into the brain repo. Originals are not committed. No block is written for a file that is over the cap.

The conversion is a step the refreshing agent performs, using any WebP encoder its harness has. mnemic has no image code. `mnemic check` only verifies that each embedded file exists. There is no per-image hash.

A description is written from the stored file, so what is described is what stays in the repo. It records what is drawn: instrument or subject, timeframe, levels, lines and labels the author added, and nothing the author did not draw.

Each image is one block under `## Images` in the archive file, as [ARCHIVE-FORMAT.md](ARCHIVE-FORMAT.md) states: the embed `![[shadows/<slug>/assets/<archive-stem>-<n>.webp]]` on its own line, then the description on the next line.

## Open images

| State | What it means |
| --- | --- |
| No `images:` line | Not checked yet. Open work. It never means no images. |
| `images: 0` and no `## Images` section | Checked. The post has no images. |
| `images: <n>` and fewer than `<n>` blocks | An image is open: not yet stored. |
| A block whose embed resolves and has no description line | That image is open: not yet described. |

## Capture, optimize, describe

1. Capture the post's images in post order, with the count.
2. Optimize each image under the optimization rule above (the paragraph that begins "Before an image is committed").
3. Write the asset whole.
4. Add its block only after that file is completely written.
5. Describe the image from the stored file.

Reopening the post page gives a fresh signed image link. A stored asset is never fetched again. A missing asset is re-fetched from the fresh link. A block never points at a file that was not completely written. A signed image link is never written to the vault.

Open work is derived from the archive file and the asset folder, using the states in the table above, never from a stored list. A run reads the state that exists and does the difference. A second run with nothing missing changes nothing.

For a new item, images are optimized and described before the filter in [FILTER.md](FILTER.md). Nothing is written to the vault until the filter keeps the item. If the item is dropped, the optimized files and descriptions are discarded.
