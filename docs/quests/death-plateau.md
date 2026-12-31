# Death Plateau source-backed quest

Reference: local pinned 2009Scape tree revision
88f3482b0f86f9d8e22bab6172950c664d512d33. Only text source/data were used.
No music or cache assets were fetched.

Source coverage:

- Server/src/main/content/region/asgarnia/burthorpe/quest/deathplateau/:
  DeathPlateau.kt (requirements, journal and rewards), DenulthDialogueFile.kt,
  EohricDialogueFile.kt, HaroldDialogueFile.kt, DiceGameInterfaceListener.kt,
  IOUNoteDialogueFile.kt, DeathPlateauInteractionListener.kt,
  DeathPlateauDoorDialogueFile.kt, SabaDialogueFile.kt, TenzingDialogueFile.kt,
  DunstanDialogueFile.kt and SecretWayLocation.kt.
- Server/data/configs/npc_spawns.json and ground_spawns.json: original actor
  IDs, positions/planes and five ball spawns.
- region/asgarnia/trollheim/handlers/TrollheimPlugin.java supplies Saba cave travel.
- region/asgarnia/trollheim/dialogue/TenzingDialogue.kt supplies the 12-coin
  climbing-boot sale outside quest stages 20 through 29.
- global/skill/smithing/{Bars,BarType,SmithingType,SmithingPulse}.java: quest
  gate, two-bar recipes, levels and XP for claw smithing.

Original stage progression:

| Stage | Objective |
| --- | --- |
| 0 → 5 | Accept Denulth's mission (no QP, skill or quest prerequisites). |
| 5 → 10 | Ask Eohric, upstairs in the castle, about last night's guard. |
| 10 → 11 → 12 | Harold refuses; Eohric suggests drink and gambling. |
| 12 → 13 | Give Harold one Asgarnian ale, item 1905. |
| 13 → 14 (optional) | Give Blurberry Special 2064 or premade 2028. |
| 13/14 → 15 | Win a wager exceeding Harold's remaining money; receive IOU 3103. |
| 15 → 16 | Read IOU to exchange it for combination 3102. |
| 16 → 19 | Place the five actual ball items correctly on six original plates. |
| 19 → 20 | Ask Saba about another route (the guard topic does not advance). |
| 20 → 21 | Accept Tenzing's errand and climbing boots 3105. |
| 21 → 22 → 23 | Dunstan wants his son enlisted; Denulth gives certificate 3114. |
| 23 → 24 | Give Dunstan the certificate; then exchange boots + iron bar 2351 for spiked boots 3107. |
| 24 → 25 | Hand Tenzing 10 bread 2309, 10 cooked trout 333 and spiked boots together; obtain map 3104. |
| 25 → 26 | Walk onto 2866,3609,0 and verify the hidden path is safe. |
| 26 → 100 | Give Denulth both map and combination: 1 QP, 3000 base Attack XP, steel claws 3097 and claw smithing unlock. |

All exchanges are atomic with capacity checks. Lost IOU, combination,
certificate, climbing boots and map can be recovered from the original contact;
banked/equipped items are not duplicated. Bankroll and private plate placements
survive logout. Tenzing sells additional climbing boots for 12 coins before
the errand and after completion. Purchases validate funds, capacity and
proximity, and consume a single confirmed dialogue choice. Opening plate or
anvil menus clears competing lamp, jewellery and fletching selections.
Existing completed Death Plateau records remain complete;
incomplete condensed legacy records reset to not started because their stages
never certified the original objectives. Other quests retain their records.

Puzzle, facing north (item IDs):

    empty       green 3113
    red 3109    purple 3112
    blue 3110   yellow 3111

Pick up the balls beside the mechanism. Click a plate and choose a carried
colour, or recover its current ball. The placement menu adapts item-on-scenery
to the native adventure protocol; it does not accept a whole-solution answer.
Wrong placements remain visible in each plate's menu and can be corrected.
Balls respawn at their five source floor coordinates every two world ticks.

Harold starts with 200 coins. Sober dice use the source's four 1..5 rolls,
retry tied totals up to five times; a final tie loses. Blurberry guarantees
wins as in the source. Native wagers are 50/100/500/1000 (the source uses a
free-entry 1..1000 input). Solvent wins return twice the stake; insolvency
returns Harold's remaining coins and IOU, matching the source payout, including
its omission of the returned stake in that branch. No stake or bankroll is
changed when the inventory cannot receive the IOU.

Access uses original NPC planes and door gates, seeded stair/cave/stile
connections, and retains return trips. The original terrain/cache placement of
stairs, stile, cave-exit and equipment door is not established by the examined
text sources; their native access tiles are explicitly curated. The NPC/ball
spawns, six plate coordinates, two Tenzing door tiles, Harold door tile, cave
travel destinations and survey tile are source-backed. Dialogue is condensed
into meaningful topic/consent choices. Original dice interface 99, animations,
cutscenes, and graphical map/scroll interfaces are represented by native text
and dialogue packets. There is no separate assault on the troll camp in this
quest's source progression.

The implementation intentionally requires stage 26 for completion. The pinned
Denulth dialogue accepts stages 24..26 and can consume the map before checking
the path, contradicting the original journal and SecretWayLocation objective.
The certificate is consumed when given to Dunstan (the pinned dialogue omits
that removal). These prevent skipping the requested objectives and repeated
certificate use.

Claws can be smithed at the existing anvil after completion with a hammer and
two matching bars. Source levels: bronze 13, iron 28, steel 43, mithril 63,
adamant 83, rune 98; XP: 25/50/75/100/125/150 before the world multiplier.
The normal bronze-dagger option remains available. Supplies already exist:
ale at Toad and Chicken shop 167, premade Blurberry at shop 243, bread from
bakeries/general stores, trout from fishing/cooking or shop 85, iron from
mining/smelting. The quest itself imposes no Smithing/Fishing level gate.

Validation commands (run from repository root):

    CARGO_TARGET_DIR=/tmp/death-plateau-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --manifest-path rust/Cargo.toml -p rs2009-server death_plateau --lib
    CARGO_TARGET_DIR=/tmp/death-plateau-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --manifest-path rust/Cargo.toml -p rs2009-server world::adventures --lib
    CARGO_TARGET_DIR=/tmp/death-plateau-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --manifest-path rust/Cargo.toml -p rs2009-protocol adventures --lib
    CARGO_TARGET_DIR=/tmp/death-plateau-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --manifest-path rust/Cargo.toml -p rs2009-db death_plateau --lib
    CARGO_TARGET_DIR=/tmp/death-plateau-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --manifest-path rust/Cargo.toml -p rs2009-client death_plateau_journal --lib
    CARGO_TARGET_DIR=/tmp/death-plateau-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo check --manifest-path rust/Cargo.toml -p rs2009-client

The end-to-end test uses talk_to, dialogue_choice, item_action(Read), pickup_item,
object_action, real walking ticks and database logout/login. It covers every
stage, wrong topics/placements, unavailable items, simultaneous food handover,
path survey before reward, persisted placements, and reward paid exactly once.
Issue #83 is closed after the five Asgarnia quest state machines were integrated
and their published acceptance criteria passed. See the dated rewrite status
report for the combined verification and remaining graphical limitations.
