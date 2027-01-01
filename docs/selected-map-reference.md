# Selected revision-530 map reference

The later [Rag and Bone Man boiler checkpoint](validation-rag-boiler-map.md)
adds square 52,54, its used scenery definitions and a local approach check.
The shared decoder retains opcode 77/92 transformation metadata. Runtime
collision and rendering still do not resolve personal quest state.

The [Digsite anchor checkpoint](validation-digsite-map-anchors.md) adds four
explicit surface/underground squares, thirteen verified non-transport anchors
and six local approach checks. The subsequent
[transport follow-up](validation-digsite-transports.md) verifies all six original
winch/rope anchors and demonstrates coherent returns while preserving the
original scripts' per-ID destinations.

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

## Selected base-scenery collision extension

The separate tool rust/tests/cache-map-collision-fetch.py adds only the
index-16 definition groups required by scenery actually decoded from a completed
maps-only selection. The original maps-only CLI, directory, manifest and test
target remain usable. The combined output has a separate authoritative
selected-map-collision-manifest.json; its copied selected-maps-manifest.json is
an unchanged source-provenance record (its old idx255 hash describes the source,
not the combined output). The collision manifest records the combined sparse
index hashes, the source-manifest and ID-export hashes, exact selected IDs,
reference-table metadata, every added group/container/sector, and byte totals.

Export IDs through the existing Rust DiskCache loader and configured local keys.
The exporter reads no definition/model/audio archives and creates a new JSON
file exclusively; it refuses to overwrite an existing export. It embeds the
source manifest alongside sorted, unique IDs. The fetcher rejects an export
from another manifest and the final real-cache test compares its ID selection
against freshly decoded placements, so omitted or extra selected IDs fail.
No decryption or key handling was added to the Python tools.

Use the same cargo lock, shared target and settings as the earlier batch. Every
cargo invocation, including this export, must run inside the lock. Touches occur
after acquiring it, including the client library:

    flock /tmp/rs2009-cargo-worktrees.lock bash -c '
      set -eu
      export CARGO_TARGET_DIR=/tmp/rs-troll-target CARGO_BUILD_JOBS=2
      export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
      export RS2009_SELECTED_MAPS="$HOME/.cache/rs2009-reference/maps-selected"
      export RS2009_SELECTED_LOCS="$HOME/.cache/rs2009-reference/maps-selected-loc-ids.json"
      touch rust/crates/rs2009-db/src/saves.rs rust/crates/rs2009-db/src/lib.rs \
        rust/crates/rs2009-protocol/src/lib.rs rust/crates/rs2009-server/src/lib.rs \
        rust/crates/rs2009-client/src/lib.rs
      cargo test --manifest-path rust/Cargo.toml --locked \
        --config profile.dev.package.bcrypt.opt-level=3 \
        --config profile.dev.package.blowfish.opt-level=3 \
        --config profile.test.package.bcrypt.opt-level=3 \
        --config profile.test.package.blowfish.opt-level=3 \
        -p rs2009-server --test selected_map_collision selected_maps_export_loc_ids \
        -- --ignored --nocapture
    '

Then, outside cargo:

    PYTHONDONTWRITEBYTECODE=1 python3 rust/tests/cache-map-collision-fetch.py \
      "$HOME/.cache/rs2009-reference/maps-selected" \
      "$HOME/.cache/rs2009-reference/maps-selected-loc-ids.json" \
      "$HOME/.cache/rs2009-reference/maps-selected-collision"

The output must be a new or empty directory, separate from and outside the
source. Existing contents and symlinks are rejected before network access.
All downloads and validation complete before output writing starts; a write
failure leaves no completed collision manifest. Use a fresh directory after
such a failure. The tool never updates or truncates the maps-only source.
It validates the original selected map sector chains and container hashes, then
copies exactly those 520-byte sectors by seek/read/write, retaining their
original sector numbers. It never reads, hashes or densely copies sparse dat2
as a whole. Source idx5 remains byte-identical. Combined idx255 exposes only
5 and 16; idx16 exposes only groups containing decoded scenery IDs. Other
subfiles in those indivisible compressed definition groups are present, but
no model or sound archives referenced by their metadata are requested.

Only dat2, idx16 and idx255 pointers enter the extension's LFS batch request,
using the same pinned GitLab revision and pointer API (or --checkout). Both
complete small indexes are transferred with exact ranges and verified against
their pinned SHA-256 values. The dat2/idx255 pointer identities must agree with
the original maps manifest. Only reference 255:16 and the exact required
index-16 group chains may be downloaded; there is no index, group-ID or byte
range option. HTTP 206, exact Content-Range/expected total, required LFS action
headers, sector headers, chain bounds/termination, CRC32 and definition revision
trailers are checked. Unnamed reference flags 0/2 are supported explicitly for
definitions; maps still require names by default. Existing named-parser output
and maps-only tests are preserved.

Offline tests (synthetic sectors and metadata only):

    PYTHONDONTWRITEBYTECODE=1 python3 rust/tests/test-cache-map-collision-fetch.py
    PYTHONDONTWRITEBYTECODE=1 python3 rust/tests/test-cache-maps-fetch.py
    PYTHONDONTWRITEBYTECODE=1 python3 rust/tests/test-cache-hud-effects-fetch.py

For the focused Rust batch, acquire the same lock, export the same build
settings, touch the same files, and use the four bcrypt/blowfish profile
settings above on each cargo command. Run:

    cargo test ... -p rs2009-server --lib movement::tests -- --nocapture
    RS2009_SELECTED_MAPS="$HOME/.cache/rs2009-reference/maps-selected" \
      cargo test ... -p rs2009-server --test selected_maps -- --ignored --nocapture
    RS2009_SELECTED_MAPS="$HOME/.cache/rs2009-reference/maps-selected-collision" \
      cargo test ... -p rs2009-server --test selected_map_collision \
        selected_maps_real_definitions_have_no_movement_fallbacks -- --ignored --nocapture

The strict test independently decodes every selected base definition, then
asserts that TerrainMap's own decoded footprint cache contains every placement's
ID after loading each square. A missing archive, subfile or unsupported opcode
cannot pass through the normal one-tile fallback unnoticed. It also checks
rotated multi-tile footprint extension tiles on walkable terrain, reciprocal
wall crossings between passable tiles, a local legal route, and blocked
unselected neighbouring squares. These validate the existing movement rules;
they do not establish upstream collision or quest-route parity.

The remaining limits include dynamic/quest-state scenery transforms (child
IDs are not followed), additional neighbouring squares, precise upstream
shape/bridge/cross-square wall semantics, interaction approach rules, stairs,
portals, alcoves, curated quest action routes, graphics/models, and a native
client playthrough. Loading the selected base footprints removes the fallback
limitation for these placements only. It does not establish complete geometry
acceptance or gameplay parity.

### Recorded collision fetch, January 1, 2027

Durable combined cache: ~/.cache/rs2009-reference/maps-selected-collision.
The established loader exported 638 distinct base scenery IDs from the original
754 / 761 / 6,937 placements. They require exactly these 55 index-16 groups:

    0, 1, 2, 3, 4, 5, 7, 8, 10, 13, 15, 16, 18, 20, 21, 24, 26, 28,
    35, 37, 39, 40, 41, 44, 47, 60, 64, 66, 68, 70, 71, 72, 90, 91,
    92, 93, 94, 95, 96, 100, 110, 111, 112, 114, 120, 130, 133, 136,
    137, 138, 139, 140, 145, 149, 150

Reference 255:16 is unnamed format 6, table revision 331, flags 0. Its container
uses sectors 177199–177201, is 1,162 bytes, and has SHA-256
82cb699ff52cc1e0f63689b6285fd2a707ac5cbd6d7419386b3f958c83cfb9fc.
Definition groups plus their reference contain 158,972 container bytes in
336 sectors = 174,720 newly transferred dat2 bytes. The complete pinned idx16
is 990 bytes and idx255 is 174 bytes, so new LFS index transfers total 1,164
bytes. New selected LFS-object transfer total: 175,884 bytes; small pointer and
LFS batch metadata exchanges are additional. The extension preserves the
original 97 map sectors / 50,440 bytes without downloading them again. Combined
selected dat2 sectors total 433 / 225,160 bytes. Sparse dat2 has logical length
92,313,000 bytes and allocated storage 356,352 bytes on this filesystem.

Pinned idx16 SHA-256:
fb4d4782cb7b829b5801f0c3326cc289ce0377348891aae5bc6beb57b3e12d9b.
The dat2 and idx255 source pointer identities remain those recorded above.
As before, the dat2 pointer is provenance rather than a verified hash of a full
local source object. Per-container CRCs/revisions and sparse-index hashes are
verified; full dat2 SHA-256 cannot be verified from a partial fetch.

Unchanged source-manifest SHA-256:
014eb47e505a0e418f3d4b3c3ce09078de0df007e6959fdd076afd8cb86ce87f.
Decoded-ID export SHA-256:
08c7ed6ff99f842eafce4a2f9785d2c56814e135c4c15c09e866134cb2418028.
The export is ~/.cache/rs2009-reference/maps-selected-loc-ids.json.
The collision manifest contains the exact sector IDs, per-group hashes,
selected subfile IDs, and combined sparse-index hashes.

Durable logs under ~/.cache/rs2009-validation/:

- maps-selected-collision-export.log
- maps-selected-collision-fetch.log
- maps-selected-collision-offline.log
- maps-selected-collision-movement.log

The final offline batch passed all 38 tests: 11 collision-extension checks,
17 unchanged maps-only checks, and 10 existing selected-fetch checks. The
flock-protected Rust batch passed 15 movement unit tests (one unrelated
Lumbridge cache test remained ignored), the original maps-only integration
test against its original directory, and the strict collision integration test
against the combined directory. All 638 selected definitions decoded and were
present in TerrainMap's own loaded definition cache for every placement.

| Selected square | Ground wall tiles with definitions | Ground blocked east crossings | Checked footprint extension tiles | Legal local path steps |
| --- | ---: | ---: | ---: | ---: |
| Uzer 54,48 | 319 | 1,637 | 59 | 4 |
| Temple 42,76 | 457 | 3,254 | 47 | 4 |
| Varrock 50,53 | 1,492 | 970 | 279 | 4 |

Extension-tile checks count placements on all applicable planes and can overlap;
they are not a count of unique geometry or verified quest routes. Each square
also passed reciprocal wall-crossing checks between passable endpoints and the
missing-neighbour check. A separate bounded-read comparison verified all 97
original map sectors byte-for-byte in the combined output, along with unchanged
source manifest and idx5. rustfmt --check and git diff --check passed. Existing
compiler warnings remain. No full workspace suite or client playthrough ran.

## Sparse-index review follow-up

Independent review reproduced acceptance of a maps-only source index with an
unlisted nonzero entry or a partial six-byte entry when both supplied manifest
hashes were updated consistently. Source validation now checks alignment and
requires exactly the manifest-selected populated entries in both idx5 and
idx255 before pointer lookup, network access or output creation. The new offline
regression covers both indexes and both malformed cases. The reviewed offline
batch passes 39 tests, including the original map and selected-fetch checks.
The existing valid sparse reference artifacts are unchanged.
