#!/usr/bin/env bash
# Run from rust/ against prebuilt release and test binaries, with no live saves.
set -euo pipefail
bin=${BIN_DIR:-target/release}
test_bin=${CHECK_DIR:-target/cache-checks}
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
mkdir -p "$scratch/game/worldprops" "$scratch/game/data"
echo '{"GameSettings":{"tutorial_island":false}}' > "$scratch/game/worldprops/default.json"
cache="$scratch/game/data/cache"
if [[ -n "${RS2009_CACHE:-}" ]]; then
  ln -s "$(realpath "$RS2009_CACHE")" "$cache"
  cp game/data/xteas.json "$scratch/game/data/"
else
  # JS5 v5 table with one named group in index 10. An eight-bit code per
  # symbol exercises the cache lookup and both wire directions without assets.
  python3 - "$cache" <<'PY'
import pathlib, struct, sys, zlib
cache = pathlib.Path(sys.argv[1])
cache.mkdir()
dat = bytearray(520)
def group(index, file, data):
    sector = len(dat) // 520
    body = struct.pack('>BI', 0, len(data)) + data
    header = struct.pack('>HH3xB', file, 0, index)
    dat.extend((header + body).ljust(520, b'\0'))
    record = len(body).to_bytes(3, 'big') + sector.to_bytes(3, 'big')
    (cache / f'main_file_cache.idx{index}').write_bytes(bytes(6 * file) + record)
    return zlib.crc32(body)
crc = group(10, 0, bytes([8]) * 256)
name = 0
for char in b'huffman':
    name = (name * 31 + char) & 0xffffffff
group(255, 10, struct.pack('>BBHHIIIHHI', 5, 1, 1, 0, name, crc, 0, 1, 0, 0))
(cache / 'main_file_cache.dat2').write_bytes(dat)
PY
fi
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:1024 -out "$scratch/private.pem" 2>/dev/null
openssl pkey -in "$scratch/private.pem" -pubout -out "$scratch/public.pem"
"$bin/rs2009-server" --game-dir "$scratch/game" --rt4-key "$scratch/private.pem" \
  --game-port 47120 --rt4-port 47121 --world-list-port 47122 --js5-port 47123 &
server_pid=$!
for i in {1..100}; do
  kill -0 "$server_pid"
  if (exec 3<>/dev/tcp/127.0.0.1/47120) 2>/dev/null; then break; fi
  sleep .1
done
kill -0 "$server_pid"
RS2009_CACHE="$cache" RS2009_TEST_KEY="$scratch/public.pem" \
  "$test_bin/rs2009_client" --ignored --exact mixed_sessions::native_and_rt4_share_one_scene --nocapture | tee "$scratch/test.log"
grep -F '1 passed' "$scratch/test.log"
