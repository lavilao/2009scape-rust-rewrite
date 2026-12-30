#!/usr/bin/env bash
# Run from rust/ with prebuilt binaries. All accounts, keys and saves are temporary.
set -euo pipefail
bin=${BIN_DIR:-target/release}
scratch=$(mktemp -d)
server_pid=''
cleanup() {
  if [[ -n "$server_pid" ]]; then
    kill -INT "$server_pid" 2>/dev/null || true
    wait "$server_pid" || true
  fi
  rm -rf "$scratch"
}
trap cleanup EXIT
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:1024 -out "$scratch/private.pem" 2>/dev/null
openssl pkey -in "$scratch/private.pem" -pubout -out "$scratch/public.pem"
"$bin/rs2009-server" --game-dir "$scratch/game" --rt4-key "$scratch/private.pem" --game-port 47110 --world-list-port 47112 --js5-port 47113 &
server_pid=$!
for i in {1..100}; do
  kill -0 "$server_pid"
  if (exec 3<>/dev/tcp/127.0.0.1/47110) 2>/dev/null; then break; fi
  sleep .1
done
smoke() {
  "$bin/rs2009-client" --smoke --cache-dir "$scratch/empty" --username bridge --password temporary "$@"
}
# All mutations below concern this disposable game directory. Prepare a
# non-default appearance so a codec silently substituting the default fails.
smoke --port 47110 | grep -F '3223, 3218, 0'
python3 - "$scratch/game/data/global.db" <<'PY'
import json
import sqlite3
import sys

with sqlite3.connect(sys.argv[1]) as db:
    row = db.execute("SELECT bank FROM members WHERE username = ?", ("bridge",)).fetchone()
    assert row is not None, "native save was not stored"
    save = json.loads(row[0])
    assert save["position"] == {"x": 3223, "y": 3218, "plane": 0}
    save["appearance"] = {
        "hair": 46, "torso": 58, "arms": 64, "legs": 75, "boots": 80,
        "gender": 1, "kit_indices": [1, 0, 2, 3, 4, 5, 1],
        "body_colors": [20, 24, 26, 3, 7], "one_button_mouse": True,
    }
    db.execute("UPDATE members SET bank = ? WHERE username = ?",
               (json.dumps(save), "bridge"))
PY
smoke --port 47110 | grep -F '3224, 3218, 0'
smoke --port 47111 --rt4-public-key "$scratch/public.pem" | grep -F '3225, 3218, 0'
java tests/Rt4Peer.java 47111 "$scratch/public.pem" "$scratch/private.pem" "$bin/rs2009-client"
# Return to the native transport after Java has inspected the shared save.
smoke --port 47110 | grep -F '3226, 3218, 0'
python3 - "$scratch/game/data/global.db" <<'PY'
import json
import sqlite3
import sys

with sqlite3.connect(sys.argv[1]) as db:
    save = json.loads(db.execute(
        "SELECT bank FROM members WHERE username = ?", ("bridge",)).fetchone()[0])
    assert save["position"] == {"x": 3226, "y": 3218, "plane": 0}
    assert save["appearance"] == {
        "hair": 46, "torso": 58, "arms": 64, "legs": 75, "boots": 80,
        "gender": 1, "kit_indices": [1, 0, 2, 3, 4, 5, 1],
        "body_colors": [20, 24, 26, 3, 7], "one_button_mouse": True,
    }, "native/RT4 sessions changed the saved design"
print("Native -> RT4 -> Java -> native movement and custom appearance save passed")
PY
