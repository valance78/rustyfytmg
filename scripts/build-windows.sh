#!/usr/bin/env bash
# Build the Windows release executable and copy it to dist/.
# Cross-compiling from Linux needs the GNU target and MinGW-w64:
#   rustup target add x86_64-pc-windows-gnu
#   sudo apt install gcc-mingw-w64-x86-64
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export PATH="$HOME/.cargo/bin:$PATH"

TARGET="x86_64-pc-windows-gnu"
EXE="target/$TARGET/release/rustyfytmg.exe"

note() { printf '\n==> %s\n' "$*"; }

if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo was not found. Install Rust from https://rustup.rs and retry." >&2
    exit 1
fi

if ! rustup target list --installed 2>/dev/null | grep -qx "$TARGET"; then
    echo "Rust target $TARGET is not installed. Run: rustup target add $TARGET" >&2
    exit 1
fi

if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1 && [ "$(uname -s)" != "MINGW64_NT"* ] && [ "$(uname -s)" != "MSYS_NT"* ]; then
    echo "MinGW-w64 gcc was not found. On Debian/Ubuntu run: sudo apt install gcc-mingw-w64-x86-64" >&2
    exit 1
fi

note "Building RustyFytmg for $TARGET (release)"
cargo build --release --target "$TARGET"

note "Copying executable to dist/"
mkdir -p dist
cp "$EXE" "dist/rustyfytmg.exe"

ls -lh "dist/rustyfytmg.exe"
sha256sum "dist/rustyfytmg.exe"
