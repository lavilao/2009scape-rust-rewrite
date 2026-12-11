#!/usr/bin/env bash
# Packages the release zip on Linux / macOS CI runners (mirrors the Windows
# PowerShell step in .github/workflows/release.yml).
#
# Usage: package-unix.sh <zip-name> <run-script>
#   e.g. package-unix.sh 2009scape-rust-linux-x64 run-linux.sh
set -euo pipefail

ZIP_NAME="${1:?zip name required}"
RUN_SCRIPT="${2:?run script required}"

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
STAGE="$ROOT/$ZIP_NAME"

BIN_DIR="$ROOT/rust/target/release"
for bin in rs2009-launcher rs2009-client rs2009-server; do
    if [ ! -f "$BIN_DIR/$bin" ]; then
        echo "error: $BIN_DIR/$bin not found — run 'cargo build --release --workspace' first" >&2
        exit 1
    fi
done

rm -rf "$STAGE"
mkdir -p "$STAGE/game/worldprops" "$ROOT/dist"

cp "$BIN_DIR/rs2009-launcher" "$STAGE/"
cp "$BIN_DIR/rs2009-client" "$STAGE/"
cp "$BIN_DIR/rs2009-server" "$STAGE/"
cp "$ROOT/rust/game/config.json" "$STAGE/game/"
cp "$ROOT/rust/game/worldprops/"* "$STAGE/game/worldprops/"
# runtime data: item definitions, XTEA keys and (when downloaded in CI) the
# real 530 cache — copied wholesale from game/data
if [ -d "$ROOT/rust/game/data" ]; then
    mkdir -p "$STAGE/game"
    cp -R "$ROOT/rust/game/data" "$STAGE/game/"
fi
cp "$ROOT/rust/packaging/QUICKSTART.md" "$STAGE/"
cp "$ROOT/rust/packaging/$RUN_SCRIPT" "$STAGE/"
cp "$ROOT/rust/packaging/PLACE_CLIENT_JAR_HERE.txt" "$STAGE/game/"
cp "$ROOT/LICENSE" "$STAGE/"
chmod +x "$STAGE/rs2009-launcher" "$STAGE/rs2009-client" "$STAGE/rs2009-server" "$STAGE/$RUN_SCRIPT"

ZIP_PATH="$ROOT/dist/$ZIP_NAME.zip"
rm -f "$ZIP_PATH" "$ZIP_PATH.sha256"
(cd "$ROOT" && zip -r -X -q "$ZIP_PATH" "$ZIP_NAME")
(cd "$ROOT" && sha256sum "dist/$(basename "$ZIP_PATH")" > "$ZIP_PATH.sha256")

echo "Packaged: $ZIP_PATH"
unzip -l "$ZIP_PATH" | tail -n +4
