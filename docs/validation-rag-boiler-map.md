# Original Rag and Bone Man boiler anchor

Reference checked on January 1, 2027 against 2009scape/2009scape commit
88f3482b0f86f9d8e22bab6172950c664d512d33 and its revision-530 cache.

## Evidence

The explicit square 52,54 contains 1,621 scenery placements and 68 distinct
base scenery IDs. Terrain group 594 and scenery group 595 were fetched using
the strict selected-map tool. It transferred 35,360 dat2 bytes including the
map reference table. The companion scenery-definition tool added 54,600 dat2
bytes and 1,164 pinned index bytes. Only indexes 5, 16 and 255 are exposed by
the combined cache. No sound, music, MIDI or model archives were fetched.

The existing DiskCache loader used the already configured key for square
52,54. No key was discovered, derived or changed. The source maps manifest
SHA-256 is

    a61b5d971c1bc75c45a805d86e66ff205aed4f92278ce0b54f1b3a367d9523e5

The decoded location is base scenery 14004 at local 32,49, world 3360,3505,
plane 0, shape 10, rotation 0. Its definition uses varbit 2046, no varp and
no fallback child. States 0–4 select 14006,14005,14007,14008,14009 respectively.
Each child is named Pot-boiler with a one-by-one footprint. Child 14007 has
Remove-pot in action slot zero and child 14009 has Remove-bone.

The former native anchor 3359,3505 contains ground decoration 2739. The native
quest now uses 3360,3505 with the original state-zero model 14006. Server menu
dispatch and client objectives share that corrected placement.

## Decoder and local tools

The scenery decoder retains opcode 77/92 transformation metadata. Child
selection follows the pinned original LocType.getMultiLoc behavior including
absent children, negative and oversized state values, and the opcode-92
fallback. Synthetic tests also check truncated input and parsing continuation.
The implementation reads the supplied state value and does not access live
player variables.

The local inspection examples perform no network requests. Map locations
are sorted tuples of object ID, world X, world Y, plane, shape and rotation.

    cargo run --manifest-path rust/Cargo.toml -p rs2009-protocol \
      --example map_locations -- "$CACHE" 52 54 14004
    cargo run --manifest-path rust/Cargo.toml -p rs2009-protocol \
      --example loc_definitions -- "$CACHE" 14004 14005 14006 14007 14008 14009

The optional reference tests require the explicitly selected combined cache.
They never download missing archives.

    export RS2009_RAG_MAPS="$CACHE"
    cargo test --manifest-path rust/Cargo.toml -p rs2009-protocol \
      --test rag_boiler_reference -- --include-ignored
    cargo test --manifest-path rust/Cargo.toml -p rs2009-server \
      --test selected_map_collision rag_boiler_original -- --include-ignored

## Verification scope

The batch passed all checks without failures, covering 201 cases in total.

| Check | Result |
| --- | --- |
| Complete protocol library | 189 passed, 7 ignored |
| Native anchor and optional original-map/definition contract | 2 passed |
| Complete Rag server selection including the public collection route | 8 passed |
| Optional original-map collision approach | 1 passed |
| Client Rag journal and objective regression | 1 passed |
| Formatting and whitespace | Passed |

The independent framing audit also matched all 512 opcode lengths against
the pinned source and checked all 83 named client decoders. Framing length
agreement does not establish captured-session replay or complete field parity.

The short path begins at 3362,3503 and ends beside the boiler. Every step must
respect decoded terrain and scenery collision and remain within the supplied
square. Every placed base scenery ID must have a decoded definition.

This establishes the anchor, definition relationship and a local approach.
Personal transformed rendering, transformed collision, item-on-scenery
controls, complete regional walking routes and a graphical playthrough remain
unverified. The native contextual menu and durable boiler behavior remain in
use. The regional issue stays open.
