# Attachments: encrypted images

Images are stored as two record kinds of the vault, decided in
[ADR 0027](../adr/0027-encrypted-images.md). They use the same envelope, key and folder rules as
every other object ([vault format](vault-format.md)). Code: `crates/vault`
(`envelope/size.rs`, `vault/blob.rs`). Read [the guide](../guides/change-the-vault-format.md) before
changing any of it.

## Kinds

| Kind byte | Kind | Folder | Holds | Written |
|---|---|---|---|---|
| 7 | `Attachment` | `attachments/` | An image's metadata: live `{state:"live", id, name, mime, width, height, bytes, sha256, created, extra}`, or marker `{state:"gone", id, deleted}` | Replaced by a newer version, except that a live copy beats a gone one on either side (sync merge). |
| 8 | `Blob` | `blobs/` | The cleaned image bytes, at most 16 MiB of content | Once only: `write_new_object`. Never replaced. |

- Both kinds are in `ObjectKind::SYNCED` (`crates/vault/src/envelope.rs`) and in the sync folders
  (`crates/sync/src/layout.rs`, `DIRS`). Kind 9 is for pins in `pins/` ([ADR 0029](../adr/0029-maps-and-pins.md)).
- Blob bytes are never read as text.

## The metadata record

`attachments/<id>.wa` holds one `AttachmentRecord` (`crates/domain/src/attachment.rs`):

- **Live:** `{state:"live", id, name, mime, width, height, bytes, sha256, created}` plus unknown
  keys in `extra`. Missing fields take their defaults, as older records were written.
- **Gone:** `{state:"gone", id, deleted}`. A removed picture; the marker wins over a live record.
- **Other:** a state this version does not know. It is read, shown by its name where it has one,
  and written back exactly as read. Nothing writes over it.

Limits, checked before a write: name 1 to 255 characters (`NAME_MAX`),
sides 1 to 4096 pixels, stored bytes 1 to 8 MiB, `image/jpeg` or `image/png`, SHA-256 in lower-case
hex. The store (`crates/app/src/attachments/store.rs`) writes a live record once, then at most a
gone marker; it never writes over a gone marker, a record of another state or a file that does not
read. Unlock reads only `attachments/`: a blob is never opened there.

`picture_state` (domain) gives the state of a picture from its record and the blob's file check:
a gone marker is removed; a live record with its blob file is here, without one not yet here; a
blob that an earlier open found unreadable is damaged while its file is there. Unlock never opens
a blob, so right after unlock a present blob reads as here until somebody opens it. `map.get`
checks the file name again, and `image.get` hands on what it found, so both say the same; a file
that is gone takes the damage mark with it, and one that comes back is judged afresh.

## Size caps

| Kind | Content cap | Largest file (envelope) |
|---|---|---|
| `Attachment` | 64 KiB | 61 + padded(64 KiB) + 16 |
| `Blob` | 16 MiB | 61 + padded(16 MiB) + 16, about 16.5 MiB |
| all others | unchanged (`MAX_PAYLOAD`, 64 MiB) | `MAX_ENVELOPE` |

- **On write:** content over the cap is refused with `TooLarge` before anything is sealed or
  written. A file is never created for it.
- **On read:** a file longer than its kind's largest envelope is refused with `Damaged`
  before it is opened. The read is bounded again while it runs.
- Padmé padding is part of the envelope, so the largest blob is 16 MiB plus 512 KiB on disk
  (padding is 1/32 at that size). Content is capped at 16 MiB, not the file.

## Write once

- `write_new_object(vault, kind, id, data)` creates the file only if no file of that name exists. Of
  several callers, in any process, exactly one succeeds (`fsx::write_new` locks the folder;
  Windows uses a hard link from a temp file). The loser gets `AlreadyExists` and the file stays.
- `Vault::write` refuses a write-once kind with `WriteOnce`. A changed picture is a new blob
  with a new id.
- Each blob's file name is its own random id. It is authenticated in the envelope: a blob copied
  under another id, or into another folder, fails to open with `Damaged`. Its kind byte is
  authenticated too, so bytes of a page or metadata cannot be opened as a blob.

## Format and old apps

- **No format bump.** The envelope, the magic `WAV2` (format 2) or `WAV3` (format 3), the keys
  and `vault.json` are unchanged. Two new kind bytes are additive under the guide. Format 4
  would need a full copy of every vault and a new re-key path, for no gain.
- **Old apps:** a release that does not list `attachments/` or `blobs/` never sees these files.
  The real v0.6.1 run that checks this (sync, re-key, remove-old) is recorded in
  [ADR 0027](../adr/0027-encrypted-images.md). It covered the folder remote only; v0.6.1 with
  Dropbox was not driven (same ADR).

## Import and read (milestone B, PR 11a)

- **Import** (`image.import`): the picked bytes leave the session under their token; cleaning
  (`images::ingest`) runs with no session lock held; then, under the lock and only if the same
  vault is still open, the blob is written (write-once, a new random id), then the record. A
  failure between the two leaves no record, so the picture reads as *not here yet*. A blob
  without a record is never swept (ADR 0027).
- **Token:** used up by a success, a refusal, a storage failure and `image.drop`; a lock drops
  it; a new pick replaces it. An unknown token answers `TokenGone`.
- **Name:** the record gets the placeholder name `Picture` (the domain requires a name); the
  file name is never kept.
- **Pending:** an import counts one write per file (the blob and the record) until a sync round takes each one off; a file written before a failure still counts. An image the place refuses leaves that count and shows as pending apart from it, also after a restart ([sync](sync.md)): it never holds up a re-key.
- **Read** (`image.get`): the state comes from the record and the blob file; the bytes are
  refused before they are read when the record is over 8 MiB, and leave only when their length
  and SHA-256 match the record. Base64 text and the `mime` go to the UI; the session lock is not
  held while hashing and encoding.
- **Switch:** `story_maps::PICTURES_ON` is on since milestone C. Were it off, `image.import` would
  answer `Unsupported` before any write.
- **Device check** (PR 11b): the first picture or pin (no live picture or pin in the vault) asks
  first. `devices.old_builds` lists the other devices below `FIRST_IMAGE_BUILD`
  (`crates/app/src/attachments/gate.rs`), and `image.import` refuses with `OldDevices` until
  `anyway` is sent. The choice is kept per vault id in this device's settings (`import_anyway`),
  never in the vault.
- **Device file:** a successful import writes this device's state file, so a device that only
  imports is listed (`crates/app/src/attachments/calls.rs`).

## Purge (milestone B, PR 16)

- **When:** the writer purges a page (`page.purge`: the maps it takes, trashed ones below it too),
  replaces or removes a map's picture, or discards an import that no map came to use
  (`image.discard`, behind the switch). Only a picture no page of the vault names is released.
  Trash alone never purges, and a failed purge never undoes the call (`session/picture_purge.rs`).
- **Uses:** every page that names the picture counts: trashed maps and conflict copies included.
  Snapshots do not count: a restore copies the text, not the picture (`calls/history.rs`).
  Nothing is purged while any file of the vault cannot be read, since it may be an unreadable page.
- **Import not used** (WB-74): held in the queue's file; if no map took it, it waits from the next unlock.
- **Queue:** released pictures wait in `local/picture-purges.json` of the slot (ids only, written
  atomically; `attachments/queue.rs`). Without sync they are purged at once, and retried at unlock.
  With sync they are purged only after a successful round that began after they were queued and
  left no file but blobs skipped or failed, with the uses counted again; so a map of another device
  that arrives in that round keeps its picture. A purge that fails stays queued for the next round
  or call. A damaged queue file is read as empty. The queue moves to a new slot at a
  re-key ([ADR 0031](../adr/0031-damaged-files-and-kept-passphrase.md)); disconnecting sync empties it: what waited then stays, and costs only space. The marker and the emptying count as pending
  writes, so they sync soon.
- **Order:** the gone marker is written first (`attachments/purge.rs`), then the blob is emptied:
  overwritten with an empty envelope that still opens, so sync reads it as a removal. Only the
  marker means "deleted"; a blob without one is never taken as removed. The marker is handed to the
  open session as soon as it is written, so the picture reads `removed` even if emptying fails. A
  crash between the steps is finished at the next unlock (blobs are read only for gone markers).
- **Only a held live record is purged.** A picture whose record this device does not hold is left
  alone, so a record that arrives later is not removed unseen.
- **Sync:** an emptied blob is `Gone` for the merge, and a removal replaces a live copy in either
  direction without a kept copy (`sync/engine/merge.rs`, `sync/keep/image.rs`). Two emptied copies
  of one image are the same image, so they are never uploaded again.
- **An emptied blob waits for its marker.** A downloaded emptied blob is installed only when this
  vault holds the picture's record as a gone marker (`sync/keep/image.rs`, `check`). Until then
  it is skipped, not failed: a live copy keeps serving, and a device with neither file shows the
  picture as not here yet. Waiting uploads nothing, and the next background round tries again.
- **Across a re-key:** a gone marker crosses without its blob, also over a live record in the
  new generation, whose blob is then emptied (`session/follow/images/gone.rs`). Remove-old asks
  the place only for the marker of such a picture.
- **What stays on disk:** the purge touches only the blob of the vault folder that is open. Older
  generations, and copies set aside under `kept/`, keep their encrypted bytes until their folder is
  removed. Dropbox version history can keep older encrypted bytes; the user docs say so ([Dropbox setup](../guides/dropbox-setup.md), Notes).

## Tests

- A blob cannot open as another kind or another id; a page cannot open as a blob.
- Write-once: a second `write_new_object` is refused and the first bytes stay; a plain `write` is refused.
- Caps: the exact limit and one byte over, on write (16 MiB and 64 KiB) and on read (the file).
- Vectors for kinds 7 and 8 in [vault test vectors](vault-test-vectors.md), checked against a
  second implementation (`crates/vault/vectors/`); the method is in that document.
