# wa-app — Tauri shell: session, lock, sync loop

The UI calls one command, `call(Request)`. This crate answers vault, sync, settings and folder export and import calls and hands
every other call to `Workspace::handle`. All logic lives in `SessionManager`, which never touches Tauri: tests drive it on temporary folders.

| File | What lives there |
|---|---|
| `shell/web.rs` | Opens the windows (only the app's origin, no new windows); Dropbox pages and `link.open` (http, https with no user name, mailto) in the system browser |
| `shell.rs` | Tauri glue: plugins (log; opener and dialog from Rust only), `call` on `spawn_blocking`, folder pickers, `image.pick` (`shell/pick_image.rs` and `pick_image/read.rs`: picker, file read capped at 25 MiB, kind by the gate; the bytes go to `session/picked.rs`; ADR 0028), events, exit and mobile background hooks; `shell/suspend.rs` locks before sleep on Linux (ADR 0034); `shell/clipboard.rs` copies, marked sensitive (`clipboard.write`, any state; `ClipPlugin.kt` on Android); `shell/keyboard.rs` the keyboard in use (`keyboard.current`, any state; `KeyboardPlugin.kt`; desktops: `None`) |
| `session.rs`, `session/` | `SessionManager` (one `impl`), dispatch; `inner.rs` `Inner`, `Session`; `reply.rs` typed replies, secret calls wiped; `vault.rs` create/unlock/recover/lock; `forget.rs` forget this device's copy; `state.rs` status, settings, idle, workspace calls, export (`file_or_workspace_call`); `import_folder.rs` import; `manuscript.rs` the `.docx` save; `unlocked.rs` the open workspace (`opened`); `obey.rs` another device's request to lock (ADR 0020); `ask.rs` the app's own locks: the UI saves first, 3 s at most (ADR 0034) |
| `sync.rs`, `sync/` | `RemoteConfig`, status; `calls.rs` connect (`adopt_during`), disconnect; `dropbox.rs` sign-in; `webdav.rs` connect, `nextcloud.rs` browser sign-in; `open.rs` opens the place (a phone's folder behind its access check); `token.rs` sealed sign-ins; `dispatch.rs` the `sync.` calls; `join.rs` header checks, joining rules; `round.rs`; `outcome.rs` pending count, header refresh; `starting.rs` the status before the first round; `guard.rs` lock hand-off; `sink.rs` answers the engine; `keep.rs` conflict copies (the status count is the length of the workspace's `conflicts()` list, nothing kept in the app; `keep/relation.rs`: a relationship that lost is kept as one flagged `conflict`; `keep_mark.rs`: another mark; `keep/pin.rs`: a pin that lost, as a copy, unless that copy was dealt with); `import.rs` `local/conflicts/` to pages, then markers for snapshots, relationships and marks of purged pages (ADR 0016, 0018, 0019); `peek.rs` decrypting; `token.rs` sealed Dropbox token |
| `phone.rs`, `phone/` | Folders in a phone's shared storage (ADR 0042): `Storage`, `AskPhone` (set only on Android), `folder.access`, `gated` (a `wa_sync::GatedFolder`); `places.rs` which folder may be looked at or synced (inside a storage; never hidden, `Android/data`, `Android/obb` or the app's data, ignoring case; sync not the top of the phone's own storage nor `Android`); `browse.rs` `folder.browse`, `folder.make` (folder names only). What is found counts only if access was on before and after |
| `store.rs`, `load.rs`, `load/decode.rs` (record decoding, `parse`) | `VaultStore` (encrypting `Store`: stamps lineage, counts pending writes); reading objects, skipping unreadable ones. `attachments.rs` (ADR 0027): image metadata records read at unlock (`attachments/records.rs`, never blobs), the write-once store rules (`store.rs`), `picture_of` (`records.rs`); held in the open vault after unlock and refreshed by carries; a folder that cannot be listed holds nothing and counts as not read; the import and reads: `calls.rs` answers `image.import` (behind `story_maps::refuse_while_off`), `image.get`, `image.discard` (through `session/picture_purge.rs`), `image.drop`, `devices.old_builds` (via `session.rs`; the device list of the open vault, empty when nothing would refuse); `import.rs` cleans, writes the blob (write-once) then the record; `progress.rs` tells how far a long cleaning is; `read.rs` checks the bytes' length and SHA-256 against the record; `base64.rs`; `purge.rs` the purge (marker, then the blob emptied; `finish` at unlock); `session/picture_purge.rs` queues (`queue.rs`, `local/picture-purges.json`; it also holds an import until a map takes it, WB-74) and runs it after a purge, a replaced, removed or discarded picture, with sync only after a later successful round; `story_maps.rs` holds the off switch (`PICTURES_ON = false`: `image.import` answers `Unsupported` before any write; reads and drops always work; with it on, `session/import_folder.rs`: a backup with pins passes the first-pin device check (`anyway`) before any write) |
| `settings.rs` | `settings.json` with this build's defaults (Android debug: privacy shield off, as `PrivacyShield.kt`; `keyboard_learning` refused, read by `KeyboardPrivacy.kt`); auto-lock clamped to 1–60 min on read; `quick_lock` (30 s, background at once) in `session/state.rs` |
| `shared.rs`, `shared/` | Text shared from other apps (ADR 0024, 0030): filed when unlocked, sealed while locked, else held in `Inner.shared` (`Zeroizing`, ≤ 50, ≤ 100 000 chars); `file_held` at each unlock; dropped by forget |
| `sealed.rs`, `sealed/` | Sealed inbox ([ADR 0030](../../docs/adr/0030-sealed-inbox.md)): `inbox.seal` (text wiped via `secret`), `inbox.sealed` and `inbox.discard_damaged` (`discard.rs`: the only deletion of an unfiled capture); `marks.rs` which captures the last unlock kept (`local/inbox-unreadable.json`: damaged or other) and the counts; `files.rs` the key file `local/inbox-key` (usable only if it is this slot's vault and seals) and `<id>.was` captures in `local/inbox/` (other names, links, folders ignored); `drain.rs` files them at each unlock (slot in use, then `older()`: open, `file_sealed`, delete) and refuses a follow while a lost re-key's slot holds captures; `handover.rs` seals those again, and what is captured while it is open, for the older slot the winner opens, and moves what waits in older slots once `remove_old`'s round found no winning re-key elsewhere |
| `cuts.rs`, `cuts/` | The darlings jar ([ADR 0037](../../docs/adr/0037-darlings-jar.md)): `files.rs` (`Shelf`: one slot's `local/cuts/`, `<id>.cut` and `days.sealed`, sealed with `Vault::seal`); `open` at each unlock, `tick` from the auto-lock timer; `carry.rs` across a re-key: older slots to the one in use, to the shared older slot when this generation lost (`to_base`, from `stash_open`), `before_removal`. `store/port.rs` writes them; they are not counted as unsynced |
| `biometric.rs`, `biometric/` | Fingerprint unlock without Tauri ([ADR 0023](../../docs/adr/0023-fingerprint-unlock.md)): `local/biometric.json` (stamp, sealed key, wrapped secret; 0600), `enable`/`unlock` with the key store as closures, `Refusal`; `hex.rs`; tests with a fake key store |
| `shell/biometric.rs`, `shell/keystore.rs`, `shell/share.rs`, `shell/storage.rs`, `shell/folders.rs` | `biometric.*` calls; the `keystore`, `share` and `storage` plugins (Android; desktop: none), called from Rust only; `storage.rs` answers `folder.ask_access` and gives the manager its `phone`, each question on a helper thread for at most 3 s (`storage/patience.rs`); folder pickers |
| `hardening.rs` | ADR 0011: `RLIMIT_CORE` 0 and not dumpable at startup (Linux, Android; Android debug stays dumpable) |
| `images/` | Untrusted pictures ([ADR 0028](../../docs/adr/0028-image-crates.md)): `decode.rs` recognises PNG, JPEG, WebP from the magic bytes, refuses markup and sizes before decoding; `png.rs`, `webp.rs` decoders with limits and 8-bit output; `jpeg.rs` decoder over `jpeg/walk.rs`, which reads the markers and refuses 12-bit, arithmetic, lossless, CMYK, over 100 scans and oversized frames before decoding; `convert.rs` 16-bit and grey conversion; `picture.rs` the decoded 8-bit result (wiped on drop); `refusal.rs` typed refusals, no file name; `limits.rs` 25 MiB, 160 MiB, 400 MiB progressive, 100 scans, 4096 side, 1 MiB profile, 8 MiB output; `clean.rs` `ingest`: orientation, shrink, profile, output, no metadata kept (ADR 0028; steps in [pictures](../../docs/architecture/pictures.md)); `orient.rs` + `orient/tiff.rs` EXIF orientation read from the block and applied; `shrink.rs`, `shrink/` Lanczos3 on premultiplied samples, rows shared by up to 4 threads (`shrink/crew.rs`; same bytes for any number, `shrink/tests/reference.rs`); `progress.rs` the percent; `metadata.rs` + `metadata/` the only reads kept (orientation block, RGB profile); `output.rs` the format rules and JPEG fallbacks, `output/` the PNG, JPEG and alpha writers; tests in `images/tests/` (synthetic pictures, fixture bytes, `clean_*.rs` with grid-based orientation expectations, `clean_peak.rs`, `clean_photo.rs` ignored: manual time and memory runs) |
| `attachments.rs`, `attachments/gate.rs`, `attachments/first.rs` | Device check before the first image or pin: a listed device below `FIRST_IMAGE_BUILD` (or unreadable build) refuses unless `anyway`, pure in `gate.rs` (`guard`, run only while no live picture or pin exists); `first.rs` reads that (`picture_here`: live images and live pins), lists the other devices (this one never), keeps the "import anyway" choice per vault id in `Settings.import_anyway` (`remembered`, `remember`) and `admit` runs the check, the choice and the remembering for `image.import` and, from PR 14, `pin.save` (called before any write); `check_open` answers `devices.old_builds` ([ADR 0027](../../docs/adr/0027-encrypted-images.md)) |
| `typed_path.rs` | Typed folder paths: `~`, `~/`, `~\` (Windows), full paths; `is_within` ignores case on Windows and macOS |
| `fence.rs`, `paths.rs` (`paths/slot.rs`: one slot per key generation, `older`, `holding`, `next`), `files.rs`, `export.rs`, `import.rs`, `timers.rs`, `clock.rs`, `error.rs` | Dev-vault fence; folders; local JSON and device id; plain-text export; reading a backup folder (`.md`, manifest and marks file, no hidden entries or links, 16 MiB a file, 512 MiB in all); auto-lock, wake and sync threads; time; `AppError` |

Folders under `app_data_dir()` (Windows: `app_local_data_dir()`, `%LOCALAPPDATA%`, never the
roaming profile; `dev/` inside it in debug builds), all in the format folder `v2/` so builds of other formats never see them: `v2/vault/` is the synced,
encrypted working copy; `v2/local/` holds `device.json`, `settings.json`, `remote.json`,
`sync-state.json`, `joining` (join mark), `secrets/dropbox.bin`, `secrets/webdav.bin` (sealed), `biometric.json`
(Android fingerprint slot), `cuts/`, and `conflicts/` (ciphertext).

## Calls and events

| Calls | Notes |
|---|---|
| `session.status`, `vault.create/unlock/recover/lock` | create seeds the demo world (debug) or the starter pages |
| `vault.forget_check`, `vault.forget` | unsynced = files `sync-state.json` lacks + `local/conflicts/` (no remote: all); forget needs "forget", consent when unsynced, then renames `v2/` to `v2.forgetting-*` in one step and deletes that (start sweeps leftovers; new device id), never the place |
| `sync.now/connect_folder/connect_webdav/prepare_move/dropbox_begin/dropbox_pending/dropbox_finish/nextcloud_begin/nextcloud_pending/nextcloud_finish/nextcloud_cancel/disconnect/unreadable_versions` (`sync.dropbox_console`: shell) | sync works in any state: a new device joins by connecting to a remote that holds a vault, then unlocks |
| `biometric.status/enable/disable/unlock` (shell) | `enable`: open vault + passphrase (Argon2id) + fingerprint; `unlock` refuses a stale stamp before any prompt; a stale slot or an invalidated key is deleted (`Retired`); `vault.recover` and `vault.forget` drop the slot and the key |
| `settings.get/set`, `export.to_folder` | export (`export.backup` of the call's scope): new, empty or earlier-export folder of the same scope (marker `.writer-aid-export` lists the files; stale ones are removed), never in the app data or sync folder; 0600/0700 |
| `export.save_docx` | `session/manuscript.rs`: `export.docx` written as one file (`.docx` added), never in the app data or sync folder; 0600. Desktop: an empty path opens the save dialog (`shell/folders.rs`); Android: Unsupported |
| `folder.pick` (shell) | native folder picker, before the session manager, so it works while locked; the UI has no dialog permission |
| `import.from_folder` | `session/import_folder.rs`: reads a backup folder outside the app data into memory, then `import.files` with `with_pins` = `story_maps::PICTURES_ON` (off: pins are counted as left out, never created); with it on, a backup with pins passes the first-pin device check (`anyway`) before any write; files it cannot read join the report's skipped list |
| `folder.access/browse/make` | `phone.rs`; a computer answers `not_needed` and refuses the other two as `Unsupported`; a phone that does not answer is an error, never "off". `sync.connect_folder` on a phone is refused while access is off, too old or unknown, or for a folder `phone/places.rs` does not take; on a device with a vault also files there without `vault.json` (still being copied) |
| every folder path | full path (Windows: `C:\…` or `\\server\share\…`), or `~` / `~/…` (`~\…` on Windows) from the home folder; other relative paths are refused |
| `inbox.seal`, `inbox.sealed`, `inbox.discard_damaged` | `sealed.rs`; counts in every state. Locked: sealed (`Locked` without a usable key; `Invalid` at 500 waiting, kept ones not counted), discard refused |
| anything else | the workspace; `Locked` / `NoVault` errors otherwise |

Empty folder path on desktop: native picker (cancel = `Invalid`). Android: the folder picker, export, import and the `.docx` save are `Unsupported` (a sync folder is chosen with the `folder.` calls). Events: `save-and-lock` (the vault locks within 3 s), `session` (`SessionStatus`), `sync` (`SyncStatus`), `picture` (`PictureProgress`: the token of the import and its percent, `attachments/progress.rs`; only while an import runs longer than 0.5 s, only the newest one, never after a lock, sent with no session lock held; the token tells a late event apart). A running import holds off no lock. Every call counts as activity except `page.refresh` (after a sync round), so the UI must not poll. `auto_lock_minutes` is 1–60.

`tauri.conf.json` keeps `withGlobalTauri` off. `capabilities/default.json` grants exactly `allow-call`,
`core:event:allow-listen`, the app plugin's register/remove listener and `exit`; `src/tests/no_global.rs`
pins both and scans the UI and editor sources, and `editor/demo.html`, for the API global (WA-F6).

```mermaid
stateDiagram-v2
    [*] --> NoVault
    [*] --> Locked: vault.json exists
    NoVault --> Unlocked: vault.create
    NoVault --> Locked: a sync round brings a vault
    Locked --> Unlocked: vault.unlock / vault.recover / biometric.unlock
    Unlocked --> Locked: vault.lock, idle, sleep, 60 s in background (quick lock: 30 s, at once), exit
    Locked --> NoVault: vault.forget
    Unlocked --> NoVault: vault.forget
```

```mermaid
sequenceDiagram
    participant T as timer or sync.now
    participant R as round (worker thread)
    participant E as wa_sync::sync_once
    participant K as Sink
    participant W as workspace
    T->>R: due (60 s, or 5 s after writes) / manual
    R->>R: session lock: take remote, phase Syncing
    R->>E: sync_once, lock dropped only around remote calls
    E->>K: check, inspect, keep(the version that loses)
    K->>W: installed: fold in before the lock goes
    R->>W: import local/conflicts
    R-->>T: phase and pending, events sync and session
```

## Invariants

- Fence: debug opens, creates and syncs only `Synthetic` vaults (`fast_insecure`), release
  only `Real` ones (`calibrate(800 ms)`). Checked on the header before any key derivation, on
  the opened vault, and on the remote's `vault.json` before every round.
- Lock drops `Unlocked`, its keys and a sealed sign-in; a remote opened before a lock is dropped after its round.
  Only a sign-in under way stays (10 min, Nextcloud 20, RAM; `check_idle` expires it). `dropbox_finish` answers `Locked`
  without using the code, and never restores a sign-in cleared during the exchange.
- `vault.recover` holds the session lock while it replaces `vault.json`, as rounds do.
- **Lock requests** ([ADR 0020](../../docs/adr/0020-passphrase-change-and-rekey.md)): before each round
  `before_round` refreshes this device's file and answers `stayed_open` a request older than this
  session (`Floor`: already in its files at unlock, never by clocks). A later one sets
  `lock_asked_by`; `vault.lock` syncs, and the round that leaves nothing pending writes the answer
  (`owed`, kept across locks), then it locks, also offline. Without the UI, the timer's
  `check_idle` obeys after `GRACE_MS` (30 s); `foregrounded` never syncs on the main thread.
- **A re-key elsewhere** (ADR 0020, 0026, `sync/rekeyed.rs`, `session/follow.rs`): each key
  generation has a slot, `v2/`, `v3/` or `v3/<id>/`; `v3/local/active` names the one in use
  (empty: `v3/`; written last). `device`, `settings`, `remote` stay in `v2/local`. The place's
  current header (stubs followed from `v3/vault.json`), if it holds this vault's key, is
  staged in its slot (`v3/vault/`, or `v3/<id>/vault/` when found in its own folder); rounds
  stop (`rekeyed::blocked`), never the unlock: the old passphrase opens the old slot. The new
  one follows once `open_previous` proves the chain: token re-sealed, then `active`; old slots
  never change. After a full round every old version is imported (`stale.json`, chained
  through every older slot owed). Empty devices join the vault in use. Before each format 3
  round `rekeyed::outrun` reads the chain from `v3/vault.json`: a generation that lost to
  another re-key stops, stages the winner, sets its writes aside (`follow/lost.rs`: `stash_open` after the unlock, before a refused round, in `lock_inner`; `lost.json` holds the hash of each file set aside, `follow/lost/note.rs`, so later writes are seen whoever makes them), and is not followed again. The winner is followed only once every file matches (`UNSAVED` until then).
- **Images follow a re-key** (`session/follow/images.rs`, ADR 0027): the stale import (after a round) carries blobs, then metadata, into the new folder, one file at a time, never failing the pages; `stale-pages.done` marks the pages done, the note stays while an image is pending; a synced blob opens as its own object before install (`sync/keep/image.rs`), and an orphan blob (no metadata) is checked by remove-old (`rekey/images/survey.rs`). A gone image's blob is not carried. A damaged blob is set aside under `kept/` (`sync/keep/image.rs`) and never overwritten.
- **Change and re-key from here** (`rekey/`, ADR 0020, 0026): `rekey.change_passphrase` (format 3
  only) retires every other slot, then syncs; `rekey.keep_only_mine` is a change to the same passphrase, never a mere retiring of the others ([ADR 0031](../../docs/adr/0031-damaged-files-and-kept-passphrase.md)). `rekey.start` holds `rounds`, sends what waits,
  stages in `v3/local/rekey/`, (`rekey/stage.rs`: a damaged file is written again from the open session, else left out), journals (`rekey.json`, no key; `skipped` names the images left out, `left_out` the other files), sends with `Expect::Absent` (a refused blob is logged and left for a later sync),
  switches (format 2: `v3/vault.json`, then the `v2/` stub; format 3: `v3/<id>/vault.json`, then
  the stub over the old header, `Expect::Rev`), renames the stage into the new slot and writes
  `active` last; `rekey.resume` needs the new passphrase. Both turn fingerprint unlock off.
  After each format 3 round `after_round` rewrites lost stubs and counts late writes in older
  generations; `rekey.remove_old` removes them all, refused until every listed device followed and images, pins (`rekey/images.rs`, ADR 0027) and everything else (`rekey/text.rs`, ADR 0031) are safe or confirmed lost. A record nothing here holds is imported under its own id (`sync/import.rs`), and the purge queue moves with the slot (`queue::carry`).
- `vault.create` takes `creating`, then `rounds`, so it never overlaps a join; it is refused
  with a remote set or objects without `vault.json`. Joining rules: [sync](../../docs/architecture/sync.md).
- `VaultStore` stamps each write with the version in memory as its parent, except stale saves
  (`put_unrelated`) (ADR 0013). Whatever
  replaces that version must call `VaultStore::holds`. Chains live in RAM; never save them.
- A record that cannot be written back whole is `Read::Newer` (`load.rs`). `VaultStore` never
  writes over a file it does not hold; `unreadable_files` counts them (ADR 0014).
- **Pending:** `SyncStatus.pending` is the write count plus `images_waiting` (images the place refused, or found unsent at start), none counted twice. What waits for the last write (re-key, lock answer) reads `writes_waiting`, never the status. The UI gets problems it explains itself as `SyncStatus.problem`, never as wording.
- Rounds and connects see the place through `wa_sync::Versioned` (only `v2/`); another
  format's vault there sets `SyncStatus.other_versions`, and a join with only that is refused.
  Files a round could not read or write go to `SyncStatus.failed_files` (vault paths only).
- Vault files are never deleted (ADR 0012), except by `vault.forget`, on this device only.
  A remote without `vault.json` stops the round, unless `RemoteConfig::fresh`. Header bytes are checked in `Sink::check`, not before.
- A place without its sign-in reports an error phase at once (WebDAV: `SyncProblem::SignIn`, which also pauses the ticks: a server blocks an address that keeps trying). Calls with a passphrase or password wipe the request JSON.
- When sync brings a new `vault.json`, the open vault re-reads it (`reread_header`) or locks.
- The session mutex is never held across network I/O, nor while the phone is asked (`AskPhone`, so any gated remote call): Android's main thread answers and may wait for that lock. No answer is `Offline`, access off `NoAccess`; neither counts as a sync (an image alone may wait for the next round). Before every round of a place never synced yet, `join::refuse_first_upload` refuses a folder another vault is still being copied into. The round lock serializes rounds and remote changes; the sync base survives only if `location` (Dropbox app key + account; WebDAV address + user, salted) matches.
- The backend knows no shared Dropbox key: the UI sends the key in `dropbox_begin`. A Dropbox
  remote always opens with the App key saved in `remote.json` (`open_remote`; `tests/own_key.rs`).
- A remote holding another vault is refused. A version is stored before `keep` answers `Ok`,
  in a copy that is checked on disk to hold exactly it (`keep.rs`, `is_copy_of`);
  files in `local/conflicts/` are removed only after their import.
- Logs and errors carry counts and categories only: no text, titles, paths, tokens.

## Tests and pitfalls

`cargo test -p wa-app --locked` (about 300 tests, ~40 s; `tests/editor*.rs` and `screen.rs` drive the real save queue, more seeds with `WA_EDITOR_CASES`; `rescue.rs` saves to purged pages; `trash*.rs` the trash screen's calls: races, stops, locks (ADR 0036); `prefix.rs` the format folder; `golden/` the fixtures (`older.rs`: 0.5.2's frozen mark types refuse setups and payoffs, ADR 0025); `calendar.rs` the calendar on two devices; joins use `tests/remote.rs`, never the network; `phone*.rs` use a fake phone over temp folders (`phone_fake.rs`); `tests/rekey/dropbox_*.rs` run remove-old over an in-memory Dropbox `Http` (`dropbox_http.rs`); `image_states.rs`, `race_images.rs` the image states and a rival race; `tests/canary.rs` greps every file for secrets). Desktop build: `cd crates/app && cargo tauri build --debug --no-bundle -- --locked`.

- `#[expect]` sites: `shell::context` (`generate_context!`: `process::exit`, a `HashMap`, a closure).
- `cfg(mobile)` code (background hook, folder refusal) only compiles in the Android build.
- Windows and macOS (`.github/workflows/cross-platform.yml`): tests that refuse writes by
  file mode are `cfg(unix)` (`header_writes.rs`, `editor::disk` is a no-op elsewhere);
  compare paths with `tests::slashed`, never `to_str()` (backslashes); disks ignore case,
  so never make two names that differ only by case. Exports keep `\n` line endings everywhere.
