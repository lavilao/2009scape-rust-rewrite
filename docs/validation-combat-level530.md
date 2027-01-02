# Original-wire player combat levels

The original-wire adapter previously encoded combat level 3 for every player.
The server now derives appearance combat levels from permanent skill XP and
refreshes both local and nearby players when the encoded body changes. Native
nearby-player packet fields remain unchanged.

The arithmetic follows Skills.calculateCombatLevel at pinned upstream revision
88f3482b0f86f9d8e22bab6172950c664d512d33. Defence, Hitpoints, halved Prayer
and halved Summoning form the base. The strongest of melee, Ranged and Magic
forms the style term. Ranged and Magic are multiplied before division, and the
combined base and style result is divided only at the end. Temporary drains
and skillcape boosts do not alter the permanent combat level.

Level lookup retains the existing XP thresholds and caches their table once.
This avoids repeated floating-point curve generation for every nearby actor
on every snapshot. A regression checks both sides of every level boundary.

CombatLevel530Reference.java independently emits 303 arithmetic vectors,
including the pinned upstream tests for odd Ranged and Magic levels, the
Summoning rounding case and maximum combat level 138. The Rust suite checks
both base and Summoning-inclusive results against the committed text fixture,
then repeats those assertions after temporary skill drains.

    bash rust/tests/combat-level530-reference.sh

For the existing ordinary world, the appearance sends the same inclusive level
in both fields outside the Wilderness. Inside the existing surface or dungeon
Wilderness bounds, an unused Summoning skill produces separate base and
inclusive fields. Carrying a supported familiar pouch or having an active
non-pet familiar combines those fields. Pets, empty pouches, shards, scrolls
and zero-count inventory entries do not activate Summoning. A later snapshot
after a level change sends a stationary appearance update once, including for
nearby players. Comparison uses the encoded body, so changes in the level pair
are detected even when the player's character design stays the same.

## Scope

Summoning usage checks cover the six familiars in the current implementation.
Other original familiar pouches and complete Summoning content remain outside
that catalogue. Wilderness detection uses the server's existing region bounds.
Dedicated PvP-world combat-range rules, equipment models, transformed players,
original interface completion and captured original-session replay remain
outstanding. These source-port and server tests do not establish a graphical
playthrough or complete issue 105.

## Source evidence

The inspected upstream Skills.java SHA-256 is
cad5e3a42c70ba3f8322312a1e6b703a56a99f1c7dd9114e45ce09cbbaf3a7ae.
CombatLevelTests.kt is
a057817f8024fb5a750102f00d065728d9aadca958cd0289757013def44ad35f.
Properties.java is
c1c1b3622f92f3b7ea8b1373f04cdc093d8bef4934499e8991e67251af84856b.
FamiliarManager.java is
5023420f845200434769a175675a25bbb8d7ed4d00cdd2855baac950b841e329.
PlayerFlags530.kt is
0290fd92bf7f840d38156f15ed085bcf7a0fe086eb4803d2cf9d6cb8fbb5ca95.

## Focused verification

All 303 standalone Java arithmetic vectors and the preceding three local
appearance byte fixtures matched. The protocol library passed 210 tests with
seven optional cases ignored. The server passed all nine skill tests, the
Wilderness split regression, nine Summoning tests and 40 RT4 tests with two
optional original-cache cases ignored in that filter. COMBAT_LEVEL_EXIT=0.
Formatting and whitespace checks passed. Compiler warnings remain.


## Complete workspace checkpoint

The unchanged workspace at b656cada3d84d94bb927419601e5f4ff1df7b3aa
passed 1,243 tests with zero failures, 56 optional cases ignored and
WORKSPACE_EXIT=0. All 26 TCP tests and every documentation target passed.
This includes the original dictionary verification additions and permanent
combat-level appearance changes. Seven broad issues remain open.
