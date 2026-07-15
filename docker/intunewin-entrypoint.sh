#!/usr/bin/env bash
# Wrap the official IntuneWinAppUtil.exe (run under Wine) to package a single
# installer .exe into an Intune .intunewin file.
#
#   build-intunewin <installer.exe> <output-dir>
set -euo pipefail

installer=${1:?usage: build-intunewin <installer.exe> <output-dir>}
outdir=${2:?usage: build-intunewin <installer.exe> <output-dir>}

# -c packages every file in the source folder, so give the installer a folder
# of its own with nothing else in it.
src=$(mktemp -d)
cp "$installer" "$src/"
mkdir -p "$outdir"

# -q runs non-interactively; xvfb provides the display Wine expects.
xvfb-run -a wine /opt/IntuneWinAppUtil.exe \
    -c "$src" -s "$(basename "$installer")" -o "$outdir" -q

rm -rf "$src"
