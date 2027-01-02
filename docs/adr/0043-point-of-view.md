# ADR 0043: The point of view of a scene

- **Status:** proposed (2027-01-02), backlog item WB-87. Waits for the writer's answers.
- **Context:** The writer wants to note whose eyes a scene uses, and to see each character's share
  of the words. It must be possible to turn off, and it must not intrude.
- **Decision:** the point of view is a **sheet value of the scene**, under the key `pov`. Scenes can
  hold sheet values since 0.1; their template has no fields, so no screen shows one today.
  Nothing new is stored: no new key, type, folder or format.

## 1. What is stored

```json
"fields": {"pov": {"type": "links", "value": ["<page id of Iris>"]}}
```

| Point of view | Value |
|---|---|
| One character | `links` with one page id |
| Several, in the order chosen | `links` with each id, once |
| A narrator, nobody's eyes | `choice` with `narrator`, a word that is never translated |
| Not set | no key; an empty `links` list reads the same |
| Anything else (a hand-edited backup, a later version) | shown as it is, counted as not set, replaced only if the writer picks something |

- `pov` is now reserved on pages of the manuscript. A scene's point of view never changes by story
  date: it has no `field_changes`.
- The id is stored, not the name, so renaming a character changes no scene.
- Only the writer sets it. The app never guesses one from the text.

## 2. What happens to it

"Released" is the code of 0.7.0, run on such scenes in a scratch test.

| Case | This version | Released |
|---|---|---|
| Text or other details saved | Kept | Kept |
| Both devices change the scene | As for any page: both versions stay, one as a conflict copy | The same |
| Split | Both halves keep it. With several viewpoints, the message says so | Both halves keep it |
| Merge | Both lists joined, first scene first. Narrator and a character: the first scene's stays, and the message says one was dropped; the other is in the snapshot | The same |
| Snapshot restored | Its point of view comes back. One without any leaves today's alone | One without any removes it; "Before restoring" has it |
| Character in the trash | Kept, shown "(in the trash)", still counted | Kept |
| Character deleted for good | Kept, shown "(missing page)", counted on its own line. The question before deleting says how many scenes use it | Kept |
| Whole backup, then import | Follows the character to its new id | The same |
| Backup of a part, imported where the character is not | Dropped, like every sheet link; the readable line `pov: "[[Iris]]"` stays in the file | The same |
| Passphrase change | The page carries it | The same |

- Two characters cannot be merged in the app. If that comes, sheet links must follow, these too.
- An older app shows the scene under the character's "Mentioned in", with the label `pov`, and has
  no screen to change it.
- **It is not a mention.** This version leaves it out of "Mentioned in", the graph, ages and "True
  then", so turning it on changes none of them.

## 3. What the writer sees

Three places, all in Details, no new screen and no new menu entry:

1. **A scene:** one line under the synopsis, "Point of view", with the name or "Not set". A tap opens
   the choice: characters (several may be ticked), "Narrator", "Not set". If the scene before has one,
   it is offered first. Binder, corkboard, timeline and the editor show nothing.
2. **A book, part or chapter:** "Points of view", the share of each in the scenes below. It appears
   once a scene below has one. "Not set" comes last and opens the list of those scenes, to set them there.
3. **A character:** one line, "Point of view of 4 scenes · 1 204 words · 38 %", if there are any.

## 4. How the words count

- The words are those the binder counts: comments are not words, trashed pages do not count.
  Conflict copies are left out, or a scene would count twice.
- Any page of the manuscript with its own text counts, and can have a point of view: also a chapter
  written without scenes. A chapter does not pass its point of view on to its scenes.
- **A scene with several viewpoints is shared equally** between them, and the line says how many
  scenes are shared. The app cannot know who has which paragraph; splitting the scene is exact.
- Shares are of all words below, "Not set" included, so they add up to 100 %.
- Computed when shown, never stored.

## 5. Turning it off

Settings › Writing › "Point of view", a switch of this device, **on** at first. Off hides the three
places above. It deletes nothing and changes no page; on again, everything is back. Split, merge,
sync and backups keep the values either way.

## 6. Build and tests

One pull request. Every released fixture still opens; one new vault and one new backup fixture hold a
scene with one viewpoint, several, a narrator, a trashed and a missing character. The code of 0.7.0
opens, edits, syncs and imports them. Export, import, export again gives the same points of view.
Shares add up to the words below for random trees (property test).

## Alternatives

- **A new key of the page** (`meta.pov`): older apps would keep it, but leave it on old ids when
  importing, drop it in a merge, and need a new backup format. The sheet value has all that already.
- **A tag** (`pov:iris`): breaks when the character is renamed, and clutters the tags.
- **The list of scenes on the character's sheet:** setting one scene would edit the character, and two
  devices setting two scenes would conflict.
- **A record per scene**, as pins have: its own sync, purge and backup rules for one small value.
- **A field on the scene template:** vaults have their own template, which an import or a new version
  never changes.
- **Inherited from the chapter:** moving a scene would silently change whose eyes it uses.
- **Guessed from the text:** wrong in dialogue and in the first person.
- **The switch stored for the book:** one more thing two devices can disagree on, for one tap a device.
