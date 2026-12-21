# Changelog

Notable changes, newest first. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [SemVer](https://semver.org/). A new vault format is always a major change
for the data, and gets its own folder ([ADR 0014](docs/adr/0014-vault-format-2.md)).

## Unreleased

## 0.6.0 — 2026-12-21

### Fixed

- Forgetting a vault on this device counts unsynced changes again just before it runs, and a failed move of its folders is rolled back, so the device is never left half-forgotten.
- Recovery words now rebuild a missing `vault.json` of a re-keyed vault; before, they were refused as belonging to another vault.

### Changed

- Dependencies: pin-project-lite moves to 0.2.19 (0.2.17 was yanked) and its advisory exception is removed.
- Dependencies: serde_json moves to 1.0.157 (fixes three advisories) once it is 14 days old on 2026-12-21, and its three advisory exceptions are removed.

### Added

- **Markdown symbols, shown everywhere**: Settings › Writing › **Markdown symbols** is now
  **Hidden** (shown only on the line you are editing, as before), **Shown everywhere** (the
  `*`, `_`, `#`, `>` and link brackets stay on every line, dimmed, while italics, bold and
  headings keep their look) or **Plain** (the text as typed, without styling). The page menu's
  **Show Markdown symbols** switches between Hidden and Shown everywhere. Draft and Edit keep
  your choice. The old "Rendered Markdown" switch carries over: on is Hidden, off is Shown everywhere.
- **Wiki table** (Wiki › **Table**): one kind at a time as a table, a row per page and a
  column per sheet field (Age, Home, Role…) plus tags, how many scenes name it and when it
  last changed. Click a heading to sort; **Columns** hides and reorders them, remembered on
  this device for each kind. Click a row to open the page, or turn on **Edit cells** to change
  text, numbers and choices in place, saved like the sheet. Chips above narrow it down: a
  tag, "has Age", in the manuscript or never mentioned, not in the trash; each shows how many
  pages it would leave, and **Clear** resets them. Phones get a compact list with the first
  two columns under each title.
- **Link cards on phones**: tapping a `[[link]]` now opens its card as a sheet along the
  bottom (kind, title, summary, **Open**) instead of leaving the scene.
- **Re-key again**: Change passphrase › **Also protect against old copies (re-key)** now works
  on a vault re-keyed before, as often as you like. Same steps: lock the other devices, the
  copy (resumable), new recovery words. Devices behind by one re-key or more follow with the
  newest passphrase and keep what they never sent. **Remove the old folder** removes every
  older key's folder once all your devices followed. Still vault format 3
  ([ADR 0026](docs/adr/0026-second-rekey.md)); devices on 0.5.2 or older stop syncing with
  "update the app" and change nothing, so update every device before a second re-key.
- **Standard manuscript DOCX**: Settings › Export › **Export manuscript…**, or **Export
  manuscript…** in a book, part or chapter's binder menu, then **Markdown** (to copy, as
  before) or **DOCX (standard manuscript)**: the format agents and publishers ask for. Times
  New Roman (or Courier New) 12 pt, double-spaced, one-inch margins; your name, contact and a
  rounded word count on the first page, the title a third down with your byline; "Surname /
  KEYWORD / page" at the top of later pages; each part and chapter on a new page, `#` between
  scenes, END at the close. Italics stay italics (or underlined, if you prefer); links show
  their text; comments are left out. Your details are remembered on this device only.
  Desktop for now: the file is saved where you choose and is not encrypted.
- **Formatting without Markdown**: select text and a small toolbar offers bold, italic,
  strikethrough, larger and smaller text, headings, quote, list, link and clear formatting
  (on phones it sits above the keyboard, clear of the system's own menu). A right-click in
  the text opens the same formats with their shortcuts, plus numbered list, scene break and
  Cut / Copy / Paste. New keys: Ctrl+Shift+X strikethrough, Ctrl+1, 2, 3 headings (Cmd on a
  Mac). Each command toggles the Markdown markers, so the text stays plain Markdown.
- **Larger and smaller text** inside a paragraph, saved as `<big>…</big>` and
  `<small>…</small>`: other Markdown apps show the size, the compiled manuscript keeps just
  the words, and word counts ignore the tags.

- **Visual timeline** (Timeline › **List | Visual**; the binder's Timeline opens the one you
  used last): story time as an axis in your own calendar, years down to hours. Scenes are
  blocks on their days (ranges as long blocks), coloured by chapter or part; scenes without a
  date wait in a tray. One lane per character named in dated scenes, a line across each
  absence; births, deaths, relationship days and continuity findings (red dots) as markers.
  Hover for a card, click to open a scene or character beside, with **Open** and **Show in
  graph**. Pinch, Ctrl+scroll and drag move through time; **Characters** hides or reorders
  lanes. A page's details › **Show on the timeline** marks it "Today in the story". Phones
  run time downwards: all scenes beside one character, picked at the foot.
- **Graph**: your pages as dots and their links as lines (relationships dashed), from the
  wiki or a page's menu (**Graph of links**, centred on that page). Choose how far it reaches
  (1, 2, 3 links away or all), hide kinds with the chips, and tap a dot to open its page.
  Each kind has its own colour and shape; the page you came from and its neighbours stand
  out. Drag to move, pinch or scroll to zoom, **Fit** to see it all again. Big vaults show the
  200 nearest (or most linked) pages, so it stays quick and readable on a phone.
- **A better graph**: point at a dot for a card (what it is, its summary, its links, how it
  relates to the page in the middle; a long press on a phone). A click opens the page beside
  the graph (a sheet on phones) with its sheet, the start of its text and its links, plus
  **Open page**, **Centre graph here** and **Link to…**; the graph stays put. Pinch and
  Ctrl+scroll now zoom the graph, never the whole app. Drag from one dot to another to add a
  relationship. Bigger dots and text, a search box, arrow keys, a key to the shapes, and a
  choice of lines (all, relationships, links); the view is kept until the vault locks.
  A graph centred on a page shows **Centred on <page> ×**: the × goes back to the whole
  graph, and **All** now means every page, the centre ringed. A click on the empty graph or
  Esc (after closing the panel) clears the highlight.
- **Interview mode**: page menu › **Interview…** on a character, place or lore page asks
  its sheet one question per screen ("How old is Maren?"), with Back, Skip and Next, a
  progress bar and a finish screen leading back to the page. Answers go into the sheet as
  you type; Enter moves on. Questions follow the edit lens language (Settings › Writing):
  English, French, or guessed from the page.
- **Two hats**: a **Draft | Edit** switch in the page bar (one button on phones), or
  Ctrl+Shift+H. Draft shows only the text and its links: no edit lens, spelling underlines,
  reading marks or cards; rendered Markdown and French typography stay. Edit shows every aid
  as you set it; your own toggles never change. Settings › Writing › **Start in** picks the
  hat each session opens in, per device.
- **Setups and payoffs**: while reading, mark a passage as a **Setup** with a short label,
  and later another as its **Payoff**, picked from your setups. **Setups and payoffs**
  (Desk menu, or the revision queue's bar) lists open setups, those paid off with both
  ends ("Ch. 2 → Ch. 5") and payoffs whose setup was deleted; tap an end to open it.
  Continuity flags setups still open in the last fifth of the manuscript. Update every
  device: 0.5.2 keeps setups and payoffs safe but does not show them.
- Settings › Spelling › **Your words**: search the words you added to the dictionary and
  remove one with its ×. Update every device: an older version that saves the dictionary
  again can bring a removed word back from another device's copy.

- A **screenshot gallery** in [docs/gallery](docs/gallery/README.md), to see the app before
  installing it: 18 screens of the demo vault, desktop and phone, light and dark, taken by
  `cargo xtask gallery` (`--check` lists the pictures older than their screen).

### Fixed

- Sync: folder places and the local scan skip symbolic links instead of reading the files they point to.
- A **Fix** mark now has a line above and below its words, in the editor and the reading
  view, so it no longer looks like a misspelling's wavy underline on the same word.
- A link pill at the end of a line moves whole to the next line instead of leaving an empty
  piece of pill behind.
- The phone **Details** sheet opens without a blue focus box on its drag handle; the ring
  still shows when Tab reaches it.
- The manuscript **DOCX** turns every formatting mark into Word formatting: larger and
  smaller text get real sizes (14 pt and 10 pt), strikethrough is struck, headings inside a
  scene are bold, quotes indented, lists keep their "•" or number; no `**`, `~~`, `#`, `>` or
  `<big>` left in the text. A forgotten **TK** now stays in the file, highlighted yellow, so
  you see it in Word (it used to vanish, leaving "-coloured" from "TK-coloured"), and the
  export dialog says how many are left.
- The manuscript **DOCX** keeps `***bold italic***` and mixed runs such as `**bold *italic***`
  as real formatting, and a `#` not followed by a space stays text ("#1 bestseller").
- A damaged local `vault.json` is set aside in `local/conflicts/` before sync installs the
  remote header, so a keyslot that only it held is no longer lost.

### Security

- The app's programming interface is no longer a global that every script in the window can
  reach (`withGlobalTauri` is off), and the window may now only listen to app events, never
  stop listening or send its own. Nothing changes for you.
- **Android: the keyboard is asked not to learn from your writing.** Every field you type in
  (the editor, titles, notes, captures) asks keyboards like Gboard not to save your words to
  their personal dictionary. Suggestions and autocorrect still work. On by default; switch it
  off in Settings › Security › **Ask the keyboard not to learn from my writing**. This is a
  request: some keyboards ignore it.

## Older versions

0.5.0 to 0.5.2: [docs/changelog/0.5.md](docs/changelog/0.5.md). 0.4.1: [docs/changelog/0.4.md](docs/changelog/0.4.md). 0.3.0: [docs/changelog/0.3.md](docs/changelog/0.3.md). 0.1.0 to 0.2.1:
[docs/changelog/0.1-0.2.md](docs/changelog/0.1-0.2.md).
