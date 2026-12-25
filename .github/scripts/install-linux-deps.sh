#!/usr/bin/env bash
# Installs the Tauri system libraries and the Rust toolchain at the same time.
# Fails when either fails; the toolchain log is printed in both cases.
set -euo pipefail
log="$RUNNER_TEMP/toolchain-install.log"
rustup toolchain install >"$log" 2>&1 &
toolchain=$!
apt_status=0
sudo apt-get update && sudo apt-get install --no-install-recommends --yes \
  libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev \
  libxdo-dev libssl-dev patchelf || apt_status=$?
toolchain_status=0
wait "$toolchain" || toolchain_status=$?
echo "::group::rustup toolchain install (exit $toolchain_status)"
cat "$log"
echo "::endgroup::"
if [ "$apt_status" -ne 0 ] || [ "$toolchain_status" -ne 0 ]; then
  echo "::error::apt exit $apt_status, rustup exit $toolchain_status"
  exit 1
fi
