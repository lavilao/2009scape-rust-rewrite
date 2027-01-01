#!/usr/bin/env bash
# Regenerate the text-only source-port fixtures without client/cache assets.
set -euo pipefail
root="$(cd -- "$(dirname -- "$0")/.." && pwd)"
actual="$(mktemp)"
trap 'rm -f -- "$actual"' EXIT
java "$root/tests/ItemUse530Reference.java" > "$actual"
cmp "$actual" "$root/crates/rs2009-protocol/tests/fixtures/item-use530-reference.hex"
echo '3 item-on-item source-port fixtures matched'
