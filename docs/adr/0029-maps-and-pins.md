# ADR 0029: Maps are pages, pins are records of their own

- **Status:** accepted (2026-12-22), for milestone B (story maps), PR 10
- **Context:** A writer wants a picture (a map) with pages placed on it. Pins inside the map
  page would make two devices adding pins write one file and lose one set of edits. Pins as
  records of their own add without clashing, and reuse the relationship rules
  ([ADR 0018](0018-relationship-records.md)).
- **Decision:**
  - A map is a page of kind `map` (its own builtin key, behaviour `note`). Its picture is
    `PageMeta.map: { image?: <image id> }`, an optional key written only on map pages. A
    page without it serializes exactly as before. Replacing the picture keeps the pins.
  - A pin is a record in `pins/<id>.wa`, envelope kind 9:
    `{"state": "live", id, map, page, x, y, label?, conflict?, of?, created, updated}` plus
    unknown keys. `of` names the pin a conflict copy was made from. `x` and `y` are integers in 0..=10 000, a fraction of the picture's width
    and height. `label` is at most 80 characters, and is omitted when empty. `conflict` is
    written only when true.
  - Removal writes `{"state": "gone", id, deleted}` plus unknown keys, never a deletion
    ([ADR 0012](0012-missing-is-not-deleted.md)).
  - Any other `state` is a record of a newer version: it is read as unreadable, kept byte for
    byte, and never written over.
  - `pins/` joins the synced folders and `ObjectKind::SYNCED` (kind 9), after the picture
    folders of [ADR 0027](0027-encrypted-images.md). Records are read at unlock like
    relationships; a file whose id does not match its name cannot be opened (the envelope
    binds the id), so it is skipped and counted.
  - Reading accepts `x` and `y` up to 65 535 (a `u16`). A larger value is a record this
    version cannot read: a newer record, kept byte for byte and counted as unreadable.
  - Reading accepts any label length the file cap allows. Only a new save refuses a label
    over 80 characters (`LABEL_MAX`) or a position over 10 000 (`POSITION_MAX`,
    `crates/workspace/src/pins/rules.rs`), so a record from elsewhere is never dropped.
  - Cap: one pin file holds at most 64 KiB of content, the cap of attachment metadata
    (kind 7, `ATTACHMENT_CONTENT_MAX`). The vault refuses a longer write before it is
    sealed, and refuses a longer file before it is read.
  - Limit: 200 pins per map (`PINS_PER_MAP_MAX`), checked when a new pin is saved or a pin is
    moved into the map (`crates/workspace/src/pins/rules.rs`). After a merge the count may
    exceed 200; every pin is kept.
  - Conflicts (rules in `crates/app/src/sync/keep/pin.rs`): two devices move the same pin, and each keeps a copy flagged
    `conflict`; a pin moved on one device while the other removed it unseen survives as a
    `conflict` copy; a removal made after seeing the move wins. A copy's id derives from the
    losing version, so every device makes the same copy and rounds settle. A version that
    says the same edit (map, page, x, y, label) as the winner adds no copy. A removed or saved
    copy was dealt with: the same losing version makes none again, and an untouched copy that
    loses against that removal or save adds none.
- A version set aside in `local/conflicts/` is imported at the next unlock or round: a live
  pin the held one does not cover becomes a copy, and the set-aside file goes. A version set
  aside that nothing holds is stored as it was, with its lineage, so it stops blocking
  Remove-old; a removal decides a version it saw whichever file is read first. A version set
  aside against a damaged or newer file stays set aside and that file is not replaced.
- **Kind and group (WB-66):** every page of kind `map` is a story map. The app creates no template
  for `map`, and Maps is a built-in wiki group, listed even when empty.
- **Calls and the screen:** the `pin.*` and `map.*` calls exist (`crates/api/src/pins.rs`,
  `crates/api/src/maps.rs`). The map and pin screens are milestone C. While the switch
  `story_maps::PICTURES_ON` is off (`crates/app/src/story_maps.rs`), `pin.save` is refused
  before any write.
- **Older builds (0.6.1):** it lists five folders and ignores `pins/`, so a pin is invisible
  to it. A map page shows as an empty note under its bare key `map`. It does not copy pins
  when it re-keys, and its cleanup removes what it listed in the old folders. Proof, run
  headless on the code with synthetic copies of `format-2-h` and `format-2-i`: v0.6.1 opened
  both copies, changed none of the 39 vault files in each, listed every page that is not in
  the trash except the story calendar page (no list shows it, by design) and the hidden
  dictionary page, where the vault has one (`is_hidden_kind`, `crates/domain/src/kind.rs`),
  and showed the map as a note-like group of its own. The first picture or pin asks
  about devices below 0.7.0 first (PR 11b, [ADR 0027](0027-encrypted-images.md)).
- **Consequences:**
  - Two devices adding pins never clash. Moving one pin on both devices gives a copy flagged
    `conflict` (built in PR 109).
  - An unlock reads one more folder of small files: at 200 pins a map is 200 files of about
    4 KiB, inside the object budget (ADR 0004).
  - Plain-text backups hold pins since PR 106: `writer-aid-pins.json`, with format 2
    (`crates/domain/src/export/pins.rs`). A backup with pins is format 2, which only 0.7 or
    later can import. Pictures are not in backups yet; they are counted as left out. While the
    switch is off an import leaves the pins out and says so. An import adds up to 1 000 pins a
    map (a merge may leave more than the 200 a save allows), and asks about older devices before
    the first ones, as `pin.save` does.
- **Alternatives:** pins inside the map's text (one file, one clash per edit, shown as raw
  text by 0.6.1); maps as records outside the page tree (no trash, snapshots, search or
  export for free).

## Rules for saving, removing and sweeping (PR 12)

- A save or removal reaches memory only after the store accepted the write.
- A save takes the draft the writer started from (map, page, x, y, label) as `base`; a held pin that differs answers `Conflict`, and so does a removal. A save clears `conflict` and `of`.
- Trash hides a pin without writing. A purge of its page or map marks it, except a `conflict`
  copy of a purged page. A purged map takes its copies too: there is no map to show them on.
- The sweep marks only pins whose page or map has a purge marker; one that has not arrived yet stays.

## Purge of a picture (PR 16)

- A picture is purged only when no page of the vault names it, trashed maps and conflict copies
  included, and no vault file is unreadable (a page this build cannot read may name it). Snapshots
  are not counted: a restore copies no picture. The rules and the order are in
  [attachments](../architecture/attachments.md#purge-milestone-b-pr-16).
- **A map not yet synced here.** With sync configured, a released picture is purged only after a
  later round brought every page, and the uses are counted again, so another device's map that was
  uploaded by then keeps it ([attachments](../architecture/attachments.md#purge-milestone-b-pr-16)).
  A map another device has not uploaded yet still cannot be seen: the purge is not undone, the
  marker and emptied blob sync everywhere, and that map shows the picture as `removed` when it
  arrives. The bytes cannot be recovered from this vault, and nothing is swept. This remaining
  loss is accepted for v1 and open for the owner: a stricter rule would keep every picture until
  every device agrees, which needs the sweep that ADR 0027 rules out.
- A removal that arrives before its marker waits on the other devices: an emptied blob is taken
  only once the picture's gone marker is here, so no device holds a live record over an emptied
  file ([attachments](../architecture/attachments.md#purge-milestone-b-pr-16)).

## Pins follow a re-key (10b)

- Catch-up: after a re-key, every pin file of an older generation that the new one does not
  hold is sealed again into the new vault folder, from where sync uploads it. Live pins,
  markers and records this build cannot read are all carried as they are. Records keep their
  lineage because the plaintext is copied unchanged. A pin the new folder already holds is
  never overwritten, whatever its content. Pins set aside in an older `kept/` are carried
  the same way. Counting and retry are those of pictures ([ADR 0027](0027-encrypted-images.md)).
  The pins a follow carries are shown in the open workspace at once, as a sync round shows
  them (PR 110, `crates/app/src/session/follow/pins.rs`).
- A generation that lost a rival re-key (ADR 0026): its pins, and those set aside in its
  `kept/`, are sealed under the older key into that key's `kept/`, so the winner carries them.
- Remove-old: the survey covers pins as it covers pictures. It refuses while a pin of an older
  folder, or set aside in an older or this `kept/`, is in neither the new generation nor
  confirmed. A marker is not a pin to keep. A pin lost everywhere takes the existing
  confirm path, listed by id only, never with a label.
  A losing pin set aside in this generation can make the first call refuse with "sync must work": its round imports the pin, removes no old folder, and the next call after one sync goes through.
- Place check: a pin file of an older scope that the new generation of the place lacks
  refuses removal of that scope, as an image does.
- Limits of this record: a pin set aside in this device's own `kept/` stays there only when
  this app cannot read it (a newer state or record, or damage), or when the held file it was
  set aside against is damaged or newer. Such a pin is not held, and Remove-old refuses while
  it is neither in the new generation nor confirmed, as the rule above says. Every other
  set-aside pin is imported: a live pin becomes a conflict copy unless the held pin covers it,
  and a removal drops the live pin it did not see into a copy as above.

