# Rejected, with reasons

Ideas we looked at and turned down, mostly in the planning debate of 2026-11-28
([research](../research/2026-11-feature-debate.md)). Each one says what it is, then why not.
A rejection can be revisited if the reason goes away.

| Idea | What it would be | Why not |
|---|---|---|
| **Built-in AI or cloud grammar** | A writing assistant or grammar checker that sends your text to an online service (like ChatGPT or Grammarly) | The vault exists so that nobody but you can read your book. Sending text to a service, even "just to check commas", hands it over unencrypted. The offline spell checker and edit lens cover the safe part |
| **Canary-trap text variants** | Give each beta reader a copy with tiny differences in wording, so a leaked copy shows who leaked it | It changes your actual text, so there would be several "true" versions of the book. A leaker can also simply rephrase a few sentences and the trace is gone. (Watermarks that leave the words alone are in the later backlog) |
| **Honeyfile next to the vault** | A decoy file in the sync folder that raises an alarm when someone opens it | Dropbox and other cloud services open files on their own to make previews and thumbnails, so the alarm would go off with nobody there |
| **Presence and take-over between devices** | The app shows "your phone is editing this page", and one device can grab a page from another | Every device would keep writing "I'm here, I'm on page X" to the sync folder: constant uploads, and a log of when and what you write. Sync already handles two devices editing the same page by keeping both versions |
| **Yes/no fingerprint gate** | A fingerprint check that only answers "it's you", while the vault key stays stored on the phone | Then the key is on the phone in a form that works without your finger, so a thief who digs it out doesn't need you. What shipped instead (ADR 0023): the key is locked inside the phone's secure chip and only your fingerprint releases it |
| **Global capture hotkey** | A keyboard shortcut that opens a capture window from anywhere, even when Writer Aid isn't in front | Linux desktops on Wayland (Nobara's default) don't let an app listen for keys while another app has focus. It would work on some systems and silently not on yours |
| **zxcvbn passphrase meter** | A strength bar that rates your passphrase as you type, using a well-known library | The library ships large word lists and needs an extra date library, all for one screen. The app instead asks for at least 4 words or 16 characters, with a live hint saying how many more are needed |
| **Time-based page ids** (UUIDv7, ULID) | Page ids that include the time they were created, which keeps lists sorted | The ids are stored unencrypted in file names, so anyone with your Dropbox could see when each page was created. Random ids reveal nothing |
| **The `age` file format** | A popular ready-made encryption format and tool, instead of our own small envelope | It pulls in 149 dependencies against our 27, can't tie a file's encryption to its id (so files could be swapped without detection), and runs a slow key step for every file. See [ADR 0003](../adr/0003-rustcrypto-not-age.md) |
| **Word targets** (2026-12-29) | A progress bar towards a number of words for the book or a part | The writer sees no use for it. The desk already shows the week's words |
| **Who knows what** (2026-12-29) | Mark when a character learns a secret, and flag scenes that use it too early | Too tedious: every secret, and everyone who learns it, would have to be recorded by hand |
| **Travel-time check** (2026-12-29) | Give a map a scale, and flag journeys too fast for the story dates | Does not work with many settings |

Set aside only for their size, now back in the backlog: graph view (built, WB-45), story
maps and facts pinned to chapters ([later](backlog-later.md)).
