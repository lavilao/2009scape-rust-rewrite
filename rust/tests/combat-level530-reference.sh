#!/usr/bin/env bash
set -euo pipefail
root="$(cd -- "$(dirname -- "$0")/.." && pwd)"
actual="$(mktemp)"
trap 'rm -f -- "$actual"' EXIT
java "$root/tests/CombatLevel530Reference.java" > "$actual"
cmp "$actual" "$root/tests/fixtures/combat-level530-reference.txt"
echo '303 original combat-level arithmetic vectors matched'
