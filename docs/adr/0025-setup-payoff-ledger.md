# ADR 0025: Setups and payoffs, as reading marks of two new kinds

- **Status:** accepted (2026-12-19), for backlog item WB-46
- **Context:** The writer tracks story promises (Chekhov's guns): a passage marked as a
  **setup** with a short label, later a passage marked as its **payoff**. A ledger lists
  what is paid off and where ("Ch. 2 → Ch. 5"), what is still open, and payoffs whose
  setup is gone. Promises are about passages, like reading marks ([ADR 0019](0019-reading-marks.md)),
  and must never touch the prose.
- **Decision:**
  - Two new `MarkKind` variants, `setup` and `payoff`, in the existing mark records
    (`marks/<id>.wa`, envelope kind 6). A setup's `note` is its label (required, at most
    120 bytes). A payoff carries one new optional key, `pays_off`: the id of its setup mark.
    Nothing else is new: same anchor, lineage, markers, sweep and conflict rules.
  - **One writer per file:** paying off a setup writes only the payoff's own file. The setup
    never lists its payoffs, so its file never changes for that, and two devices paying off
    the same setup at once write two different files: no conflict. "Paid off" is derived in
    RAM (a live setup named by a live payoff on a page outside the trash), never stored.
  - **Two devices editing one mark** settle as any mark ([ADR 0019](0019-reading-marks.md)):
    the version not built on the other is kept as another mark flagged `conflict`, with
    the same kind, label and `pays_off`. A kept setup shows as a second setup marked "Kept
    from a sync conflict" (payoffs keep naming the original); a kept payoff pays off the
    same setup twice. Nothing is merged and nothing is lost; the writer deletes the extra.
  - **Orphans** are derived too: a payoff whose setup is deleted (marker), purged with its
    page, in the trash, or was never imported. Nothing is rewritten when a setup goes.
  - Story kinds stay apart from reading kinds: `mark.edit` refuses to turn one into the
    other, so a file written by an older build never becomes a story mark by an edit.
    The revision queue lists reading kinds only; the ledger lists story kinds.
  - The plain-text backup writes `pays_off` in `writer-aid-marks.json` (additive to format 1,
    [ADR 0015](0015-plaintext-backup-format.md)); an import maps it to the setup's new id,
    or drops it (an orphan) when the setup was not imported. Fixtures: vault `format-2-g`,
    backup `export-1-c`.
  - **Continuity:** an open setup whose page sits in the last fifth of the manuscript order
    (binder pages, `place × 5 ≥ count × 4`) is a `check`: little story is left to pay it
    off. Earlier open setups are not findings (drafts are full of them): the ledger lists
    them. Each orphan payoff is an `info`.
- **Older builds (0.5.2 and before):** an additive change; no new format ([ADR 0014](0014-vault-format-2.md),
  the guide's "new enum variant" row). 0.5.2 parses a mark file through `load::parse`: an
  unknown `kind` fails, so the record is `Read::Newer`. It is counted in "files from a newer
  version", never shown, never written over (`VaultStore` writes only files it holds), its
  sweep cannot see it, and its first download is carried as opaque bytes (a losing version
  it cannot read is stashed encrypted in `local/conflicts/`, never dropped). Once an
  updated device edits or deletes that setup or payoff, 0.5.2 holds two versions it cannot
  read and its sync plan waits on that path: it keeps its older copy, skips the path every
  round, and its count of writes waiting to sync can stay up. Nothing is lost: the remote
  keeps the newest version, and an updated device settles the path by lineage (ADR 0014:
  where both sides differ, that path waits for an update). A marker of a deleted setup
  has no kind, so 0.5.2 reads it as any marker. Evidence:
  - `crates/app/src/tests/golden/older.rs` freezes 0.5.2's mark types (copied from tag
    `v0.5.2`) and shows, on fixture `format-2-g`, that each setup and payoff is refused and
    every other mark reads and writes back exactly.
  - The real code of tag `v0.5.2` (commit `d54cff5`), run outside the repo against
    `format-2-g`: one device recovered it with the words (4 files counted), edited a page,
    linked an in-memory Dropbox stand-in and synced; a second device joined; it trashed and
    purged the four pages holding setups and payoffs, edited another, and both synced three
    times, one after a lock. Every setup and payoff file stayed byte for byte on both
    devices and on the remote. Importing backup fixture `export-1-c` (16 marks, 7 of them
    setups and payoffs), it brought in every page and the 9 reading marks, and named the
    marks file once: "some marks could not be read".
  - So a device on 0.5.2 neither fails nor loses promises; it does not show them, and
    marks it purges are swept by an updated device later. Update every device.
- **No plaintext:** labels, notes and quotes live only inside encrypted mark files and in
  RAM. Continuity keys are `setup:<mark id>` and `payoff:<mark id>`; errors carry fixed words.
- **Alternatives:** a ledger file per device (needs every device's file to agree on
  deletions); a list of payoffs in the setup's record (two writers per file, a conflict on
  every concurrent payoff); setups as `kind: "idea"` plus an extra key, readable by 0.5.2
  (changes what an old key means: a new format by the guide).
