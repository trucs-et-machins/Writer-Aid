# Documentation map

Start with the [root README](../README.md) for the pitch, [AGENTS.md](../AGENTS.md) for the rules.

```mermaid
flowchart LR
    R["README"] --> G["guides"]
    R --> A["architecture"]
    A --> D["adr"]
    A --> S["security"]
    P["plan"] --> D
    X["research"] --> D
```

| Area | File | What it answers |
|---|---|---|
| Plan | [ROADMAP](plan/ROADMAP.md) | Phases and status |
| Plan | [v0.1](plan/backlog-v0.1.md), [v0.2](plan/backlog-v0.2.md), [cross-platform](plan/backlog-cross-platform.md), [later](plan/backlog-later.md), [rejected](plan/rejected.md) | What is built, next, maybe, never |
| Architecture | [overview](architecture/overview.md) | Crates, request flow |
| Architecture | [data-model](architecture/data-model.md) | Pages, kinds, links, ranks, tombstones |
| Architecture | [vault-format](architecture/vault-format.md) | Files, keyslots, encryption layout |
| Architecture | [vault test vectors](architecture/vault-test-vectors.md) | Fixed bytes every build must reproduce |
| Architecture | [vault test vectors, format 3](architecture/vault-test-vectors-v3.md) | Format 3 values and the second implementation |
| Architecture | [attachments](architecture/attachments.md) | Encrypted images: kinds 7 and 8, caps, write once |
| Architecture | [pictures](architecture/pictures.md) | Cleaning a picked picture before it is kept: orientation, shrink, profile, output, timing |
| Architecture | [links and ranks](architecture/links-and-ranks.md) | Links between pages, the order rule |
| Architecture | [sync](architecture/sync.md) | Engine, remotes, conflicts |
| Architecture | [Dropbox remote](architecture/dropbox.md) | Requests, listings, rate limits, what the fake server imitates |
| Architecture | [WebDAV remote](architecture/webdav.md) | Nextcloud, Koofr and others: writing, listing, the connect test, the fake server |
| Security | [threat-model](security/threat-model.md) | What we defend, what we do not |
| Decisions | [adr/](adr/) | ADRs 0001 to 0042 |
| Research | [stack](research/2026-11-stack.md), [tooling](research/2026-11-tooling.md), [sync-crypto](research/2026-11-sync-crypto.md), [feature-debate](research/2026-11-feature-debate.md) | Evidence behind the ADRs |
| Guides | [install](guides/install.md) | Install, first start, the warnings: for friends |
| Guides | [build your own AppImage](guides/build-appimage.md) | Linux without an RPM or DEB: one command |
| Guides | [getting-started](guides/getting-started.md) | Set up a Fedora/Nobara machine |
| Guides | [dropbox-setup](guides/dropbox-setup.md) | Connect Dropbox; your own app; register the shared app |
| Guides | [webdav-setup](guides/webdav-setup.md) | Connect Nextcloud, Koofr or another WebDAV service; move there |
| Guides | [syncthing-setup](guides/syncthing-setup.md) | Sync without a cloud; the folder on the phone |
| Guides | [pull request screenshots](guides/pull-request-screenshots.md) | Take them, and show them in the description |
| Guides | [releases](guides/releases.md) | Publish a version; go back to an older one |
| Guides | [dependency updates](guides/dependency-updates.md) | Renovate, the weekly task, security exceptions |
| Guides | [GitHub settings](guides/github-settings.md) | Settings for the public repository: rulesets, Actions, security |
| Guides | [add a call](guides/add-a-call.md), [add a page kind](guides/add-a-page-kind.md), [change the vault format](guides/change-the-vault-format.md), [plain-text backup](guides/plaintext-backup.md), [add a remote](architecture/sync.md), add a screen (in `crates/ui/AGENTS.md`), [Android](guides/android.md) | Recipes for common changes |
| Releases | [CHANGELOG](../CHANGELOG.md), [0.6](changelog/0.6.md), [0.5](changelog/0.5.md), [0.4](changelog/0.4.md), [0.3](changelog/0.3.md), [0.1–0.2](changelog/0.1-0.2.md) | What changed in each version |
| Tour | [screenshot gallery](gallery/README.md), [v0.1 slide deck](tour/index.html) (open in a browser, arrow keys) | What the app looks like, desktop and phone |

## ADR index

| # | Title |
|---|---|
| [0001](adr/0001-tauri-leptos.md) | Tauri 2 + Leptos CSR |
| [0002](adr/0002-codemirror-island.md) | CodeMirror island |
| [0003](adr/0003-rustcrypto-not-age.md) | RustCrypto, not age |
| [0004](adr/0004-one-file-per-page.md) | One file per page |
| [0005](adr/0005-pluggable-remotes-dropbox-first.md) | Pluggable remotes, Dropbox first |
| [0006](adr/0006-material3-ink-theme.md) | Material 3 + Ink theme |
| [0007](adr/0007-dependency-policy.md) | Dependency policy |
| [0008](adr/0008-no-ai-in-app.md) | No AI in the app |
| [0009](adr/0009-dev-vault-fence.md) | Dev-vault fence |
| [0010](adr/0010-android-hardening.md) | Android hardening |
| [0011](adr/0011-core-dump-guard.md) | Core dump guard |
| [0012](adr/0012-missing-is-not-deleted.md) | A missing file is never a deletion |
| [0013](adr/0013-page-lineage.md) | Page lineage |
| [0014](adr/0014-vault-format-2.md) | Vault format 2, and how it may change |
| [0015](adr/0015-plaintext-backup-format.md) | The plain-text backup is a stored format |
| [0016](adr/0016-snapshot-tombstones.md) | Snapshot tombstones: a purge takes the page's snapshots |
| [0017](adr/0017-story-dates-and-calendar.md) | Story dates on a custom calendar |
| [0018](adr/0018-relationship-records.md) | Relationships are records of their own |
| [0019](adr/0019-reading-marks.md) | Reading marks, a record kind of their own |
| [0020](adr/0020-passphrase-change-and-rekey.md) | Real passphrase change: lock other devices and re-key (built) |
| [0021](adr/0021-rendered-markdown.md) | Rendered Markdown is a decoration layer |
| [0022](adr/0022-offline-spelling.md) | Offline spelling with bundled Hunspell dictionaries |
| [0023](adr/0023-fingerprint-unlock.md) | Fingerprint unlock through the Android Keystore |
| [0024](adr/0024-shared-text-in-memory.md) | Shared text waits in memory, never on disk |
| [0025](adr/0025-setup-payoff-ledger.md) | Setups and payoffs, as marks of two new kinds |
| [0026](adr/0026-second-rekey.md) | A second (and later) re-key, still format 3 |
| [0027](adr/0027-encrypted-images.md) | Encrypted images: two record kinds, no format change |
| [0028](adr/0028-image-crates.md) | Image crates for untrusted pictures |
| [0029](adr/0029-maps-and-pins.md) | Maps are pages, pins are records of their own |
| [0030](adr/0030-sealed-inbox.md) | The sealed inbox: captures sealed to the vault's public key |
| [0031](adr/0031-damaged-files-and-kept-passphrase.md) | Damaged files never stop a re-key; one kept passphrase; why a lock is asked |
| [0032](adr/0032-unchanged-pictures-on-windows.md) | Telling an unchanged picture on Windows |
| [0033](adr/0033-split-and-merge-scenes.md) | Splitting and merging scenes |
| [0034](adr/0034-lock-on-sleep.md) | The vault locks when the computer sleeps; copies marked sensitive |
| [0035](adr/0035-combining-two-versions.md) | Settling two versions of a page (proposed) |
| [0036](adr/0036-trash-screen.md) | The trash screen: read, restore, delete for good |
| [0037](adr/0037-darlings-jar.md) | The darlings jar: long cuts kept for a while |
| [0038](adr/0038-facts-by-story-date.md) | Facts that change at a story date |
| [0039](adr/0039-replace-across-the-book.md) | Replacing words across the book |
| [0040](adr/0040-comparing-a-snapshot.md) | Seeing what changed since a snapshot |
| [0041](adr/0041-webdav-places.md) | WebDAV places: Nextcloud, Koofr; why not S3 |
| [0042](adr/0042-folder-on-the-phone.md) | A sync folder on the phone, with All files access |

## Doc rules

Docs at most 150 lines (ADRs 40). One diagram plus a table beats paragraphs. Mermaid labels with special characters are quoted. Mark v0.2 items clearly.
