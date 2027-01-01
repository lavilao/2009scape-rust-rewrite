# Selected original Digsite anchors

Checked on January 1, 2027 against 2009scape/2009scape source commit
88f3482b0f86f9d8e22bab6172950c664d512d33 and its revision-530 cache.

## Reference selection

The explicit squares 52,52, 52,53, 52,152 and 52,153 contain 1,821, 3,403,
4,029 and 4,028 placements respectively. The total is 13,281 placements with
359 distinct base scenery IDs. The strict maps-only fetch transferred 58,760
dat2 bytes. The companion scenery-definition fetch added 98,280 dat2 bytes
and 1,164 pinned index bytes. Only selected terrain, scenery and scenery
definitions are exposed. No music, sound or model archives were fetched.

The existing loader used the four already configured region-key entries.
No keys were discovered or derived. Native decoder tools read the supplied
local cache without making network requests. The fetch manifests retain the
pinned pointer identities, selected sectors, container hashes and checksums.

## Verified interaction anchors

The table includes thirteen source interactions. Twelve move from their
former native positions. The tool cupboard already shared its original
anchor. The three corresponding journal objectives move with their scenery.

| Interaction | Native ID | Original base ID | World X, Y |
| --- | --- | --- | --- |
| Teddy bush | 2358 | 2358 | 3357, 3372 |
| Selected panning point | 2363 | 2363 | 3379, 3377 |
| Open specimen-jar cupboard | 17303 | 17302 | 3354, 3332 |
| Open rock-pick cupboard | 35223 | 35222 | 3355, 3337 |
| Selected level-3 soil | 2376 | 2376 | 3353, 3408 |
| Selected level-1 soil | 2377 | 2377 | 3361, 3406 |
| Selected level-2 soil | 2378 | 2378 | 3356, 3426 |
| Selected specimen tray | 2375 | 2375 | 3353, 3386 |
| Blocked brickwork | 2362 | 2362 | 3378, 9824 |
| Chemical chest | 2361 | 2361 | 3374, 3378 |
| Sealed barrel | 17296 | 2359 | 3364, 3378 |
| Chemistry bookcase | 35224 | 35224 | 3366, 3334 |
| Stone tablet in the opened cavern | 17367 | 17369 | 3373, 9746 |

All listed placements are on plane zero. Multiple panning, soil and tray
placements exist in the original maps. The selected representatives are real
placements and preserve the source learning-zone boundaries. This change
does not register every original gathering tile as a native interaction.

DoorManagingPlugin.java opens cupboards by replacing their ID with ID + 1.
The selected base definitions expose Open and the corresponding open cupboard
definitions expose Search. They share the same one-by-two dimensions. The
native menu continues to represent the opened interaction directly.

Base 2359 uses varbit 2547 and selects sealed barrel 17296 at state zero.
Base 17369 uses varbit 2548 and selects tablet 17367 at state zero. The native
menu retains saved quest-state guards and its fixed interaction models.
Personal transformed rendering and clipping remain separate work.

## Transport discrepancy retained explicitly

The pinned source/cache combination has conflicting winch identities and
transport locations. The original map places winch 2350 at 3352,3417 and
winch 2351 at 3370,3428. The source listeners send 2350 to the eastern shaft
at 3369,9827 or 3369,9763, and 2351 to the western shaft at 3352,9818 or
3352,9753. The corresponding return scripts send rope 2352 to 3370,3427 and
2353 to 3354,3417, while the cache places 2352 in the western shaft and 2353
in the eastern shaft. Both underground phases were decoded and checked.

This batch leaves the six native winch/rope interaction sites and their
existing source-endpoint adaptation unchanged. It does not silently select
one side of that discrepancy or claim a cache-accurate full transport route.
That conflict remains part of the open regional acceptance work.

## Validation

The combined batch exited successfully with 211 passing tests and no failures.
The protocol library passed 192 tests with seven optional cases ignored. Both
original-map contracts passed with their reference cache supplied. The server
selection passed 14 Digsite tests and the original-map collision test. Both
client Digsite regressions passed. The independent contracts check all thirteen native anchors against decoded original bases,
both cupboard variants and both varbit relationships. Native journal steps
must use the corrected anchors. Server tests reject the former curated tiles
and dispatch real object menus at the new locations. Existing public quest
routes and rewards remain part of the selected server regression run.

The optional collision test requires every placed base ID in all four squares
to have a decoded definition. It searches a short approach for six interaction
sites, checks each step through the movement implementation and requires the
route to remain within the explicitly loaded squares. These local approaches
do not constitute a complete quest playthrough.

    export RS2009_DIGSITE_MAPS="$CACHE"
    cargo test --manifest-path rust/Cargo.toml -p rs2009-protocol \
      --test digsite_map_reference -- --include-ignored
    cargo test --manifest-path rust/Cargo.toml -p rs2009-server \
      --test digsite_reference -- --include-ignored --nocapture

The complete regional walking route, transport discrepancy, original dialogue
and journal wording, random gathering tables, full animation/interface behavior
and graphical playthrough remain outside this checkpoint. Issue 87 stays open.
