# wa-sync — sync engine and remotes

Mirrors one device's encrypted working copy to a **remote** and back. Only ciphertext moves:
the engine never decrypts, logs or returns file contents. How a round works, the decision
table and the recipe for a new remote: [sync architecture](../../docs/architecture/sync.md).

```mermaid
flowchart LR
    app["wa-app sync loop"] -->|"sync_once"| engine
    engine -->|"scan, write_atomic"| local[("working copy")]
    engine -->|"save after each step"| state[("SyncState JSON")]
    engine -->|"Remote trait"| remotes
    engine -->|"check, inspect, keep"| sink["ConflictSink (app: fence, key, copies)"]
    subgraph remotes
        folder["FolderRemote"]
        gated["GatedFolder (phone)"] --> folder
        memory["MemoryRemote (tests)"]
        dropbox["DropboxRemote"] --> http["Http: UreqHttp or fake"]
        webdav["WebDavRemote"] --> http
    end
```

## Files

| File | What lives there |
|---|---|
| `engine.rs`, `engine/sink.rs` | `sync_once`/`sync_until` (`ROUND_LIMIT`), `SyncReport`, per-path dispatch; `ConflictSink`, `Content` |
| `engine/objects.rs` | Every path in order, image blobs last; a path that fails alone, or is past the deadline, waits; a blob the remote refuses waits and stops the other blobs of the round |
| `lineage.rs`, `lineage/stamp.rs` | `Lineage`, `Dot`, `Relation`: proof of which version is built on which (ADR 0013) |
| `engine/plan.rs` | The table deciding between two versions |
| `engine/steps.rs`, `engine/merge.rs` | Transfers; objects both sides hold |
| `engine/header.rs`, `engine/shadow.rs` | `vault.json`, first and last; sync-tool conflict files |
| `layout.rs` | Which paths sync (`DIRS`); mapping `*.sync-conflict-*` / `(conflicted copy)` names back |
| `local.rs`, `state.rs` | Working-copy access; the persisted three-way base; `SyncState::unsent` (files not sent yet) |
| `local/blob_cache.rs` | Blob hashes with their stamps: the working copy's in `<state file>.blobs` (never in `state.json`), a folder place's in memory |
| `local/fingerprint.rs` | What tells an unchanged file without reading it, per system |
| `http.rs`, `http/` | `Http::post_capped`: a reply over the cap is refused on `Content-Length`, and the read stops at it |
| `remote.rs`, `error.rs` | `Remote`, `RemoteEntry`, `Expect`; `SyncError` (alias `RemoteError`, names files, never their folders) |
| `versioned.rs` | `Versioned`, `FORMAT_DIR`: the place seen through this format's folder `v2/`; `other_folder`/`other_header`: the one rule for other formats |
| `folder.rs`, `folder/listing.rs`, `memory.rs` | Folder remote (SHA-256 revisions; listing `v2/`, `v3/` with each generation's `vault.json`, other formats' headers); in-memory remote with `Fault` injection |
| `folder/gated.rs` | `GatedFolder`, `Gate`: a folder the system can close to the app (Android shared storage, ADR 0042); `half_copied` (`folder/half.rs`): part of a vault without its header, so a tool is still copying |
| `http.rs`, `http/any.rs` | `Http` trait (`post`; `request` for any method), `HttpResponse`, `UreqHttp` (HTTPS only, timeouts, no gzip, no redirects); errors in fixed words that name nobody |
| `dropbox.rs`, `dropbox/` | [Dropbox remote](../../docs/architecture/dropbox.md), API shapes, PKCE sign-in, wiped and redacted tokens; `listed.rs` follows a listing that changes while it is read; `pace.rs` keeps to `Retry-After`; `fake/` server for tests |
| `webdav.rs`, `webdav/` | [WebDAV remote](../../docs/architecture/webdav.md): connect test, upload aside and read back, strict listings, Nextcloud's browser sign-in, `fake/` server (also included by `wa-app`'s tests) |
| `testkit.rs` | Test-only: recording sink, replica helper, the shared remote contract |

## Invariants

- **A missing file is never a deletion** (ADR 0012): it is restored. Apart from the app's
  "Remove the old folder" after a re-key (ADR 0020), `Remote::delete` is only
  called for sync-tool conflict files, after their content is stored. Never add another caller.
- **Only this format's folder of a place** (`Versioned::scoped`: `Scope::V2` is `v2/`,
  `Scope::V3(id)` is `v3/vault.json` and `v3/<id>/`, `Scope::Later(id)` is `v3/<id>/` alone,
  its `vault.json` included: ADR 0026) is listed, read or written; the
  app wraps every remote it syncs or checks in it. `FolderRemote` and `DropboxRemote` list `v2/` and `v3/`: elsewhere they only look for other
  formats' headers (`vault.json` at the root; `vN/vault.json`, `N` from 1 without leading
  zeros, `v`/`V`, not 2), never read them and never follow a link. So they cannot stop us.
  Only a genuine not-found means no header: a lookup refused (`restricted_content`, no
  permission) lists it as unreadable, so a newer format is never missed.
- A remote without `vault.json` is `Vanished` before any change, unless `may_start_empty`:
  then our header goes up first, before any object.
  Downloaded bytes are used only after `check`; header bytes are fetched again at the end.
- **No proof, no silent replacement.** Only `Relation` (never a clock, the base or a rev)
  lets a version replace another without `keep`; this includes uploads. `keep` makes sure
  an exact copy exists now. It is downloaded and compared (`there`) before the last remote
  version goes; afterwards `keep` and `still` run again, as the writer may have acted.
- A stamp has one parent: the version a writer changed. Never claim a version that lost.
- `FolderRemote` never creates its root. Every name of a path it touches passes
  `fsx::plain_name` (stricter on Windows). Tests that make files unreadable by mode are `cfg(unix)`.
- **Never overwrite blindly.** Every `put` carries an `Expect`; every `delete` a revision.
  Sync tools ignore our locks, so `FolderRemote` looks again once its temp file is on disk
  (`write_existing_if`, `write_new`). Only the instant between that look and the rename is left.
- **A closed folder hides files instead of refusing** (Android without All files access shows only
  what the app wrote). `GatedFolder` believes a listing only if the gate said open before and
  after it. Every error of `get`, `put` or `delete`, `NotFound` and `Conflict` too, becomes
  `NoAccess` (closed) or `Offline` (no answer); `put` and `delete` also ask first. Not noticed: closed
  and opened again between the two questions. A phone folder is never used unwrapped.
- **`NoAccess` stops the round at once.** It is never a per-file failure (`only_this`), a
  missing file or an empty place; `midway` leaves it as it is. The base keeps completed steps.
- A root that is gone or whose mount is dead (`NotConnected`) is `Vanished`.
- **Image blobs** (`blobs/<id>.wa`, `layout::is_blob`) sync with `DIRS` (ADR 0027). A round sends and receives every other file first, blobs last. An Offline error on one blob skips it (it waits for the next round, not named failed); two Offline results in a row stop the other blobs of that round, and a success resets the count. A Protocol or Unreadable error names the blob failed (tried next round). Pages go on. A blob the sink finds to be the same image as ours (`ConflictSink::same_image`) is agreed at the remote's revision, with no copy and no write. A blob the sink cannot check yet (a locked vault answers `Conflict`) is skipped on install and comes in a later round, like a blob that fetch skips. `SyncReport::unsent_blobs` names those of ours still to be uploaded, whatever the reason; never one damaged there, unreadable here or only waiting to come down. A blob download is capped at `wa_vault::envelope_max(Blob)` (`dropbox::download_cap`); other downloads keep the 256 MiB limit.
- **Image merge rules** (`engine/merge.rs`, `blob_plan`, `write_once_plan`): a blob that does
  not open (`Unreadable`) never replaces a live one, and two damaged copies are `Damaged`;
  a live copy beats an unreadable one on either side. Two live copies of one id that differ
  are a clash (`same_image` = `Some(false)`): the sync stops on that path, never choosing.
  Attachments are write-once: a live copy beats a `Gone` one on either side. A blob the sink
  calls `Gone` (emptied by a purge, PR 16) works the same way: the removal replaces a live copy
  with no copy kept; `same_image` answers `None` for a mixed pair, so the merge decides.
- **Blob hash cache**: a stored hash is reused only if length, inode, mtime and ctime match (`local/fingerprint.rs`), the hash was taken more than 2 s after the file's mtime (coarse-clock margin), and the hash time is not in the future. Windows gives no change time: there the file index and creation time (`winapi-util`, ADR 0032) stand in, and no hash is reused after 24 hours, in the working copy too. A rewrite in place that keeps the length and sets the mtime back is not seen there until then. Any missing field or damaged cache means reading again. `FolderRemote::list` keeps such hashes for the blobs of the place under the same rules, in memory only: a new remote reads every blob once, a hash is dropped after 24 hours (damage that changes no stamp is still found daily), and `get`, `put` and `delete` always read the real bytes. `state.json` is unchanged because v0.6.1 refuses unknown keys (`deny_unknown_fields`); the cache is in a sidecar.
- Only layout paths sync (`vault.json`, `pages|snapshots|devices|relations|marks|attachments|blobs|pins/<id>.wa`); the
  rest is ignored. Builds 0.3.0 and older know neither `relations/` nor `marks/` and so ignore
  them (ADR 0018, 0019). Builds 0.6.1 and older ignore `pins/` too (ADR 0029).
- Two headers that both changed are merged by the sink; neither passphrase is dropped.
- A sink that answers `Conflict` leaves that path for a later round.
- A file one side cannot read or write (`RemoteEntry::unreadable`, `Io` naming it,
  `Unreadable`), or damaged on the remote (`Plan::Damaged`), is left alone, never taken as
  missing, and named once in `SyncReport::failed`; the others go on. Conflict files of a
  failed original wait and are never deleted; an error about the original, or about a copy
  being checked, fails only that path. Only an unreadable `vault.json` stops the round.
  `Versioned` names errors by vault path again, so a refused `v2/` file fails only itself;
  `Unreadable` carries the remote's `reason` for the log, never file contents.
- What cannot be guaranteed is listed in the architecture doc: keep that list honest.
- **Never believe a write's own revision** where the server compares first and writes later
  (WebDAV, ADR 0041): `WebDavRemote::put` answers what it reads back, or `Conflict`.
- `SyncState` is saved with `write_atomic` after every completed step.
- Errors carry paths and short reasons only, never bodies or tokens. Tokens are wiped on drop
  and print as `<redacted>`; `HttpResponse` debug shows sizes, not bodies.
- `Remote::list` names each path once. A listing cut short (a reset cursor) is an error or
  begins again, never a shorter listing.
- Tests never touch the network or a real Dropbox: `dropbox/fake.rs` answers in-process. What
  it imitates, and on what evidence: [the Dropbox remote](../../docs/architecture/dropbox.md).

## Tests

- `testkit::contract` runs the same checks on every remote (folder, gated folder, memory, Dropbox and WebDAV fakes).
- `folder/gated/revoked_tests.rs` (with `phone.rs`): access taken away as Android does it, at
  each point of a two-device round. `folder/shared_tests.rs`: sync-tool and crash leftovers,
  half files, names that differ by case, files put there while we write.
- `engine/model.rs` (with `model_world.rs`, `model_texts.rs`, `model_harm.rs`, `model_remote.rs`):
  three devices and one remote with real lineage, edited and purged copies, joins that set
  versions aside, through losses on either side, stale edits, backups, clones, edits with
  bad stamps, locked rounds, cuts, faults and wrong locations. No text of any
  place may be lost or leave the remote, unless a writer replaced it there and the replacement
  still exists. `watched_tests.rs`: a remote that notes every call, for quiet rounds, passphrase
  changes and copies that change while they are looked up. `race_tests.rs`, `order_tests.rs`: changes during remote calls, order of steps. Never add an excuse. More cases:
  `WA_MODEL_CASES=150000 cargo test -p wa-sync --release --locked --lib engine::model` (~1 h).
- `engine/model_race.rs`: the same with writers that race on a server that checks first and writes later; `model_race/limits.rs` pins what that can still cost. `model_race/half_written.rs`: a page or header cut in half on the remote (a half header stops every device: never let a remote write one).
- Other crates use `MemoryRemote` (`fail_next(Fault::…)`) to test their sync loop.

## Gate

```sh
cargo clippy -p wa-sync --all-targets --locked --no-deps -- -D warnings
cargo test -p wa-sync --locked
```
