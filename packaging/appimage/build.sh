#!/usr/bin/env bash
# Builds a Writer Aid AppImage on any Linux, for your own use: docs/guides/build-appimage.md.
# Everything happens in a throwaway container; only release-files/ is written here.
#
#   packaging/appimage/build.sh          needs Podman or Docker, nothing else
#   CONTAINER_ENGINE=docker ...          choose one when both are installed
#   WA_DROPBOX_APP_KEY=... ...           the Dropbox App key to build in (optional)
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
image=writer-aid-appimage-builder
container="writer-aid-appimage-$$"

engine=${CONTAINER_ENGINE:-}
for candidate in podman docker; do
  if [ -z "$engine" ] && command -v "$candidate" > /dev/null; then
    engine=$candidate
  fi
done
if [ -z "$engine" ]; then
  echo "Install Podman or Docker first, then run this again." >&2
  exit 1
fi

context=$(mktemp -d)
cleanup() {
  rm -rf "$context"
  "$engine" rm --force "$container" > /dev/null 2>&1 || true
}
trap cleanup EXIT

echo "== 1/2 Preparing the build tools (slow the first time, then reused)"
cp "$root/packaging/appimage/Containerfile" "$root/rust-toolchain.toml" \
  "$root/quality/tools.toml" "$root/editor/package.json" "$context/"
"$engine" build --tag "$image" --file "$context/Containerfile" "$context"

echo "== 2/2 Building the AppImage"
# The source goes in through a pipe and the result comes out with `cp`: no shared folder, so
# no trouble with SELinux labels or files owned by root.
tar -C "$root" --exclude=./target --exclude=./release-files --exclude=./.git \
  --exclude=./.claude --exclude=node_modules --exclude=./editor/dist \
  --exclude=./crates/ui/dist --exclude=./crates/ui/vendor --exclude=./crates/app/gen/android \
  -cf - . \
  | "$engine" run --interactive --name "$container" --env WA_DROPBOX_APP_KEY "$image" bash -c '
      set -euo pipefail
      mkdir writer-aid && cd writer-aid && tar -xf -
      (cd editor && pnpm install --frozen-lockfile)
      cargo fetch --locked
      .github/scripts/desktop-bundles.sh appimage'

mkdir -p "$root/release-files"
"$engine" cp "$container:/home/builder/writer-aid/release-files/." "$root/release-files/"
echo "Done. Your AppImage:"
ls -1 "$root"/release-files/*.AppImage
