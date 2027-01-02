# ADR 0043: The point of view of a scene

- **Status:** proposed (2027-01-02), backlog item WB-87. Waits for the writer's answers.
- **Context:** The writer wants to note whose eyes a scene uses, and to see each character's share
  of the words. It must be possible to turn off, and it must not intrude.
- **Decision:** the point of view is a **sheet value of the scene**, under the key `pov`. Scenes could
  always hold sheet values; their template has no fields, so no editing screen shows one.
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

"0.7.0" is the released code, run on such scenes in scratch tests; rows marked * were only read.

| Case | This version | 0.7.0 |
|---|---|---|
| Text or other details saved | Kept | Kept |
| Two devices change one scene * | Both versions stay, one as a conflict copy, as for any page. The list says "only the point of view differs: Iris / Maren" when that is so | Both stay; the list does not say what differs |
| Split | Both halves keep it. With several viewpoints, the message says so | Both keep it |
| Merge | Both lists joined, first scene first; not set and Iris gives Iris. **Whenever the result differs from one of the two, the message says what it is now** | The same value, no message |
| Merge, narrator and a character | The first scene's stays, the message says so; the other is in the snapshot | The same |
| Snapshot restored | Exactly the one it holds. If that is none, the question says the scene goes back to "Not set"; "Before restoring" has today's | The same, not said |
| Character in the trash | Kept, shown "(in the trash)", still counted | Kept |
| Character deleted for good | Kept, shown "(missing page)", counted on a line of its own. The question before deleting says how many scenes use it | Kept |
| Backup, then import | Follows the character to its new id. One the backup lacks (in the trash, or outside an exported part) is kept as "(missing page)" | Follows too, but one that is lacking is **dropped**, so a shared scene becomes the other character's |
| Passphrase change * | The page carries it | The same |

- So import exempts `pov` on manuscript pages, and in their snapshots, from the rule that drops sheet
  links to unknown pages, as it does for facts by story date.
- An older app lists the scene on the character's page with the label `pov`, draws a line in the
  graph, shows the character's age in the scene, and has no screen to change it.
- **It is not a mention.** This version leaves it out of "Mentioned in", the graph and "Ages then". The
  index of links stays complete; those screens filter it. The trash calls it "Point of view".
- **Many scenes at once, on a device that has not synced,** can give as many conflict copies. So
  scenes are set one at a time, and the list of section 3 asks for a sync first if one is due.

## 3. What the writer sees

Three places, all in Details, no new screen and no new menu entry:

1. **A scene:** one line under the synopsis, "Point of view", with the name or "Not set". A tap opens
   the choice: characters (several may be ticked, no conflict copies), "Narrator", "Not set". If the
   scene before has one, it is offered first. Binder, corkboard, timeline and editor show nothing.
2. **A book, part or chapter:** "Points of view", the share of each in the scenes below. It appears
   once a scene below has one. "Not set" comes last and opens the list of those scenes, to set them there.
3. **A character:** one line for each book with such scenes, "Point of view of 4 scenes · 38 % of The
   Saltglass Archive". Nothing otherwise.

## 4. How the words count

- Each page counts as in the binder: its own text, without comments. The pages are those the
  binder shows below the book, part or chapter, so nothing in the trash.
- A conflict copy's own words are left out, or a scene would count twice. So with an open conflict
  the total is lower than the binder's.
- Any page of the manuscript with its own text counts, and can have a point of view: also a chapter
  written without scenes. A chapter does not pass its point of view on to its scenes.
- **A scene with several viewpoints is shared equally**, and the section says how many are. The app
  cannot know who has which paragraph; splitting the scene is exact. A repeated id counts once.
- Shares are of all words below, "Not set" included. Words and percentages are rounded so that they
  add up to the total and to 100 (largest remainder).
- Computed when shown, never stored.

## 5. Turning it off

Settings › Writing › "Point of view", a switch of this device, **on** at first. Off hides the three
places above. It deletes nothing and changes no page; on again, everything is back. Split, merge,
sync and backups keep the values either way.

## 6. Build and tests

One pull request. Every released fixture still opens; one new vault and one new backup fixture hold
scenes with one viewpoint, several, a narrator, a trashed and a missing character. The code of 0.7.0
opens, edits, syncs and imports them, also on two devices and after a passphrase change. Export,
import, export again gives the same points of view. Shares add up for random trees (property test).

An independent review attacked the first draft. Keeping today's point of view when an old snapshot has
none (it made a restore impossible to take back), dropping a missing character on import, silent
merges and undefined rounding were changed as above.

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
- **Setting a whole chapter in one tap:** many files changed at once, see section 2.
- **No conflict copy when only this value differs:** a change to sync, for a rare case.
- **Guessed from the text:** wrong in dialogue and in the first person.
- **The switch stored for the book:** one more thing two devices can disagree on, for one tap a device.
