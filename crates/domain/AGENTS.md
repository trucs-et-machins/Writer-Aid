# wa-domain — pure data model

Plain types and pure functions shared by every other crate. No files, no network,
no clock: callers pass `now` / `today` in. The only outside call is the OS random
source behind `Id::random` (and so `starter_templates`). Read the
[data model](../../docs/architecture/data-model.md) first.

Stored types follow [the format guide](../../docs/guides/change-the-vault-format.md): each struct
has `extra`, and `tests/round_trip.rs` covers every type.

## Map

| File | What lives there |
|---|---|
| `ids.rs` | `Id<K>`: random 128-bit ids, 26 lowercase Crockford base32 characters |
| `time.rs` | `Timestamp` (ms, UTC) and `DayKey` (local day, Monday-based weeks) |
| `slug.rs` | `KindKey`, `FieldKey`: validated, never-renamed keys |
| `kind.rs` | `TemplateSpec`, `FieldDef`, `FieldType`, `Behavior`, `builtin` keys, `template_for`, `is_name_kind` (titles are names; the list of `editor/src/spell/names.ts`) |
| `page.rs` | `Page`, `PageMeta` (unknown keys kept in `extra`), `FieldValue`, `Status`, `PageRecord`, `Tombstone` |
| `rank.rs` | Fractional `Rank` (tests in `rank/tests.rs`) |
| `links.rs` | `find_links`, `link_markup` |
| `markers.rs` | `loose_ends` (TK, `%%comments%%`), `strip_comments` |
| `words.rs` | `count_words` (comments and size tags are not words) |
| `sizes.rs` | `strip_sizes`: drops paired `<big>`/`<small>` tags on a line, keeps the text; `size_tags` finds them for the `.docx` ([ADR 0021](../../docs/adr/0021-rendered-markdown.md)) |
| `mentions.rs` | `find_mentions` (names as plain text), `link_spans` (turn them into id links) |
| `replace.rs`, `replace/` | `Finder` (where words stand: `seek`, word edges in `edge`), `fit` (capitals) and `hint`, `replace_hits` (links keep their target; `None` if markup would break: `guard`), `moved_to` ([ADR 0039](../../docs/adr/0039-replace-across-the-book.md)) |
| `names.rs`, `names/` | `harvest_names`: recurring capitalised names (`scan` reads runs, `stop` the EN/FR stop lists) |
| `close.rs`, `close/` | `close`, `is_slip`: how near two spellings are; `find_slips`: manuscript words close to a known name (`book`) ([ADR 0046](../../docs/adr/0046-almost-the-same-name.md)) |
| `device.rs`, `stats.rs` | `DeviceState` (`build`, `seen`), `latest_bridge`, `week_summary` |
| `device/lock.rs` | `LockRequest`, `LockAck`, `LockOrder` (epoch, then device id), `lock_due`, `next_lock_epoch` (epochs over `MAX_EPOCH_JUMP` above the others' ignored), `answered` ([ADR 0020](../../docs/adr/0020-passphrase-change-and-rekey.md)) |
| `mark.rs`, `mark/anchor.rs` | `MarkRecord` (live, or `"state": "gone"`), `Mark`, `MarkKind` (reading `ALL`, story `STORY`: setup, payoff naming its setup in `pays_off`, [ADR 0025](../../docs/adr/0025-setup-payoff-ledger.md)); `Anchor::around`/`locate` (quote, 32 characters each side, offset; `None` = detached) ([ADR 0019](../../docs/adr/0019-reading-marks.md)) |
| `attachment.rs`, `attachment/picture.rs`, `attachment/lenient.rs` (gone marker and name read leniently), `attachment/show.rs` (Debug without names) | `AttachmentRecord` (kind 7: live, `"state": "gone"`, or a state this version keeps as read: `Other`), `Attachment::check` (name ≤ 255, sides ≤ 4096, ≤ 8 MiB, JPEG/PNG, SHA-256), `picture_state` (pure: here, not yet, removed, damaged) ([ADR 0027](../../docs/adr/0027-encrypted-images.md)) |
| `cut.rs`, `cut/notice.rs` | `Cut` (a long passage that left a page; `place` finds where it was, `fitted` adds the blank space it needs), `CutDays` (one day per date never seen before, so a wrong clock empties nothing), `passages_gone(base, after)` (runs of over 40 words a save took out) ([ADR 0037](../../docs/adr/0037-darlings-jar.md)). Device-local, never a vault record |
| `pin.rs` | `Pin` (a page placed at integer 0..=10 000 on a map; `label` ≤ 80, `conflict` only when true), `PinRecord` (`state` live or gone, any other state fails to read), `PinTombstone`, `MapSpec` (the picture of a map page, `PageMeta.map`) ([ADR 0029](../../docs/adr/0029-maps-and-pins.md)). Read does not refuse out-of-range values |
| `compare.rs`, `compare/` | `compare(old, new, shown)`: two texts as one page of prose ([ADR 0040](../../docs/adr/0040-comparing-a-snapshot.md)): `units` (passages), `tokens` (words as shown, and what counts as equal), `align` (longest common list within a `Budget`), `pairs` + `pairs/gap`, `likeness` (which passage became which: moved, reworded, split, joined), `runs` (words inside a pair), `assemble` (reading order), `restore` (`bring_back`, `can_come_back`) |
| `relation.rs` | `Relation` (two pages, a label each way, note, reserved `start`/`end` story days), `RelationRecord` (`state` live or gone), `RelationTombstone`, `RELATION_PAIRS` ([ADR 0018](../../docs/adr/0018-relationship-records.md)) |
| `snapshot.rs` | `Snapshot`; `SnapshotRecord` (live without `state`, or `"state": "gone"`), `SnapshotTombstone` ([ADR 0016](../../docs/adr/0016-snapshot-tombstones.md)) |
| `starter.rs` | `starter_templates`: the nine built-in template pages (tests in `starter/tests.rs`) |
| `export.rs`, `export/` | `export_markdown`, `export_backup` / `export_backup_marked` (`tree` scopes, `paths`, `front`, `snapshots`, `manifest`, `data`, `yaml`, `marks`: `writer-aid-marks.json`, `pins`: `writer-aid-pins.json`, format 2 when present, `facts`: the readable `field-changes` list, format 3 when a page or snapshot has facts by story date, [ADR 0038](../../docs/adr/0038-facts-by-story-date.md)) and `compile_manuscript` (no comments or size tags) |
| `export/docx.rs`, `export/docx/` | `manuscript_docx` (standard manuscript, Shunn): `body` (document.xml), `lines` (block markers: heading, quote, list, rule), `inline` (runs and their properties), `marks` (where the look changes: strike, sizes, TK), `emphasis` (`*`/`_` pairing), `text` (escaping, spaces), `parts` (styles, headers, rels), `style` (`ManuscriptStyle`, rounded count, keyword), `zip` (stored entries, CRC-32) |
| `import.rs`, `import/` | `read_backup` (`front` parser, `read`; the manifest's format number on its own; the marks and pins files) and `rebind` (`links`: names back to id links, new ids, also in facts by story date; `cycles`: parent cycles cut), `rebind_marks`, `select_pins` / `rebind_pins` (at most 1 000 a map) |
| `calendar.rs`, `story_date.rs` | `StoryCalendar` (day number ↔ `CalendarDate`, names, ages; tests in `calendar/tests.rs`), `calendar/in_use.rs` (`calendar_in_use`, `calendar_pages`: the one rule for which calendar page counts; `CONFLICT_TAG`), `StoryDate`/`StoryMoment`, `minutes` ([ADR 0017](../../docs/adr/0017-story-dates-and-calendar.md)) |
| `time/iso.rs` | `Timestamp::to_iso` / `parse_iso` (UTC, years 0–9999) |

## Contracts other crates rely on

- `Rank::between(low, high)`: strictly between; `None` = open end; equal or reversed
  bounds give a rank after `low` (so the workspace unties equal sibling ranks before inserting
  among them). Appends and prepends grow one character per ~30 inserts.
- `find_links`: single-line `[[…]]` without `[`/`]` inside; byte offsets; malformed
  brackets are plain text. `link_markup` drops `[`, `]`, `|` and line breaks from labels.
- `loose_ends`: whole-word uppercase `TK` (text = trimmed line) and `%%…%%` comments
  (multi-line, an unclosed one runs to the end). A TK inside a comment is not listed twice.
- `count_words`: Unicode word bounds holding a letter or digit; comments skipped; id
  links count their label only, title links their label or title.
- `find_mentions`: whole words only, case as written (a lowercase name may also start with a
  capital); `Iris's`/`Iris’` and French elisions (`l’`, `d’`, `qu’`…) count, `O’Neill`,
  `Jean-Iris` and text inside links do not; the longest name wins an overlap.
  `link_spans` writes `[[@id|text]]` with any `'s` inside the label, so words count the same.
- `harvest_names`: runs of ≤ 4 capitalised words on a line (`O’Neill` whole, `Iris’s` as `Iris`), outer stop words dropped, headings
  and all-caps skipped; a name seen only at sentence starts, or known (title, alias, or a
  word of one), is left out. Ranked by count, then bodies, then name.
- `template_for(pages, kind)` returns the template **page** (title = plural label,
  body = skeleton for new pages, `meta.template` = spec); live beats trashed.
- `StoryCalendar::date` and `day` are inverses for every usable calendar (property tests);
  a calendar with a `problem()` or without months reads plain "Day N", never fails.
- `week_summary`: all devices summed, Monday to `today`; later days are ignored.
- The backup is a stored format ([ADR 0015](../../docs/adr/0015-plaintext-backup-format.md)):
  `export_backup` → `read_backup` → `rebind` with the same ids gives every live page and
  snapshot back exactly (`tests/backup.rs`). Front matter keys are forever, like serde names.
- `export_markdown`: layout is documented at the top of `export.rs`; links point at
  file names, which are unique across the export. `compile_manuscript`: book `#`,
  part `##`, chapter `###`, `* * *` between scenes, comments dropped, links as text.
- `manuscript_docx`: same blocks as the compile, minus the book page's own text; same bytes
  for the same input (no clock). Parts and chapters on new pages, `#` between scenes, `END`.
  Every mark becomes Word formatting, never marker text: italic, bold, `~~strike~~`,
  `<big>` 14 pt / `<small>` 10 pt (nesting), TK kept with a yellow highlight, `#` headings
  bold, `>` quotes indented, `-`/`1.` lists as "•"/"1." and a tab. Counts round to 100 below
  17,500 words, else 1,000.

- `compare`: every passage of either text is in the answer once, in its order (a moved one also
  marks its old place); `bring_back` changes only that passage (`compare/tests/props.rs`). The
  work is bounded: raise `WORK` only after `cargo test -p wa-domain --release speed -- --nocapture`.

## Rules for editing

- On-disk names are forever: serde field names, enum tags, `builtin` keys and field
  keys of the starter templates. Add fields with `#[serde(default)]`; never remove one.
- `PageMeta::extra` must keep round-tripping unknown keys (test in `page.rs`).
- Nothing derived (backlinks, counts, loose ends, indexes) gets stored on a page.
- Text positions are UTF-8 byte offsets; read with `str::get`, never slice.
- Icons are Material Symbols names; the design agent ships exactly the nine in `starter.rs`.

## Recipe: add a built-in kind

1. Add its key to `kind::builtin`.
2. Add a row to `STARTERS` in `starter.rs` (plural title, behavior, icon, skeleton body)
   and its sheet fields in `fields`.
3. Extend `starter/tests.rs` and the kinds table in the data model doc.
4. Existing vaults do not get it: templates are ordinary pages created at vault creation.

## Tests

- Unit tests next to the code; proptest for ranks, links and markers.
- `tests/docx.rs` reads the `.docx` back (its own zip reader, CRCs checked) and checks every
  part is well-formed XML.
- Export snapshots: `tests/export.rs` on a synthetic vault, snapshots in `tests/snapshots/`.
  After an intended change run `INSTA_UPDATE=always cargo test -p wa-domain --test export`
  and review the snapshot diff before committing.
