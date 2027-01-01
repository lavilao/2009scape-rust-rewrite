# Original Digsite winches and return ropes

Checked on January 1, 2027 against 2009scape/2009scape source commit
88f3482b0f86f9d8e22bab6172950c664d512d33, its selected revision-530 maps
and TheDigSiteListeners.kt. All six winch/rope sites now use the original
map placements. Per-ID script destinations and saved rope flags are unchanged.

## Correcting the earlier geography assumption

The earlier anchor checkpoint retained curated transport sites because the
surface and underground east/west ordering differed. Keeping both original
map placements and the original per-ID destinations produces coherent return
routes. Four underground landing approaches and both surface return approaches
pass through the selected original collision data. There is no need to require
the same east/west order above and below ground.

Winch 2350 is at west surface 3352,3417. Its script sends the player to the
eastern cavern, beside rope 2353. That rope's script returns to 3354,3417,
with a walkable approach back to the same west surface winch. Winch 2351 is at
northeast surface 3370,3428. Its script sends the player to the western cavern,
near rope 2352. That rope returns to 3370,3427, beside the same northeast winch.
Both excavation phases preserve those script identities.

| Winch | Surface anchor | Script landing | Return rope and anchor | Script return |
| --- | --- | --- | --- | --- |
| 2350 | 3352,3417 | 3369,9827 | 2353 at 3369,9826 | 3354,3417 |
| 2351 | 3370,3428 | 3352,9818 | 2352 at 3352,9816 | 3370,3427 |
| 2350 after blast | 3352,3417 | 3369,9763 | 2353 at 3369,9762 | 3354,3417 |
| 2351 after blast | 3370,3428 | 3352,9753 | 2352 at 3352,9752 | 3370,3427 |

The world-map objective for stage eight now points to winch 2350 at its actual
west surface anchor. Journal rope labels describe actual surface locations.
The first rope flag still belongs to ID 2350 and the second to ID 2351. Save
fields, opcode 140 flags, stage gates, rope consumption, post-blast rope-free
access and physical travel under teleblock remain unchanged.

## Evidence

The selected cache was already present locally. This batch fetched no new
archives. The four selected squares retain 13,281 placements with decoded
base definitions for every used scenery ID. An independent protocol contract
checks all six transport anchors against the actual original map entries.

The movement check starts at each exact source script landing and finds an
approach to its original rope or winch. Every movement step must pass through
the movement implementation and stay within the explicitly loaded squares.
Already adjacent landings may have an empty approach. These are short local
approaches, rather than a complete route through the regional quest.

The native server regression descends through both original winches before
and after the blast, walks to the corresponding rope and climbs using its
actual source ID. The completed-save regression additionally checks rope-free
access and retained teleblock. Client tests independently assert the original
stage-eight objective coordinates and corrected rope labels.

## Validation

Both original-map collision tests passed before applying the production
transport changes. The final combined batch exited successfully with 222
passing tests and no failures. The protocol library passed all 199 tests with
seven optional cases ignored. All four native/original-map anchor contracts,
15 Digsite server tests, both original-map collision tests and both client
Digsite regressions passed. These checks include the complete existing native
quest route and its once-only rewards, plus the new source transport pairs.

The earlier complete workspace checkpoint at
6006f158177df499b303f3b8ae204059498fb2a3 passed 1,200 tests with 45 optional
cases ignored. It predates this transport correction and the equipment adapter
follow-up. Full regional walking, original dialogue, personal scenery state,
original interfaces and graphical playthrough remain outside these checkpoints.
Issue 87 stays open.
