# Changelog

Notable changes, newest first. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [SemVer](https://semver.org/). A new vault format is always a major change
for the data, and gets its own folder ([ADR 0014](docs/adr/0014-vault-format-2.md)).

## Unreleased

### Added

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

### Fixed

- A **Fix** mark now has a line above and below its words, in the editor and the reading
  view, so it no longer looks like a misspelling's wavy underline on the same word.
- A link pill at the end of a line moves whole to the next line instead of leaving an empty
  piece of pill behind.
- The phone **Details** sheet opens without a blue focus box on its drag handle; the ring
  still shows when Tab reaches it.

## 0.5.2 — 2026-12-13

### Fixed

- Page menu › **Reading marks** shows the marks again: they were fetched only when the page
  opened, so marks made on another device (synced after the page opened) never reached the
  editor and the toggle had nothing to show. Turning them on, and each sync, now fetches them.
- The unlock screen offers **Not this vault? Forget it on this device…**: the same typed
  "forget" as in Settings, without unlocking first. The sync place is never touched; while
  locked, the warning counts this device's unsynced encrypted files and says that only they
  could be counted. Afterwards the welcome screen shows, and a restart opens nothing.
- Edit lens: pointing at a mark, or tapping it, opens a card at once that says what it is,
  in English or French like the page: "Repeated word: “glass” also appears 6 words
  earlier.", "Filter word: “seemed” often weakens the sentence.", "Long sentence: 48
  words." It replaces the slow system tooltips. The unexplained sentence bars beside
  paragraphs are gone; sentences over 30 words get a faint tint instead, named in the legend.
- Wiki pages can be exported on their own: the page menu has **Export as plain text…**, the
  binder row's dialog and Markdown files, for any page and what lies under it (not Android).
- One card for everything the editor explains, styled like the app (rounded, raised, light
  and dark). It opens at once when pointing, on a tap, or with the cursor on the spot; it
  stays while the pointer moves onto it, and Escape or typing closes it. Reading marks and
  missing links no longer use the system's plain tooltips.
  - A **spelling** underline says "Not in the English dictionary" (or French), offers up to
    three fixes to click and **Add to dictionary**. Right-click still lists every suggestion.
  - A **reading mark** shows its kind and the note.
  - A **`[[link]]`** shows the page's title, kind and synopsis (or its first lines), with
    **Open**; a link to a page in the trash or not in this vault says so.

## 0.5.1 — 2026-12-13

### Fixed

- Windows packages build again: GitHub's Windows machines lost `unzip`, so the 0.5.0
  release could not be built. 0.5.0 has no release; 0.5.1 is the same app.

## 0.5.0 — 2026-12-13

### Added

- **Change passphrase** (Settings → Security; WB-20, ADR 0020): type the current passphrase and
  the new one twice. **Also protect against old copies** re-keys the vault: the other devices
  are asked to lock (or you go without them), the vault is copied under a new key with its
  progress shown (resumable after a crash or a lost connection), and you confirm 24 new
  recovery words. Old copies already taken stay readable with the old passphrase; devices on
  0.4.1 must update; the vault takes twice the space until **Remove the old folder**, which
  waits until every device has followed. The device list shows devices not re-keyed yet.
  Fingerprint unlock turns off after a change.
- **Ready for a re-key** (ADR 0020, part 2; no button yet): when another device re-keys the vault,
  this one stops syncing and says so; the old passphrase still opens it. The new one follows,
  and what it never sent comes back as conflict copies. 0.4.1 and older stop and change nothing.
- **Fingerprint unlock** on Android (Settings → Security, off by default; WB-01): turning it on
  asks for the passphrase, then a finger. The passphrase always works too. It turns itself off
  after a new passphrase, a recovery or a newly enrolled fingerprint; once on, **Lock sooner**
  locks after 30 seconds and as soon as you leave the app
  ([ADR 0023](docs/adr/0023-fingerprint-unlock.md)).
- **Share to Writer Aid** on Android (WB-03): text and links shared from any app become Inbox
  captures. While the vault is locked they wait in memory only until you unlock, and the lock
  screen says so. Long-press the app icon for **New capture**
  ([ADR 0024](docs/adr/0024-shared-text-in-memory.md)).
- **Settings › Devices** lists every device that wrote to the vault: its name, when it was last
  active and its app version. **Lock others…** asks each one to save its open text, send it, and
  lock at its next sync; the list shows which did, and which answered *still open* because
  the app was closed and opened again after hearing it. An offline device, or one on 0.4.1 or older, cannot
  hear it ([ADR 0020](docs/adr/0020-passphrase-change-and-rekey.md)).
  Update every device: 0.4.1 keeps the new keys but neither shows nor obeys them.
- **Roomier desktop layout** (WB-33): fold the Details panel to a thin strip (its arrow, or
  Ctrl+Shift+D) and drag the edges of the page list and Details to resize them; double-click
  an edge to reset, or use the arrow keys on it. Remembered on each device; phones unchanged.
- **Reading marks while you edit** (WB-34): open marks show on the text in the editor, each
  kind with its own line (Fix wavy, Cut struck through, Check fact double, Idea above, Good
  solid) and a light tint; they follow your edits and never change the text. Page menu ›
  Reading marks hides them on this device.
- The plain-text backup now holds the marks of its pages (`writer-aid-marks.json`, open and
  done), and importing it brings them back. Older versions import such a backup without marks.
- **Rendered Markdown** (Settings → Writing, per device, on by default; WB-35): `*`, `_`,
  `**`, `#`, `>` and link brackets disappear except on the line you are editing, leaving
  italic, bold, headings and quotes. The text stays exactly as you typed it.
- **Spelling, offline** (Settings → Spelling: Off, English, French or Both; WB-36): misspelled
  words get a wavy underline; right-click or long press for suggestions or **Add to
  dictionary** (kept encrypted in the vault, on a hidden page, shared by your devices;
  Settings can clear it). Bundled dictionaries, nothing sent anywhere; links, code and web
  addresses are skipped ([ADR 0022](docs/adr/0022-offline-spelling.md)).

### Changed

- Fix marks are deep blue, far from Cut's red for every kind of colour vision.
- Releases go through a pull request: `cargo xtask bump` makes a `release/vX.Y.Z` branch, and
  merging its PR tags the version and starts the release (still after your approval).

## Older versions

0.4.1: [docs/changelog/0.4.md](docs/changelog/0.4.md). 0.3.0: [docs/changelog/0.3.md](docs/changelog/0.3.md). 0.1.0 to 0.2.1:
[docs/changelog/0.1-0.2.md](docs/changelog/0.1-0.2.md).
