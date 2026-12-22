#!/usr/bin/env bash
# Builds the desktop packages for the runner's system and copies them to release-files/
# under the names a release publishes (docs/guides/releases.md). Run from the repository
# root, after `.github/actions/desktop-bundles` installed the tools.
#
# `desktop-bundles.sh appimage` builds only the AppImage, for packaging/appimage/build.sh.
# Releases have none: it holds copies of system libraries whose licences (GPL, LGPL) ask
# whoever passes them on to provide their source too (docs/guides/releases.md).
set -euo pipefail
shopt -s nullglob

version=$(node -p 'JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")).version' \
  crates/app/tauri.conf.json)
scripts="${GITHUB_WORKSPACE:-$PWD}/.github/scripts"
runner="$scripts/auditable-runner.sh"
target=""
arch=X64
if [ "$(uname -m)" = aarch64 ]; then
  arch=ARM64
fi
case "${RUNNER_OS:-Linux}-${RUNNER_ARCH:-$arch}" in
  Linux-X64) bundles=deb,rpm deb=amd64 rpm=x86_64 ;;
  Linux-ARM64) bundles=deb,rpm deb=arm64 rpm=aarch64 ;;
  Windows-X64) bundles=nsis,msi runner="$scripts/auditable-runner.cmd" ;;
  macOS-*) bundles=dmg target=universal-apple-darwin ;;
  *)
    echo "::error::no desktop packages for $RUNNER_OS $RUNNER_ARCH"
    exit 1
    ;;
esac
if [ "${1:-}" = appimage ]; then
  bundles=appimage
fi

args=(tauri build --ci --bundles "$bundles" --runner "$runner")
if [ -n "$target" ]; then
  args+=(--target "$target")
fi
(cd crates/app && cargo "${args[@]}")

bundle="target/${target:+$target/}release/bundle"
mkdir -p release-files

# Copies the one file the pattern matched to release-files/<name>.
take() {
  local name=$1
  shift
  if [ "$#" -ne 1 ]; then
    echo "::error::expected one file for $name, found $#"
    exit 1
  fi
  cp "$1" "release-files/$name"
  echo "release-files/$name"
}

case "${RUNNER_OS:-Linux}" in
  Linux)
    if [ "$bundles" = appimage ]; then
      take "writer-aid_${version}_${deb}.AppImage" "$bundle"/appimage/*.AppImage
    else
      take "writer-aid_${version}_${deb}.deb" "$bundle"/deb/*.deb
      take "writer-aid-${version}.${rpm}.rpm" "$bundle"/rpm/*.rpm
    fi
    ;;
  Windows)
    # The release publishes the source of this WiX version beside the MSI (release.yml).
    if [ ! -d "$LOCALAPPDATA/tauri/WixTools314" ]; then
      echo "::error::Tauri no longer uses WiX 3.14.1: update the WiX source in release.yml"
      exit 1
    fi
    take "writer-aid_${version}_x64-setup.exe" "$bundle"/nsis/*-setup.exe
    take "writer-aid_${version}_x64.msi" "$bundle"/msi/*.msi
    ;;
  macOS)
    take "writer-aid_${version}_universal.dmg" "$bundle"/dmg/*.dmg
    ;;
esac
