# Lost City source coverage

Quest 28 uses the original stages 0, 10, 20, 21 and 100. The server owns progression, item checks and the single 3 QP completion reward. Level 31 Crafting and level 36 Woodcutting gate the relevant actions. Starting the quest has no skill gate.

The authority is 2009Scape revision 88f3482b0f86f9d8e22bab6172950c664d512d33. Local reference files are under ~/.cache/rs2009-reference/lost-city and /tmp/rs530-reference-lost-city. The latter repository provides the additional item, NPC, tool, woodcutting and drop configuration below. No protected music was fetched or reconstructed for this work.

| Original source | Native coverage |
| --- | --- |
| LostCity.kt, WarriorDialogue.kt | Warrior 650 at 3148,3205. The player asks about the hidden city, presses the warrior about his plan and thanks him for revealing the leprechaun. Stage 10 records that discovery. |
| ShamusTreeListener.kt, ShamusDialogue.kt | Tree 2409 needs a usable axe. Shamus 654 is available for 100 ticks after chopping. Asking about Zanaris advances to stage 20 and explains the shed, dramen staff and Entrana route. |
| ItemDefinition.java, MonkOfEntranaDialogue.java, EntranaListeners.kt | Monks 657 and 658 provide the return boat route. The outward check covers inventory and equipped items, all fifteen equipment bonuses, explicit source exceptions, forbidden cannon parts and supported familiar pouches. Active familiars are barred and active pets can travel. |
| CaveMonk.java, EntranaObjectPlugin.java | Cave monk 656 and ladder 2408 lead to 2822,9774 after a warning. Prayer is capped at two points. There is no return ladder. Magic door 2407 leads to deep Wilderness at 3208,3764. |
| LostCity.kt, TreeSpiritNPC.kt | Touching dramen tree 1292 at stage 20 creates one private guardian per player at 2862,9734. It pursues its owner and disappears after escape, death or logout. The owner can defeat it through native combat or poison. Victory advances to stage 21. |
| npc_configs.json | Guardian 655 has 64 HP and level 45 Defence/Strength. The native formula derives a maximum hit of 5 and combat XP from those source values. The original quest describes a level 101 spirit. |
| WoodcuttingNode.java, SkillingTool.java | Stage 21 or completion permits repeatable dramen branches 771 with Woodcutting 36 and a usable axe, awarding 25 base Woodcutting XP per branch. The tool list includes the original bronze through dragon axes, black axe and supported class hatchets. |
| drop_tables.json | Dungeon zombies 73/74/75 can drop a bronze axe 1351. The native supplemental roll uses the source weight of 4 as 4/128. Other native monster drops remain in effect. |
| LostCityListeners.kt | Knife 946 converts one branch into staff 772 at Crafting 31. An equipped staff and entering shed door 2406 from the west at stage 21 teleports to Zanaris at 2452,4473 and completes the quest. Later visits retain access. A carried staff, wrong approach side or teleblock cannot complete the quest. |

Native NPC placements use the bundled source spawns for Warrior 650, Port Sarim monk 657, Entrana monk 658 at 2832,3336 and Cave monk 656. Shamus and Tree Spirit locations come from their scripts. The source files identify scenery IDs and certain destinations but do not provide every scenery placement. The following access tiles are curated for the native map.

| Scenery | Native tile |
| --- | --- |
| Shamus tree 2409 | 3138,3210,0 |
| Dungeon ladder 2408 | 2821,3374,0 |
| Dramen tree 1292 | 2861,9734,0 |
| Magic door 2407 | 2871,9752,0 |
| Swamp shed door 2406 | 3202,3169,0 |

Conversations are condensed into the native choice packet. Shamus remains a visible marker, with a personal reveal timer controlling dialogue. Boat travel uses immediate tile transitions and lands on Entrana at 2834,3334,0. The source boat animation lands aboard the ship on plane 1. Branch cutting, carving and shed teleport complete immediately through existing interaction packets. Original travel animations and scripted delays are outside this adaptation.

The original shed pulse could finish the quest after a blocked teleport. This port requires the successful route before completion. The source dungeon prayer subtraction has edge behavior when current prayer differs from its level. This port consistently preserves at most two points. The native map does not reproduce original cache collision geometry. The private guardian uses native movement and combat formulas. These choices are deliberate adaptations.

The source stage marker is saved. Legacy incomplete progress from the former condensed route resets once on load. Legacy completion is retained. The stage 21 victory survives logout. Live guardian indices, unfinished HP and the Shamus timer are session state and reset on logout. Invalid source stages reset to 0. Completion grants 3 QP once and no quest XP.

The client journal explains both skill requirements, the unarmed boat restriction, acquiring an axe from dungeon zombies, the one way ladder and Wilderness exit, stage 21 crafting and the equipped staff requirement. Map objectives use the original stage numbers.

Focused verification uses the following commands after sourcing ~/.cargo/env.

    export CARGO_TARGET_DIR=/tmp/rs-troll-target
    export CARGO_BUILD_JOBS=2
    export CARGO_INCREMENTAL=0
    export CARGO_PROFILE_DEV_DEBUG=0
    export CARGO_PROFILE_TEST_DEBUG=0
    cargo test --manifest-path rust/Cargo.toml --locked --config 'profile.dev.package.blowfish.opt-level=3' --config 'profile.dev.package.bcrypt.opt-level=3' -p rs2009-server --lib world::adventures::lost_city
    cargo test --manifest-path rust/Cargo.toml --locked --config 'profile.dev.package.blowfish.opt-level=3' --config 'profile.dev.package.bcrypt.opt-level=3' -p rs2009-protocol -p rs2009-db -p rs2009-client --lib lost_city

The server flow exercises public talk/dialogue, scenery, item-on-item, equip, attack, ticks and logout/login actions. It places the player beside each interaction and raises combat skills to 99, keeping the spirit at its full source HP. The harness supplies the externally obtained dungeon axe after checking the boat prohibition. Separate tests cover wrong dialogue choices, stale and distant replies, ownership, duplicate spawning, escape, poison victory, skill thresholds, a full pack, teleblock, Entrana exceptions and save migration. Protocol, save and journal tests cover metadata and persistence. This is automated native verification. A manual full quest run remains unperformed in this batch.
