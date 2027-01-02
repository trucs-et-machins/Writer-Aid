# ADR 0042: A sync folder on the phone, with "All files access"

- **Status:** accepted (2027-01-02), backlog item WB-12. Extends [ADR 0005](0005-pluggable-remotes-dropbox-first.md).
- **Context:** Syncthing keeps devices in step without any cloud. On Android it writes to shared
  storage, which an app cannot see by default. The vault stays in app-private storage; only the
  encrypted copies go to the shared folder.
- **Decision:** Opt-in, the app asks for **All files access** (`MANAGE_EXTERNAL_STORAGE`, Android 11
  and newer) and uses the same `FolderRemote` as on a computer. Nothing is asked for until the writer
  chooses "Folder on this phone" and has read what the permission allows. **Android 10** does not have
  it: the place says so, and the others work there. No stored vault byte changes, no new dependency.

## Why not the Storage Access Framework

| | All files access (chosen) | Storage Access Framework |
|---|---|---|
| What the app may open | all of shared storage | only the folder picked |
| Replacing a file | write aside, `fsync`, rename over the old one: whole or not at all | no rename over an existing file: delete then rename, or write in place |
| If the app is stopped midway | the old file stays | a missing or half-written file, which Syncthing then spreads |
| Code | the tested `FolderRemote` | a second remote in Kotlin, each file through another app |
| Play Store | needs a review | fine |

Losing text is the worse risk, so the wider permission wins. The price is real: the app **could** read
photos and downloads. It lists folder names while the writer chooses, then opens only the chosen folder.
The app is not in the Play Store.

## A closed folder looks like an emptier one

Without the permission Android does not refuse a listing: it shows an app only the files that app
made. After the access is turned off, a folder would seem to have lost every file of the other
devices, and a round could end as "synced". So on a phone the folder is wrapped (`GatedFolder`):

- A listing counts only if access was on **before and after** it.
- After any error access is looked at again. If it is off, the round stops with `NoAccess`: nothing
  more is read or written, what waits stays waiting, and the writer is told how to turn it on again.
- No answer within 3 seconds is "not now" and the round stops, never "off" (only a picture can wait alone for
  the next round, as with any place out of reach). The question is never asked with
  the session lock held, because Android's main thread answers it and may want that lock.

A missing folder or card stops the round as on a computer (`Vanished`) and is never created again.

## Choosing the folder

In the app, not with Android's picker, which answers with a document address and not a path, and sends
the writer away once more (the vault may lock). Our list marks folders that hold Syncthing's `.stfolder`
or a vault. Refused: the top of the phone's storage, hidden folders, and `Android/data` and `Android/obb`,
which other apps cannot open and which go when the app is uninstalled. A folder with anything of a vault
in it (even hidden temporary files) but no `vault.json` is refused on a device that has a vault: Syncthing is
still copying, and a second header would mix two vaults. This is looked at when connecting and before every
round until the first good one.

## Syncthing beside us

- It ignores our locks. Before every rename the file is looked at once more; what is left is an instant.
  A version overwritten in that instant is still on the device that wrote it, and comes back as a copy
  ([ADR 0013](0013-page-lineage.md)).
- It writes to a hidden temporary file and renames, so we never see half a file of its making. Another
  tool may copy in place: a cut file fails its check, is left alone and named.
- `.stfolder`, `.stversions` and its temporary files are never listed, read or deleted.

## What was not checked on a device

Nothing here ran on a phone, and Android's source could not be opened from where it was written. The pull
request lists what to try. Known only from documentation, search results or memory: what a listing shows without
access, that Android ends the app when access is turned off, that folder locks work on shared storage
(a fallback exists if they are refused), and how fast a round is with thousands of files: each round
reads every page in the folder.
