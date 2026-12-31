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

# Compare both directions in the same observed order. Interchanging two lines
# preserves both one-way streams, but must fail the trace comparison.
printf 'C 5d\nS 0b01\nC d705810c960c12\nS e10000\n' > "$scratch/ref.trace"
printf 'C 5D\r\nS 0B01\r\nC D705810C960C12\r\nS E10000' > "$scratch/test.trace"
"$compare" trace "$scratch/ref.trace" "$scratch/test.trace" | grep -Fx 'Matched 4 frames (13 bytes)'
expect_trace_failure() {
  if "$compare" trace "$scratch/ref.trace" "$scratch/test.trace" > "$scratch/error" 2>&1; then
    echo 'Unexpected trace match' >&2
    exit 1
  fi
  grep -Fx "$1" "$scratch/error"
}
printf 'C 5d\nC d705810c960c12\nS 0b01\nS e10000\n' > "$scratch/test.trace"
expect_trace_failure 'line 2: expected from-server, got from-client'
printf 'C 5d\nS 0b01\nC d705810c960c13\nS e10000\n' > "$scratch/test.trace"
expect_trace_failure 'line 3 (from-client) at stream offset 3: opcode 215 differs at body offset 4 (stream offset 9)'
printf 'C 5d\nS 0b010b02\n' > "$scratch/test.trace"
expect_trace_failure 'line 2: candidate: trailing bytes after frame'
