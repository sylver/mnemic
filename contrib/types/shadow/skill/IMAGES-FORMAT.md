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
| `images: 0` and no `## Images` section | Checked. The item has no images. |
| `images: <n>` and fewer than `<n>` blocks | An image is open: not yet stored. |
| A block whose embed resolves and has no description line | That image is open: not yet described. |

## New item

1. Capture the post's images in post order, with the count.
2. Optimize each image under the optimization rule above (the paragraph that begins "Before an image is committed").
3. Describe each image from those optimized bytes. Those bytes are what is written if the item is kept, so what is described is what stays in the repo.
4. Run the F0/F2 filter on the item's text plus those descriptions ([FILTER.md](FILTER.md)).
5. Only if the filter keeps the item, write each asset whole, then add its block: the embed, then the description.
6. If the item is dropped, discard the optimized files and the descriptions. Write nothing.

## Stored item

The separate pass does not run the filter.

1. Reopen the post page. That gives a fresh signed image link.
2. Never re-fetch a stored asset. Re-fetch a missing asset from the fresh link.
3. Write that asset whole.
4. Add its block only after that write.
5. Describe the image from the stored file.

A signed image link is never written to the vault.

Open work is derived from the archive file and the asset folder, using the states in the table above, never from a stored list. A run reads the state that exists and does the difference. A second run with nothing missing changes nothing.

## Video

A video item comes from a source whose read returns videos and their transcripts ([SOURCES-FORMAT.md](SOURCES-FORMAT.md)). The archive header `- source:` names that source, and `sources.md` records its `kind`. `youtube` is the example. Post items keep the rules above. A video has no post image list. Its images are key frames of the video.

A moment is a place in the timed transcript where the speaker refers to something on screen: a chart, a table, a slide, "as you can see", "here". Zero moments is valid and means zero frames.

The cap is 5 frames per video. When more than 5 moments qualify, keep the 5 where the speaker explains the visual at greatest length. A tie goes to the earlier moment.

The frame is the second the agent captured, inside the passage where the speaker refers to the visual. Record that second as a whole second from the start of the video. Order the frames by timestamp, ascending. `n` in `<archive-stem>-<n>.webp` follows that order. The nth timestamp belongs to image n.

The timestamps are one archive header line, `- frames: <seconds>, <seconds>`, ascending ([ARCHIVE-FORMAT.md](ARCHIVE-FORMAT.md)). Omit the line when there are no frames. `images:` equals that count. The file, the WebP limits, never-enlarge, the 200,000-byte cap, and the description rule are the same as for a post image. A block stays two lines: the embed, then the description.

### New video

1. Read the timed transcript and pick the moments. Apply the cap.
2. Capture a frame at each chosen second.
3. Optimize each frame under the optimization rule above (the paragraph that begins "Before an image is committed").
4. Describe each frame from those optimized bytes. Those bytes are what is written if the item is kept.
5. Run the F0/F2 filter on the transcript plus those descriptions ([FILTER.md](FILTER.md)).
6. Only if the filter keeps the item, write `images: <n>` (`0` included). Write `- frames:` when the count is greater than 0, timestamps ascending. Write each asset whole, then add its block: the embed, then the description. Omit `## Images` when the count is 0.
7. If the item is dropped, discard the optimized files and the descriptions. Write nothing.
8. When the read has no timed transcript, or there is no way to read a frame at a given second, filter the item on its text. If it is kept, store it with no `images:` line. The flag names the missing capability. A video with no transcript at all in the read is the F2 media-only drop ([FILTER.md](FILTER.md)), not this flag.

### Stored video

The separate pass does not run the filter. The ledger row and the cursor stay unchanged.

1. Reopen the item's URL from the archive header (`- url:`). That URL is the video.
2. Read its timed transcript. When the item has no `- frames:` line, record the moments under the cap and the ordering rule, then write `- frames:` (omit it when the count is 0) and `images: <n>` (`0` included). When `- frames:` is already present, use those seconds and do not pick moments again.
3. Never re-fetch a stored asset. Capture a missing frame from the video at the recorded second for that `n`.
4. Write that asset whole.
5. Add its block only after that write.
6. Describe the frame from the stored file.

When the read has no timed transcript, or there is no way to read a frame at a given second, leave the `images:` line absent, do not re-filter, and flag the missing capability.

When the video can no longer be read, the frames stay open. The source follows the existing blocked rules, and a human is flagged.
