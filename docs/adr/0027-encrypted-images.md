# ADR 0027: Encrypted images, as two record kinds and no format change

- **Status:** accepted (2026-12-22) for the whole images design (backlog A); built so far:
  record kinds 7 and 8, the sync, re-key, purge and import parts of milestones A and B (see the
  updates below). The feature stays off until milestone C. Still open: the screen that asks
  the writer to confirm lost images (milestone C) and the Dropbox version-history note in the
  user docs.
- **Context:** A writer wants pictures in a vault. An image is large (up to 8 MiB stored),
  is copied to every device, and must never be readable in the clear on disk or in the
  cloud. The vault format is pinned by [ADR 0014](0014-vault-format-2.md) and the change
  rules by the [format guide](../guides/change-the-vault-format.md). Adding a format
  (format 4) would need a full copy of every vault and a new re-key path.
- **Decision:**
  1. **Two new record kinds, not a new format.** Kind 7 is an image's metadata, in
     `attachments/<id>.wa`. Kind 8 is the image's bytes, in `blobs/<id>.wa`. Both use the
     unchanged envelope (`WAV2`, the same padding, the same key). A new kind byte is
     additive under the guide's table, so no format bump. Kind 9 holds map pins
     (ADR 0029). Details: [attachments](../architecture/attachments.md).
  2. **Blobs are write-once.** `write_new_object` creates a blob only if no file of that
     name exists. `Vault::write` refuses a blob with `WriteOnce`. An image is never
     replaced; a changed picture is a new blob with a new id.
  3. **Size caps, checked before a file is read or written.** A blob holds at most 16 MiB
     of content, metadata at most 64 KiB. Content over the cap is refused before sealing;
     a file longer than the largest envelope of its kind is refused before it is opened.
     The largest stored blob file is about 16.5 MiB, because Padmé padding adds up to 1/32
     at that size. Transport and download limits must use the largest valid envelope of the
     kind (about 16.5 MiB for a blob), not 16 MiB, so no valid blob is refused in transit. The 8 MiB limit on the cleaned picture is set by the image pipeline,
     not by the vault.
  4. **Kinds 7 and 8 are synced.** They are in `ObjectKind::SYNCED` and the sync folder
     list (`attachments/`, `blobs/`). A build older than this one (v0.6.1 and before) ignores
     both folders, so it never sees these images. A re-key copies blobs once, write-once;
     an image that cannot be opened stays in the old folder for the image check.
  5. **Old apps.** Built: a re-key carries kinds 7 and 8 into the new vault folder, never
     into `kept/` (`session/follow/images.rs`, `rekey/images.rs`); remove-old refuses while
     an image known here is missing from the new generation; the device check refuses the
     first image or pin while a listed device is below this release (`attachments/gate.rs`,
     PR 11b). The real v0.6.1 run is recorded in the updates below.
  6. **Purge: marker first, then empty the blob.** Built (PR 16, `attachments/purge.rs`). A
     purged image's metadata gets a `gone` marker first; only then is the blob emptied to an
     empty envelope that still opens. A blob without a marker is never "deleted": it is "not
     here yet" or "damaged". After a crash, the next unlock empties every blob whose marker
     still holds bytes.
  7. **No sweep of unreferenced blobs.** A blob may arrive by sync before its metadata, so
     a sweep could delete a good image. Unreferenced bytes cost space only.
  8. **Round order.** Built: within one sync round, every other file goes before blobs
     (`crates/sync/src/engine/objects.rs`), so a slow blob does not hold back pages.
  9. **Eager download.** Built through sync: every device downloads every image, because
     blobs are in the synced folders; there is no lazy fetch in v1. Known limit: about
     160 MiB on each device for 20 maps of 8 MiB (an estimate).
  10. **The way out when images are lost everywhere.** Built in part. Remove-old never
      deletes an image that is only in `kept/`. For an image lost everywhere or
      unreadable, the app lists it; the writer confirms the exact list, and
      `rekey.remove_old_confirmed` (`crates/api/src/rekey.rs`) removes the old folder once it is
      confirmed (`crates/app/src/rekey.rs`). The confirmation is stored in this device's
      `local/lost-images.json` (ids only, written atomically; `crates/app/src/rekey/images.rs`),
      never in the vault. The screen that asks the writer is milestone C (WB-63). An older
      folder whose images cannot be opened keeps the hard refusal: nothing there is removed.
- **Consequences:**
  - Before kinds 7 and 8 joined `ObjectKind::SYNCED` and the sync folder list, proof that the
    last released app skips `attachments/` and `blobs/` (the real v0.6.1 run) was a condition.
    That proof is done (see the update of 2026-12-22 below).
  - Format 2 and 3 readers are unchanged: the folder layout, `vault.json` and keys are the
    same. A kind 7 or 8 envelope has its own kind byte, so opening it as another kind fails
    (`Damaged`), as does opening it under another id.
  - Re-keying a vault with images needs about twice the storage while the new generation is
    staged (an estimate).
  - Dropbox version history can keep purged, encrypted bytes. Done: the user docs say so
    (`docs/guides/dropbox-setup.md`, Notes).
- **Not in the first PR** (later PRs are in the updates below): the picture pipeline, UI,
  import and read calls, purge, sync carry, the device check, the v0.6.1 run, and backups.
  Backups hold no images in v1 (owner's choice, open below).
- **Open for the owner:**
  - Images in plaintext backups: recommended not in v1, documented.
- **Tests (first PR):** a blob cannot open as another kind or another id; the cap at the
  exact limit and one byte over, on write and on read; write-once refuses a second write
  and a replacing write; the blob is never in the synced set; the vectors for kinds 7 and 8
  were checked once with a separate implementation (not in the repository). Golden fixtures and the existing vectors are
  unchanged.
- **Update (2026-12-22, PR 87 review):** catch-up runs from the stale import after a round, never
  from the unlock: blobs first, then metadata, each file on its own; a damaged new copy is set
  aside under `kept/` before the good one is written; failures are counted and retried, and the
  note stays while an image is pending (`stale-pages.done` records that the pages are carried).
  Remove-old first brings across what older folders hold, then refuses with a plain
  `NotCopied` for an image the new generation does not open (or the place does not hold), and
  lists only the lost ones for confirmation. A kept image is listed like any other. The shared
  listing is read only when an image is known. The race loser's images are sealed under the
  older key into its `kept/` (ADR 0026), so the winner carries them.
  Not yet done: a Dropbox-level test of remove-old, and a test of several missed re-keys
  through the real path (the chain is walked; remove-old brings across every older folder).
- **Update (2026-12-22, PR 88 review):** v0.6.1's own "Remove old folder" does not know
  images: it removes them from the old scope of the shared place. So every device must be
  updated before the first image is made; the device check of the next PR enforces it, and
  it is not in this PR.
  Sync and re-key now treat image blobs differently from pages. A blob that does not open
  is set aside under `kept/`, never written over; a blob that opens on one side and not on
  the other is kept as it opens. Two copies of one image that both open and differ are a
  clash, and the sync refuses to choose. Attachments are write-once: a gone copy on one
  side wins over a live copy on the other, and no copy of the live one is kept (`crates/sync/src/engine/merge.rs`,
  `crates/sync/src/engine/attachment_tests.rs`). A blob the place refuses does not stop a
  re-key: the new folder gets it, a later sync sends it, and remove-old waits (`NotCopied`)
  until the place takes it. An image that is lost everywhere is named in the start reply
  (`skipped_images`), not silently dropped.
  Accepted: two neighbouring blobs that always get a 5xx hold up the later ones in a round.
  Not here: showing waiting images on the sync screen, and the folder remote reading every
  blob each round.
- **Update (2026-12-22, PR 89 device check):** `crates/app/src/attachments/gate.rs` holds the
  device check: a listed device whose build is below `FIRST_IMAGE_BUILD` (`0.7.0`), or has no
  readable build, refuses the first image or pin unless the writer passes `anyway` once. No
  caller yet, so it was `#[expect(dead_code)]` on its module. PR 11b added the caller and
  that expectation is gone.
- **Update (2026-12-22, proof with the real v0.6.1):** tag v0.6.1 against this version, headless, synthetic vaults without demo devices, a shared FOLDER as the sync place.
  - a, b (on a vault with demo devices). v0.6.1 joins and syncs for 3 rounds: image files unchanged. v0.6.1 re-keys while the new app is away: it follows, 3 of 3 images open.
  - c. v0.6.1 "Remove old folder" before the new app followed: refused, a listed device is behind.
  - c2. The new app has followed, but its images haven't reached the new part of the place: v0.6.1's removal goes through. The new app opens 3 of 3 and uploads them again; a device that joined in between gets them then.
  - c3. The same with a device v0.6.1 doesn't have on its list: the images come back when that device returns.
  - d2. Both re-key offline and meet: one generation wins, 4 of 4 images are in it, the one made after the re-key included.
  - No image was lost. NOT driven: Dropbox. There v0.6.1 lists the old part recursively (`dropbox.rs` `list`, `rekey/old.rs`), so by its code its removal DELETES the image files of the old part, where the folder remote leaves them. An image is lost then only if no updated device holds it. This is why the device check comes before the first image.
  - The same run with the pin fixture `format-2-i` is in [ADR 0029](0029-maps-and-pins.md), "Older builds (0.6.1)".
  - A device's file is written after a text save only: a device that only imports images stays unlisted. The import must write it (next milestone). Fixed in PR 11b: the import writes it.

Pins follow a re-key by the same rule: see [ADR 0029](0029-maps-and-pins.md), section "Pins follow a re-key".
- **Update (milestone B, PR 16, purge):** decision 6 is built (`attachments/purge.rs`). A purge writes the marker, then
  empties the blob to an empty envelope that still opens; sync reads that as a removal, which replaces a live copy with no
  copy kept. Older generations and `kept/` keep their bytes until removed. Rules: [attachments](../architecture/attachments.md#purge-milestone-b-pr-16).
- **Update (milestone B, PR 11a, import and read):** `image.import`, `image.get` and `image.drop` are in
  `crates/app/src/attachments/` (`calls.rs`, `import.rs`, `read.rs`), behind the switch
  `story_maps::PICTURES_ON`, which is off, so no real vault can create a picture yet. The import
  counts one pending write per file (blob and record). `sha2` moved from dev-dependencies to dependencies of `wa-app` (already
  in the lock and in `wa-vault`; no new crate). Base64 is a 40-line encoder, not a new crate.
- **Update (milestone B, PR 11b, device check):** the first picture or pin of a vault asks first.
  "First" means the vault has no *live* picture record and no *live* pin record; a removed picture
  (a gone marker) does not count, so the next first picture asks again. `devices.old_builds` lists
  the other devices below `FIRST_IMAGE_BUILD` (this device is never listed), and `image.import`
  refuses with `OldDevices` until `anyway` is sent. The refusal writes nothing and keeps the picked
  token. `image.import` calls `attachments::first::admit(manager, anyway)` before it writes, and
  `pin.save` (PR 14) makes the same call. When the writer goes on with `anyway`, the vault id is
  remembered in this device's settings (`import_anyway`; the id only, never in the vault) as soon
  as that happens, also if the picture is then refused or the write fails. The same choice then
  passes for that vault on this device without asking again. A device listed while a picture is
  being cleaned does not stop the import: the check ran before the picture was taken, and the
  picture is kept. Once a picture or pin is in, nothing is asked again and nothing refuses: a
  device that joins later, that goes back to an older version, or that the writer went on with can
  change the passphrase without carrying pictures or pins. Its own "Remove old folder" then deletes
  the old ones from the place. What protects them is another updated device that has them. A
  failing settings write is logged and does not undo the import. The import writes this device's
  file as a text save does, so a device that only imports is listed. The override question is
  settled by the approved plan for milestone B.
