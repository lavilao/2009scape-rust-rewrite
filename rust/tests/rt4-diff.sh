#!/usr/bin/env bash
# Offline checks with synthetic gameplay data. Run from rust/.
set -euo pipefail
cargo test --locked -p rs2009-protocol --example rt4_diff
cargo build --locked -p rs2009-protocol --example rt4_diff
compare="${CARGO_TARGET_DIR:-target}/debug/examples/rt4_diff"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
printf '\x5d\xd7\x05\x81\x0c\x96\x0c\x12' > "$scratch/reference"
printf '\x5d\xd7\x05\x81\x0c\x96\x0c\x13' > "$scratch/candidate"
"$compare" from-client "$scratch/reference" "$scratch/reference" | grep -Fx 'Matched 2 frames (8 bytes)'
if "$compare" from-client "$scratch/reference" "$scratch/candidate" > "$scratch/error" 2>&1; then
  exit 1
fi
[[ $(cat "$scratch/error") == 'frame 2 at stream offset 1: opcode 215 differs at body offset 4 (stream offset 7)' ]]
printf '\x0b\x01\xe1\x00\x00' > "$scratch/server"
"$compare" from-server "$scratch/server" "$scratch/server" | grep -Fx 'Matched 2 frames (5 bytes)'
dd if=/dev/zero of="$scratch/large" bs=1 count=1 seek=16777216 2>/dev/null
if "$compare" from-client "$scratch/large" "$scratch/reference" > "$scratch/error" 2>&1; then
  exit 1
fi
grep -Fx 'reference: input exceeds 16777216 bytes' "$scratch/error"
