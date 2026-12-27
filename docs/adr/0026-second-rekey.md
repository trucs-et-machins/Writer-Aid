# ADR 0026: A second (and later) re-key, still format 3

- **Status:** accepted (2026-12-20), WB-37. Extends [ADR 0020](0020-passphrase-change-and-rekey.md)
  section 4, which re-keyed only from format 2.
- **Context:** ADR 0020 already gives each key generation a vault id of its own, its
  objects in `v3/<vault id>/`, and keeps every older key wrapped in the newest header
  (`previous_keys`). What was missing: where a later generation's header goes, what the
  switch is when `v3/vault.json` is already in use, and where a device keeps two `v3`
  generations. The library re-keyed format 3 already; only the place and the app did not.

## Decision: format 3, no format 4

No byte of a header, keyslot, envelope or key changes. Two things are new, both within
what format 3 already defined:

1. **A later generation keeps its header in its own folder:** `v3/<id>/vault.json`, next
   to its objects. The first generation keeps `v3/vault.json`, as before.
2. **The switch is a stub over the old generation's header**, the way `v2/` closed in part
   3: `{"format": 3, "moved": "v3/<new id>", "vault_id", "key_check"}` replaces it in one
   write, expecting the revision read (`Expect::Rev`). Of two racing re-keys one write
   wins; the loser re-reads, sees a stub naming another generation, drops its stage and
   follows the winner. Its unused folder stays (as the loser's of a first re-key did).

```mermaid
flowchart LR
    S2["v2/vault.json<br/>stub: moved v3"] --> H1["v3/vault.json<br/>stub: moved v3/B"]
    H1 --> H2["v3/B/vault.json<br/>header of B"]
    O1["v3/A/ objects"] -.- H1
    O2["v3/B/ objects"] -.- H2
```

A device finds the vault in use by following stubs from `v3/vault.json` (at most 64): a
header found at `v3/<id>/vault.json` must have vault id `<id>`. It follows only when that
header holds its own key (`follows`), proven at unlock by `open_previous`, as before.
A third re-key writes `v3/C/` and turns `v3/B/vault.json` into a stub; nothing else moves.

**Why not format 4:** a new format folder and new labels for every byte, so a full copy
and a new reader, to say what a stub already says. Format 3 headers are unchanged; only
the stub's `moved` value is wider, and only builds that understand it ever read it.

## Older builds (evidence, run 2026-12-20)

Builds 0.5.x parse any format 3 `vault.json` holding `moved` as a stub (`Moved`), so on
the first generation's header they stop before writing. Their real code (tag `v0.5.2`,
and `main` before this change, each in a temporary worktree, removed after) met a place
this build had re-keyed twice (folder remote, 213 files):

| Device | What it did |
|---|---|
| On the first generation (`v3/`) | Sync stopped: "…holds files of another version of the app. Nothing there was changed… update the app" |
| Still on format 2, the first re-key staged | Stopped with the same words (its code first drops that stale stage, in its own data folder) |
| New, joining | Refused: "this vault was re-keyed on another device…" |

The place stayed byte for byte the same, each round and the join. They never list
`v3/<id>/vault.json`.

## Devices: one slot per generation

The data folder keeps a generation per **slot**: `v2/`, `v3/` (the first format 3 one a
device used) and `v3/<id>/` (later ones), each with `vault/` and `local/`. `v3/local/active`
names the slot in use: empty for `v3/`, a vault id for `v3/<id>/` (builds 0.5.x read any
marker as `v3/`, which then holds the older generation they stop on). It is written last,
so a crash leaves the old slot in use. The journal and stage stay `v3/local/rekey*`.
The slot also tells where the header lives in the place: `v3/<id>/` syncs
`Scope::Later` (`v3/<id>/` alone, header included), `v3/` syncs `Scope::V3`. A header
alone cannot tell: fixture `format-3-a` holds a twice re-keyed header at `v3/vault.json`.

## What part 3 guaranteed, again

- **Lock others, resumable, Cancel:** unchanged; the journal sets `switching` before the
  stub write, and Cancel asks the place: a chain leading to the stage means switched.
- **Words, fingerprint:** new words confirmed (3 positions); the old slot's fingerprint
  slot is deleted and nothing is carried.
- **Stale devices:** a device several generations behind stages the newest header in its
  slot (dropping an older stage) and follows straight there: the newest header wraps every
  older key. Its unsent work, and work it synced into an old generation after the copy
  (catch-up), come back as conflict copies; `stale.json` chains through every older slot
  still owed, tagged per generation so copies never collide.
- **Two offline re-keys in one synced folder** (Syncthing, Dropbox desktop) can both
  switch in their own copy; the folder keeps one stub. A device on the other generation
  syncs only `v3/<id>/`, so before every round it also follows the chain from
  `v3/vault.json`: if that never reaches its vault it stops ("another device re-keyed this
  vault first"), stages the winner when the winner holds the key of an older generation
  kept here, and while open seals what it wrote again under that older key, so following
  brings it back as copies. `lost.json` lists the hash of each file set aside; it is checked
  after the unlock, before each round and at the lock, and what changed or failed since is
  set aside again. Until it matches every file, the new passphrase is refused with a request to
  unlock once with the old one (WB-70). A damaged file never holds that back. A slot with that note is never
  followed again unless the place itself ends on it, which removes the note. A stub there counts as kept only if its chain
  reaches the vault in use. The header of the copy a pending re-key moves in is never
  dropped, and a resume after the switch keeps what followers wrote there.
- **Forged header:** a forged stub or later header stops sync (anyone who can write the
  place can) and never the unlock: the passphrase that opens the copy here still does.
- **Remove the old folder:** removes every older generation, here and in the place, once
  every listed device writes in the vault in use. In the place only generations whose stub
  leads to the vault in use go, headers (stubs) kept; refused if a generation this device
  holds has no stub there. After each round, a lost or reverted stub is written again.

**Tests:** `app/src/tests/rekey/second.rs` (three devices, two re-keys in a row; a device
that missed both; catch-up), `second_safety.rs` (cut and resumed, cancel before and after
the switch, crash, the loser follows, forged); fixture `format-3-b` (the place after a
second re-key: both stubs, the first generation's objects, the second in `v3/<id>/`).
