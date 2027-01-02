# wa-workspace — the service layer

Answers every content call of `wa-api` over the decrypted vault held in RAM. The Tauri
app uses it over the real (encrypted) store; the UI's browser demo uses it with
`MemoryStore` and the `demo` feature. It never reads a clock or the disk: callers pass
`now`, and every change leaves through the `Store` at once (one file per change).

## How `handle` answers a call

```mermaid
flowchart TD
    R["Request: name + JSON args"] --> D{"dispatch.rs: match Call::NAME"}
    D -- "session, sync, settings, export.to_folder" --> U["ApiError::UnknownCall: the app answers"]
    D -- "content call" --> A["decode_args into the typed call"]
    A -- "bad JSON" --> I["ApiError::Invalid"]
    A --> H["handler in calls/family.rs"]
    H -- "reads" --> S["State: pages, search index, derived data"]
    H -- "writes" --> C["Ctx: put_page, purge, purge_snapshots, put_snapshot, put_device"]
    C --> ST["Store: encrypt + write one file"]
    ST -- "error" --> E["ApiError::Storage, memory unchanged"]
    ST -- "ok" --> M["State::commit: pages, index, backlinks, titles, words"]
    S --> J["encode_reply"]
    M --> J
    J --> V["Ok: JSON reply"]
```

## Public API

| Item | What |
|---|---|
| `Workspace::open(loaded, me, device_name, store)` | Unlock: index what the vault held (`Loaded`) |
| `Workspace::create_new(me, device_name, store, now)` | New vault: starter templates, "My Book" › "Chapter 1" › "Scene 1" |
| `Workspace::demo(store, now)`, `demo_page_id(key)` | Feature `demo`: `fixtures/demo/demo.json` with stable FNV-1a ids |
| `Workspace::handle(request, now)` | Answer one call (names in `dispatch.rs`) |
| `add_conflict_copy(id, version, now)`, `is_copy_of`, `take_copies()` | Keeps a version as page `id` after the original, tagged `conflict` (false if `id` was ever used); whether a copy holds a version; copies made by saves |
| `bury(id, now)` | Writes the tombstone again for a purged page that came back |
| `apply_page`, `apply_snapshot`, `apply_device` | Sync already stored a newer file: update memory only (`apply_snapshot` takes a `SnapshotRecord`) |
| `devices()` → `Devices`: `note_seen`, `lock_due`, `answer_lock`, `list`, `set_vault`, `set_old_waiting` | Before a round: refresh this device's `build`/`seen`/`vault` (hourly, or once the vault changed; never creates the file); after a re-key, who followed and the late writes; the request to lock it has not answered; answer it in its own file ([ADR 0020](../../docs/adr/0020-passphrase-change-and-rekey.md)) |
| `file_sealed(id, text, sealed_at)` | Files a capture unsealed at the unlock as page `id`, created at `sealed_at` (ADR 0030); false, nothing written, if `id` was ever used (live, trashed or purged); blank text `Invalid` |
| `forget_snapshot(id)` | A snapshot file can no longer be read: drop it from memory, write nothing |
| `purge_leftover_snapshots(now)` | Markers for snapshots of purged pages that arrived later or a failed write left ([ADR 0016](../../docs/adr/0016-snapshot-tombstones.md)) |
| `relations()` → `Relations` | `apply`, `forget`, `get`, `add_copy` (flagged `conflict`), `flagged` (open copies), `bury`, `sweep` (markers for relationships of purged pages, never for flagged copies; [ADR 0018](../../docs/adr/0018-relationship-records.md)) |
| `pins()` → `Pins` | `save` (`base` is the draft the writer started from; a different held pin → `Conflict`), `remove` (marker; same `base` rule), `get`, `shown` (live map, page not in the trash), `on_map`, `apply`, `forget`, `bury`, `add_copy` (flagged `conflict`), `flagged`, `sweep` (markers for pins of purged pages or maps, only once a purge marker exists; flagged copies only with their map; [ADR 0029](../../docs/adr/0029-maps-and-pins.md)) |
| `marks()` → `Marks` | `apply`, `forget`, `add_copy` (another mark, false if its id was used), `bury`, `sweep` (markers for marks of purged pages; one changed after the purge is kept as a conflict; [ADR 0019](../../docs/adr/0019-reading-marks.md)) |
| `set_pictures(iter)` | What the app knows of each picture (state, size); a picture not listed is `NotYet` |
| `picture_uses(image)`, `map_picture(page)` | Pages naming a picture (trashed maps and conflict copies count; the app purges a picture at zero); the picture a map names |
| `store()`, `store_mut()` | The store (pending counts live there) |
| `Store`, `StoreError`, `MemoryStore`, `Loaded` | The storage port and its in-memory version |

## Layout

| File | Role |
|---|---|
| `workspace.rs`, `loaded.rs`, `rescue.rs` | `Workspace` (the single inherent `impl`); `Loaded`; `write_again` saves an object from memory when its file was damaged |
| `dispatch.rs` | Call name → handler; decode args, encode reply |
| `calls/*.rs` | Handlers, one file per `wa-api` family (`pages/wiki.rs` for the wiki, `pages/table.rs` for its table with scene counts in one pass; `backup.rs`: `export.backup`, `import.files`; `backup/marks.rs` their reading marks; `backup/pins.rs` pins; `backup/check.rs` `export.check`; `backup/place.rs` where top pages go) |
| `ctx.rs` | `Ctx`: store first, then memory; `update_device` stamps `build` and `seen` |
| `devices.rs` | `devices.list`, `devices.lock_others`, and the methods above; writes only this device's file |
| `state.rs`, `state/derived.rs` | Pages, snapshots, devices, index; words, links, titles, kinds |
| `tree.rs`, `backlinks.rs`, `text.rs` | Ranks and the binder; backlink context and `excerpt`; text helpers |
| `calls/mentions.rs`, `calls/names.rs`, `calls/close.rs` | Appearances and linking mentions; the name harvester (manuscript bodies only, names of live pages known); words close to a wiki name (`is_name_kind` pages, the writer's words right; reads only) |
| `seed.rs`, `demo.rs`, `demo/fixture.rs`, `demo/relations.rs`, `demo/marks.rs`, `demo/ledger.rs`, `demo/maps.rs`, `hooks.rs` | New vault, demo world (with relationships, marks, setups, payoffs and one map with three pins), conflict copies |
| `calls/continuity.rs` + `continuity/` | `continuity.list`: `links`, `dates` (undated, out of order), `lives` (after death, before birth), `relations`, `setups` (open in the last fifth, orphan payoffs), `facts` (a change whose scene moved off its day) |
| `calls/facts.rs` + `facts/` | `sheet.as_of` and the lens's `then` ([ADR 0038](../../docs/adr/0038-facts-by-story-date.md)): `named` (sheets a scene names), `ties` (dated relationships), `words` (`fields` in sheet order, a value or a whole history as words; the trash, peek card, backlinks and lint use it too) |
| `calls/scenes.rs` + `scenes/` | `scene.split`, `scene.merge`, `scene.undo` ([ADR 0033](../../docs/adr/0033-split-and-merge-scenes.md)): `journal` (writes, noted in order), `back` (undo, and after a failed write), `carry` (marks follow their passage), `relink` (links), `details` |
| `calls/replace.rs` + `replace/` | `replace.*` ([ADR 0039](../../docs/adr/0039-replace-across-the-book.md)): `list` (scope, places), `around` (excerpts), `page` (the parts searched, the changed page), `run` (snapshot, page, marks through `scenes::journal::Work`), `undo` (page by page) |
| `calls/trash.rs` + `trash/` | `trash.*` ([ADR 0036](../../docs/adr/0036-trash-screen.md)): `heap` (groups, what a deletion takes, `seen`), `read` (plain text) |
| `calls/compare.rs` | `snapshot.compare`, `snapshot.bring_back` and its undo, both through `pages::save_body` ([ADR 0040](../../docs/adr/0040-comparing-a-snapshot.md)) |
| `cuts.rs`, `cuts/watch.rs`, `calls/cuts.rs` | The darlings jar ([ADR 0037](../../docs/adr/0037-darlings-jar.md)): `Workspace::cuts()` (`open`, `set_keep`, `tick`); `before_save` keeps what `page.save_text` takes out, before the page is written; `after_save` drops a cut once a stored live page holds all of it; the `cut.*` calls |
| `calls/conflicts.rs` | `conflicts()` and `conflict.list`: every open conflict, one item each (the sync count is its length): page copies, relationships with a live end, reading marks (a gone page still listed), setups and payoffs (page here), shown pin copies |
| `calls/ledger.rs` | `ledger.list`; `check` (a setup's label, a payoff's live setup); `Places` (binder order, chapter numbers) ([ADR 0025](../../docs/adr/0025-setup-payoff-ledger.md)) |
| `relations.rs`, `calls/relations.rs` | `Relations` for the app around sync; the `relation.*` calls |
| `pins.rs`, `pins/` | `Pins` for the app around sync; `held.rs` keeps live pins with a forward (by map) and a reverse (by page) index; `rules.rs` save, remove and `shown`; `cascade.rs` the purge of pins |
| `calls/maps.rs`, `calls/pins.rs` | `map.*` and `pin.*` calls; the first-pin old-build check is in the app (`attachments/first.rs`), before any write |
| `pictures.rs` | `PictureFact`: the app's state and size of each picture; the bytes stay in the app |
| `calls/graph.rs` + `graph/` | `graph.get`: `whole` (dots, lines, hops by breadth-first search), `layout` (force layout) |
| `marks.rs`, `calls/marks.rs`, `calls/reading.rs` | `Marks` for the app around sync; `mark.*` (never change the text); `read.pages` in binder order, `mark.list` (the queue, detached marks included) |

## Rules and semantics

- One inherent `impl` per type (lint): logic lives in free functions taking `&State` or `&mut Ctx`.
- Errors carry fixed messages only. `Debug` of `Workspace`, `Loaded`, `MemoryStore` shows counts.
- Kind behavior: its template (first live by id, as `wa_domain::template_for`), else the built-in key, else note.
- Maps (ADR 0029): every page of kind `map` is a story map; `wiki.list` always has its group ("Maps", `map`), even empty. The app makes no template for `map`.
- Binder: live manuscript pages by parent and rank; top-level pages first, then pages whose
  parent is missing, trashed or not manuscript, with theirs; a sync cycle is cut, never hidden.
- Trash marks a page and its descendants with one time; restore brings back those trashed
  with it; purge (trashed pages only) leaves tombstones for it and its trashed descendants,
  and replaces each of their snapshots and marks by a marker (`put_snapshot_tombstone`, `put_mark`). A marker
  that fails never fails the purge or blocks other markers: the sweep writes it later.
  The same goes for its relationships (`Store::put_relation_tombstone`). Relationships with
  a page in the trash are hidden, not changed; removing one writes its marker.
- Split and merge (ADR 0033): snapshots, the new or longer page, what follows the text, then the shorter or trashed page; every write goes through `scenes::journal::Work`, or an undo misses it.
- A text save to a page in the trash brings it back; details saves leave it there.
- Words today: gains from `page.save_text` on this device, on the day given by the UTC offset
  of the first `stats.week` after unlock (fixed until lock; UTC before it). Other calls never count words.
- A save to a page that is gone here (purged elsewhere, unreadable, unknown) is stored at once
  in one new page tagged `conflict` (`calls/pages/rescue.rs`), answered as `Saved.moved_to`;
  later saves to it land there by the usual rules, after a lock too: its id is derived from
  the gone page, this device and a counter, so nothing has to remember it.
- `page.save_text`: unless the page holds exactly `base`, it becomes a conflict copy first, and
  the save goes through `put_unrelated` (no lineage parent). `page.save_details` changes only
  what differs from `base`, per value and sheet field; a value changed on both sides does the
  same. No clocks, nothing remembered. `is_copy_of` says when a copy counts; retries reuse it.
- Ties: siblings sharing a rank (left by sync) are re-ranked by `tree::untie` before a page is
  placed after/before one of them (`page.create`, `page.move`, conflict copies); `ties.rs` tests it.
- Story time (`calls/story.rs`, `story/timeline.rs`, `story/lens.rs`): the calendar in use is the live
  calendar page not tagged `conflict`, oldest `created`, then lowest id; imports and restores are
  tagged (`demote`); only `calendar.use` switches it, keeping the replaced one.
  `calendar.set` makes that page on first save and keeps a calendar it was not edited from
  as a copy. Timeline: binder pages with a date by start, untimed first, then binder order;
  undated scenes after. The lens ages only bible pages the page links to. `timeline.board`
  (`story/board.rs`, `board/cast.rs`): nearest chapter and part, characters (live, no copies) matched once per scene as `page.appearances` does, lanes by first appearance; relationships with a day touching a lane; `continuity::lives` findings.
- Facts by story date (`calls/facts.rs`): only days are compared (`fact_at`); no change is ever left out. The lens reads only the scene's own text, for live bible pages (no copies) with changes or a relationship that holds. Without a scene (trash, peek card) a field shows its path. `relation.save` checks days only when the save changes them.
- Spelling dictionary (`calls/dictionary.rs`): words on live pages of kind `dictionary`, read
  as a union of all of them less words older than the newest Clear stamp or than their newest
  removal line (`dictionary/list.rs`); `add` and `remove` write the oldest non-copy, made on
  first add; `clear` stamps it and trashes copies. The demo has one, `demo_page_id("dictionary")`.
  `is_hidden_kind` pages skip the index and `Derived`, and the wiki and loose ends filter them.
- Continuity (`continuity.list`, read-only, in memory): links in live pages but templates and
  conflict copies; scenes are binder pages of kind `scene`. Undated only once a scene is dated.
  Out of order compares with the last dated scene not tagged `flashback` (any case); same day
  only when both have a time. A character's date runs birth → death (`end`); scenes are matched
  as `page.appearances` does, each scanned once for the characters outside their lives.
  Relationships: same page, or one end trashed or gone (both gone: none). Keys are ids only.
- Graph (`graph.get`, read-only, in memory): dots are live pages but templates, captures, the
  calendar, hidden kinds and conflict copies; a line joins two dots that link (by id, title or
  alias, or a link field) or share a relationship, both ways as one. Hops count on every line;
  hidden kinds drop after (never the centre); an unknown centre gives the whole vault. At most `MAX_DOTS` (200): nearest, then most linked, then title order. Layout: sunflower start with a
  seeded jitter, 160 rounds, pushes only between dots in touching grid bins (no float casts:
  bins come from sorted positions), the centre pinned at the origin; same input, same picture.
- An empty `bridge.set` hides older notes from other devices.
- `import.files` never changes an existing page: new ids (same order as the old ones), top
  pages last under the parent (manuscript) or at the top level, templates for kinds the vault
  has are skipped and named, sheet links to unknown pages dropped, parents written first
  ([guide](../../docs/guides/plaintext-backup.md)). A missing, damaged or newer manifest is
  refused whole; a second template for one kind is skipped. `backup_meta_props.rs` round-trips every kind of metadata.
- Pins (ADR 0029): a save or removal reaches memory only after the store accepted it. Trash hides a pin without writing. A purge of a page or map marks its pins, a `conflict` copy only with its map; a pin whose page or map has not arrived is kept.

## Tests

`src/tests/<family>.rs` send JSON and check JSON for every call (`promises/`, `story_promises/`: exact limits);
`backup_props.rs`: export, import, export again give the same files but the ids; `props.rs` runs random
create/move/trash/restore sequences (acyclic, sibling order, binder complete); `demo.rs`
snapshots the demo binder with insta; `perf.rs` is ignored: run
`cargo test -p wa-workspace --release --locked -- --ignored --nocapture`
(1,000 pages: `page.get` about 30 µs, a hub with 999 backlinks about 6 ms);
`continuity_perf.rs`: 150,000 words, 750 after-death findings, about 16 ms in release;
`facts_perf.rs`: 200 changing sheets and a 5,200-word scene, `timeline.lens` about 13 ms in release; `graph_perf.rs`: 1,000 pages and 5,000 links, `graph.get` about 60 ms and a layout of all
1,000 dots about 1 s in release (loose bounds so debug builds pass); `board.rs`: 500 dated scenes and 40 characters, `timeline.board` about 40 ms in debug. Snapshot changes: `INSTA_UPDATE=always cargo test -p wa-workspace --all-features --locked`, then review the diff.
