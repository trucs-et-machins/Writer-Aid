# ADR 0031: Damaged files never stop a re-key; one kept passphrase; why a lock is asked

- **Status:** accepted (2026-12-26). Changes [ADR 0020](0020-passphrase-change-and-rekey.md)
  sections 2 to 5. Backlog: WB-72, WB-71, WB-69, WB-38, WB-39.

## 1. A damaged file is left out and named (WB-72)

One damaged page or pin stopped a re-key, so a writer whose passphrase was known to somebody
could not act until the file was repaired, which may be impossible. Pictures were already
skipped and counted. Now every kind is:

- **Written again from memory** (`session/rescue.rs`): what the open vault still holds of a
  damaged or missing file is saved again when a sync round meets it, before the re-key and
  before the removal of an old folder. It is the **same version, with the lineage it had**: a
  newer one of another device still wins, and an edit not sent yet is not lost.
- **Before the copy:** the last round takes a whole version from the place when there is one. A
  file damaged or refused in the place does not stop the re-key: this device's copy is staged,
  and goes to a new folder. A remote file that is no vault file at all gives way to a whole one
  this device has not sent, or is asked to send again before an old folder goes; its bytes are
  set aside. The re-key starts only after a round that ended well.
- **Left out:** what is still damaged or missing is not copied. The journal keeps its path
  (`left_out`; images: `skipped`), never a title, and the last step says how many pages,
  pictures, pins and other details stayed behind. A **disk error** still stops the re-key.
- **Another device still has it:** when that device follows, a record the vault in use does not
  hold is stored **as it is, under its own id**, not as a conflict copy, so links to it work. A
  missing file is no proof of a deletion ([ADR 0012](0012-missing-is-not-deleted.md)). A purged
  page keeps its marker, so it does not come back this way, unless the marker itself was the
  damaged file: then a device that never heard of the purge brings the page back.
- **Removing the old folder** (`rekey/text.rs`): every page, snapshot, device state,
  relationship and mark of an older folder must open in the vault in use, else it is saved from
  memory, else brought over from the newest older folder that opens it. What opened there was
  carried over before, so what comes back now can be an **older version**: it is listed, and
  nothing is touched before the writer confirms it. What opens nowhere is confirmed too, in the
  same list as pictures and pins. With a sync place the removal waits until the place holds
  each file that opens here as this device has it, and sends again one damaged there since.
- **Without a sync place**, what the old folder still owed is imported at the unlock of the new
  generation, as there is no round to wait for, and the removal does not wait for devices that
  can never follow: only this device's own copy goes. Before, that folder could never go.
- **This device's own state** (its "what happens next?" note) is carried by a follower too; one
  that lost to a newer note becomes a note page.

## 2. The purge queue moves too (WB-71)

`local/picture-purges.json` is added to that of the new slot, on the device that re-keys and on
each that follows. Nothing is purged while pages of the older generation are owed, as one may
name the picture; a picture owed and not here yet stays queued.

## 3. Keep only mine (WB-38)

More than one passphrase opens a vault after a recovery that rebuilt the header, or changes on
two devices at once. Settings then says so, and **Keep only mine** retires the others.

It is a change of passphrase **to the same one**: the kept passphrase gets a new slot and every
slot seen is retired. Only retiring the other slots would break the rule that a slot is retired
only by a change that adds a newer one: two devices each keeping their own at once would retire
each other's, the join would be empty, and nothing would open the vault. The writer types the
passphrase, so it is known to work. Format 2 has no retired slots: there the row points to the
passphrase change, which re-keys. It syncs first, so a passphrase another device retired
meanwhile is refused. As before, a device that synced only while locked still opens with a
retired passphrase until its next round while open (ADR 0020, section 2); the dialog says so.

## 4. A lock request says why (WB-39)

`lock_request` gains an optional `purpose` in the asking device's own file: `"passphrase"` when
the re-key asks, absent for just locking. Additive: older builds keep it in `extra` and lock all
the same. It is text, so a word a later version adds never makes the file unreadable here; an
unknown one is no reason. The real 0.6.1 code opened, joined, edited and re-keyed fixture
`format-2-j`, which has it. The other device says it in the message shown when it locks.
A request less than 10 minutes old is not sent again, so its reason stays.

## Consequences

- A newer version that only the place holds and this app cannot take (a newer app wrote it, or
  the round ran out of time) stays in the old folder without being counted. The device that wrote
  it brings it when it follows, and the old folder waits for every listed device.
- A re-key can end with pages left behind. That is said at once and again before the old folder
  goes; until then the damaged file stays where it was.
- Reading every file of the older folders before removing them takes seconds on a large vault, as
  does the check for damaged files before a re-key.
