# ADR 0033: Splitting and merging scenes

- **Status:** accepted (2026-12-27), for backlog item WB-06
- **Context:** Structural revision means cutting a scene in two and joining two scenes. Both
  change several files, any of which another device may be editing, and the app can stop
  between any two writes. The app had no screen for the trash then, so a page in it was out of
  the writer's reach once the Undo of a message was gone ([ADR 0036](0036-trash-screen.md) adds one).
- **Decision:** three calls, `scene.split`, `scene.merge` and `scene.undo`, made only of
  records that already exist. No stored format changes; older builds see ordinary edits.

## Order of writes

1. Snapshots. 2. The new page, or the longer one. 3. What follows the text: marks, pins,
relationships, links. 4. Only then the page that gets shorter, or goes to the trash.

Stopped anywhere, text is there twice, never gone. Sync sends new files before changed ones,
so another device gets the second half before the first shrinks. In a merge both pages are
changed files: another device may for one round see the added text only in its snapshot. An
edit made elsewhere at the same time is settled as any page conflict, with a copy. When a
write fails, what was written is taken back as far as the store allows.

## What goes where

| | Split at the cursor | Merge with the next page |
|---|---|---|
| Text | After the cursor: new page right below. Blank space at the cut goes | Added after a blank line. An open `%%` is closed first, or it would hide it |
| Title | "Title (2)", the first free number | The first page's |
| Synopsis, aliases | Stay with the first | Joined (synopses on two lines) |
| Status | Same | The less finished of the two |
| Tags | Same | Joined |
| Sheet, story date | Same | The first page's; blanks filled from the second. `differing` says one was dropped |
| Comments, `TK` | In the text, so they move with it | The same |
| Marks, setups, payoffs | Follow their passage; one across the cut keeps its first part | Follow their passage; `pays_off` names marks, so it holds |
| Detached marks | Stay with the first | Move, still detached unless the merged text holds that very passage |
| Pins, relationships | Stay with the first | Name the merged page; one between the two pages stays with the trashed one |
| `[[links]]` | Stay with the first | Lead to the merged page and read as before, also from pages in the trash. `[[Title]]` only if no other page answers to it; never in conflict copies |
| Snapshots | "Before splitting", on the first | "Before merging", and the second page's text and details, both on the merged page. The second page's older snapshots stay with it in the trash |

**Refused, changing nothing** (`SceneRefusal`): a cursor inside a comment or link, or with
nothing on one side; text that is no longer what the writer saw; pages under either page; a
page that is no longer the next one under the same parent, or of another kind; conflict copies.

## Undo

- The last split or merge can be taken back until the vault locks. The changes are kept in
  memory with the version before and after, and undone last first: the same safe order.
- It is refused, whole, if one of its pages says something else now, or something new names
  the page it would trash (a mark, pin, relationship, snapshot or link). A page's place in the
  binder does not count. An edited page that only had a link changed keeps its edit.
- After a lock, the snapshots are the way back.

## Also decided

- **A text save to a page in the trash brings the page back** (`page.save_text`). Someone was
  still writing on it, perhaps on a device that had not heard of the merge. The words were
  saved before too, but where nobody would find them.
- The interface saves pending text first and does nothing if that fails; nothing can be typed
  until the page on screen shows the result.
- **Cut text** (WB-04, the darlings jar): nothing here deletes text, so nothing has to be kept.

- **Known limits:** labels taken from a title lose `[`, `]` and `|`, which links cannot hold.
  Emphasis cut in the middle (`*one | two*`) leaves its symbols apart. Unknown keys of the
  second page stay on the page in the trash.
- **Alternatives:** a "merged into" key on the second page, resolved when read (a stored change
  every reader must know, and old builds would show dead links); its title as an alias of the
  first (would change what `[[Title]]` and name mentions reach); an undo stored in the vault (a
  second history beside snapshots); merging across chapters (move the scene first).
