#!/usr/bin/env bash
set -euo pipefail
root="$(cd -- "$(dirname -- "$0")/.." && pwd)"
actual="$(mktemp)"
trap 'rm -f -- "$actual"' EXIT
java "$root/tests/NpcDefinition530Reference.java" > "$actual"
cmp "$actual" "$root/crates/rs2009-protocol/tests/fixtures/npc-definition530-reference.hex"
echo '12 NPC-definition source-port fixtures matched'
