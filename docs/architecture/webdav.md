# The WebDAV remote

`WebDavRemote` ([`webdav.rs`](../../crates/sync/src/webdav.rs)) keeps a vault in the folder
"Writer Aid" of a WebDAV account over HTTPS: Nextcloud, Koofr or another service. What a round does
with it: [sync](sync.md). Why it is built like this, with the measurements:
[ADR 0041](../adr/0041-webdav-places.md). Setup: [guide](../guides/webdav-setup.md).

## Parts

| File | What lives there |
|---|---|
| `place.rs`, `account.rs` | `Address` (https only, read as typed), `Account` (wiped, never shown) |
| `client.rs` | Requests of one account: signed, capped, paced (`dropbox/pace.rs`), none after a 401 |
| `list.rs`, `xml.rs` | Folder by folder, `Depth: 1`; strict reading of a `multistatus` |
| `write.rs` | Upload to `tmp/`, move in under a condition, read back |
| `check.rs` | The connect test, answering how files must be written (`Writing`) |
| `nextcloud.rs` | Browser sign-in (login flow v2); withdrawing an app password |
| `fake.rs`, `fake/` | The fake server; `real_tests.rs`: the same against a real one, by hand |

## Requests and replies

| Reply | Becomes |
|---|---|
| 404, 410 | `NotFound`; a folder: empty; a missing "Writer Aid": `Vanished`, never made again |
| 409, 412, 423 | `Conflict` |
| 401 | `Auth`, and nothing more is sent: servers block an address that keeps trying |
| 403, 413 | `Unreadable`: that file waits, the others go on |
| 507 | `Full`: the same, and `SyncReport::full` |
| 429, 5xx but 501, network | `Offline`; a 429's `Retry-After` is kept. About one file while the place itself still answers: `Unreadable` |
| redirect, web page, unknown status | `Protocol`; never followed |
| certificate not from a known public authority | `Certificate` |
| a download without a tag | `Unreadable` |

**The revision** is the `ETag` of a download without quotes and `W/`. A write answers the one it
reads back, only if the bytes are its own; else `Conflict`. The tag in a write's reply is never used.

**A listing counts** only as a 207 with complete XML that names the folder itself. A header seen
before and now missing is looked for again after a second, as a server replacing it takes the old
one away first.

**`tmp/`** holds uploads on their way, named after the device. What a cut session left is removed
by the same device's next one.

## Two writers at once

Servers compare first and write later. If both are told "saved", one version is gone from the place
but not from the device that wrote it: its next round finds a version not built on its own and keeps
both ([lineage](../adr/0013-page-lineage.md)). `engine/model_race.rs` tests this over random histories;
what it cannot save is pinned in `model_race/limits.rs` and named in the ADR.

## In the app

- `sync/webdav.rs` connects: address, connect test, header checks, seal, first round. The account is
  sealed in `local/secrets/webdav.bin`; `remote.json` has only the kind and a salted fingerprint.
- `SyncProblem::SignIn` pauses the background rounds until the writer syncs or connects again.
- `sync/nextcloud.rs`: the server tells the app password once. It is asked for only while it can be
  kept, stays with the sign-in until the place is connected (sealed at a lock), and is withdrawn on
  Cancel, on disconnecting and when another replaces it. Not if the vault is locked then, the server
  is out of reach, the vault is forgotten or the app closes in between: the guide says how to remove it.
- A re-key carries the sealed account over; connecting or disconnecting deletes it in every slot.
- Forgetting the vault runs a round first; if that fails, the vault counts as not synced.

## The fake server

[`fake.rs`](../../crates/sync/src/webdav/fake.rs) answers in-process. It was compared with Nextcloud
35.0.4 and Apache 2.4 `mod_dav` in containers on 2026-12-29 with 840 random requests. Koofr
(`Style::NoIf`) is only as others reported it. The app's tests include the same file.

Against a real server on this machine, with made-up files only:

```sh
docker run -d --name nc -p 127.0.0.1:8081:80 -e SQLITE_DATABASE=nc \
  -e NEXTCLOUD_ADMIN_USER=writer -e NEXTCLOUD_ADMIN_PASSWORD=synthetic-pass-1 nextcloud
WA_WEBDAV="127.0.0.1:8081 /remote.php/webdav writer synthetic-pass-1" \
  cargo test -p wa-sync --lib webdav::real -- --ignored --nocapture --test-threads 1
```

The browser sign-in has such a test too (`browser_sign_in`): it prints a page to open and grant.

## Known limits

- **A server at home, from the phone:** Android 17 keeps apps from addresses of the home network
  unless they ask for a permission. Writer Aid does not ask, so the phone needs an address that
  works from outside too.
- An app password opens the whole account, not only this folder.
- Old encrypted versions stay in the service's trash until it empties it.
