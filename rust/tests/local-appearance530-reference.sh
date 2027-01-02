#!/usr/bin/env bash
set -euo pipefail
root="$(cd -- "$(dirname -- "$0")/.." && pwd)"
actual="$(mktemp)"
trap 'rm -f -- "$actual"' EXIT
java "$root/tests/LocalAppearance530Reference.java" > "$actual"
cmp "$actual" "$root/crates/rs2009-protocol/tests/fixtures/local-appearance530-reference.hex"
echo '3 local-appearance source-port fixtures matched'
