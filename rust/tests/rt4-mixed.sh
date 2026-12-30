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
  # JS5 v5 tables with an eight-bit code per symbol and one walkable map
  # square. The server correctly blocks movement on missing terrain.
  python3 - "$cache" <<'PY'
import gzip, pathlib, struct, sys, zlib
cache = pathlib.Path(sys.argv[1])
cache.mkdir()
dat = bytearray(520)
def group(index, file, data, compress=False):
    sector = len(dat) // 520
    if compress:
        packed = gzip.compress(data, mtime=0)
        body = struct.pack('>BII', 2, len(packed), len(data)) + packed
    else:
        body = struct.pack('>BI', 0, len(data)) + data
    assert len(body) <= 512
    header = struct.pack('>HH3xB', file, 0, index)
    dat.extend((header + body).ljust(520, b'\0'))
    record = len(body).to_bytes(3, 'big') + sector.to_bytes(3, 'big')
    with (cache / f'main_file_cache.idx{index}').open('ab') as idx:
        assert idx.tell() <= 6 * file
        idx.write(bytes(6 * file - idx.tell()) + record)
    return zlib.crc32(body)
def table(index, label, crc):
    name = 0
    for char in label:
        name = (name * 31 + char) & 0xffffffff
    group(255, index, struct.pack('>BBHHIIIHHI', 5, 1, 1, 0, name, crc, 0, 1, 0, 0))
table(5, b'm50_50', group(5, 0, bytes(4 * 64 * 64), compress=True))
table(10, b'huffman', group(10, 0, bytes([8]) * 256))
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
