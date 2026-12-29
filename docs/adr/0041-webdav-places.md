# ADR 0041: WebDAV places (Nextcloud, Koofr and others), and why not S3 yet

- **Status:** accepted (2026-12-29), backlog item WB-09. Extends [ADR 0005](0005-pluggable-remotes-dropbox-first.md).
- **Context:** Sync needs a Dropbox account or a folder tool. Writers who avoid Dropbox need another
  place, set up without technical knowledge, that never loses a version silently.
- **Decision:** a `WebDavRemote` in `wa-sync`. A place is **tested when it is connected** and refused
  if it overwrites blindly. A file is **uploaded beside its place, moved in, then read back**, because
  real servers check first and write later. S3 is left out. **No stored vault byte changes.**

## Services

"Measured": run on 2026-12-29 against the real server in a container. "Reported": somebody else's
measurement. The websites of Nextcloud, Koofr, Backblaze, Cloudflare, Amazon, Zotero and Cryptomator
could not be opened from here; what rests on them came through search summaries only.

| Service | Stale `If-Match`, second `If-None-Match: *` | An upload cut off halfway | Two writers at once | Free |
|---|---|---|---|---|
| Nextcloud 35.0.4 | refused, 412 (measured) | **destroys the old file** (measured: 900 bytes became 0) | **several told "saved" in 7 of 17 rounds** (8 writers within 0.15 s; measured) | own server or a host |
| Apache 2.4 `mod_dav` | refused, 412 (measured) | old file stays (measured) | in 2 of 18 rounds; creating, in 6 of 30 (measured) | own server |
| Koofr | right `If-Match` works, stale one **unknown** ([reported](https://github.com/Domingax/lekto/pull/134)) | unknown | unknown | 10 GB (search) |
| pCloud, kDrive | unknown | unknown | unknown | WebDAV on paid plans only (search) |
| Backblaze B2 (S3) | **501, not implemented** ([reported](https://github.com/wal-g/wal-g/issues/2874), several projects) | | | 10 GB |
| Cloudflare R2 (S3) | supported (search) | | one wins (search) | 10 GB; sources disagree whether a card is asked for |

Listing: Nextcloud and Apache answer `Depth: 1` whole, in one reply; Apache refuses `infinity` (403).
The ETag changed on every complete write, same bytes included; Apache's is weak (`W/`) in a download,
not in a listing, for the first second. Our largest file is about 16.5 MiB; a server's own limit shows
as 413 or 507. After wrong passwords Nextcloud delays an address, and blocks it after ten in half an
hour (its source).

## How a file is written

Nextcloud compares the ETag, then takes its lock; Apache compares it before the upload and writes
after. In 4 of the 17 rounds a losing writer was even given **the winner's ETag**: believing it, a
device would think the place holds its text and never look again. So a `put` is:

1. `PUT` to a temporary name of our own beside the file. A cut upload harms nothing.
2. `MOVE` it in: `Overwrite: F` to create, `If: <file> (["etag"])` to replace. Measured on both: a
   second create and a stale tag are refused (412). The race shrinks from the whole upload to an
   instant, but stays: two winners in 1 of 6 rounds on Nextcloud, none in 25 on Apache.
3. Download it. The answer is the ETag of that download, only if the bytes are ours; otherwise
   `Conflict`, and the next round merges. The upload's own ETag is never used.

The version that lost is still on the device that wrote it, and [lineage](0013-page-lineage.md) does
not let another replace it without a copy. `W/` is taken off every ETag. Left-over temporary files
of this device are removed. **A service that refuses `If`** (Koofr, reportedly) gets `PUT` with `If-Match`
instead, but only if the connect test shows that a cut upload leaves the old file whole.

On Nextcloud a `MOVE` removes the old file first: for an instant it is "not found" (2 of 96 reads), so
a missing `vault.json` is asked for again before the round stops. The old, encrypted file goes to
Nextcloud's trash, which empties itself.

**Evidence:** `engine/model_race.rs` runs random histories on a server that checks first and writes any
time later, with cuts and failed read-backs: 3,900 histories, 17,834 racing writes, every text and (format
3) every passphrase kept. Without step 3 it fails at once. What stays possible, pinned in `limits.rs`:

- **Text:** a write still under way on the server can land on top of a newer version that was sent and
  read back. That text is then only on its device, until the next round there sends it again. If the
  device is lost before, so is the text. "Forget this vault" therefore syncs once more first and, if
  that fails, counts the vault as not synced.
- **Passphrase, in a vault never re-keyed (format 2):** while two devices write `vault.json` at once, a
  new passphrase can be lost and a retired one come back. The 24 words open the vault.
- Two first re-keys crossing can leave one device needing to join again.

## The test when connecting

With small random files in our own folder, deleted afterwards: create twice, replace with a wrong and
a right tag, delete with a wrong one, in the way uploads will go; the tag must change; the listing
must show the exact names and tags. A failure refuses the place: "This service can overwrite a newer
version without telling. Writer Aid does not use it, to keep your text safe."

## Reading what the server says

- **A listing** is `PROPFIND` with `Depth: 1` on the folders `FolderRemote` lists: the root and other
  formats' headers, `v2/`, `v3/`, its generations and their layout folders. It counts only as a 207, complete
  XML to the closing tag, that names the folder itself. Else the round stops and nothing changes. 404
  is an empty folder; without `vault.json` the round stops as `Vanished`.
- A file missing from a listing is never deleted: at most it is created again, which a server that
  holds it refuses (412). A file listed without ETag is `Unreadable`.
- **Redirects are never followed**; a 3xx or a 200 login page is an error. Addresses in replies are
  only compared as paths inside our folder, never requested.
- **XML:** a `DOCTYPE` is refused, no entity but the five standard ones, replies capped at 32 MiB,
  depth at 32. Conflict files of sync tools are listed too, as elsewhere; other names are ignored.
- 412 and 423 are `Conflict`, 404 `NotFound`, 401 `Auth`, 429 and 5xx `Offline` (keeping `Retry-After`).
  403, 413 and 507 name **one file**, which waits while the others go on; "full" gets its own words.
- **After a 401 no round runs until the writer acts.** A retry each minute would get the whole home
  blocked by Nextcloud.

## Secrets

- Address, user name and app password are sealed together with the vault key in
  `local/secrets/webdav.bin`, as the Dropbox token is, and **carried through a re-key** like it; wiped
  when dropped, `<redacted>` in debug. `remote.json` holds only the kind and a salted fingerprint, the
  salt sealed. While joining, before the vault opens, they stay in memory only.
- Network errors become fixed words. Today's text can hold the server's name (certificates) or address.
- **HTTPS only**, on every system. `http://` is refused, and so is an address with a password in it.
- The password and the sign-in token go only to the origin the writer typed, never to one a server names.
- An app password opens **the whole account**, not one folder as with Dropbox: the threat model and the
  guide say so. Disconnecting from Nextcloud withdraws it.
- **Nextcloud at home:** needs a certificate from a public authority (Let's Encrypt, or Tailscale). A
  self-made one is refused with words that say so, not shown as "offline". The phone also
  needs an address that works outside the home network (Android 17). Trusting a certificate file can come later; there will be no "connect anyway".

## Dependencies

`quick-xml` 0.42 becomes a direct dependency of `wa-sync`. That exact version is in the lockfile
today (through `plist`), so no new code enters the build. `Http` gets one
method with a verb (GET, PUT, MOVE, DELETE, MKCOL, PROPFIND). S3 would need `hmac`, also in the lockfile.

## What the writer sees

One list, "Where to sync": **Dropbox, Nextcloud, Koofr, Other WebDAV, A folder** (desktop).

- **Nextcloud:** type the server's address, press Connect, press "Grant access" in the browser.
  Nextcloud then hands the app a password of its own ("login flow v2", 20 minutes, handed out once).
  Only the paths of the pages it names are used, on the address typed. A form for a user name and
  app password is the way round, and the server is asked for the folder, as an e-mail is not one.
- **Koofr:** e-mail and an app password, with the steps for making one. The address is filled in.
- **Other WebDAV:** address, user name, app password.
- The app makes a folder "Writer Aid" there. The first device creates, others join, as with Dropbox.
- **Moving** is a step of its own: a full round on the old place first, and it says so if anything could
  not come along. Then this device fills the new place and the others join it. The old place is not
  touched, and should be kept until every device has moved. One place at a time.

## Why not S3 yet

The free one, B2, cannot refuse a stale write, so the rule above excludes it. What is left asks a
writer for a bucket, a region and two keys, and perhaps a payment card. Koofr gives as much space
for an e-mail address. If somebody asks, R2 fits the same `Remote`; `docs/plan` keeps the item.

## Order

| Pull request | Holds | Size |
|---|---|---|
| 1 | `wa-sync`: remote, XML, connect test, fake server with races and cut uploads, model test. Not used yet | L |
| 2 | `wa-api`, `wa-app`: connect, seal, re-key, forget, stop after 401, moving between places | L |
| 3 | Screens, guide, README | M |
| 4 | Nextcloud sign-in through the browser | M |

**Tests:** the shared contract and two-device rounds against the fake; the same against real Nextcloud
and Apache containers by hand, not in CI. **Needs a real account:** a free Koofr account with an app
password, used by the writer in the app. If its stale `If-Match` is not refused, the app says so
and Koofr leaves the list and the README.

## Alternatives

- **`PUT` with `If-Match` alone:** simpler; measured to destroy files and lose track of versions.
- **WebDAV `LOCK`:** reported missing on a plain Nextcloud; a phone that dies keeps the lock.
- **Never overwrite, a new file for each version:** safe anywhere, but changes the vault format.
- **Accept unsafe servers with a warning:** a writer cannot judge it, and the loss is silent.
