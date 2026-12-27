# ADR 0034: A lock when the computer sleeps, and copies marked sensitive

- **Status:** accepted (2026-12-27), backlog WB-11
- **Context:** Copied writing stays in clipboard histories and may go to a cloud clipboard. A sleeping computer kept the vault open until the idle limit had passed. The
  workspace forbids `unsafe`, so only safe interfaces count.

## Copies

Every copy goes through one call, `clipboard.write`, which offers the text with the system's
"keep this out of the history" mark. The UI takes over the DOM `copy` and `cut` events, so
shortcuts, system menus, fields and the editor all pass there; pasting is untouched. If the call
fails, the plain text is copied the browser's way, unmarked, so a copy never fails for the mark.

| System | Mark | What it does | What it does not |
|---|---|---|---|
| Linux, KDE | `x-kde-passwordManagerHint` = `secret` | Klipper does not keep the copy | |
| Linux, GNOME | the same | GNOME has no history of its own; an extension may follow the mark | many extensions ignore it |
| Windows | `CanIncludeInClipboardHistory` 0, `CanUploadToCloudClipboard` 0, `ExcludeClipboardContentFromMonitorProcessing` | kept out of Win+V and of other devices | |
| macOS | `org.nspasteboard.ConcealedType` | a convention clipboard managers follow | Apple promises nothing: Universal Clipboard still hands the copy to your nearby Apple devices |
| Android | `EXTRA_IS_SENSITIVE` | from Android 13 the system shows no preview | only a request: a keyboard may keep the copy in its history |

Any app can still read the clipboard while the copy is on it, and on X11 the selected text is
readable without a copy (the middle-click selection).

## Sleep

- **Linux with systemd-logind:** a "delay" inhibitor holds sleep back (5 seconds at most by
  default) until the vault is locked; the app waits 3 seconds for the UI, then locks by itself.
- **Every desktop:** a thread naps for a second. If the wall clock moved 30 seconds or more
  meanwhile, the computer slept, and the vault locks at wake. This is all Windows, macOS
  and Linux without logind get: their warnings before sleep need `unsafe` calls. For up to about a
  second after a wake the screen may still show the page, and shorter sleeps do not lock.
- **Android:** unchanged. The system pauses the app as soon as the screen goes off, which starts
  the background rule (one minute, or at once with quick lock), measured by the wall clock and
  checked before the app shows again. Locking at each screen-off would undo that choice.
- The UI hides everything, files text typed in an open form in the Inbox, saves the page and
  locks. Page text it cannot save in time stays in its queue. The idle limit on desktops asks the
  UI the same way: it used to drop the text of open forms.
- A lock holds: a re-key that ends, or a lock request that is still syncing, after the vault was
  locked neither opens it again nor locks the next session.

## Dependencies

- `gio` 0.18 and `gtk` 0.18 (Linux) become direct; both were already in the tree through Tauri.
  `zbus`, also there, has open advisories.
- `arboard` 3.7.0 (Windows and macOS only, no default features; 1Password; MIT or Apache-2.0)
  is new, with `clipboard-win` and `error-code` (BSL-1.0) on Windows. Its Linux half (`x11rb`,
  `gethostname`) is in the lockfile but never built: GTK also works on Wayland, where that half
  needs a protocol GNOME lacks.

## Alternatives

- `tauri-plugin-clipboard-manager`: cannot set the marks. The web clipboard API: the same.
- Clearing the clipboard after a while: surprises a writer who moves text between apps.
- Our own `unsafe` calls for the Windows and macOS sleep warnings: would lift the ban on `unsafe`.
- Locking at every screen lock: too often for a writer who steps away for a minute.
