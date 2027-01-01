# Rag and Bone Man source coverage

Native quest 36 implements the original eight-specimen collection from
pinned 2009scape/2009scape, GitLab commit
88f3482b0f86f9d8e22bab6172950c664d512d33. Only source text and JSON
configuration were read from the existing source-only bare repository
/tmp/rs530-barbarian-text. The initial implementation read no cache or media.
The later boiler-anchor check used only selected terrain, scenery placements
and scenery definitions from the pinned cache. No music, sound or model
archives were fetched.

## Playable route

Speak to Odd Old Man at **3361,3505** and agree to help. Kill the appropriate
normal monsters in any order; each eligible kill has the pinned one-in-four
chance of dropping a whole specimen. Pick up your own quest drops. Ordinary
monster loot continues through its existing normal drop table.

Buy jugs of vinegar from **Fortunato (3085,3251)** in Draynor. Source shop 143
stocks ten jugs and uses its existing restock timer. The pinned base price is
one coin; the native shop applies normal stock-based pricing. Normal general
stores sell empty pots and tinderboxes. Collect logs through Woodcutting or
acquire any of the six supported log types.

Use a vinegar jug on an empty pot, then the whole bone on the vinegar pot.
At the **pot boiler (3360,3505)**, add logs, place a bone in vinegar, light the
logs with a carried tinderbox, wait, then remove the polished bone and empty
pot. The menu consumes the first supported carried logs / vinegar specimen
in source recipe order. Carry just the specimen you want when selecting a
particular recipe. Remove-pot returns the exact unlit specimen and leaves
its logs in the grate. A lit pot cannot be removed early. Retrieval needs
two inventory spaces; failure leaves the finished pot unchanged. Reuse its
returned pot for the next specimen.

Hand polished specimens to Odd Old Man separately or together, in any order.
Each submission survives relog independently. The final hand-in awards exactly
**2 quest points, 500 base Cooking XP and 500 base Prayer XP**, using the normal
configured XP rate. There is no invented combat, QP or skill requirement.
Swamp-cave entry retains existing rope and light-source systems; Karamja
retains normal travel. Monster objective coordinates are source spawn examples;
the kill need not occur at one prescribed tile.

| Specimen | Whole / vinegar / polished IDs | Example source monster location |
| --- | --- | --- |
| Goblin skull | 7812 / 7813 / 7814 | Goblin 100: 2567,3440 |
| Bear ribs | 7815 / 7816 / 7817 | Black bear 106: 2968,3480 |
| Big frog leg | 7908 / 7909 / 7910 | Big frog 1829: 3221,9558, underground |
| Ram skull | 7818 / 7819 / 7820 | Ram 5168: 3209,3259 |
| Unicorn bone | 7821 / 7822 / 7823 | Unicorn 89: 3289,3349 |
| Monkey paw | 7854 / 7855 / 7856 | Monkey 132: 2867,3163, Karamja |
| Giant rat bone | 7824 / 7825 / 7826 | Giant rat 87: 3242,3530 |
| Giant bat wing | 7827 / 7828 / 7829 | Giant bat 78: 2585,3479 |

## Source ledger

Paths below are relative to the pinned repository. Quest files share the
Server/src/main/content/region/misthalin/silvarea/quest/ragandboneman directory.

| Source | Implemented evidence |
| --- | --- |
| RagAndBoneMan.kt | Stages 0, active 1..3 and completion 100; eight independent required-bone attributes; journal; 2 QP and 500 XP each in Cooking and Prayer. Its comment explicitly documents the post-August-11-2009 2-QP main-quest rule. The source comment establishes the reward version followed by this port. |
| OddOldManDialogueFile.kt | Agreement starts stage 1. Any unsubmitted polished bones are removed and independently recorded. All eight unlock the final reward. Preparation instructions, Fortunato and monster families. Narrative dialogue is condensed into native menus. |
| BoneBoilerEnum.kt | Exact whole/vinegar/polished triplets. Extra enum entries alone do not establish an implemented wish-list quest. |
| GoblinBehavior.kt, BearBehavior.kt, BigFrogBehavior.kt, RamBehavior.kt, UnicornBehavior.kt, MonkeyBehavior.kt, GiantRatBehavior.kt, GiantBatBehavior.kt | All listed eligible NPC variants; quest-in-progress stages 1..99; RandomFunction.roll(4). Native progression creates stages 1 and 100 and accepts source active stages 2/3. Duplicate specimens remain possible; delivered families are not silently excluded. |
| Server/src/main/core/tools/RandomFunction.java | The roll(n) implementation supports a one-in-n probability. |
| RagAndBoneManListeners.kt | 7810+1931 -> 7811+1935; whole bone+7811 -> matching vinegar specimen. Logs 1511,1521,1519,1517,1515,1513; scenery 14006/14005/14007/14009, varbit 2046; tinderbox 590 and animation 733; three ignition ticks then 20 boiling ticks; unlit pot removal and polished bone plus empty pot retrieval. No preparation XP. |
| Server/src/main/content/region/misthalin/draynor/dialogue/FortunatoDialogue.kt | Fortunato opens his normal shop; no additional vinegar-unlock conversation. |
| Server/data/configs/shops.json, shop 143 | Fortunato 3671, vinegar 7810, stock 10 and restock parameter 100. General stores supply pots and tinderboxes. |
| Server/data/configs/item_configs.json | Original item names, vinegar and empty-pot base price 1; specimens lack an enabled tradeable flag. Fallback names cover every implemented form. |
| Server/data/configs/npc_spawns.json and npc_configs.json | Exact source NPC coordinates and example monster spawns above. Combat NPCs are not curated quest actors. Three example spawns missing in the older bundled extract are supplemented without replacing any normal population. Pinned npc_configs correct stale Black bear 106 and Ram 5168 HP/levels; other existing normal stats remain in use. |

## Persistence and transaction behavior

The save stores eight submission bits, logs, loaded recipe, remaining active
ticks and finished-pot state. Inventory and bank preserve all specimen forms.
The source's temporary pot attribute/pulse is deliberately made durable:
logout pauses the remaining 23-tick interval instead of losing contents or
finishing instantly. Death and movement do not reset or duplicate the personal
pot. Duplicate main specimens can still be prepared after completion, without
additional rewards.

Private opcode **141** sends submission bits and personal boiler state. The
client resets it on disconnect and combines it with actual inventory for the
checklist and map objectives. Private opcodes 136–140 remain unchanged.

Specimens cannot pass through shops or player trading. Kill, voluntary-drop
and death-drop specimens are owner-only. Multiple specimens on a tile use
checked quantity arithmetic; pickups retrieve one nonstackable specimen at a
time. Quest ground drops use the normal expiry interval and are session-local:
pick them up before logout. Losing one never clears a submission and replacement
whole bones remain obtainable. Loaded pots and submissions are saved separately.

Recipes and boiler retrieval roll back the full inventory on failed output
allocation. Full-pack pickup leaves the ground item. Replies validate opening
position, alive/tutorial/activity state, quest stage, actor ID/spawn/generation,
or the exact personal boiler snapshot and scenery placement. Replays, movement,
death and replaced actors cannot consume specimens or repeat rewards.

Legacy completed saves retain stage 100 and all earned QP, XP and items; their
eight submission bits migrate to complete. Their old 1-QP award remains as
earned: migration grants no retrospective QP/XP. Incomplete condensed counters
cannot prove source hand-ins, so only quest 36's unproven stage resets to 0.
Other quest stages and earned rewards remain untouched. Migration runs once.

## Explicit limits

The pinned quest directory supplies the main quest, eight drop listeners,
preparation recipes including extra enum entries, and journal references to a
wish list. It provides no completed wish-list state machine, additional
collection/drop criteria, additional rewards or postquest event sequence.
This port invents no wish-list checkboxes, extra QP, costume rewards or event
completion. Those remain unsupported. The separate BatBehavior listener is
not an additional main-quest requirement.

The native scene uses one fixed pot-boiler model 14006 and a stateful menu in
place of per-player varbit transforms 14005–14009 and item-on-scenery controls.
The original 530 map places base scenery 14004 at 3360,3505, plane 0,
shape 10, rotation 0. Its varbit 2046 maps states 0–4 to
14006,14005,14007,14008,14009. The native boiler now shares that anchor
and the state-zero model. The original-map check also verifies a short local
approach through decoded scenery collision. See
[the boiler reference checkpoint](../validation-rag-boiler-map.md).
Per-player transformed rendering and item-on-scenery controls remain pending.
Existing native cave collision, lighting,
combat max-hit conversion and travel remain the underlying implementation;
this quest does not establish original map-traversal or cutscene parity.

## Validation

The parent validates this quest together with the NPC impact and journal
changes. The first combined compilation exposed two unrelated test-module
access errors, corrected in 05cc621. Results are recorded in the integration
checkpoint. The main route starts at
stage 0, buys vinegar/pot/tinderbox through public NPC/shop actions, kills
normal monsters using production random drops, uses owner pickup, recipes and
boiler menus, submits all eight in reverse order, relogs around collection,
preparation and submission, and checks once-only rewards at 1x/3x rates.
Its fixture supplies high combat skills, a rune scimitar, logs and coins,
and positions the player beside interactions; it never injects specimens,
lowers monster HP or injects completion. Additional cases cover boiler relogs,
early removal, full-pack rollback and pickup, death ownership, stacked-input
rollback, overflow, stale/moved/dead/respawned menus, migration, save defaults,
protocol validation and client objectives.
