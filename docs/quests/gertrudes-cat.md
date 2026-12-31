# Gertrude's Cat source coverage

Quest 27 uses the original stages 0 → 10 → 20 → 30 → 40 → 50 → 60 → 100. Its former seven-step condensed route and synthetic objects 61600/61601 are replaced.

## Local authority

The eleven files in ~/.cache/rs2009-reference/gertrude/ are the implementation authority, pinned by the protocol metadata to 2009Scape revision 88f3482. No external assets were fetched.

| Source | Ported behavior |
| --- | --- |
| GertrudesCat.java | Original stages; completion grants 1 QP, 1,525 base Cooking XP, kitten, chocolate cake 1897 and stew 2003. A free follower slot summons the pet; an occupied slot sends its item to inventory or bank. Food falls to the player's feet when their pack is full. |
| GertrudeDialogue.kt | Gertrude 780 accepts or declines the quest, points to her sons, explains doogle sardines and thanks the player after the reunion. Replacement kittens cost 100 coins and are denied while a small kitten is owned. |
| ShilopDialogue.java, WiloughDialogue.java | Either son (781/783) accepts exactly 100 coins at stage 10, then reveals the lumber yard. Repeated reminders cost nothing. |
| GertrudesCatDialogue.java | Fluffs 2997 hisses at attempts to pick her up; hunger and distant mewing explain the next objective. Talk and stroke options provide flavor. |
| GertrudeCatUsePlugin.java | Milk 1927 at stage 20 returns bucket 1925 and advances to 30; seasoned sardine 1552 at stage 30 advances to 40; lost kitten 13236 at stage 50 is consumed for reunion and stage 60. Early or wrong-stage hand-ins cannot bypass the sequence. |
| SeasonedSardinePlugin.java | Inventory item-on-item in either order consumes raw sardine 327 and doogle leaves 1573, producing seasoned sardine 1552. |
| DoogleLeafInteraction.kt | Bush 31155 supplies leaves, with inventory capacity checked. |
| LumberYardCratePlugin.java | Crate 2620 or mewing-crate NPC 767: a one-in-four search hears kittens; another search with room recovers kitten 13236. At stage 50 a kitten missing from inventory and bank is recoverable; a banked kitten never duplicates. Fence 31149 crosses between 3295,3498 and 3296,3498. |
| LumberKittenNPC.java, FluffNPC.java | Mewing crate and Fluffs have stage-gated interactions; the temporary original hiding/overhead-chat pulses are represented by dialogue and search messages, rather than private NPC visibility. |

## Native interface and placement

The client currently has no item-on-NPC packet. **Use Fluffs' dialogue to offer milk, seasoned sardine and the rescued kitten.** Each dialogue reply revalidates the actor, stage, plane, range and inventory before consuming anything. A raw sardine cannot replace a seasoned sardine. Item exchange is atomic, including milk-to-empty-bucket with a full pack.

The original dialogue is condensed while retaining acceptance, refusal, clues, payment, hand-ins and reunion. Reunion immediately reports Fluffs and her kitten running home; the original animation/purring/walk-away sequence and one-minute hiding timer are not reproduced. Actors remain shared markers and do not disappear for individual players.

The native protocol lists Gertrude at 3150,3413,0; sons at 3221,3434,0 and 3220,3434,0; Fluffs at 3308,3511,1; mewing crate at 3305,3505,0. Scenery access tiles are curated because these source plugins specify IDs without authoritative map placements: bush 3152,3404,0; fence 3295,3498,0; crate 3305,3506,0; ladder up/down at 3309,3510 on planes 0/1. Ladder transitions make the two-floor search playable in the native map.

The real Summoning follower subsystem handles the reward kitten, including visible NPC, feeding, growth and dismissal. That subsystem has one cat state per character and a shared kitten model; inventory/bank kitten items retain a random source color ID 1555…1560, while the active model uses the subsystem's generic kitten. Stored reward items have the normal **Summon** action and are consumed only after successful follower allocation. A failed allocation safely keeps the item. Adopting a new kitten after the previous one has grown starts a new cat growth state.

The replacement check covers every kitten item color in inventory/bank and the saved small-cat state. The latter also protects a dismissed kitten because this subsystem keeps ownership in the save when dismissed. Adult cats and dogs do not block adoption. With another follower out, a purchased kitten is placed in inventory or bank. Completion and food delivery also work with a full inventory.

## Persistence and verification

The serde-defaulted GertrudeCat field stores the original-stage marker and the heard-kitten clue. Stages and clue survive logout. Legacy unfinished condensed stages reset once to 0; legacy completed quests retain completion and cannot claim rewards again. Invalid original stage values reset to not started.

Focused server tests use public talk/dialogue, object, inventory item-on-item, Summon and logout/login actions. They cover the complete source stage order, both sons, refusal and missing money, both fence directions, ladders, full-pack milk exchange, sardine preparation, crate RNG/search and full-pack recovery, bank deduplication and lost kitten replacement, quest reward exactly once, free/occupied follower with full pack, bank fallback, all kitten colors, adult-vs-small pet adoption checks, remote/replayed replies and legacy migration. The harness places players adjacent to interactions; crate discovery uses the real random search loop with a generous bound.

DB tests cover serialization and old-save defaults. Protocol tests cover actor/object/item registration and rewards. Client tests cover original-stage journal clues, the dialogue adaptation and kitten Summon actions. Generic regional tests exclude this dedicated state machine and use its source completion stage for reward packet validation.

    source ~/.cargo/env
    CARGO_TARGET_DIR=/tmp/rs-troll-target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path rust/Cargo.toml --locked --config profile.dev.package.blowfish.opt-level=3 --config profile.dev.package.bcrypt.opt-level=3 -p rs2009-server --lib world::adventures::gertrude
