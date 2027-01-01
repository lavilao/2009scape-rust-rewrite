# Selected revision-530 map reference

The maps-only tool supports regional reference work without a complete cache.
It preserves the existing HUD/effects fetcher's CLI and never selects music,
MIDI, audio, sound effects, models, object definitions, or any other archive
index. All fixtures in its offline tests are synthetic metadata and sectors.

## Fetch exactly named map squares

From the repository root, using only Python's standard library:

    python3 rust/tests/cache-maps-fetch.py \
      "$HOME/.cache/rs2009-reference/maps-selected" \
      --regions 54,48 42,76 50,53

Coordinates are map-square coordinates, not world tiles: RX = world_x // 64,
RY = world_y // 64. Both mRX_RY (terrain) and lRX_RY (scenery placements) must
resolve uniquely in the named reference table. There is no default region or
implicit surrounding-square selection. Repeating a square deduplicates it.
Missing names, collisions affecting selected names, and multi-file map groups
are errors rather than invitations to scan or download other groups.

By default the tool reads three small LFS pointer texts through the GitLab
raw-file API for project 2009scape%2F2009scape, pinned to upstream commit
88f3482b0f86f9d8e22bab6172950c664d512d33, under Server/data/cache/.
Alternatively append --checkout /trusted/source.git to read the pointers with
git show from a trusted local partial or bare repository. Lazy Git fetching is
disabled; the tool never clones, checks out, smudges LFS, or requests a full
cache object. An unavailable local pointer is an error; omit --checkout to use
the API explicitly.

Only dat2, idx5 and idx255 enter the LFS batch request. Every LFS object GET
requires status 206 and an exact Content-Range including the expected original
object size; a nonmatching response is closed before its body is read. Pointer
API responses and the small LFS JSON batch exchange are metadata requests,
not ranged cache-object downloads.

The two small complete index files are transferred with Range and verified
against their pinned pointer SHA-256 values. Only reference-table group 255:5
and the exact selected index-5 sector chains are read from dat2. Group ID,
chunk ordinal, index byte, chain bounds, cycles, and terminal next pointer are
checked. A bad header is rejected before following its next pointer. Named
reference versions 5/6 (u16 deltas) and 7 (smart deltas) are parsed strictly,
including optional digest fields and sub-file metadata. The tool checks each
map's container length, CRC32 and revision trailer against table 255:5 without
decrypting or decoding the map body.

Output contains a sparse dat2, sparse idx5 and idx255 exposing only selected
entries, and selected-maps-manifest.json. The manifest records source pointer
hashes/sizes, exact regions, resolved groups, all sector IDs, per-container
SHA-256, table version/revision, sparse-index hashes, and transfer totals.
Unselected sectors remain holes. Sparse file logical size is not downloaded
size. A rerun replaces the selected set; it does not accumulate regions. Only
an empty directory or this tool's own output is accepted. A failed replacement
after writing starts leaves no success manifest and must be rerun.

## Configured keys and focused movement checks

The downloader does not load keys or implement decryption. The existing Rust
DiskCache loader reads an already authorized configuration at ../xteas.json
relative to the cache directory. For this validation, only the entries for
region IDs 13872 (54,48), 10828 (42,76), and 12853 (50,53) were copied from
rust/game/data/xteas.json into the durable cache's sibling configuration.
No keys were searched for, inferred, solved, or derived.

Source configuration SHA-256:
31edf3e7b74606c1a78a9d35037fb38a9d2d1a918c340ae359757586c25d25ef.
Selected configuration SHA-256:
bf49f8dabd7034cafdb85f781d0ad7cefdcb0c34511cec9b24f55e3b54d2643a.

Run the deterministic offline checks:

    PYTHONDONTWRITEBYTECODE=1 python3 rust/tests/test-cache-maps-fetch.py
    PYTHONDONTWRITEBYTECODE=1 python3 rust/tests/test-cache-hud-effects-fetch.py

The opt-in selected_maps integration test uses DiskCache to decode every
selected terrain and scenery archive and TerrainMap's existing movement rules
to check loaded wall bits, blocked crossings, a local legal path, and refusal
to step into an absent neighbouring square. It requires an explicit cache
path and a completed manifest; it cannot silently skip a missing cache.
The existing real-cache tests target Lumbridge (50,50), which this fetch does
not select, so they must not be reported as passing against these three squares.

The focused batch is serialized with other worktrees. Touches occur after
acquiring the lock to invalidate artifacts from another checkout. No full
suite, direct rustc invocation, or shared-target bypass is used:

    flock /tmp/rs2009-cargo-worktrees.lock bash -c '
      set -eu
      export CARGO_TARGET_DIR=/tmp/rs-troll-target CARGO_BUILD_JOBS=2
      export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
      export RS2009_SELECTED_MAPS="$HOME/.cache/rs2009-reference/maps-selected"
      touch rust/crates/rs2009-db/src/saves.rs rust/crates/rs2009-db/src/lib.rs \
        rust/crates/rs2009-protocol/src/lib.rs rust/crates/rs2009-server/src/lib.rs
      cargo test --manifest-path rust/Cargo.toml --locked \
        --config profile.dev.package.bcrypt.opt-level=3 \
        --config profile.dev.package.blowfish.opt-level=3 \
        --config profile.test.package.bcrypt.opt-level=3 \
        --config profile.test.package.blowfish.opt-level=3 \
        -p rs2009-server --lib movement::tests -- --nocapture
      cargo test --manifest-path rust/Cargo.toml --locked \
        --config profile.dev.package.bcrypt.opt-level=3 \
        --config profile.dev.package.blowfish.opt-level=3 \
        --config profile.test.package.bcrypt.opt-level=3 \
        --config profile.test.package.blowfish.opt-level=3 \
        -p rs2009-server --test selected_maps -- --ignored --nocapture
    '

## Recorded fetch, January 1, 2027

Durable output: ~/.cache/rs2009-reference/maps-selected.
Reference table 255:5 uses format 6, table revision 616, named flag 1.
The table occupies sectors 177474 through 177524 (51 sectors).
Its container SHA-256 is
f9c7a238c65161f3e9a60c0be87066a649202a2ac6254fe7120e9df4ae7453dd.

| Region | Purpose / world-tile bounds | Terrain group / sectors | Scenery group / sectors |
| --- | --- | --- | --- |
| 54,48 | Uzer surface: x3456–3519, y3072–3135 | m54_48 = 1160 / 30187–30196 | l54_48 = 1161 / 30197–30200 |
| 42,76 | Uzer temple: x2688–2751, y4864–4927 | m42_76 = 1158 / 30182–30183 | l42_76 = 1159 / 30184–30186 |
| 50,53 | Varrock fountain/museum: x3200–3263, y3392–3455 | m50_53 = 388 / 25689–25697 | l50_53 = 389 / 25698–25715 |

The selected chains total 97 dat2 sectors = 50,440 transferred bytes, including
table 255:5. Complete idx5 + idx255 transfers total 22,362 bytes. The selected
map containers total 21,749 bytes; table container is 25,777 bytes.

Pinned source LFS object identities:

| File | Source bytes | Source SHA-256 |
| --- | ---: | --- |
| dat2 | 92,313,000 | cb68cc3b7cd656ba1b6c4cc90dca7aac01b4a4643930566a202e8db2cf3f4399 |
| idx5 | 22,188 | 2feba06115c7c813f3853b6662bd0e20176e28887fb8a6ca3bdf47962607626e |
| idx255 | 174 | e6faff7fb876802420914025210bf0934e999ebca453903d89c44ebf3a25d0f8 |

The dat2 identity is provenance from the pinned pointer, not a verified hash of
the partial output. The output sparse indexes intentionally differ from the
original full indexes. Their SHA-256 values are recorded in the manifest.
Map CRCs validate consistency with the fetched reference table; the partial
fetch cannot verify the full dat2 object's SHA-256.

## Validation result, January 1, 2027

All 17 synthetic maps-only offline tests and 10 existing selected-fetch tests
passed. rustfmt --check passed for the new integration test. The single
flock-protected focused Cargo batch passed 15 existing movement unit tests
(with the unrelated Lumbridge real-cache test still ignored) and the new
opt-in selected-map integration test. Existing compiler warnings remain.

The established DiskCache loader decoded 754 Uzer surface placements, 761
Uzer temple placements and 6,937 Varrock placements using the configured keys.
TerrainMap exposed respectively 319, 457 and 1,494 ground-plane wall tiles.
Each selected square had blocked crossings and a legal four-step local path;
unselected western neighbours remained blocked. These are smoke checks with
fallback object footprints, not verified quest-action routes.

Durable fetch log: ~/.cache/rs2009-validation/maps-selected-fetch.log.
Durable focused Cargo log: ~/.cache/rs2009-validation/maps-selected-movement.log.
The output manifest contains all per-container hashes and exact sector IDs.
No full suite or client playthrough was run for this change.

## Acceptance limits

Selected terrain and object placement decoding can now be tested without the
full cache. Object definitions from index 16 are absent, so TerrainMap uses
its existing default one-tile solid footprints. Those fallbacks can both add
and omit collision relative to the full cache. Local path and boundary checks
therefore establish loader/movement smoke coverage only. They do not establish
accurate object footprints, transformed/quest-state scenery, curated quest
object coordinates, stairs/alcove/portal identity, approach reachability for
every quest action, rendering, or a native client playthrough. Missing map
squares stay blocked. Full geometry acceptance remains pending the required
non-audio definitions and explicitly selected additional squares.

## Integration review

Independent review found that the first movement smoke check could count walls
and terrain-blocked crossings separately without proving the walls blocked a
step. The integrated test now finds reciprocal east/west wall bits between
individually passable endpoints and asserts that both crossing directions fail.
It also requires the selected route to start on a passable tile. The reviewed
test passed for all three selected squares on January 1, 2027. The parent reran
all 27 Python offline tests successfully. Object definition footprints and a
complete graphical quest playthrough remain unverified.
