#!/usr/bin/env bash
set -euo pipefail
root="$(cd -- "$(dirname -- "$0")/.." && pwd)"
actual="$(mktemp)"
trap 'rm -f -- "$actual"' EXIT
java "$root/tests/Equipment530Reference.java" > "$actual"
cmp "$actual" "$root/crates/rs2009-protocol/tests/fixtures/equipment530-reference.hex"
echo '4 equipment source-port fixtures matched'
