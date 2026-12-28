# ADR 0037: The darlings jar

- **Status:** proposed (2026-12-28), backlog item WB-04. Nothing is built. The writer decides section 2
  (where), section 4 (the 90 days) and when to build.
- **Context:** Cutting is easier when nothing is lost. When a long passage leaves a page, the app keeps
  it for a while, without asking. The backlog proposed synced monthly logs, one per device.
- **Decision:**
  1. A cut is noticed **when a page is saved**, not in the editor. Typing costs nothing more.
  2. The jar stays **on the device where the cut was made**. The vault and sync do not change.
  3. A cut leaves after 90 days on which the app was opened. Kept as a note, it stays for good.

## 1. What counts as a cut

`page.save_text` carries the new text and `base`, the text it was typed over (`calls/pages.rs`,
`save_body`). The editor sends it 400 ms after a pause, every 2 s at most (`instance.ts`). Comparing the
two is enough:

- Skip what both texts share at the start and the end. If 40 words or fewer are gone, stop.
- **If nothing came in**, all that is gone is the cut, word for word.
- Else mark each gone word that still stands in the page inside the same five words in a row. A stretch
  over 40 words (`count_words`) is a cut if more than half of it is unmarked; marked gaps of up to 20
  words stay inside it, so a repeated phrase does not split a passage.
- A passage still whole in a **live page** (not trashed, not a conflict copy) is no cut: it moved.

| What the writer does | Result |
|---|---|
| Deletes or cuts a selection | A cut |
| Holds or taps Backspace | One cut, growing: while saves only remove at one spot, they are compared with the text before the first. Typing a word between starts anew |
| Pastes over a selection | The old text is a cut; not if the paste is a light revision of it |
| Undoes it | Before the save: never a cut. After: it leaves the jar |
| Moves it by cut and paste, in the page or to another | In the jar until the paste is saved, then it leaves |
| Find and replace | Not a cut, unless about every fourth word or more changes |
| Rewrites sentence by sentence | Not a cut: snapshots are for that |

**Order:** the cut is written first, then the page. **One rule takes a cut out again:** its whole text
stands in a live page, and only after that page is stored. A failed save sent again reuses its cut. A
page purged elsewhere saves into a new page (`pages/rescue.rs`): noticed there too.

**Not covered:** `%%comments%%` do not count as words; sheet fields and synopses; whole pages (the
trash); split, merge and restore (they take snapshots); text that came and went between two saves; two
short Backspace runs with typing or a lock between; cuts on a device with an older app.

**Measured** with a throwaway prototype (release build, this container; not kept): it gave the results
above for selection, move, paste, replace and Backspace. In 5,000 words a typing save costs 0.02 ms, one
with a cut 2 ms at most; searching 150,000 words, only then, 0.5 ms. A phone is slower: measure there in
step 1.

**Rejected: a listener in the editor.** It sees every step, so it needs its own rules for undo, moves
and Backspace, a timer, and a message that can be lost.

**A lock right after a cut:** cut and page are written in one call. If that call never comes, the page
on disk still holds the passage. Text the lock left in the save queue is saved after the next unlock,
with its `base`, and noticed then. If the jar cannot be written, the page is saved anyway and the app
says so once.

## 2. Where cuts are kept

| | A. This device only | B. Synced | C. Compare snapshots |
|---|---|---|---|
| Finds every cut | yes | yes | no: only the writer, a freeze, restore, split, merge or import makes one |
| On the other device, or after a lost one | no | yes, once synced | yes, once synced |
| Emptying | deletes the files | leaves markers for good | needs snapshots deleted |
| Vault format | unchanged | a new kind and folder, for good | unchanged |

**Recommended: A.** B has two shapes. **Monthly logs** (the backlog): one writer per file, so nobody
prunes a lost phone's log, and each cut or undo uploads the month again. **One file per cut** is better:
any device may put a marker, as for snapshots ([ADR 0016](0016-snapshot-tombstones.md)). Both still
cost:

- Files are never deleted ([ADR 0012](0012-missing-is-not-deleted.md)): at least 4 KiB stays per cut or
  month, and Dropbox keeps earlier versions for a while.
- An older app never lists the folder, but its **re-key copies only the kinds it knows**
  (`vault/rekey.rs`, `copy_all`): the cuts would stay behind.

A cut wanted elsewhere is kept as a note, which syncs. A can become B later; a stored kind can never be
taken back.

**How A is stored:** `local/cuts/<id>.cut`, one file per cut, sealed with `Vault::seal` as the Dropbox
sign-in is. It holds `what: "cut"`, id, page, the page's title then, text, up to 32 characters each
side, offset, time, day of the jar, `extra`. `local/` never syncs ([ADR 0014](0014-vault-format-2.md),
[0030](0030-sealed-inbox.md)), so there is no lineage ([ADR 0013](0013-page-lineage.md)), marker or
golden fixture. An unreadable file is kept and counted.

- **New passphrase, or recovery:** the vault key stays, nothing to do.
- **Re-key:** cuts are sealed again for the new key, then the old file goes: at each unlock from older
  slots, and before "Remove the old folder". **If this device's re-key lost** ([ADR
  0026](0026-second-rekey.md)), the winner cannot open them: they move to the older slot both share
  wherever `stash_open` runs (unlock, lock, before a refused round), and the device does not follow
  while one waits, as `refuse_stranded` does for captures.
- **Older app on this device:** ignores the folder. If it removes a re-key's old folder, cuts still
  waiting there are lost.
- **Forget this device, uninstall, a lost device:** the jar goes; the forget dialog says how many.

## 3. The screen

```text
 Phone                             Desktop
┌─────────────────────────────┐   ┌──────────────────────────────────────────────────┐
│ ‹  Trash                  ⋮ │   │  Trash    [ Pages | Cuts ]          Empty cuts…  │
│    [ Pages | Cuts ]         │   │  Long cuts made on this device, kept 90 days.    │
│ Made here, kept 90 days.    │   │ ┌ Today ───────────────┐ ┌ The Ferry · 212 words │
│ Today                       │   │ │ The Ferry            │ │ Chapter 3 · today 9:12│
│  The Ferry · 212 words      │   │ │ The gulls had gone…  │ │ The gulls had gone by │
│  The gulls had gone by the… │   │ ├ Last week ───────────┤ │ the time Mara came    │
│ Last week                   │   │ │ Harbour, night       │ │ down to the quay…     │
│  Harbour, night · 64 words  │   │ │ She never liked the… │ │                       │
│  She never liked the…       │   │ │ 64 words · 5 days    │ │ [Put back] [Copy]     │
│  5 days left                │   │ │ left                 │ │ [Keep as a note]  ⋮   │
└─────────────────────────────┘   └──────────────────────────────────────────────────┘
```

- **The scene's name** is its title now, and its chapter. In the trash: "The Ferry (in the trash)".
  Purged: the title it had. The page menu has "Cuts from this page".
- **Put back** only inserts, never replaces. It opens the scene and looks for the characters that stood
  on both sides, or on one, if they occur once. The passage goes in there, selected; Undo works.
- **If that place is gone or doubtful:** the scene opens and a bar says "This part has changed. [Put at
  the end] [Copy]". A page in the trash or purged offers Copy and Keep as a note.
- **⋮** has "Delete now". Search and the plain-text backup leave cuts out.
- **Beside the trash (WB-76, ADR 0036):** yes, two tabs of one screen, as both answer "where did it
  go?". They stay separate inside: pages sync and wait for the writer, cuts do neither. Each tab says
  its rule. If one is ready first, it ships without the tabs.

## 4. The 90 days

- **Who prunes:** each device, its own jar only, after an unlock and once a day while open.
- **Which clock:** the jar counts days itself. `local/cuts/days.json` (sealed) lists the dates (UTC) it
  has seen; a new one adds one day, however far the date jumped. A phone that wakes up in 2031 loses one
  day, not the jar, and a date seen before adds none. If the file is lost or damaged, it starts from the
  newest cut's day.
- So it means 90 days **on which the app was opened**: after a long break everything is still there.
- **Last week:** "5 days left"; no message interrupts. **For good:** "Keep as a note" makes an ordinary
  page, so the cut leaves the jar (section 1).

## 5. Privacy

- Settings › Writing: **Keep long cuts**, per device, on by default. Turning it off keeps nothing new,
  and asks whether to empty the jar too. The first cut ever shows one message with a link.
- **Empty cuts…** asks once, then deletes the files, in every re-key folder.
- Cuts are encrypted, open only with the vault, and stay out of logs. Deleting a file does not wipe the
  disk: its encrypted bytes can remain. The passage can also still be in a snapshot, or in Dropbox's
  earlier versions of the page: emptying the jar does not reach those.
- **Purging a page keeps its cuts** until they expire: delete them in the tab. Number, sizes and times
  of the files are visible on the device, as for captures.

## 6. Build plan and tests

| # | Pull request | Size |
|---|---|---|
| 1 | Notice, keep, count days, prune, move at a re-key. Switched off in code | M |
| 2 | The tab, put back (one new editor call: insert at an offset), setting, empty. Switched on | M |

- **Notice:** each row of section 1; accents; 40 and 41 words; a repeated phrase; a failed save.
  Property: a passage over 40 words removed in one save is in a live page or in the jar.
- **Keep:** a stop between the cut and the page; a full disk; a lock during a cut; no plaintext in any
  file (canary words); after each test the vault folder holds only the files it holds today.
- **Days:** forward by years, back, flipping; a lost counter; the 90th and 91st day.
- **Re-key:** own, followed, lost, then the old folder removed; a stop at each step; an unreadable cut.
  All old golden fixtures pass unchanged.
- **Put back:** same place, moved, twice, gone, trashed, purged; text not saved yet is not lost.
- **By hand, on the test day:** a phone: cut, lock at once, unlock, put back; save time.
