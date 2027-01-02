# Changelog

Notable changes, newest first. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [SemVer](https://semver.org/). A new vault format is always a major change
for the data, and gets its own folder ([ADR 0014](docs/adr/0014-vault-format-2.md)).

## Unreleased

### Added

- **Sync on the phone without a cloud.** Settings → Sync → "Folder on this phone" uses a folder that Syncthing keeps in step, on Android 11 or newer. Android's permission "All files access" is needed for it; the app says what it allows before asking, and asks only if you choose this place. Only encrypted files go there. If the permission is turned off later, or the folder or memory card is gone, sync stops and says so, and nothing is lost. [How to set it up](docs/guides/syncthing-setup.md). Not tried on a real phone yet.

### Changed

- In a sync folder, a file that Syncthing puts in place while Writer Aid is writing the same one is now noticed until the last instant, on computers too.

## 0.7.0 — 2026-12-29

### Added

- **Sync without Dropbox.** Settings → Sync now also offers Nextcloud, Koofr (not tried with a real account yet) and other WebDAV services. With Nextcloud you grant access in the browser and type no password. A service is tested when you connect it, and refused if it could overwrite your text without telling. [How to connect](docs/guides/webdav-setup.md).
- **Move to another place.** Settings → Sync takes your vault from one service to another, step by step. Nothing is deleted in the old one.
- **Facts that change in the story.** "Blue eyes until the accident": a sheet field's ⋮ menu → "Changes in the story…" says what it becomes and from which scene or date. A dated scene's details list what is true then, and open a sheet as of that scene. If a scene moves, its facts keep their dates, and Continuity tells you. Facts that never change look as before.
- **Dates on relationships.** A relationship can have a first and a last story day.
- Version 0.6.1 shows only the first value of such a fact, and restoring a snapshot there does not bring its changes back: update every device. A plain-text backup with such facts cannot be imported by older versions.
- **See what changed.** In a page's Details, press a snapshot to read what changed since: whole paragraphs, with the words that went struck through and the new ones underlined. A paragraph that moved is said to have moved, and long unchanged stretches fold. Go from change to change, compare two snapshots, bring a single paragraph back into the page, or take an added one out again, with Undo.
- **Replace across the book.** Search → Text → Replace…, or "Find and replace…" in the menu of a page or a binder row. Type a name or a phrase, see every place in its sentence, untick the ones to leave, and replace the rest, in the whole manuscript, a part of it, or the wiki too. Links keep working and marks follow. Undo takes it back in one step, and each changed page gets a snapshot first. A page that changed meanwhile is left alone and named.
- **Darlings jar.** Cut boldly: a passage of more than 40 words that you delete, cut or paste over is kept on this device for 90 days on which you open the app. Trash → Cuts shows them: read, put back where it was, copy, keep as a note, or delete. Undo, or pasting the text somewhere else, takes it out again. Cuts never sync and are not in the backup, so a cut made on the phone is only on the phone. Settings → Writing turns it off.
- **Corkboard.** The binder's new Corkboard button shows your scenes as cards under their chapters (on a wide window it replaces the outline). Type a title or synopsis on a card, add scenes without leaving the board, and move cards by dragging, with Alt and the arrow keys, or from their menu. On a touch screen, drag a card by its handle.
- **Split and merge scenes.** In a page's menu: "Split at the cursor" (Ctrl+Shift+Enter) makes a new scene of the text after it, and "Merge with the next" joins two scenes. Marks, setups, payoffs, pins, relationships and links follow the text. Undo is offered, and the text before is kept in the scene's snapshots.
- **Sealed inbox.** You can save an idea or a shared quote while the app is locked. It is sealed to your vault, so a locked app cannot read it, and it appears in the Inbox as an ordinary capture the next time you unlock. Captures stay on the device that made them and are not synced.
- After an update, the first unlock must come before captures can be sealed. Until then, text shared while locked waits in memory as before, and is lost if the app closes first.
- Up to 500 captures can wait at once. The app says so when that is reached, and never drops an older one.
- A capture whose file is damaged is kept and tried again at each unlock. The Inbox shows how many there are, and Remove… deletes them if you agree.
- **Story maps.** Wiki → Maps: give a map a picture (PNG, JPEG or WebP), zoom and move around it, and pin your characters, places and scenes on it. A page shows which maps it is on. Pictures are encrypted like your writing and sync between your devices. A picture added just as the app locks, before it is on its map, is cleared after the next unlock: add it again.
- Pictures are **not** in the plain-text backup: keep the original files. Pins are.
- Versions before 0.7.0 cannot show pictures or pins; the app asks before the first one if another device is older.
- Before old files are removed after a passphrase change, Settings lists any pictures and pins that would be lost and asks you to confirm. It also says how many pictures a passphrase change had to leave out.
- Settings → About → Open-source licenses now also lists the code borrowed into the app, the installer parts and the Rust standard library. The About page credits the Independent JPEG Group.
- **Keep only mine.** After a recovery with your 24 words, or two passphrase changes at once, more than one passphrase can open your vault. Settings → Security now says so, and retires every other one in one step.
- When a device asks the others to lock because the passphrase is changing, they say so before they lock. Update every device to see the reason; older versions still lock.
- **Which keyboard?** On Android, Settings → Security names the keyboard you use and says whether it came with the phone or was installed later. Either may ignore the request not to learn.
- **Private copies.** Text you copy or cut is marked as sensitive: Windows and KDE keep it out of their clipboard history, Windows also out of its cloud clipboard, and Android 13 and later show no preview of it. Other systems and phone keyboards may ignore the mark. Pasting works as before.
- **Locks when the computer sleeps.** On Linux before it sleeps, on Windows and macOS as soon as it wakes. The screen is hidden at once, your page is saved first, and text typed in an open form goes to the Inbox.

### Fixed

- Sync could say "1 conflict" while its page showed none. Every conflict it counts is now listed, map pins and relationships too, with a link to where to settle it. A conflict no longer looks like a failed sync.
- Sync no longer says "Up to date." while a file could not be synced.
- Pressing Enter quickly in Ctrl+K, search or "File into…" now waits for the results of what you typed, so it cannot open an older hit or create a note by mistake.
- Search results no longer show `%%`, `##` or other Markdown marks.
- Small interface fixes: menus no longer end under the phone's system bar or off screen; the find box's × stays clear of the scrollbar; map messages no longer cover the pin hints; the binder header shows "words" in full; moving a card from its menu on the corkboard offers Undo.
- Typing on a page that another device moved to the trash brings the page back, instead of saving the words where you would not see them.
- The idle lock on a computer no longer drops text typed in an open form: it goes to the Inbox.
- If the vault locked while the 24 recovery words of a new vault were shown, Continue now leads to the unlock screen instead of doing nothing.
- A vault that locks during a passphrase change stays locked when the change ends.
- When two devices change the passphrase at the same time, everything written on the one that loses now reaches the other, also edits made after the app noticed and pictures that could not be copied at first. If something still waits, the app asks for that device's own passphrase once more.
- A damaged page or pin no longer stops a passphrase change. What cannot be read is left out, counted at the end, and listed again before the old folder is removed. If another device still has it whole, it comes back when that device follows.
- Pages, relationships and marks written on a device that was behind come back as themselves after a passphrase change, not as conflict copies, when nothing else changed them.
- A picture you removed just before a passphrase change is now really removed, and its space freed.
- The old folder can be removed after a passphrase change on a device that does not sync.
- A picture still waiting to be uploaded shows as waiting, also after a restart, instead of "Synced". One the sync place refuses no longer blocks a passphrase change.
- A damaged picture whose file disappears shows as not here yet, and is checked again when it comes back.
- Choosing a page in a sheet's page picker could stop the app's interface.
- Dropbox: a listing that changes while it is read no longer stops a sync or "Remove the old folder", and the app waits as long as Dropbox asks when it limits requests.

### Changed

- Adding a very large picture is faster on devices with several cores, and the dialog shows how far it is.
- Syncing with a folder no longer reads every unchanged picture again each time.
- No more ready-made AppImage: it contains system libraries whose licences ask us to publish their source too. On a Linux without an RPM or DEB, [build your own](https://github.com/trucs-et-machins/Writer-Aid/blob/main/docs/guides/build-appimage.md) with one command.
- Releases include the source of WiX, the tool that makes the Windows `.msi`, as its licence asks. Nobody needs it to install the app.
- Long messages, such as the summary after an import, stay on screen long enough to read.
- For contributors: pull request checks finish sooner, and every pull request gets a quick Windows check.
- The browser demo can now try the backup export dialog; it writes no files.
- For contributors: the vault format 3 bytes are checked by a second program written from the documents; `cargo xtask bump` refuses a version that disagrees with the first build that knows pictures; `cargo xtask gallery --check` compares content, not dates.
- CI: cargo-deny 0.22.3, and a faster check that golden fixtures are only ever added.
- For contributors: pnpm 12.29.0, which fixes a critical flaw in the tool that installs the editor's packages (GHSA-jg5c-8mvg-5wph). The app itself was not affected.
- For contributors: serde 1.0.230 replaces the yanked 1.0.229, so its three advisory exceptions are gone.
- For contributors: Renovate looks up Android packages on Google's mirror of Maven Central, whose rate limit stopped its runs.

## 0.6.1 — 2026-12-21

### Changed

- The same app as 0.6.0, whose release was tagged but not published: everything new since 0.5.2 is listed in the [0.6.0 notes](https://github.com/trucs-et-machins/Writer-Aid/blob/main/docs/changelog/0.6.md).

## Older versions

0.6.0: [docs/changelog/0.6.md](docs/changelog/0.6.md). 0.5.0 to 0.5.2: [docs/changelog/0.5.md](docs/changelog/0.5.md). 0.4.1: [docs/changelog/0.4.md](docs/changelog/0.4.md). 0.3.0: [docs/changelog/0.3.md](docs/changelog/0.3.md). 0.1.0 to 0.2.1:
[docs/changelog/0.1-0.2.md](docs/changelog/0.1-0.2.md).
