# Threat model

Goal: nobody but the writer reads the manuscript, wiki or notes, and the writer never loses them.

## Trust boundaries

```mermaid
flowchart LR
    subgraph Device["Device (desktop or phone)"]
        W["WebView: Leptos UI + CodeMirror"]
        B["Rust backend: app, workspace, vault"]
        L[("Local encrypted copy")]
        W <-->|"typed calls only"| B
        B --> L
    end
    B -->|"ciphertext, random names"| R[("Remote: Dropbox App folder, WebDAV or folder")]
    A["Coding agents / other same-user processes"] -.->|"can read files, not keys"| L
    P["Phone OS: assistants, backup, keyboard"] -.-> W
    R -.-> C["Cloud provider and its AI"]
```

Plaintext exists only in the WebView and backend RAM. The WebView has no network access; only the backend talks to the remote.
It may load only the app's own origin (plus the dev server in debug builds), and every new window is refused. Rust opens the Dropbox
sign-in, its fixed App Console and the Nextcloud sign-in (only at the address typed) in the system browser. The UI can open nothing and has no opener permission.
The Tauri API is not a page global (`withGlobalTauri` off, WA-F6): the UI calls `window.__TAURI_INTERNALS__.invoke`,
which Tauri always injects. That object is still reachable by any script in the page, so the real fence is the CSP
(own scripts only) and the `default` capability: `call`, listening to events, the back-button listener and exit, pinned by a test.

## Threats

| Threat | In scope | Mitigation | Residual |
|---|---|---|---|
| Cloud provider, its AI, breach | yes | E2EE before upload, random names, Padmé padding, App-folder scope (Dropbox) | provider sees count, sizes, times, IP, account |
| Tampering or rollback at the remote | yes | AEAD with AAD (vault, page, version); failure is closed; a missing file is restored, a missing or foreign `vault.json` stops sync | rollback, same-vault clones, replaced keyslots, races on dumb remotes ([limits](../architecture/sync.md#what-is-not-guaranteed)): keep backups |
| Phone assistants, screenshots, recents | yes | `FLAG_SECURE`, autofill and content capture off | accessibility services, root |
| Google backup, device transfer | yes | no backup, `dataExtractionRules` for both modes | none known |
| Keyboard learning | partly | Android: `IME_FLAG_NO_PERSONALIZED_LEARNING` on every input connection of the WebView, a setting on by default (`KeyboardPrivacy.kt`); Settings names the keyboard in use and says if it was installed later | a keyboard may ignore the flag, or send what is typed to its maker |
| Clipboard history, cloud clipboard | partly | Every copy is marked as sensitive ([ADR 0034](../adr/0034-lock-on-sleep.md)): kept out of the history on Windows and KDE, no preview from Android 13 | Android keyboards, GNOME extensions and macOS may ignore the mark; Apple's Universal Clipboard; any app can read a copy while it is there |
| Coding agents and same-user processes | partly | dev-vault fence, key never in files or env, agents denied vault path, no core dumps, auto-lock | a determined same-user process can read RAM |
| Computer left asleep | yes | Locks before sleep (Linux with logind) or at wake (every desktop) ([ADR 0034](../adr/0034-lock-on-sleep.md)) | Windows, macOS: decrypted text stays in RAM during the sleep and may show for about a second at wake; sleeps under 30 seconds do not lock |
| Lost or stolen phone | yes | auto-lock, key wiped on lock, revoke Dropbox token | unlocked and seized device |
| Fingerprint unlock (Android, opt-in) | yes | Keystore key (StrongBox if present) needed for each unlock, dropped when a finger is enrolled; slot bound to the passphrase ([ADR 0023](../adr/0023-fingerprint-unlock.md)); passphrase to turn it on | a finger the phone accepts; a rooted phone |
| Text shared from other apps (Android) | yes | Filed as a capture when unlocked; while locked sealed to the vault's public key ([ADR 0030](../adr/0030-sealed-inbox.md)); held in RAM only if sealing fails, for example before the first unlock after an update ([ADR 0024](../adr/0024-shared-text-in-memory.md)) | held in RAM only when sealing fails: lost if the app is closed first; a memory dump while it waits |
| Text captured while locked (sealed inbox) | yes | Sealed to the vault's public key: the secret is an HKDF subkey of the vault key and is never stored. A thief of the locked device can add captures, not read them; the locked app shows only how many wait ([ADR 0030](../adr/0030-sealed-inbox.md)) | file count, padded sizes and times are visible on the device; a device lost before its next unlock takes its waiting captures with it |
| Forged captures | partly | A capture has no author; it arrives as plain text in the Inbox and is treated as such | whoever can write to the app's folder can add one |
| Replaced public key file | partly | Rewritten with the right key at every unlock; captures that do not open are kept and counted; only the writer removes them | whoever can write to the app's folder can replace the key and read captures made until the next unlock; a locked app has no secret to check the file with |
| Long cuts kept for a while (darlings jar) | yes | Sealed with the vault key, on the device where the cut was made only, never synced or exported; deleted after 90 days of use, or at once with Empty cuts; can be turned off ([ADR 0037](../adr/0037-darlings-jar.md)) | text the writer deleted can be read in the unlocked app until then; number, sizes and times of the files are visible; a deleted file's encrypted bytes can stay on the disk |
| Weak passphrase | yes | Argon2id (m=64 MiB, t=3), diceware advice | offline guessing on stolen ciphertext |
| Losing the work | yes (likeliest) | 24-word recovery phrase, no deletion by absence ([ADR 0012](../adr/0012-missing-is-not-deleted.md)), keep-both conflicts unless [lineage](../adr/0013-page-lineage.md) proves descent, both passphrases, tombstones, plain-text backup that imports back ([ADR 0015](../adr/0015-plaintext-backup-format.md)) | lost phrase and passphrase: unrecoverable; text whose last copy is gone; devices with older builds ([limits](../architecture/sync.md#what-is-not-guaranteed)) |
| Dropbox sign-in on a locked device | yes | only the PKCE verifier stays (RAM, 10 min, wiped); finishing needs an unlocked vault | a token obtained as the vault locks, or in a join, stays in RAM until unlock |
| WebDAV app password | yes | Sealed with the vault key, RAM only while open, wiped, never logged; HTTPS to the typed server only, no redirect followed; one that Nextcloud made is withdrawn on disconnecting while unlocked ([ADR 0041](../adr/0041-webdav-places.md)) | it opens the whole account, not one folder: whoever has the open device can read the other files there |
| All files access (Android, opt-in) | partly | Asked for only when the writer chooses a folder on the phone, after saying what it allows; the app lists folder names while choosing, then opens only that folder; only ciphertext is written ([ADR 0042](../adr/0042-folder-on-the-phone.md)) | a flaw in the app could reach photos and downloads; other apps with this access see the number, sizes and times of the files, and can replace or delete them (as [at any remote](../architecture/sync.md#what-is-not-guaranteed)) |
| Supply chain | yes | [dependency policy](../adr/0007-dependency-policy.md) | zero-day in a trusted crate |
| Logs and panics leaking text | yes | content-free logging rule, tests with canary strings | new code paths |

## What this does NOT protect against

- Malware, a rooted phone or an accessibility spy on an unlocked device.
- A targeted attacker with physical access and time, or who sees you type.
- Someone who obtains both the recovery phrase and the vault.
- Metadata the provider necessarily sees (activity times, sizes, IP).
- Beta-reader leaks after you export plaintext (watermarks are a later idea).
- Anyone who can open a plain-text backup folder: it is not encrypted, by the writer's choice.

## Windows and macOS desktop

- **File permissions.** On Unix, exports are 0600 and their new folders 0700. Windows has
  no such modes: the app keeps its data in `%LOCALAPPDATA%` (never the roaming profile,
  which a server copies), readable only by the user by the profile's default ACLs. An
  export folder the writer picks outside the profile keeps that folder's ACLs: choose one
  inside your user folder.
- **Core dumps.** The ADR 0011 hardening is Linux and Android only. macOS writes no core
  files unless enabled; Windows Error Reporting may keep a crash dump of a crashed app
  (with decrypted text in RAM) under the user's profile. Turn off WER dumps if that matters.
- **Names.** Export and sync names that Windows would read as a device (`CON`), a stream
  (`a:b`) or trims (`name.`) are refused (`fsx::plain_name`); such an export file is skipped.
- **Case.** The disks ignore case by default; vault file names are lowercase ids and export
  names are unique ignoring case, so none collide. Folder checks ignore case there too.

## Related

[ADR 0003](../adr/0003-rustcrypto-not-age.md), [0008](../adr/0008-no-ai-in-app.md), [0009](../adr/0009-dev-vault-fence.md), [0010](../adr/0010-android-hardening.md); [vault format](../architecture/vault-format.md); [research](../research/2026-11-sync-crypto.md).
