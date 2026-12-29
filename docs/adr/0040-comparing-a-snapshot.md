# ADR 0040: Seeing what changed since a snapshot

- **Status:** accepted (2026-12-28), backlog item WB-79.
- **Context:** A snapshot could be taken and restored whole, but not looked at: the only way to
  know what a revision did to a scene was to remember it. The writer asked to "see what changed
  in a scene, shown for an author rather than a developer".
- **Decision:** a screen (`/page/:id/compare/:snapshot`) that shows one page of prose, and lets one
  paragraph be put back as it was. The comparison is a pure function of two texts in `wa-domain`, without a
  new crate in the build. **Nothing stored or synced changes.**

## What the writer sees

- Whole paragraphs in reading order. Words that went are struck through, words that came are
  underlined, and each changed paragraph has a line at its side; colour only helps. No line
  numbers, no plus or minus, no columns.
- **A moved paragraph is said to have moved**, at both places, and shown once, where it is now.
  A paragraph split in two, or two joined, stays one passage with "¶ split" or "¶ joined" in it.
- Unchanged stretches fold but for one paragraph beside each change.
- A sentence sums it up ("3 paragraphs changed, 1 added · 42 words shorter"). Two buttons go from
  change to change, on from where the reader has scrolled to.
- Two menus choose the versions: any snapshot, to the page now or to a newer snapshot.
- Title, and whether synopsis, status or sheet differ, are said in a line. Only text is compared.

## What counts as a change

A passage is a line with text, as in [ADR 0035](0035-combining-two-versions.md); a closed
`%%comment%%` over several lines is one passage. It is compared by **what it shows**:

| In the text | In the comparison |
|---|---|
| `*…*`, `**…**`, `~~…~~`, size tags | The look. Another look is a change of those words |
| `[[links]]` | The words shown; a name that became a link did not change |
| `#`, `>`, `-` | The kind of passage: "Now a heading, was plain text" |
| Straight or curly quotes, « », `...` or `…`; a space of another kind, or one more or less beside a mark; an accent typed apart | The same. A line says in how many paragraphs only these differ, not where |
| A link that shows the same words and leads elsewhere | The same, and not said |

1. Passages of three words or more that read the same are matched in order (longest common
   list). Shorter lines and scene breaks only fill what is left between, and never "move".
2. The rest that reads the same elsewhere has moved.
3. Between two matched passages, the others are paired by the words they share: 45 of 100, or 80
   of 100 of the shorter one in much the same order, so that a paragraph that grew is still
   itself. One may be split in up to eight, or joined from as many.
4. A long passage that shares 70 of 100 words with one elsewhere moved and was changed.
5. Inside a pair, words are matched the same way; up to three common words between two bigger
   changes join them, or the text would read as confetti.

## Speed

The matching has a fixed ceiling (`align::Budget`, `pairs::WORK`). Above it, stretches are cut in
halves, or only what stands exactly once is matched: changes get coarser, never wrong. 20,000 words
took, in a release build on this container, 0.02 s lightly edited and 0.1 to 0.2 s at worst
(everything rewritten; one word a line; one single paragraph). No phone was measured. It runs in
the backend, not in the interface, which then draws the text in parts.

## Putting a paragraph back as it was

- Offered for a removed passage (it goes in where it is shown), a reworded one (it gets its old
  words, Markdown included) and an added one ("Take this out": its lines go, with the blank
  lines beside them down to the longer of the two runs). Not between two snapshots, nor for a
  page in the trash.
- **A moved paragraph has no button** unless its words changed too: all of it is still in the
  page, and moving it is a cut and paste in the editor.
- It is **an ordinary text save** (`page.save_text`): lineage, words of the day and the darlings jar
  ([ADR 0037](0037-darlings-jar.md)) work as for typing. So **a new wording it replaces is mostly
  not in the jar**, which keeps only more than 40 words in a row: Undo has it, while the screen is
  open. A writer who wants to be sure takes a snapshot first.
- The writer's request carries a name (`seen`) of the two texts and how they were paired. If the
  page is not that any more, nothing is written and the new comparison is shown.
- Undo puts the text from before back, only if the page still holds what that step left. Each
  one can be undone, newest first, while these two versions are on screen. **No snapshot is taken**: snapshots sync and are never
  deleted, and a review would leave dozens.
- **"Added" means no old passage was recognised.** In a very large, wholly reshuffled text
  (2,000 paragraphs, half reworded), edited ones can show as added. Taking one out removes it
  from the page; the old wording stays in the snapshot.
- Not offered where it could change what the text after it is: a passage with an open `%%`, with
  any comment while another is open in the page, or with a code fence. The screen does not say
  why there is no button.

## Rejected

- **A diff crate.** They compare lines or words, and know nothing of moves, splits or Markdown;
  most of the code would stay, plus a dependency to vet.
- **Two columns:** not on a phone, and it makes the reader do the comparing.
- **Comparing in the editor:** decorations over text that is not there need a second document in
  it, and a stray key would change the page.

## For WB-05

`wa_domain::compare(old, new, shown)` knows nothing of snapshots, and gives each passage's bytes in
both texts. Settling two versions would still need its own rules: which side is chosen, and that no
passage is lost (ADR 0035, section 4).
