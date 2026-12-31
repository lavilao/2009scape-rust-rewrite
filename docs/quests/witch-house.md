# Witch's House source coverage

Quest 24 has a dedicated server state machine. Issue #83 is closed after integration and acceptance verification of all five requested Asgarnia quests. Unrelated regional adventure routes remain under development.

## Pinned authority

Read locally with git show from revision 88f3482b0f86f9d8e22bab6172950c664d512d33 in /tmp/rs530-reference-quests. No cache or musical assets were fetched. Source paths below are beneath Server/src/main/content/region/asgarnia/taverley/quest/witchshouse/.

| Source | Implemented behavior |
| --- | --- |
| WitchsHouse.java, BoyDialoguePlugin.java | Boy 895 at 2929,3456,0; accept/reject; stages 0 → 10 → 100; ball return; 4 QP and 6,325 base Hitpoints XP; no formal skill/quest gate (defeating up to level 53 is a recommendation). |
| WitchsHousePlugin.java | Flower pot 2867 supplies key 2409; front door 2861; stairs 24672/24673; boxes 24692 offer the first missing needle, gloves, boots, cabbage, thread; electric gate 2865 needs **worn** leather gloves 1059 or deals 2–3 damage; cupboard 2869 supplies magnet 2410; cheese 1985 at mouse hole 15518; magnet on mouse 901 unlocks garden door 2862 once; diary needed to find shed key 2411 in fountain 2864; shed door 2863. |
| WitchesDiaryBook.kt | Read item 2408 to the end to learn mouse/magnet security and the fountain compartment. |
| MouseNPC.java | Six-tick mouse opportunity, removed when the owner leaves eight-tile range or logs out. |
| NoraTHaggNPC.java | Nora 896 patrols x=2904…2930 at y=3463; same source x sectors and direction check; detection reclaims inventory ball and both keys and teleports to 2900,3473,0. |
| BallInteraction.java, WitchsExperimentNPC.java | Ball pickup begins a private fight at 2936,3463; four full-health forms 897 → 898 → 899 → 900; only the owner can attack; forms pursue the owner inside the shed; ball cannot be collected before final victory. |

Server/data/configs/npc_spawns.json establishes Boy 895's tile. ground_spawns.json establishes diary 2408 at 2903,3471,0 and ball 2407 at 2935,3460,0. npc_configs.json establishes experiment HP 21/31/41/51, Defence 19/29/39/49, Strength 10/20/30/40; these quest-only entries were absent from the bundled spawn-based extract and are supplied in npcdata::stats, using the native max-hit and XP conversion. item_configs.json establishes gloves slot 9 and boots slot 10. Wydin's existing real shop stocks the external cheese requirement. The commented-out ExperimentSession.java is not active authority.

## Locations and native interface adaptations

The source scripts establish scenery IDs and door-side conditions, but not the following scenery placements. These are **curated native access tiles**, not verified original map coordinates:

| Scenery | Native tile (x,y,plane) |
| --- | --- |
| Flower pot / front door | 2900,3474,0 / 2900,3473,0 |
| Stairs | 2906,3468,0 / 2906,3472,1 (source teleport destinations) |
| Boxes / electric gate / cupboard | 2907,3472,1 / 2904,3472,1 / 2901,3472,1 |
| Mouse hole / garden door | 2903,3467,0 / 2903,3466,0 (source mouse appears at 2903,3466,0) |
| Fountain / shed door | 2915,3460,0 / 2934,3463,0 |

The native client lacks item-on-scenery/item-on-NPC and paged-book protocols. Clicking the mouse hole consumes cheese; mouse dialogue “Attach a magnet” consumes the magnet; **Read** on the diary supplies its clue and final-page flag. Condensed conversations retain acceptance, refusal, reminder, item checks and completion. The mouse is a shared visible marker with a personal six-tick availability check. Diary and ball replenish every five ticks; ball ownership and victory checks are personal.

Original projectile clipping is unavailable in the native terrain interface. Nora's original x sectors and direction are retained, with sight bands y=3461…3465; y=3460/3466 provides hedge cover. Detection is immediate rather than the original delayed spell/minimap animation. This is a playable stealth adaptation, not a verified reproduction of hedge geometry. Scenery clicks and temporary access flags enforce the puzzle on a cache-free map; stairs and doors use native tile transitions.

The journal retains stage 10 throughout independent puzzles and explains the route. Markers lead to the boy before acceptance and the house afterward. Security flags and the next undefeated experiment form persist; mouse timers, live NPC indices and unfinished form HP do not. Leaving the shed or logging out removes the private actor; the next pickup restarts the unfinished form at full HP. Defeated forms, final victory and diary reading survive logout. Legacy unfinished condensed stages reset once to 0; legacy completed quests remain completed.

Two source defects are deliberately corrected: the original attribute saves the just-killed form and loses final victory on logout; this port saves the **next** form including final victory. The original weakening loop drains indices 0…4 despite naming five combat skills; this port drains Attack, Defence, Strength, Ranged and Magic by five, preserving Hitpoints. Standard native combat and reward scaling apply; exact original combat formulas, transformation effects and spell animations are outside this port.

## Verification

Use a private target and optimized bcrypt/blowfish to keep focused tests fast:

    export CARGO_TARGET_DIR=/tmp/death-plateau-target
    export CARGO_INCREMENTAL=0
    export CARGO_PROFILE_DEV_DEBUG=0
    cargo test --config 'profile.dev.package.bcrypt.opt-level=3' --config 'profile.dev.package.blowfish.opt-level=3' --manifest-path rust/Cargo.toml -p rs2009-server witch_house --lib
    cargo test --config 'profile.dev.package.bcrypt.opt-level=3' --config 'profile.dev.package.blowfish.opt-level=3' --manifest-path rust/Cargo.toml -p rs2009-server world::adventures --lib
    cargo test --config 'profile.dev.package.bcrypt.opt-level=3' --config 'profile.dev.package.blowfish.opt-level=3' --manifest-path rust/Cargo.toml -p rs2009-protocol adventures --lib
    cargo test --config 'profile.dev.package.bcrypt.opt-level=3' --config 'profile.dev.package.blowfish.opt-level=3' --manifest-path rust/Cargo.toml -p rs2009-db witch_house --lib
    cargo test --config 'profile.dev.package.bcrypt.opt-level=3' --config 'profile.dev.package.blowfish.opt-level=3' --manifest-path rust/Cargo.toml -p rs2009-client witch_house --lib

The full flow uses public talk/dialogue, scenery, inventory Read/Equip, actual Wydin shop purchase, ground pickup, combat attacks/ticks and logout/login actions. The harness places the player adjacent to interactions and uses level-99 combat skills; experiment HP remains at its full source value. It traverses both floors, equips gloves, solves the mouse puzzle, finds both keys, fights all four forms, returns the ball and verifies the exact base reward. It also checks private ownership, reconnects during/between forms and after victory, full-pack recovery and duplicate completion. Other tests cover wrong/missing items, mouse timeout, fountain diary gate, getting caught and key recovery, remote replies, full-pack key failure, legacy migration and stale menus. DB and journal tests cover old-save defaults, flag serialization and instructions.

Results on this batch: 24 server adventure tests passed, 16 protocol adventure tests passed, one DB save test passed, and one client journal/Read test passed. The four dedicated server flow/edge-case tests passed again after the final live-patrol and drained-skill packet updates. Existing compiler warnings outside this batch remain.
