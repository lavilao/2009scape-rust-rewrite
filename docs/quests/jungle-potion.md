# Jungle Potion source port

Native quest/save ID **38** remains unchanged, including requirements in downstream quests. Original stage values are 0 (not started), 1/3/5/7/9 (requested snake weed/ardrigal/sito foil/volencia moss/rogue's purse), 2/4/6/8/10 (personally picked), 11 (all delivered), 100 (complete). Completion awards **1 QP and 775 base Herblore XP once**. No completion item is awarded. World XP multipliers still apply normally.

Speak to Trufitus (740) at **2808,3086,0**. Search each requested plant, clean the grimy herb using its inventory action, and return it in your backpack. Buying or receiving a clean herb cannot replace the personal gathering stage. Cleaning requires **Druidic Ritual (native 19) and dynamic level 3 Herblore**. Admission itself has no quest/skill gate in the original quest. Cleaning awards its separate normal 2.5 base XP per herb.

| Herb | Requested / picked | Search object | Grimy → clean | Native plant tile (plane0) |
|---|---|---|---|---|
| Snake weed | 1 / 2 | Marshy jungle vine 2575 | 1525 → 1526 | 2762,3074 |
| Ardrigal | 3 / 4 | Palm tree 2577 | 1527 → 1528 | 2925,3113 |
| Sito foil | 5 / 6 | Scorched earth 2579 | 1529 → 1530 | 2784,3046 |
| Volencia moss | 7 / 8 | Rock 2581 | 1531 → 1532 | 2854,3035 |
| Rogue's purse | 9 / 10 | Fungus-covered cavern wall 32106 | 1533 → 1534 | 2832,9522 |

Search rocks 2584 at 2823,3120 and confirm entry to arrive at the source destination **2830,9523,0**. Climb hand holds 2585 there to leave at the source destination **2823,3120,0**. These access objects work before admission, as in the original listener. Rogue's purse is inside the cavern, rather than on the old condensed surface wall.

Snake weed and rogue's purse search once after a queued animation, with a **1-in-4** success roll; failure neither advances progress nor depletes the plant, and never retries automatically. The other three plants yield immediately. Every successful harvest replaces object ID with object ID+1 for **80 game ticks (48 seconds)** globally; the plant restores exactly at the deadline, including across player relogs. Gathering remains available after its request has been satisfied and after quest completion. Losing/banking a herb does not erase the picked stage; repeat the search after regrowth. Previously delivered clean herbs can be exchanged through Trufitus's spare-herb option for **1–4 coins**, matching the source random(1,5) exclusive upper bound.

Quest state and inventory commit together. Hand-ins consume backpack items only. A full backpack rejects a harvest without consuming the plant, advancing the stage, or creating an unowned ground item. Failed spare-herb exchanges restore the original pack. NPC replies validate live index, spawn, generation, current stage, range and plane. Cave confirmation validates its object and range again. Search callbacks validate their original stage/position and current plant, player life, plane and Tutorial state. Walking and new talk/object/item/combat actions cancel a pending search; callbacks are not saved across relogs.

Old saves without the source-stage marker retain completed 38=100 and all earned rewards. Condensed partial progress is reset once; inventory, bank, equipment, XP, QP and unrelated quests remain intact. The marker persists, so source partials survive subsequent relogs. Invalid source stages are rejected on load. Neither migration nor post-completion dialogue regrants QP/XP.

## Source ledger

All original evidence was read with git show from local checkout /tmp/rs530-source-golem at commit **88f3482b0f86f9d8e22bab6172950c664d512d33**. No cache, music or media was fetched. Paths below are relative to that checkout.

| Original source text | Ported evidence |
|---|---|
| Server/src/main/content/region/karamja/quest/junglepotion/JunglePotion.kt | Stages 0..11/100 journal, source varp 175, 1 QP/775 Herblore, completion village varbits |
| Server/src/main/content/region/karamja/quest/junglepotion/JunglePotionListeners.kt | Object IDs 2575/2577/2579/2581/32106, grimy item pairs, staged requests, one-in-four searches, animation 2094/2097, replaceScenery 80 ticks, cavern IDs/destinations, duplicate herb exchange |
| Server/src/main/content/region/karamja/quest/junglepotion/TrufitusJPDialogue.kt | Personal picking check, clean-only sequential hand-ins, all five clues, completion 11→100, Timfraku epilogue |
| Server/src/main/content/region/karamja/handlers/TrufitusHandler.kt | NPC 740, dirty/clean herb branches and already-delivered herb exchanges |
| Server/data/configs/npc_spawns.json, npc_id 740 | Trufitus 2808,3086,0 |
| Server/src/main/content/global/skill/herblore/Herbs.java | Five grimy/clean pairs, level 3, 2.5 XP each |
| Server/src/main/content/global/skill/herblore/HerbCleanListener.kt | Druidic Ritual prerequisite, dynamic level gate and in-place cleaning |
| Server/src/main/core/tools/RandomFunction.java | roll(4) means 1-in-4; random(1,5) means 1..4 |
| Server/src/main/core/api/ContentAPI.kt, replaceScenery | Timed ID replacement semantics |
| Server/src/main/core/game/world/update/flag/context/Animation.java, getDuration | Cache-derived animation ticks, missing-definition fallback 1 |

## Native mapping limits

* Plant coordinates are curated native access tiles, retained from the earlier native route where possible. They are **not verified original cache object placements**. The rogue's purse wall is mapped near the source cavern arrival. The rock/hand-hold positions are curated from the source teleport endpoints; only the teleport destinations themselves are directly sourced. The full original cavern scenery and encounter layout have not been reconstructed or verified here.
* The native server has no animation-duration table. The queued chance search uses the source missing-definition fallback of **one tick**, and sends the original animation ID. It does not claim the cache's actual animation length. The successful-plant **80-tick** replacement duration and one-shot roll rules are preserved exactly.
* Native dialogue summarizes the original conversations and exposes hand-ins and spare herbs through talk options; no new item-on-NPC protocol is added. At most the first eligible spare herb in quest order is exchanged per click. Source stage 11's finishing conversation is represented by a final continuation option that can be resumed after relog.
* The source chance-search helper can accidentally advance 9→10 when searching the snakeweed vine. Native progress is tied to the requested plant, so this cross-herb freshness bypass is deliberately excluded.
* Original addItemOrDrop overflow becomes a transactional refusal when the backpack is full. This preserves the native inventory/rollback contract. Original villager varbits 892–902/varp 175 are represented by the native quest journal/save key; native Tai Bwo Wannai NPC transformation parity is outside this port.
* Existing native skill storage rounds individual XP gains to whole points. Each 2.5 base cleaning gain rounds to 3 at 1×; the integer 775 completion reward is exact. Global object depletion survives player relogs, but world restart rebuilds plants as with other native renewable objects.
* No new quest combat actor is introduced. Existing world NPC/combat ownership remains authoritative. This quest port does not establish completion of the wider rewrite or issue 81.

## Focused validation

Final focused run: **16 tests passed, 0 failed**: server Jungle Potion 9, DB save marker 1, protocol source catalog 1, native client journal 1, existing island catalog/regression 3 and ordinary Herblore cleaning/mixing 1. Client cargo check, scoped rustfmt check and git diff --check passed. The first test run exposed an incorrect NPC-death fixture (HP was changed without the native respawn lifecycle); the fixture was corrected and the full focused selection passed on rerun.

Commands used --locked with CARGO_TARGET_DIR=/tmp/rs-troll-target, CARGO_BUILD_JOBS=2, CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0, CARGO_PROFILE_TEST_DEBUG=0, and bcrypt/blowfish opt-level 3 in both dev/test profiles. /tmp/rs2009-cargo-worktrees.lock serialized all Cargo calls, with changed crate roots/DB touched after acquiring the lock. No full suite was run for this port.

Route tests place the player adjacent to each objective and exercise normal talk/object/clean actions, including cave entry/exit, relogs and reward delivery. The random-search scheduler has a deterministic result seam for success/failure assertions. These tests do not verify continuous terrain pathfinding between the curated locations or original cache collision geometry.

## Integration review

An independent review identified queued searches surviving Golem book reading,
Nature Spirit item actions, item-on-item crafting and an accepted trade. Search
cancellation now occurs before inventory quest dispatch, before item-on-item
processing, and for both participants when a valid trade opens. Deterministic
public-action regressions force the queued success roll and verify that these
interruptions leave the herb, quest stage and plant unchanged. The trade finding
was an interaction overlap. Existing escrow did not establish a duplication path.
