# ADR 0038: Facts that change at a story date

- **Status:** accepted (2026-12-28), backlog item WB-77. The owner chose: a fact keeps its date when its
  scene moves, the first value on top of the plain sheet, and dates on relationships from the start.
- **Context:** "Blue eyes until the accident", "lives in Port Vale from year 312". A sheet holds one
  value per field, so it is wrong for part of the story. Story dates exist
  ([ADR 0017](0017-story-dates-and-calendar.md)); a sheet that never changes must stay as simple as now.
- **Decision:** a field keeps its value, which is what is true **at the start**, and may get a list of
  **changes**: from this moment on, that value. Seen from a dated scene, the sheet shows what is true then.

## 1. What is stored

One optional key in `PageMeta`, beside `fields`, written only when it is not empty:

```json
"fields":        {"eyes": {"type": "text", "value": "blue"}},
"field_changes": {"eyes": [{"from": {"day": 112013, "time": "evening"},
                            "value": {"type": "text", "value": "grey"}, "scene": "<page id>"}]}
```

- `from` is a `StoryMoment`. No `value` means "nothing known from here on". `scene` (optional) is the
  scene the date was taken from. The struct has `extra`.
- **Order:** by day; changes on one day in the order of the list. The time is only shown, never compared.
- **There is no "until".** A value holds until the next change, so gaps and overlaps cannot be
  stored. "In prison from day 10 to 20" is two changes; the form offers the second.
- `fields` keeps its meaning for older apps: the value before any change. So this is additive
  ([ADR 0014](0014-vault-format-2.md)): no new format, folder or record kind.

| Case | What happens |
|---|---|
| Two devices edit the sheet at once | As today: lineage keeps both, one as a conflict copy with its changes |
| Two saves in one app | **A field's start value and its changes are merged as one value.** If both sides changed either part, a copy is kept first. The form and its Undo act on the sheet as it is at Save; if the fact changed since the form opened, it asks again |
| Older app (checked with the code of 0.6.1) | It shows the start value, and keeps the key through text edits, details edits and its conflict copies |
| Passphrase change; trash or purge of the sheet | Nothing new: the page carries its facts |
| A page that a change links to is trashed, purged or not here yet | **A change is never left out.** It reads "(missing page)", or where it is known "(in the trash)"; hiding it would let the value before it run on |
| Snapshots | They copy `meta`, so they have the changes. Restore must put back `fields` **and** `field_changes` |
| Links in changes, and `scene` | Count as links of the page: backlinks (with the date), graph, new ids on import. Merging scenes moves `scene` along if the kept scene covers the change's day, else drops it; the date stays |
| Plain-text backup | In the `writer-aid` line, plus a readable `field-changes` list. A backup with changes, also only in a snapshot, is **format 3**, so older apps refuse it: 0.6.1 leaves the links on the old ids (checked). An import keeps a link to a page it did not bring, as "(missing page)", and drops such a `scene` |

**Limits while a device still runs 0.6.1 (both checked); the release notes ask to update every device:**
restoring a snapshot there puts old start values beside today's changes (its "Before restoring"
snapshot has both); and a fact known "only from a later date" looks empty there, so someone may fill it in.

## 2. Which value is true in a scene

- Changes on days before the scene have happened. Changes on days after it have not.
- **A change on a day the scene covers is always shown, with its date and time, beside the value before
  it:** "blue · grey from 14 Thaw, evening". The app does not claim to know whether the scene comes before
  or after: "evening" is no exact hour, and a scene rarely says when it ends.
- A scene without a date shows no guess: the sheet as it is, and a line asking for a date.
- Changing the calendar changes how dates read, never which day, as for scenes.
- **A scene as the boundary** copies its day and time, and the change remembers the scene. A scene over
  several days asks which day. If the scene moves so that it no longer covers that day, the fact stays,
  and the history and the lint say so. "Use the new date" is offered only while the change stays between
  its neighbours. A fact that followed by itself would jump when a scene loses its date or is trashed.

A prototype compared this rule with every possible hour in 20 000 random cases: no possible value was
missing and no impossible one shown.

## 3. What the writer sees

A fact that never changes looks as it does today. Its menu (⋮) has one new line, "Changes in the story…".

```text
 Phone: the sheet                    Phone: adding a change
┌───────────────────────────────┐   ┌───────────────────────────────┐
│ Eyes                        ⋮ │   │ Eyes                          │
│ blue                          │   │ "blue" is true                │
│ ↳ grey, from 14 Thaw 312    › │   │ (•) at first, then it changes │
│ Home                        ⋮ │   │ ( ) only from a later date    │
│ Saltmere                      │   │ When  [ Scene: The accident ▾]│
│ ↳ Port Vale, from 1 Rain 312 ›│   │       14 Thaw 312 · evening   │
│ Want                        ⋮ │   │ Then  [ grey                 ]│
│ To find her brother           │   │ [ ] and back again on…        │
└───────────────────────────────┘   │            Cancel      Save   │
                                    └───────────────────────────────┘

 Phone: the sheet as of a scene      The whole history of one fact (dialog; a bottom sheet on phones)
┌───────────────────────────────┐   ┌───────────────────────────────────────────┐
│ As of The accident          × │   │ Home                                      │
│ 14 Thaw 312 · evening         │   │ Before any change   Saltmere            ⋮ │
│ Eyes  blue                    │   │ 1 Rain 312          Port Vale           ⋮ │
│       grey from 14 Thaw, even…│   │ 9 Ember 313         nothing known       ⋮ │
│ Home  Saltmere                │   │   The fire · that scene is now 12 Ember   │
│ Want  To find her brother     │   │   [Use the new date]                      │
└───────────────────────────────┘   │ + Add a change                            │
                                    └───────────────────────────────────────────┘
 Desktop: Details beside a scene
┌──────────────────────────────────────┬─────────────────────────────────────┐
│ The accident                         │ Around it in story time             │
│                                      │ ← The ferry, 2 days before          │
│ Mira heard the beam before she saw   │ True then                           │
│ it fall.                             │ Mira Vos     Eyes  blue             │
│                                      │ (31 years)         grey from 14 Thaw│
│                                      │              Home  Saltmere         │
│                                      │ Bram Hollis  Rank  mate             │
└──────────────────────────────────────┴─────────────────────────────────────┘
```

- **True then** lists only facts that change, of the sheets the scene links to or names, conflict copies
  left out. A tap opens that sheet as of the scene, header included. That view is read-only, so nobody
  types today's words into another time.
- "Only from a later date" moves the value already on the sheet into the change and leaves the start empty.
- The plain sheet edits the start value. Interview mode asks for it too, says when changes exist, and
  counts a fact known only from a later date as answered.
- Tables, cards, the peek card, the graph and the trash have no scene, so they show the path:
  "blue → grey". In a table such a cell opens the history instead of being typed in. Filters match any of
  the values; sorting uses the start. Changes of a field the sheet no longer has show in the trash by key.

**Relationships** ([ADR 0018](0018-relationship-records.md)) get "From" and "Until" days in their dialog, each
optional. They use the `start` and `end` stored since 0.4, so nothing stored changes; both days are included.
True then and the sheet as of a scene list a dated relationship if it holds on a day of the scene, with
the date if it begins or ends on such a day. Backups still hold no relationships.

## 4. Continuity lint

First version, one check: a change whose scene no longer covers its day.

**Left out at first:** searching the prose for "blue eyes" after the accident (too many false alarms);
changes after a death; comparing Home with a place's People; changes as marks on the timeline; facts tied to undated scenes or chapters.

## 5. Build plan

| # | Pull request | Size | Tests that prove it |
|---|---|---|---|
| 1 | Stored key, the rule, saving, restore, links, import and export; new fixtures. No screen | L | Rule against every possible hour (property test); round trip with unknown keys; every old fixture; new vault and backup fixtures; two devices; each half of a field changed by another save: a copy; re-key; restore; export → import gives the same facts; linked page trashed, purged, missing; merging a scene that a change names |
| 2 | Sheet: add, edit, remove with Undo, history with "that scene is now…"; interview; "blue → grey" everywhere without a scene | L | Each form action as a pure function; a sync while the form is open; a sheet without changes gives the same page as before; no view of a changing field shows the start value alone |
| 3 | From a scene: True then, and the sheet as of a scene | M | Undated scene, scene over days, scene of the change itself, trashed sheet, conflict copy, name without link |
| 4 | Relationship days: the dialog, True then, the sheet as of a scene | M | Days kept by every other edit; an end before the start refused; first and last day included |
| 5 | The lint check | S | Moved, undated, trashed and merged scene |

PR 1 alone is safe on `main`: nothing can make a change yet. No release between PR 1 and PR 3.

An independent review attacked the first draft. Comparing clock times, merging the two keys apart, and
leaving out links to trashed pages each misshowed or lost a fact, and were changed as above.

## Alternatives

- **A record per change**, as relationships and pins have: two devices could add facts without a conflict
  copy. But one sheet has one writer at a time, and records are not in snapshots, not synced by
  older apps, and need their own conflict, purge, re-key and backup rules (about 5 900 lines for pins).
- **A new kind of field value:** older apps would refuse the whole page.
- **Periods with a start and an end:** gaps and overlaps to explain, for the same facts.
- **Facts tied to chapters:** a flashback is a later chapter at an earlier date.
