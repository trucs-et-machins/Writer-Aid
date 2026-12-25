# Build your own AppImage (any Linux)

For Linux systems without an RPM or DEB (Arch, openSUSE, Gentoo…). An AppImage is the whole
app in one file: nothing to install, and nothing to remove but the file.

```mermaid
flowchart LR
    A["Get the source of a release"] --> B["Run build.sh"] --> C["release-files/…AppImage"] --> D["Allow it to run, open it"]
```

## What you need

- [Podman](https://podman.io) or Docker, from your distribution. The build tools stay inside
  a container: nothing else is installed on your computer.
- About 15 GB of free disk space, an internet connection, and some patience the first time.
- Linux from 2024 or newer (glibc 2.39), on a PC (x86_64) or ARM (aarch64).

## Build it

Replace `X.Y.Z` with the newest version on the
[Releases page](https://github.com/trucs-et-machins/Writer-Aid/releases).

```sh
git clone --depth 1 --branch vX.Y.Z https://github.com/trucs-et-machins/Writer-Aid.git
cd Writer-Aid
packaging/appimage/build.sh
```

The file appears in `release-files/`. Allow it to run (`chmod +x`, or right-click →
Properties), then double-click it. To update, do the same with the newer version.

The first release with this script is the one after 0.6.1.

## Good to know

- **Dropbox**: a self-made build may ask for an **App key** when you connect Dropbox:
  [use your own Dropbox app](dropbox-setup.md#use-your-own-dropbox-app-advanced). To build
  yours in, run `WA_DROPBOX_APP_KEY=yourkey packaging/appimage/build.sh`.
- **Your vault** stays where every other Linux package keeps it, so you can switch between them.
- **Docker instead of Podman**, with both installed: `CONTAINER_ENGINE=docker packaging/appimage/build.sh`.
- **Free the space again**: `podman rmi writer-aid-appimage-builder` (or `docker rmi …`).
- **Sharing the file**: it is meant for your own computers. It contains copies of Linux
  system libraries, some under the GPL and LGPL; if you pass it on, you must also provide
  their source code. Better: send this page.

## Why it is not on the Releases page

For that same reason: publishing it means publishing the source of about 40 other projects
with every version. The RPM and DEB use the libraries your system already has, so they
don't carry that duty.

## If it fails

| Symptom | Fix |
|---|---|
| "Install Podman or Docker first" | Install one, for example `sudo pacman -S podman` |
| Permission denied on `docker.sock` | Use Podman, or add yourself to the `docker` group |
| No space left on device | Free some space, then run it again |
| Anything else | Run it again (downloads sometimes fail), then [open an issue](https://github.com/trucs-et-machins/Writer-Aid/issues) with the last lines |

Every week, and whenever these files change, CI builds an AppImage with this same script on
both PC and ARM (`self-build.yml`), so a broken recipe shows up there first. A change that only
bumps a tool the recipe does not use in `quality/tools.toml` skips that build.
