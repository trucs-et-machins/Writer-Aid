# wa-ui screens — writing and tools

Companion to [AGENTS.md](AGENTS.md). Each module's first doc line says what it does; this
page shows how the pieces fit.

## Writing screens
| Route / place | Module | What |
|---|---|---|
| `/page/:id` | `screens/page.rs` | Top bar (`bar`, "Open map" on maps), sheet (`sheet/`), editor, details (`details/`), thumb bar (`thumbs`) |
| list pane, `/binder` | `screens/binder.rs` | `BinderPane` tree (`tree`, `row`, `menu/`, `actions`); `BinderScreen` is the corkboard on wide windows |
| `/board`, `/binder` on wide windows | `screens/board.rs` | Corkboard: `model` (pure: sections, where a card may go, one step on or back), `section`, `card` + `card/fields` (title and synopsis typed on the card), `drag` + `drag/aim` (mouse from anywhere, a finger from the handle; scrolls at the edges), `draft` (saves what is typed; `flush` before a lock, split or merge), `state` (moves with Undo, new cards). Demo: `?edit=demo:<key>` opens a card |
| list pane, `/wiki` | `screens/wiki.rs` | `WikiPane` by kind; `WikiScreen` card grid (`cards`) on wide windows; Maps group always listed (`maps.rs`: rows and cards open `/map/:id`, pin count, hint) |
| `/read?from=<id>`, `/read` | `screens/read.rs` | Reading view: `text` (pieces tied to body bytes), `pager` (CSS columns, page per session), `select` (DOM selection → byte range), `dialog` (reading kinds, then Setup and Payoff; `story` picks a payoff's setup); demo `&mark` opens the dialog, `&mark=payoff` on a Payoff |
| `/marks` | `screens/marks.rs` | Revision queue (reading kinds): filters by kind, chapter, open/done; a row opens `/page/:id?at=` |
| `/ledger` | `screens/ledger.rs` | Setups and payoffs: open, paid off ("Ch. 2 → Ch. 5"), payoffs without a setup; words in `text`; each end opens `/page/:id?at=`; from the Desk menu and the queue's bar |
| `/page/:id/interview` | `screens/interview.rs` | Interview mode: the sheet one question per screen (`flow`: questions and Back/Skip/Next; `prompts`: EN/FR wording; `answer`; `finish`); from the page menu on sheet pages; `?step=N\|done` |
| `/page/:id/compare/:snapshot[?with=<snapshot>]` | `screens/compare.rs` | What changed since a snapshot ([ADR 0040](../../docs/adr/0040-comparing-a-snapshot.md)): `pick` (the two menus, the address), `plan` (pure: folds, stops, the next jump), `words` (sentences), `text` (drawn in parts) + `passage` (`<del>`, `<ins>`), `jump`, `actions` (bring back, take an added passage out, undo; held while the screen is open), `stay` (pure: where the reader stays after that); from the rows of Details › Snapshots, which stay the place to restore. Demo: `/page/demo:s_arrival/compare/demo:0?revised` |
| `/wiki/table?kind=` | `screens/wiki/table.rs` | One kind from `wiki.table` as a table (`grid`; phones: `compact`, the first two shown columns under each title); kind and filter chips with counts (`bar`, pure `filter`); sort, hide, reorder (`columns`, pure `prefs`; `Settings.tables` per kind, keys only); "Edit cells" saves via `page.save_details` (`cell`); `&edit` |
| `/wiki/names` | `screens/wiki/names.rs` | Name harvester (`names.harvest`): rows (`row`) with examples, Create page (kind chips), Ignore |

- `page/session.rs` (`PageState`) holds the loaded page and its edited metadata; `open` flushes
  the previous page first. `saver.rs` sends one save at a time and decides what is shown.
- Split and merge (`page/scenes.rs`, ADR 0033): page, binder row and card menus, Ctrl/Cmd+Shift+Enter (split). `run` saves what waits (`before_lock`, card drafts), sends the call while `changes::busy` makes the editor inert, then `changes::ask_show` tells the page on screen what to show. Do the same for any call that changes a page behind the editor.
- `page/editor.rs` (`EditorRef`) binds `globalThis.WaEditor`; `mount.rs` mounts it once its
  node exists and sets `app.before_lock` to a flush.
- Writing sprint (`state/sprint.rs`, pure clock in `sprint/timer.rs`): memory only, started
  from the page menu (`page/sprint.rs`); its pill sits in `Progress` beside the word count.
  Delta = `stats.words` now − at the start (polled every 5 s, after a flush at the end);
  a lock ends it quietly. Demo: `?sprint=running|over`.
- Edit lens: `Shell.lens` (memory only), toggled from the page menu or Ctrl/Cmd+Shift+E
  (`page.rs`), sent as `lens` in the editor config; its language is
  `EditorPrefs.lens_language` (Settings → Writing). Demo: `?lens`; `/page/demo:fr_essai` is
  a French note. The page menu's "Export as plain text…" (not on Android) opens the binder's
  backup dialog for the page and what is under it, wiki pages too.
- Two hats (`page/hat.rs`): `HatSwitch` in the page bar (segmented on wide windows, one chip
  on phones) or Ctrl/Cmd+Shift+H sets `Shell.hat` for the session; unset, the page wears
  `EditorPrefs.hat` (Settings → Writing → Start in). Sent as `draft`, a layer over the lens,
  spelling and marks settings. Turning the lens or marks on from the menu puts on Edit.
  Demo: `?hat=draft|edit`.
- Editor cards (spelling, reading mark, lens, link): drawn by the editor; a link card's
  `peek` event is answered with `page.peek` (`page/events.rs`); a touch tap on a link opens
  its card, a bottom sheet under 600 px. Demo: `?tip=spell|mark|lens|link`.
- Markdown symbols: `EditorPrefs.markup` (Settings → Writing → Hidden | Shown everywhere |
  Plain, `settings/writing.rs`), sent as `markdown`; the page menu's "Show Markdown symbols"
  (`page/menu/modes.rs`) switches Hidden ↔ Shown everywhere. Hats never change it.
  Demo: `?markdown=everywhere|plain`.
- Spelling: `EditorPrefs.spelling` (Settings → Spelling, `settings/spelling.rs`), sent as
  `spelling`; added words come from the vault (`dictionary.*` calls, `state/dictionary.rs`,
  `use_dictionary()`), sent as `spellWords`; the editor's `add-word` event calls
  `dictionary.add`. Settings › Spelling › Your words (`settings/spelling_words.rs`) searches
  them and calls `dictionary.remove`. Dictionaries: `assets/dict/` (licences beside them).
- Reading marks in the editor (`page/highlights.rs`): `mark.page` after each load or newer version, each sync round and each time they are turned on, once saves settle, sent only if the editor still holds the stored text; the page menu's "Reading marks" toggles
  `EditorPrefs.marks` (per device). Kind inks and line styles
  are shared with `/read` (`style/app-read.css`, `editor/src/readmarks.ts`).
- `?at=<byte offset>` places the cursor (`setCursor`) on open, and when only `?at` changes.
- The thumb bar (`.wa-thumbbar.wa-page-thumbs`) shows while the editor has focus on compact
  windows, and on any window while the keyboard is up; it sits on `--wa-keyboard-inset` +
  `--wa-inset-bottom` and hides the bottom bar. With the keyboard up only the text and the bar
  show; a window under 400 px tall (a phone in landscape) also hides the page bar.
- Details › "Mentioned" (`details/mentions.rs`): wiki scenes first (`appearances.rs`, Link /
  Link all, Undo as `page.save_text`), then linking pages. `?details` opens the sheet on phones.
- Details › "On maps" (`details/maps.rs`): `pin.on_page` per map; a pin links to
  `/map/:id?show=<pin>`; a copy to settle is marked; hidden when on no map.
- Ignored harvester names live in memory (`names::ignore`); `SessionGuard` forgets them on lock.
- `details/relations/`: the Relationships section (both ways: "Iris — sister of" on Maren's
  page), its dialog (`editor.rs`, the sheet's `Picker` finds the other page) and the pure
  form (`form.rs`: direction kept, ready-made pairs; `days.rs`: first and last story day).
- Facts that change (ADR 0038): each sheet field (`sheet/fact.rs`) has a ⋮ and a line per change; both open `sheet/history.rs` (list in `rows`, form in `form`, a scene or a date in `since`, pure `draft`). Words and the path "blue → grey": pure `sheet/changes.rs`; actions: `changes/act.rs`, always on the sheet as it is at Save. `place.rs` says where an input writes: the sheet or a form. `/page/<id>?facts=<field key>` opens a history (table cells link there); demo `&change=add\|start\|n` its form. Views without a scene show the path (`wiki/text.rs` `fact`).
- Details: `details/when.rs` (+ `when/moment.rs`; `when/field.rs` `MomentField` edits any signal) picks a story date through the calendar
  (day, month, year selects, or a day number; time of day with suggestions);
  `details/lens.rs` shows the scenes before and after it, ages of linked characters, and "True then" (`sheet/then.rs`), whose names open `/page/<id>?as-of=<scene>`: the sheet as of the scene, read-only (`sheet/as_of.rs`).
- Wide windows show the details in the inspector (`InspectorPane`), whose top bar folds it to
  a strip (`layout/fold.rs`, Ctrl/Cmd+Shift+D); phones keep the bottom sheet.
- Interview mode reuses `PageState` and the sheet's fields (`sheet/field.rs`, `links.rs`):
  answers save as typed, and what waits is saved as soon as the address changes (the next
  screen is up before this one goes). Questions are asked in the edit lens language
  (`EditorPrefs.lens_language`; Auto guesses from the page's synopsis and text); the rest of
  the screen stays English, like the app. `later.rs` says which later changes stay. Enter is Next in a text or number answer
  (Shift+Enter: new line). Built-in fields have their own wording, others a fallback.
- `page/changes.rs` counters tell the binder, wiki, snapshot and relationship lists to reload. Styles: `style/app-writing.css` (imports `app-writing-*.css`), linked by `index.html`.

## Tool screens

| Route | Module | What |
|---|---|---|
| `/` | `screens/desk.rs` | Greeting, bridge note, week, inbox and loose-end cards, recent pages, Stop for today |
| `/sync` | `screens/desk/sync.rs` | `SyncScreen`: status, Sync now, conflicts to settle from `conflict.list` (each with a link to where it is settled), files sync could not reach (also a dialog from the desk, `/?sync`; the sync chip links here) |
| `/search` | `screens/search.rs` | Titles, Text and Loose ends tabs over one field (`?q=`, `?tab=`) |
| `/replace` | `screens/replace.rs` | Replace across the book (ADR 0039): `form`, `state` (the list, made again as the form or the book changes), pure `ticks` and `text`, `page` (a page's places), `act` (saves first, then runs or takes back, as split and merge do), `done` (what happened, Undo). `?q=`, `?with=`, `?in=<id>`, `?wiki`; demo `&done[=undone]` |
| `/inbox` | `screens/inbox.rs` | Captures newest first; "File into…" (`inbox/file.rs`); a note with Remove… while damaged sealed captures are kept (`inbox/damaged.rs`) |
| `/trash`, `/trash/:id` | `screens/trash.rs` | Trashed pages (`row`, words in `text`), one to read (`read`), Restore with Undo and deletion (`actions`), the question first (`ask`: holds what was shown; ADR 0036); from the Desk menu, the Inbox bar and the end of the binder and wiki (`TrashLink`); `tabs`: Pages \| Cuts; demo `?trash[=one\|all\|empty]` |
| `/trash/cuts`, `/trash/cuts/:id` | `screens/cuts.rs` | The darlings jar ([ADR 0037](../../docs/adr/0037-darlings-jar.md)): long cuts of this device (`row`, words in `text`), of one page with `?page=<id>` (page menu › Cuts from this page); one to read (`read`), copy, keep as a note, delete (`actions`); Empty cuts… (`ask`). `putback`: `ask` leaves a request that the page screen takes once when it mounts (never kept, so nothing inserts twice): `cut.place` with the editor's exact text, again if that changed, then the editor's `insertAt`; a doubtful place sets `PageState.doubt` and shows `bar`. `news`: toasts from `Saved.cut`, `lead_to`. Switch in Settings › Writing (`settings/cuts.rs`). Demo: `?cuts[=ask\|unreadable]` fills the jar, `/trash/cuts/demo:n` the nth cut, `/page/<id>?cuts&putback=n` puts it back |
| `/capture` | `screens/capture.rs` | One box; after saving goes back (or to the desk) |
| `/relationships` | `screens/relations.rs` | Every page with relationships, characters first (from the wiki pane and board, which stay current: `Place::Relationships`); read-only |
| `/timeline` | `screens/timeline.rs` | Dated pages in story order with gaps, then undated scenes; from the binder bar, which opens the view last used (`memory.rs`, `switch.rs`: List \| Visual) |
| `/timeline/visual` | `screens/timeline/visual.rs` | `timeline.board` drawn on an axis in the story calendar (`ticks`, `axis`): blocks (`model`, `rows`), character lanes, markers (`marks`), undated `tray`; card, side panel (`side.rs`), `lanes.rs` (Characters dialog, phone picker); `?from=` today cursor, `?open=` |
| `/graph`, `/graph?of=<id>` | `screens/graph.rs` | Pages as dots, links and relationships as lines; hops (1, 2, 3, All: the whole vault) and a "Centred on … ×" chip back to `/graph` (centre only from `?of=`, `address.rs`), lines and kind chips, search (`bar.rs`); a card on hover or long press, a tap opens the side panel (`side.rs`); drag dot to dot to relate; `?open=`/`?card=`/`?hops=` for shots |
| `/continuity` | `screens/continuity.rs` | Findings of `continuity.list` as cards (`card`); filter chips and sentences in `text`; Hide keeps keys (ids only) in memory, forgotten on lock; from the Desk menu and the Timeline bar |
| `/map/:id` | `screens/map.rs` | Map (ADR 0029): picture on a stage (`stage`, `canvas`, `pointer`, `keys` on `view/`), pins as buttons (`pin`, `labels`), the card (`peek`, `actions`), the pin list (`list`); editing (`edit`, `placing`, `moving`, `form/`, `settle/`, `bar`, `show`); empty map and notes (`picture`); add, change, remove the picture (`import/`: `flow`, `dialog`; `progress` the bar of a long import, from the `picture` event of its own token; pure `step`, `words`, `preview`; `picture_menu`, menu in the top bar); `state` reads `map.get` and `image.get`, again on `changes` and sync rounds; demo `?pin=n`, `?picture=`, `?import=` |
| `/timeline/calendar` | `screens/timeline/calendar.rs` | Story calendar form (`form`, `months`), other versions sync kept (`others`) |

- `QuickSwitcher` (`search/switcher.rs`) is mounted once in `AppShell`: Ctrl/Cmd+K opens it,
  on `/search` the keys focus the field instead.
- Graph: `canvas.rs` draws an SVG on a stage (`stage.rs`: camera, glides). `pointer.rs` and
  pure `gesture.rs`: hover, tap, drag, pinch, long press, drag-to-link (opens the relationship
  `Editor`, `ties.rs` adds the line at once). `listen.rs` takes wheel and `gesture*` events
  (not passive, prevented: only the graph zooms, `wheel.rs`) and keys (`keys.rs`). `scene.rs`
  is shared state; previews (`preview.rs`, from `page.get`) stay in memory. `labels.rs` sizes
  and places labels; `memory.rs` keeps the view until lock. Demo: `/graph?of=demo:iris`.
- Visual timeline: pure `model`, `place` (lanes, culling to what is on screen, `For` keyed
  items), `input` (wheel, keys; the graph's `Pointers` and wheel rules) are tested; `stage`,
  `listen`, `pointer` mirror the graph's. "Along" is time, "across" the lanes, so phones
  (`.wa-vtl--down`) swap axes only. Lanes, colours and zoom stay in memory until lock.
- `search/kit.rs`: page addresses (`page_href`, `page_at`), kind icons, query parameters,
  highlighted snippets.
- Styles: `style/app-tools.css` (imports `app-tools-*.css`), linked by `index.html`.

## Unlock and joining

`screens/unlock.rs` picks the part by step, session and whether a remote is set.

| Part | When |
|---|---|
| `welcome`, `create`, `words` | No vault, no remote |
| `join` | "Join my existing vault": the list of places, then the form of one, as in Settings |
| `finish` | No vault but a place: progress, or Try again / connect again (`link_again`) / recover / disconnect |
| `locked`, `recover` | A vault; "Vault found" if it just arrived. "Not this vault? Forget it on this device…" opens `settings/forget.rs` without unlocking |

- `flow.rs`: steps, `part()` (what shows) and `Flow`, the state that outlives each part, so a
  running create always delivers its words. Making a vault ignores session news.
- `back.rs`: `back()` is the one rule for the Back arrow (`title.rs`) and the system Back
  (`BackHook`). It stays on the 24 words, during calls and on an unfinished join; only
  Welcome and Locked leave the app. Welcome offers a sign-in that still waits for its code.
- `state/linking.rs`: the Dropbox sign-in, shared by every form. Each form calls `resume` once
  when it appears: `DropboxPending` decides between the code and the key. `ApiError::Locked`
  keeps the code for after the unlock; after another failure the backend is asked again.
- `state/connecting.rs`: the open form, the WebDAV fields and calls. `connecting/nextcloud.rs`: the browser sign-in; the waiting step asks every 3 s, one question at a time, only while visible, and `resume` finds the sign-in again after a lock.
- `settings/sync/`, shared with joining: `choose` (the list, `Entry`: how a form was reached), `nextcloud_form`, `webdav`, `dropbox_form`, `folder_form` (computers), `phone_folder_form` (phones: `ask`, `browse`, `new_folder`, `words`; asks access again on return, reopens after a lock); `again` (when and how to connect again), `moving` (Move to another place…), `names` (what a place is called, use it everywhere), `problem` (refused sign-in, full place), `guide`, `AttemptError`, `DisconnectButton`.
- `finish::way` picks the main action: Try again, or connect again when the sign-in was refused.
- `no_access.rs`: Android took "All files access" away. Calm notice with "Open Android settings"; syncs again by itself on return. Settings, `/sync` and joining (`Way::Access`).
- `paused.rs`: sync stopped at an empty or disconnected location. Never offer deleting, creating, disconnecting or linking again there.
- "Connect … again" shows from a refused sign-in (Dropbox: any error) until a sync works, and while a browser sign-in waits; `/sync` shows the reason and links there.
- `platform/focus.rs`: a new step focuses its title or first field, a refused form its first invalid field. Errors, and the typed field with its button, scroll into view.
- `backend::preview()` is the demo's `?join=` state, always `None` in the app.

## Safe areas

Use `--wa-inset-top/bottom/left/right` (defined in `layout.css`), never `env()` directly:
on Android the InsetBridge pushes `--wa-safe-*` because the WebView misreports the gesture bar.
