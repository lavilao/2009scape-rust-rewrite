# Digsite, Barbarian Training and selected maps

Integrated on January 1, 2027 through source commit 6dbe86b. The pinned source
reference is 2009Scape commit 88f3482b0f86f9d8e22bab6172950c664d512d33.

## Delivered behavior

Digsite uses its original exams, independent student answers, permissions,
excavation, chemical preparation, explosion and tablet hand-in stages. It
persists the original progression and pays two quest points, 15,300 Mining XP,
2,000 Herblore XP and two gold bars once. After the explosion, both shafts
remain accessible without reattaching ropes. Physical shaft travel works under
Tele Block. The journal directs carried finds to the expert. Its private view
uses opcode 140.

Barbarian Training uses seven independent saved lesson stages. Fishing,
smithing, bow fires, potion mixes, pyres and Prayer charges use source recipes
and rewards. The absent Tai Bwo Wannai Trio package uses the pinned source's
recursive prerequisite fallback. No fictional completion marker is awarded.
Its private view uses opcode 139. Integration retains Digsite, Tribal Totem,
Curse of Zaros and Golem state and action dispatch.

Waterfall now pays the one quest point specified by both its pinned source
constructor and completion panel. The issue summary's two-point figure was
incorrect. Existing saved quest-point balances are preserved because the save
format has no per-reward version history.

The selective map fetcher obtains index-5 reference and terrain/location groups
for Uzer, its temple and Varrock. Offline validation exercises strict range,
sector-chain, reference and integrity checks. This batch does not retrieve
music, MIDI or audio archives.

## Verification

| Check | Result |
| --- | --- |
| Digsite client journal and carried-objective regressions | 2 passed |
| Barbarian client journal/session regression | 1 passed |
| Digsite and Barbarian save roundtrips and legacy defaults | 2 passed |
| Digsite, Barbarian and Kandarin protocol filters | 7 passed |
| Integrated server adventure filter | 202 passed, one obsolete Waterfall assertion failed |
| Corrected independent Waterfall assertion and complete Kandarin filter | 9 passed |
| Digsite tests included in the server adventure run | 11 passed |
| Barbarian tests included in the server adventure run | 18 passed |
| Map and existing HUD-effects fetcher offline tests | 27 passed |
| Selected real-map wall and path integration | 1 passed |
| Rust formatting and whitespace checks | Passed |

The Waterfall failure expected two quest points while the implementation paid
one. Commit 6dbe86b updates that independent expected payout to the pinned source
value. The rerun covers all nine Kandarin tests, including full-pack rollback,
relogin and duplicate-reward prevention. No complete workspace success is
claimed for this checkpoint.

The selected-map regression checks an actual wall edge between otherwise
passable endpoints in both directions and a legal route from a passable origin.
This checkpoint still uses fallback scenery footprints. A separate follow-up
adds selected real scenery definitions.

## Remaining work

The quest documents list curated geometry, paraphrased dialogue, native timing
and presentation differences. Barbarian Training still lacks the 26 cavern
research pages and full drinking effects for every mix. Digsite uses contextual
native interaction menus and deterministic quest finds. Original-map walking
routes for the complete quests remain unverified. These limitations keep the
broader regional fidelity issues open.

The WGS dependency fixture now reaches 146 quest points before its retained
270-point gate. This fixture is not a total for every available game quest.
The original prerequisite chain and independently verified completion rewards
remain incomplete. See docs/kandarin-unlocks.md.
