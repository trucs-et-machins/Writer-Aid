# ADR 0035: Settling two versions of a page

- **Status:** proposed (2026-12-27), backlog item WB-05. The direction is approved; building
  waits until there are other users, or until conflicts start to happen. Nothing is built.
- **Context:** A page edited on two devices is kept twice, one version as a page tagged `conflict`,
  and the writer compares them by eye. The backlog asked for a merge by paragraph.
- **Decision:** the app **prepares** the combined page and the writer accepts it. Sync does not
  change: it still keeps both versions, and never combines (section 7 says why).
  1. A **settle screen** shows one page of prose. Only real clashes ask a question.
  2. The common older text, kept on the device, lets the app choose most passages beforehand.
  3. A second way, off by default: a page without a clash opens already combined.

## 1. What the writer sees

Finished prose, not a diff: no red and green, no plus and minus, no columns. A quiet mark in the
margin says where a passage came from. Words that differ show only on request.

```text
 Phone                             Desktop
┌─────────────────────────────┐   ┌──────────────────────────────────────────────┐
│ ‹  The Ferry       Use page │   │ ‹  The Ferry       2 questions      Use page │
│   Mara counted the lamps    │   │              Mara counted the lamps along    │
│   along the quay.           │   │              the quay.                       │
│ ▏ The ferry was late, and   │   │ other device ▏ The ferry was late, and       │
│ ▏ nobody said why.          │   │  Tue evening ▏ nobody said why.              │
│ ┌ Two versions ───────────┐ │   │ ┌ Two versions of this passage ────────────┐ │
│ │ She bought one ticket.  │ │   │ │ She bought one ticket.       [Keep this] │ │
│ │ [Keep this]             │ │   │ │ She bought two tickets, one  [Keep this] │ │
│ │ She bought two tickets, │ │   │ │ for a man who was dead.      [Keep both] │ │
│ │ one for a dead man.     │ │   │ └──────────────────────────────────────────┘ │
│ │ [Keep this] [Keep both] │ │   │ ┌ Only on this device ─────────────────────┐ │
│ └─────────────────────────┘ │   │ │ A gull screamed.      [Keep] [Leave out] │ │
└─────────────────────────────┘   └──────────────────────────────────────────────┘
```

- **Use page** saves; going back changes nothing. Details that differ are asked above the text.
- **Undo** snapshots the page, puts it back as it was and takes the copy out of the trash.
- A version does not say which device wrote it. The margin names a device only when the vault
  has exactly two; its time is known only with the record of section 3.
- A clean page can still read badly: Tom became Tim here, a new paragraph from elsewhere says
  Tom. The marks point at what to read again.

## 2. Rules that keep the text safe

The settle step is **one backend call** under the session lock. It gets the two versions shown
and the result, and:

1. refuses unless page and copy still hold exactly what was shown, details included, and no save
   for either waits in the queue; the screen then loads again;
2. takes a snapshot of the page **and one of the copy, both under the page**, so rejected text
   stays in its history even if the copy is purged;
3. deletes the older text of this conflict (section 3);
4. writes text and details of the page in **one** write; the suffix "(conflict copy)" and the tag
   `conflict` never reach it;
5. moves the copy alone to the trash. Pages the writer put under it move under the page.

A stop after any step loses nothing: the copy is still there, to be compared again.

**A missing passage is always a question.** The app never leaves one out on its own, however
sure it seems. A wrong older text makes new text look deleted: a review reproduced that with a
save by a writer who had not seen the synced version, and with a reply lost after an upload.

**Lineage ([ADR 0013](0013-page-lineage.md)) stays as it is.** The result has one parent, the page
the writer had open and changed. The other version is protected by its copy, which counts in the
trash too. A device still holding that version makes the copy again if it was purged.

**Two devices settle the same conflict at once:** two edits of one page, so again a conflict. The
copy trashed twice also comes back as a second, live copy (read in `keep.rs`, not reproduced). Fix
it in step 1: versions that differ only in trash state and times need no copy.

## 3. The common older text

An encrypted, device-local copy, taken at the first edit after a sync. It is ciphertext of the same
vault, only of pages edited since. Rejected: snapshots (rarely there, nothing proves their age),
the remote's version history (wider Dropbox access, not offline, not in folder places), the page
file itself (every page twice, lost by older apps), memory (gone at every lock).

- `local/forks/<page id>.wa` is the file as it was before the first edit built on it. A save that
  has not seen the page (`put_unrelated`) deletes it instead. When sync agrees on some bytes: if
  the file still holds them, the fork goes, else those bytes become the fork.
- **When sync keeps a copy**, and only then, both real stamps are at hand; the copy's own stamp
  is new and proves nothing. If both versions are built on the fork, and no dot the two share is
  newer than it, a sealed record `local/conflicts-older/<copy id>` is written: page id, hashes of
  both versions, the other's time, the older text. Else, or if a stamp holds 100 dots (the cut
  makes the proof wrong: reproduced), there is none. It serves that one conflict and no other.
- Both go at a purge of the page (which makes no fork), at a re-key and when the vault is
  forgotten; the record also when its copy is settled or gone. Other devices do not have it.
- **Finding the page of a copy:** copies store no link. The record has it; without one the
  screen suggests a page by title and kind, and the writer confirms. Do not add a key to the
  copy: `is_copy_of` in older apps would fail and make another copy.

## 4. Which passages are chosen beforehand

A unit is a line with text and the empty lines after it. A table, a fenced block and a
`%%comment%%` over several lines are one unit each. List items, headings and scene breaks are units.

| Case, with the older text | The screen |
|---|---|
| Changed, added, split or joined on one side, an unchanged unit between it and the other's changes | chosen, with a margin mark |
| Same change on both sides | shown once |
| Same or neighbouring unit changed on both sides; both wrote on at the end | question, with Both in either order |
| Moved on one side, changed on the other | question: the old place may be left out, the new one is kept |
| Left out on one side | question, set to Keep |
| Unclosed `%%` or fence on a side | no prepared page: it could hide the rest; two whole versions |

- Without the older text every difference is a question, set to Keep where only one side has it.
- A check apart from the diff: no unit occurs in the result less often than in the version that
  has it least. (Each side removing another of two equal lines left none: reproduced.)
- **Details:** changed on one side is chosen, on both is a question. Tags and other names: all of
  both. Comments and TK are text. A move in the binder is not shown: a copy does not keep its
  old place. Marks, relationships and pins are files of their own and find the text again.
- **As today, no settle screen:** templates, calendar, maps, the dictionary, pages of different
  kinds, a purged original, rescued pages and notes tagged `conflict`.

## 5. The second way: "Combine when I open the page"

**Opening a page is not enough for ADR 0013**, which asks for a version a writer *had open and
changed*. So opening only **shows** the prepared page, with "Combined from two devices · See what
changed · Use page · Separate". It is saved by Use page or by the first real edit; leaving stores
nothing. It applies only with a record of section 3 and no question at all. To solve first:

- Today's `SaveQueue` would save the shown text at every screen change, hide or lock, with no edit
  (reproduced). It needs a state "shown, not the writer's yet".
- The first edit may be a comma, by someone who read nothing else. That meets the rule, as for
  any synced page, and both originals stay in the history. This is why it is off by default.

## 6. Steps and tests

| # | Pull request, each useful alone | Size |
|---|---|---|
| 1 | Settle call and screen, comparing two versions; no copy for a trash-only difference | L |
| 2 | Older text, the record, passages chosen beforehand | L |
| 3 | The second way, off by default | M |

No step changes the format, a stamp or what is synced. Steps 2 and 3 wait until step 1 feels slow.

- **Step 1:** a stop after each part; page, copy or details changed since shown; a waiting save;
  pages under the copy; two devices settling at once; the copy purged later; undo.
- **Step 2:** properties, with repeated lines: every unit of either version is in the result, in a
  question, or marked as reworded; sides swapped give the same page. The stale save, the lost
  reply and 100 dots as named tests. No fork outlives a purge, a re-key or its conflict.
- **Step 3:** open, hide, lock and leave store nothing; one edit stores once, with one parent.

## 7. Rejected: sync combines by itself

It needs a stamp that claims both versions; ADR 0013 forbids claiming one that *lost*. A throwaway
prototype in the real engine lost nothing in 24 000 random runs of the loss model, which caught two
unsound variants at once. But that model has no repeated lines, no old text put back and no 100
sessions, and a review broke the rule with exactly those. It could be mended, but a mistake there
loses text nobody was shown, to save one tap. A CRDT (every keystroke stored) needs a new format.
