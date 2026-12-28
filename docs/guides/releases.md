# Releases and going back to an older version

Every version is published on GitHub (Releases) and is **never deleted**, so if an update
ever cannot open your vault, you reinstall the version before it.

```mermaid
flowchart LR
    C["CHANGELOG: entries under Unreleased"] --> B["cargo xtask bump X.Y.Z"]
    B --> P["Pull request chore(release): vX.Y.Z"]
    P --> M["Merge: tag-release.yml tags vX.Y.Z"]
    M --> W["Release workflow, after your OK"]
    W --> D["Linux, Windows packages"]
    W --> A["APK, signed with your key"]
    D & A --> R["GitHub release + SHA256SUMS + attestations"]
    M2["macOS package, when a Mac is free"] --> R
    W --> M2
```

## What each file is for

| File | Who |
|---|---|
| `writer-aid-X.Y.Z.x86_64.rpm` / `.aarch64.rpm` | Fedora, Nobara (PC / ARM) |
| `writer-aid_X.Y.Z_amd64.deb` / `_arm64.deb` | Debian, Ubuntu, Mint (PC / ARM) |
| `writer-aid_X.Y.Z_x64-setup.exe` | Windows 10 and 11: the installer to use |
| `writer-aid_X.Y.Z_x64.msi` | Windows, for admins who deploy MSI packages |
| `wix-3.14.1-source.zip` | Nobody needs it to install: source and licence (MS-RL) of the WiX parts inside the MSI |
| `writer-aid_X.Y.Z_universal.dmg` | macOS 10.13 or newer, Intel and Apple silicon |
| `writer-aid-X.Y.Z.apk` | Android 10 or newer |
| `SHA256SUMS`, `writer-aid.cdx.json` | Checksums of every file; list of components (SBOM) |

**No AppImage**: it carries copies of system libraries, about 40 of them under the GPL or LGPL,
and whoever publishes those must publish their source too. Other Linux systems
[build their own](build-appimage.md); `self-build.yml` checks weekly that this still works.
Before adding any package that bundles system libraries, check their licences.

Every package is attested (`gh attestation verify FILE --repo trucs-et-machins/Writer-Aid`).
To try the packages before tagging: Actions → **Package check** → *Run workflow* (from
any branch; nothing signed or published; downloads kept 3 days).

## Install for friends

Step by step, for non-technical friends (which file, the one-time Windows, macOS and
Android warnings, first start): [install](install.md). The builds are not signed with a
paid certificate yet (WX-05), so each system warns once at the first start.

## Make a release

1. List what changed under `## Unreleased` in `CHANGELOG.md` (lines starting with `- `).
2. From an up-to-date `main`: `cargo xtask bump 0.5.0`. It makes the branch `release/v0.5.0`,
   sets the version in `Cargo.toml`, `Cargo.lock` and `tauri.conf.json`, moves the changelog
   entries under `## 0.5.0 — <today>` and commits `chore(release): v0.5.0`.
3. `git push -u origin release/v0.5.0`, then open the pull request on GitHub. Keep the title
   exactly `chore(release): v0.5.0`.
4. Merge it once the checks are green. `tag-release.yml` checks that the title and versions
   agree, tags the merged commit `v0.5.0` and starts the release workflow.
5. Actions → **Release** → *Review deployments* → approve. The workflow checks the tag,
   versions and changelog again, builds, signs, and publishes the release with the changelog
   section as notes.

Never push a `v*` tag by hand before the release PR is merged: the tag would point at the
old version and the release would refuse it.
Before a release, Actions → **Cross-platform** → *Run workflow* tests the Mac version.

**The Mac package comes last.** The release does not wait for it. If GitHub found no Mac
("not acquired by Runner"), open the release run and choose *Re-run failed jobs*, as often as
needed, within 30 days. Never *Re-run all jobs*: the release exists already.

A failed release: fix the cause, then release the next patch version; a tag is never moved.
`v0.1.0` (the first trialled build) has no release: `v0.1.1` is the same app. `v0.4.0` was
pushed before its bump and has no release either: `v0.4.1` is the first 0.4.

## One-time setup (GitHub)

1. Settings → Environments → **New environment** `release`. Deployment branches and tags:
   *Selected* → tag rule `v*`. Required reviewer: yourself (each release waits for your OK).
2. Add the two secrets, from a terminal (`gh` prompts for the password; it never lands in
   your shell history):

```sh
base64 -w0 ~/keys/writer-aid.jks | gh secret set ANDROID_KEYSTORE_BASE64 --env release
gh secret set ANDROID_KEYSTORE_PASSWORD --env release
```

The workflow refuses an APK whose certificate is not the one pinned in `ANDROID_CERT_SHA256`
(`.github/workflows/release.yml`): the phone would refuse it as an update. A new key means a
new pin, and an uninstall on the phone.

## Go back on the desktop

Your vault stays where it is: only the app changes. Download the older version, check it,
then install it over the newer one.

```sh
gh release download v0.1.1 --pattern '*.rpm' --pattern SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify ./*.rpm --repo trucs-et-machins/Writer-Aid   # releases built since it is public
sudo dnf downgrade ./*.rpm
```

- **Debian, Ubuntu**: `sudo apt install --allow-downgrades ./writer-aid_X.Y.Z_amd64.deb`.
- **Your own AppImage**: run the older file, or [build](build-appimage.md) the older version.
- **Windows**: run the older `-setup.exe` and let it remove the newer version first.
  Never tick **Delete the application data** in an uninstaller: that is this computer's
  copy of the vault (`%LOCALAPPDATA%\dev.writeraid.app`).
- **macOS**: open the older `.dmg` and drag Writer Aid into Applications, choosing
  **Replace** (the vault in `~/Library/Application Support/dev.writeraid.app` stays).

## Go back on the phone

Android never installs an older version over a newer one. Going back means uninstalling,
which **deletes the phone's copy** of the vault, so:

1. On the desktop: sync and check the chip says **Synced**.
2. On the phone: sync once more if it still opens; then uninstall Writer Aid.
3. `gh release download v0.1.1 --pattern '*.apk'`, then `adb install writer-aid-0.1.1.apk`.
4. Open it and choose **Join my existing vault**.

## Why an older version can still open the vault

- Each vault format lives in its own folder (`v2/`, later `v3/`…), locally and in Dropbox.
  A newer format never rewrites the older folder ([ADR 0014](../adr/0014-vault-format-2.md)).
- Golden fixtures of every released format must keep opening; CI refuses any change to them.
- Limit: after a newer format took over, the older version only sees the vault **as it was**
  when the newer one started. Keep a plaintext export before risky updates.

## First release that knows images

The constant `FIRST_IMAGE_BUILD` in `crates/app/src/attachments/gate.rs` is the first release
that reads `attachments/` and `blobs/` (ADR 0027). It is `0.7.0` until that release is cut.
Change it in the same pull request as the release notes, never later: an older build is
refused for the first image or pin while it is below this value.

`cargo xtask bump` checks the constant against the release before it writes anything, using
`PICTURES_ON` in `crates/app/src/story_maps.rs` (true once the build can add images):

| Versions | Result |
|---|---|
| The last release is at or above the constant | Nothing to check: the images release has happened, and the constant never changes again |
| The new version is the constant | Allowed: this is the images release |
| The new version is above it, the last release below it | Refused: raise the constant to the new version in the same pull request |
| The new version is below it, `PICTURES_ON` true | Refused: this build could add images, but the gate would call it too old |
| The new version is below it, `PICTURES_ON` false | Allowed |

So the first release that adds images is the one whose version is the constant, and the
constant is raised to it in that release's pull request. The bump message says which file to
change and to which value.
