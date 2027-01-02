# wa-api — the UI ↔ backend contract

Every feature the UI uses is a **call**: a struct implementing [`Call`] with a stable
`NAME` and a typed `Reply`. Nothing else crosses the bridge.

```mermaid
sequenceDiagram
    participant UI as wa-ui (WASM)
    participant App as wa-app (Tauri)
    participant WS as wa-workspace
    UI->>App: invoke("call", Request{name, args})
    alt session / sync / settings / export.to_folder / import.from_folder
        App->>App: handle itself
    else everything else
        App->>WS: Workspace::handle(request, now)
    end
    App-->>UI: Ok(JSON reply) or Err(ApiError)
```

## Call families

| File | Calls | Handled by |
|---|---|---|
| `session.rs` | `session.status`, `vault.create/unlock/recover/lock`, `vault.forget_check/forget` (this device only; typed `FORGET_WORD`) | app |
| `table.rs` | `wiki.table`: one kind's pages (trash included) with their editable meta and how many manuscript pages name each | workspace |
| `pages.rs` | `binder.tree`, `wiki.list`, `page.get/refresh/create/save_text/save_details`; saves carry `base`, the exact value the writer saw; `page.refresh` is not activity | workspace |
| `organize.rs` | `page.move/trash/restore/purge`, `pages.titles`, `page.peek` (a link card: title, kind, trashed, synopsis or first lines; `NotFound` when gone) | workspace |
| `cuts.rs` | `cut.list`, `cut.place` (where it goes in the text on screen; `sure: false` means ask first), `cut.to_note`, `cut.delete`, `cut.empty`; `Saved.cut` tells of a cut a save kept or could not keep ([ADR 0037](../../docs/adr/0037-darlings-jar.md)) | workspace |
| `trash.rs` | `trash.list` (one entry per group trashed together, newest first), `trash.read` (a trashed page or a snapshot as plain text), `trash.restore` → `Restored`, `trash.undo_restore`; deleting is `page.purge` with the entry's `seen`: `Conflict`, nothing deleted, if it would take anything else ([ADR 0036](../../docs/adr/0036-trash-screen.md)) | workspace |
| `find.rs` | `search.titles`, `search.text`, `loose_ends.list` | workspace |
| `mentions.rs` | `page.appearances` (manuscript pages naming a page, binder order, at most `SPOTS` spots each, counts complete), `mentions.link` (plain mentions → links through `page.save_text`; `at: None` = all; `NotFound` when that spot moved), `names.harvest` (at most `LIMIT`) | workspace |
| `close.rs` | `names.close` → `CloseList`: capitalised words close to a wiki name but not it (`wa_domain::find_slips`; at most `SPOTS` places, `more` says so), each with its sentence and the page's `seen`; a fix is a `replace.run` of the spot | workspace |
| `inbox.rs` | `inbox.capture/list/file` | workspace |
| `inbox.rs` (sealed) | `inbox.seal` → `SealedInbox` (a capture while locked: sealed to `local/inbox/<id>.was`, filed at the unlock; `Locked` without a key file, `NoVault`, `Invalid` for blank or over 100 000 characters or 500 waiting); `inbox.sealed` → `SealedInbox { ready, waiting, unreadable, damaged }` (counts only, any state); `inbox.discard_damaged` → `SealedInbox` (deletes the damaged ones the writer agreed to remove; open vault only); [ADR 0030](../../docs/adr/0030-sealed-inbox.md) | app (shell) |
| `history.rs` | `snapshot.take/list/restore`, `draft.freeze` | workspace |
| `compare.rs` | `snapshot.compare` (a snapshot and the page now, or two snapshots, the older first; `back`: passages that can come back; `seen` names both texts), `snapshot.bring_back` (a text save; `Conflict`, nothing written, unless `seen` still holds) → `BroughtBack { undo, saved }`, `snapshot.undo_bring_back` ([ADR 0040](../../docs/adr/0040-comparing-a-snapshot.md)) | workspace |
| `marks.rs` | `read.pages`, `mark.add/edit/done/delete/page/list`: byte ranges of the body; marks never change it; a setup needs a label, a payoff its setup (`pays_off`); `mark.list` holds reading kinds only | workspace |
| `scenes.rs` | `scene.split` (`at` in `base`, the exact text on screen), `scene.merge` (`next` as the writer saw it), `scene.undo` (the last one, until the lock); `SceneRefusal` in `ApiError::Scene`: fixed words, nothing changed ([ADR 0033](../../docs/adr/0033-split-and-merge-scenes.md)) | workspace |
| `replace.rs` | `replace.find` (every place, changing nothing; `seen` names each page's version), `replace.run` (the ticked places; a page not as listed is in `skipped`), `replace.undo` (`left`: pages changed since; `NotFound` when too late) ([ADR 0039](../../docs/adr/0039-replace-across-the-book.md)) | workspace |
| `ledger.rs` | `ledger.list`: open setups, paid ones with their payoffs, orphan payoffs ([ADR 0025](../../docs/adr/0025-setup-payoff-ledger.md)) | workspace |
| `relations.rs` | `relation.list` (one page, both ways), `relation.all` (grouped by page, characters first), `relation.save` (a change carries `base`; changed since → `Invalid`), `relation.remove` | workspace |
| `pins.rs` | `pin.save` (`base` is the draft the writer started from; `anyway` for a first pin), `pin.remove` (`base` too), `pin.on_page` (pins by live map); `PinView` has `gone` (page not here or purged; trashed pages' pins are not sent) and `of`; `PinRefusal` and `PageGone`: why a pin was refused (fixed words, no label or title); `pin.save` is refused while pictures are off ([ADR 0029](../../docs/adr/0029-maps-and-pins.md)) | workspace (save refused by app while off) |
| `conflicts.rs` | `conflict.list` (null): `Conflict`, one item per open conflict (`sort`: page, relation, mark, story_mark, pin) with what it names and its ids; workspace answers it, the sync count is its length |
| `maps.rs` | `map.list` (null; `pins` and `conflicts` counts), `map.get`, `map.set_image` (`base` is the picture seen; `PictureNotHere` unless here), `map.remove_image` (pins stay); `PictureState` is the app's view of a picture | workspace (`set_image` refused by app while off) |
| `progress.rs` | `stats.week`, `stats.words` (words outside the trash, read-only), `bridge.get/set/last_open` | workspace |
| `devices.rs` | `devices.list` (this device first; `build`, `seen`, how each answered this device's last request), `devices.lock_others` (cooperative; ADR 0020); `devices.old_builds` → `[OldDevice { name, build }]`: the other devices that would refuse the first picture or pin, empty when none would (app) | workspace; `old_builds` app |
| `rekey.rs` | `rekey.change_passphrase/keep_only_mine/start/resume/cancel/status/words/confirm/remove_old`; `rekey.remove_old_confirmed` (`ConfirmRemoveOldVault`) removes the old folder after the writer confirms the lost images that `remove_old` refused for (`ApiError::RemoveOld(RemoveOldRefusal)`, ADR 0027) | app |
| `webdav.rs` | `sync.connect_webdav/prepare_move/nextcloud_begin/nextcloud_pending/nextcloud_finish/nextcloud_cancel`; `Debug` shows no address, user or password | app |
| `sync.rs` | `sync.now/connect_folder/dropbox_begin/dropbox_pending/dropbox_finish/dropbox_console/disconnect/unreadable_versions` | app |
| `settings.rs` | `settings.get/set` (`quick_lock`: 30 s idle, lock in the background; `tables`: wiki table columns and sort per kind, keys only; `keyboard_learning`: Android IME flag, `refused` when missing; `manuscript`: the writer's name, contact and font for the `.docx`, this device only) | app |
| `share.rs` | `share.take` → `SharedReport` (counts only: filed, held, open the capture screen); Android share sheet, [ADR 0024](../../docs/adr/0024-shared-text-in-memory.md) | app (shell) |
| `biometric.rs` | `biometric.status/enable/disable/unlock` (Android fingerprint, [ADR 0023](../../docs/adr/0023-fingerprint-unlock.md)); `enable` carries the passphrase; prompts answer a `BiometricOutcome`, never an error for cancel or lockout | app (shell) |
| `export.rs` | `export.markdown`, `export.backup`, `export.check` (counts left out, writes nothing; workspace), `export.compile`, `export.docx` (bytes) (workspace), `export.to_folder` (app; optional `scope`), `export.save_docx` (app; empty `path` = save dialog suggesting `name`) | both |
| `image.rs` | `image.pick` (shell: native picker, read and checked there; reply `Picked { token }` or `Cancelled`; `Locked` when no vault is open); `image.import { token, anyway? }` → `ImportedImage { id, width, height }` (refused while the switch is off; `OldDevices { devices }` for the first picture while an older device is listed, token kept; `anyway` once per vault, remembered in settings); `image.get { id }` → `ImageData { mime, data }` (base64); `image.discard { id }` → `()` (removes an imported picture no page names; refused while the switch is off); `image.drop` → `()`; `PictureRefusal` (fixed words: `tooBig`, `notAPicture`, `svg`, ...) in `ApiError::Picture`; `TokenGone`, `PictureNotHere`, `PictureRemoved`, `PictureDamaged` | app |
| `folder.rs` | `folder.pick` (shell: native picker on desktop, reply `None` when cancelled; `Unsupported` on Android), `link.open` (http, https, mailto only) | app |
| `story.rs` | `calendar.get/set/use` (`set` carries `base`, the calendar it was edited from), `timeline.list`, `timeline.lens`, `timeline.board` (dated scenes with chapter, part and characters, lanes with lives, dated relationships, after-death/before-birth findings) ([ADR 0017](../../docs/adr/0017-story-dates-and-calendar.md)) | workspace |
| `facts.rs` | `sheet.as_of` (a sheet as of a binder page: facts and dated relationships as words; `sheet` is `None` when that page has no date; `NotFound` when either is in the trash); `Lens.then` has the same types for the sheets a scene names, `Lens.wants_date` asks for a date ([ADR 0038](../../docs/adr/0038-facts-by-story-date.md)) | workspace |
| `dictionary.rs` | `dictionary.get/add/remove/clear`: added spelling words, on a hidden page of kind `dictionary`; copies merge as a union, a Clear or removal never undone ([ADR 0022](../../docs/adr/0022-offline-spelling.md)) | workspace |
| `graph.rs` | `graph.get`: dots (pages) and lines (links, link fields, relationships) around a page or for the whole vault, laid out; `hops`, hidden kinds; `total` before the cap | workspace |
| `continuity.rs` | `continuity.list`: findings (dangling links, undated scenes, named after death or before birth, out of order, odd relationships, open setups late in the manuscript, orphan payoffs, a fact whose scene moved), each `info` or `check`, never an error; `key` is ids only | workspace |
| `import.rs` | `import.files` (workspace), `import.from_folder` (app); reply `ImportReport` with skipped files by name (`pins_off`: pins left out by the switch); `from_folder` takes `anyway` (first pins past older devices: `OldDevices`) | both |

`saving.rs` is the save queue, shared by the UI and the app's tests. **A base moves only when
that exact value is shown, or a save of that exact value succeeds**; text and base wait together.
A reply with `Saved.moved_to` (the page was purged elsewhere) moves what waits to that page
(`finished_with`); `SessionStatus.lock_asked_by` names a device that asked this one to lock (save, then `vault.lock`); `SyncStatus.other_versions` says the place holds another format's vault;
`failed_files` names (by vault path) files the last round could not read or write. `app_key` is the
Dropbox App key the connection uses (public); `is_app_key` is the one check of a key's shape.

## Invariants

- A `NAME` is never reused for a different shape. Breaking change = new name.
- Replies and errors never carry passphrases; `ApiError` messages never carry writing.
- What the UI must react to is a typed value (`SyncStatus.problem`), never the wording of a message.
- Types are plain data (serde). No logic here beyond `saving` and `Request::new`, `decode_args`, `encode_reply`.

## Add a call (recipe)

1. Add the struct + `impl Call` in the right file (≤ 250 lines; split if needed) and re-export it in `lib.rs`.
2. Handle it: `crates/workspace/src/dispatch.rs` (content) or `crates/app` (vault, sync, settings).
3. Use it from the UI through the typed backend client in `crates/ui`.
4. Test the handler with JSON in/out; run `cargo xtask quick`.
