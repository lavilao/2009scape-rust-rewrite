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
# Reuse a save between native and RT4 and check that it moves twice.
smoke --port 47110 | grep -F '3223, 3218, 0'
smoke --port 47111 --rt4-public-key "$scratch/public.pem" | grep -F '3224, 3218, 0'
java tests/Rt4Peer.java 47111 "$scratch/public.pem" "$scratch/private.pem" "$bin/rs2009-client"
