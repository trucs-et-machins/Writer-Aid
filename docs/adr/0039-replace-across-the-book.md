# ADR 0039: Replacing words across the book

- **Status:** accepted (2026-12-28), for backlog item WB-78
- **Context:** Renaming a character or fixing a term means changing many pages at once, any of
  which may be open, edited on another device, or half-way through a sync.
- **Decision:** three calls, `replace.find`, `replace.run` and `replace.undo`, made only of
  records that already exist (pages, snapshots, marks). No stored format changes; older builds
  see ordinary edits. The rules for words are pure functions in `wa_domain::replace`.

## The writer decides on each place

`replace.find` changes nothing: it lists every place in its sentence, by page, with what will
stand there. All start ticked but the doubtful ones: a part of a compound or another name
(`Vane-Tempest`, `O’Neill`), a common word when a name was typed (`iris` for `Iris`), a title
that `[[Title]]` links lead to, words that already stand inside the new ones (`Iris` of `Iris
Vane`). After a replacement nothing is ticked, nor is a page that changed since it was shown. At most 5,000 places; past that it says so.

| Question | Rule |
|---|---|
| Whole words (default) | `Iris’s`, `d’Iris`, `*Iris*` count, the ending and the elision stay outside; `Irises`, and `Don` in `Don’t`, do not. "Parts of words" is a choice |
| Capitals | Any capitals match, and the found ones are kept: `LAMP` → `LANTERN`. With "Same capitals", only exact ones, and nothing is adapted |
| Apostrophes, spaces | Straight and curly match each other, so do plain, non-breaking and several spaces. Never across lines |
| Accents | Count: `Eloise` is not `Éloïse`. Stored whole or in two characters is the same |
| New words | Taken as typed, spaces at the ends left out. No patterns. Empty removes the old words |
| `d’Iris` → `d’Maeve`, `Iris’ coat` → `Maeve’ coat` | Not corrected: marked "Check", and counted above the list |

## What changes and what stays

| | |
|---|---|
| Text, comments | Changed; a place in a comment says so |
| `[[links]]` | Only the words shown. `[[@id\|Iris]]` → `[[@id\|Maeve]]`; `[[Iris]]` → `[[@id\|Maeve]]`, or `[[Iris\|Maeve]]` if it leads to no page or to several. The target never changes, so no link breaks. A link left with nothing to show goes whole. `[[@id]]` shows its page's title and follows a rename |
| Titles | Of manuscript pages: changed. Of wiki pages and notes: never, nor any page's other names. That is renaming the page, which exists: the screen names those pages and opens them |
| Synopses, text fields of sheets, also what they become at a story date ([ADR 0038](0038-facts-by-story-date.md)) | Changed. Choices, numbers, linked pages, tags: never |
| Marks, setups, payoffs | Follow their passage onto the new words (as in [ADR 0033](0033-split-and-merge-scenes.md)). Their notes and labels stay |
| `TK` | Plain text like the rest: it can be replaced |
| Markdown, size tags, addresses | `*` and `#` are text; size tags, `%%`, brackets, web and mail addresses are never matched |
| Relationships, pins, inbox, trash, templates, calendar, dictionary, conflict copies | Never. Conflict copies holding the words are counted on the screen |

New words with `[`, `]`, `|`, `%%` or a line break are refused. A page where the result would
still open, close or break a comment, link or size tag (`%` next to `%`) is skipped.

## Never losing text

- The interface saves what waits first, and does nothing if that fails; the editor takes no
  typing until the reply is there. Forms do, and their saves merge field by field as always.
- Each listed page carries `seen`, a name for its exact text and details. If the page says
  anything else when the replacement comes, it is **skipped and named**, never written. Only its
  place in the binder, its status and its tags do not matter: they are kept as they are now.
- Each page is on its own: a snapshot "Before replacing …", then one write of text and details
  together through the ordinary page write (with its lineage), then its marks.
- **Stopped part-way** (the app is killed, the disk is full): every page is whole, old or new,
  and a new one has its snapshot. A page that cannot be saved is skipped and named, the others go
  on. The other marks still follow when one cannot; the
  reply says so.
- **Lock and sync** cannot come in between: a call holds the session until it is answered. A
  sync cut short brings some pages now and the others later. An edit made elsewhere at the same
  time is settled as any conflict, with a copy.
- Words added this way do not count as written today, and nothing goes to the darlings jar.

## Taking it back

- **Undo**, until the next replacement or the lock: every page that still says what the
  replacement left is put back with its marks, also those made since, where it is now. A page
  where anything else changed, even its status, is left as it is and named. What cannot be saved
  does not stop the rest; the same undo can be asked again for it.
- **Later**, the snapshot of each page. Restoring one does not move marks back: one on a
  replaced word is detached, or sits on another place with the same words.

- **Known limits:** words with formatting inside (`Iris *Vane*`) or partly in a link are not
  found as one phrase. The screen follows the app's language, English. Elisions are not
  corrected. Two accents on one letter only match in the same order. A removed word leaves the
  spaces around it. A mark over a passage near the longest length (4,000 bytes) may detach.
- **Alternatives:** a replacement record that other devices replay (a stored change, and it would
  touch pages the writer never looked at); all pages or none (one page edited elsewhere would
  block a whole book); correcting `d’` and `le` (needs to know French words; a wrong guess is
  worse than a mark); sending each page's whole text back as its base (the same check, a book's
  size twice).
