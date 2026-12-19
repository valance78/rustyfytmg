#!/usr/bin/env bash
# Build the Windows installer (NSIS) into dist/.
# Needs: RustyFytmg Windows release binary in target/ and NSIS (makensis).
# On Debian/Ubuntu: sudo apt install nsis
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"
TARGET_EXE="target/x86_64-pc-windows-gnu/release/rustyfytmg.exe"
INSTALLER="dist/RustyFytmg-Setup-${VERSION}.exe"

note() { printf '\n==> %s\n' "$*"; }

if ! command -v makensis >/dev/null 2>&1; then
    echo "makensis was not found. Install NSIS 3.x (Debian/Ubuntu: sudo apt install nsis)." >&2
    exit 1
fi

if [ ! -f "$TARGET_EXE" ]; then
    note "Windows executable is missing; building it first"
    bash "$ROOT/scripts/build-windows.sh"
fi

note "Building installer with NSIS (version $VERSION)"
mkdir -p dist
makensis -V2 installer/rustyfytmg.nsi

if [ ! -f "$INSTALLER" ]; then
    echo "Expected installer was not created: $INSTALLER" >&2
    exit 1
fi

note "Installer ready"
ls -lh "$INSTALLER" "dist/rustyfytmg.exe"
sha256sum "$INSTALLER" "dist/rustyfytmg.exe"
