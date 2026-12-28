# ADR 0036: The trash screen

- **Status:** accepted (2026-12-28), for backlog item WB-76
- **Context:** Pages have gone to the trash since the first version, but no screen listed them:
  once the Undo message was gone, a page was out of reach, and so were its snapshots
  ([ADR 0033](0033-split-and-merge-scenes.md)). Deleting for good (`page.purge`) existed with
  no way to ask for it. Losing text is the worst thing this screen could do.
- **Decision:** a list (`/trash`), a reading screen (`/trash/:id`), and four calls that only
  show or undo what `page.restore` and `page.purge` already do. **Nothing stored changes**: the
  time a page was trashed was always stored, and says which pages were trashed together.

## The list

- Pages trashed together are one entry: the top one, "with 5 pages below it". A page trashed at
  another time is its own entry, even inside a trashed chapter. **Every trashed page is an entry
  or counted in one**, whatever sync left (a missing parent, a cycle), so none is out of reach.
  The one exception is the hidden spelling dictionary.
- Reading shows everything written, as plain text: text with comments and symbols, synopsis,
  sheet, story date, a calendar's months, a template's fields, and the notes on its marks,
  relationships and pins. Not shown: a map's picture, and keys only a newer version knows.
  There is no editor, because a text save to a trashed page restores it (ADR 0033).

## Restoring

- It brings back the page and those below it trashed at the same moment.
- If the page above is in the trash or gone, the page keeps its place under it and stands on its
  own at the end of the binder, with its own pages below it. The message says so. Restoring the
  page above puts it back inside.
- Undo puts back exactly the pages that came back, with the time they had. It is not
  `page.trash`, which would also take pages that were live before, or were added since.

- Because of that, trashing a book leaves alone a page that already stands on its own (its
  chapter is in the trash): it is not in the book any more. Before, it went along unseen.

## Deleting for good

- Only `page.purge` deletes. It takes every trashed page below, also those trashed at another
  time: the question counts them, and the snapshots.
- **A deletion takes only what the writer saw.** Each entry has a `seen` value, made from the
  whole of every page the deletion would take, its snapshots, marks, relationships and pins. `page.purge` compares
  it under the same lock as the deletion. If sync brought an edit, a restore, another page,
  snapshot or note while the question was open, it answers `Conflict` and nothing is deleted.
- The only template of a kind is refused while any other page has that kind: a sheet without its
  template cannot be shown.
- "Delete all" is one `page.purge` per outermost entry. Closing the question stops it before the
  next page. Whatever stops it, what is left is still in the trash. No timer ever empties it.

## What two devices do

| Here | Meanwhile elsewhere | Result |
|---|---|---|
| Deleted | Restored or edited, not synced yet | The deletion holds; that version comes back as a conflict copy (ADR 0012, 0013). Its snapshots, and a map's picture, are deleted |
| Deleted | Nothing | Deleted there too |
| Question open | Restored or edited, synced | Refused; the list shows the page as it is now |

- **Known limits**, all when one device deletes a page while another, not synced yet, restores
  it: its snapshots go, and its marks, pins, relationships and picture can (its text is always
  kept); a chapter and its scenes come back as separate
  copies, the scenes on their own in the binder; a restore already undone there counts as a
  change too, so the pages come back as copies.
- **Alternatives:** opening trashed pages in the editor, read-only (one slip of a flag restores
  or changes them); emptying after 30 days (silent loss on a device left in a drawer);
  restoring parents too (brings back what nobody asked for); a deletion call of its own (two
  ways to delete, and pictures, marks and pins to forget in one of them).
