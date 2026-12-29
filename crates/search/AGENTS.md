# wa-search

In-memory fuzzy title search and full-text search. Nothing is ever written to disk:
the owner builds an `Index` at unlock and drops it at lock.

## API

- `SearchDoc { id, title, aliases, kind, body }`: what one page contributes.
- `Index::new / upsert / remove / len / is_empty`.
- `Index::titles(query, limit) -> Vec<TitleMatch>`: fuzzy match on title and aliases.
  `TitleMatch { id, alias, score, ranges }`; `ranges` are byte ranges in the shown text
  (the alias when `alias` is set, else the title).
- `Index::text(query, kinds, limit) -> Vec<TextMatch>`: all words must match, the last as a
  prefix. `TextMatch { id, score, snippet, ranges }`; `ranges` are byte ranges in `snippet`.
  Empty `kinds` means all kinds.

Order is always score descending, then title, then id.

## Layout

| File | Role |
|---|---|
| `norm.rs` | NFD, drop combining marks, lowercase; keeps original byte spans |
| `words.rs` | Unicode word segmentation shared by indexing and queries |
| `fuzzy.rs` | Tiers: exact 1000, prefix 800, word-start substring 700, substring 600, subsequence DP (< 500) |
| `titles.rs` | Title and alias search |
| `index.rs` | `Index`, `SearchDoc`, inverted index build and removal |
| `text.rs` | Full-text query: intersection, title boost (+10), ranking |
| `plain.rs` | The body as the book reads it: comments, links, sizes, heading and quote marks, rules removed; newlines become spaces |
| `emphasis.rs` | Paired `**`, `~~`, `*`, `_` markers removed on one line; unpaired ones kept |
| `snippet.rs` | About 120 chars around the first hit, cut from the readable text, with an ellipsis |

Snippets are cut from the readable text, so the highlight ranges point into what is shown. Comment
words are used only when the query matches nothing else. A `[[@id]]` link shows the index's title
for that id, or its label; an unknown id with no label shows nothing.

## Rules

- One inherent `impl` per type (lint): put logic in free functions in the module, call them from `Index`.
- No indexing or slicing of strings: use `get`, `char_indices`, byte spans from `Norm`.
- Postings are sorted `Vec<(PageId, Posting)>`; ids arriving in ascending order append in O(1).
- Never log titles or text.

## Performance

`cargo test -p wa-search --release --locked -- --ignored --nocapture`
builds 1,000 docs x 2,000 words (about 1.26M postings): roughly 340 ms build on a loaded
machine, text query about 6 ms, title query about 1.5 ms. Targets: 300 ms / 10 ms. Making the
snippets readable added about 4 ms for 20 hits of 2,000 words: the text query is over target there.

## Tests

Unit tests in `tests.rs`; `src/tests/`: `titles.rs` (order and marks), `snippets.rs`, `plain.rs` (readable text), `edits.rs` (a changed
page is found by its new words only), properties in `src/tests/props.rs` (no panics, ranges on char
boundaries, upsert-then-remove leaves the index empty), perf in `src/tests/perf.rs` (ignored).
