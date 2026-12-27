# ADR 0034: A lock when the computer sleeps

- **Status:** accepted (2026-12-27), backlog WB-11
- **Context:** A sleeping computer kept the vault open until the idle limit had passed. The
  workspace forbids `unsafe`, so only safe interfaces count.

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

- `gio` 0.18 (Linux) becomes direct; it was already in the tree through Tauri. `zbus`, also
  there, has open advisories.

## Alternatives

- Our own `unsafe` calls for the Windows and macOS sleep warnings: would lift the ban on `unsafe`.
- Locking at every screen lock: too often for a writer who steps away for a minute.
