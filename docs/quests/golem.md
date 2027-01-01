# The Golem (native quest 207)

Source baseline: 2009Scape commit

    88f3482b0f86f9d8e22bab6172950c664d512d33

Only relevant source text was read with git show from the supplied blobless
repository. No cache, music or audio assets are used.

## Source ledger

All paths below are relative to the pinned repository.

| Source | Behavior used |
| --- | --- |
| Server/src/main/content/region/desert/quest/thegolem/TheGolemQuest.kt | Start requires 20 Crafting and 25 Thieving. Four individual soft-clay repairs advance 1 to 2. Source rewards are 1 QP, 1,000 Crafting XP and 1,000 Thieving XP. Saved clay, letter, notes, statuette, rotations, door, demon and throne flags. |
| Same file, TheGolemListeners | Curator 646 pickpockets tiny key 4617, with inventory/bank duplicate guard; museum case 24627 requires a carried key and gives statuette 4618; alcove 6309 consumes it. Four binary rotations solve to [1,1,0,0], with the fourth statuette placed. Portal 6364 discovers the dead demon and enters (3552,4948,0); return portal 6282 goes to (2722,4911,0). |
| Same file, recipes and programme listeners | Mortar 233 plus black mushroom 4620 consumes mushroom and empty vial 229, yielding ink 4622. Feather 4621 plus ink yields quill 4623, consuming only the feather. Papyrus 970 plus quill yields programme 4624, consuming only papyrus, after the notes are read. Implement 4619 plus read notes opens the golem at stage 7. Neither implement nor programme is removed by the source interaction. |
| Same file, takeThroneGems | Optional once-only throne 6301 loot: two cut sapphires 1607, two emeralds 1605 and two rubies 1603. A hammer 2347, chisel 1755 and six free inventory slots are required. This is independent of quest completion. |
| Server/src/main/content/region/desert/quest/thegolem/TheGolemDialogue.kt | Original stages 0 -> 1 -> 2 -> 3 -> 4 -> 5 -> 6 -> 7 -> 8 -> 100. Stages 4, 5 and 6 are separate attempts to convince the golem. Final programme dialogue at stage 8 completes the quest. Letter and curator hints are paraphrased. |
| Server/src/main/content/region/desert/quest/thegolem/VarmensNotes.kt | Ten PageSets (nineteen physical paper pages), ending with papyrus, natural ink and a phoenix tail feather overriding verbal orders. The source marks notes read at the final spread. |
| Server/src/main/content/global/handlers/item/withitem/SoftclayPlugin.java | Clay 434 + water bucket 1929 / water bowl 1921 / water jug 1937 -> soft clay 1761 + empty bucket 1925 / bowl 1923 / jug 1935. No quest or Crafting prerequisite. |
| Server/src/main/content/global/handlers/item/withobject/WaterSourceListener.kt | Water source 879 fills empty buckets, bowls and jugs. The native fountain menu exposes these source vessel conversions one at a time. |
| Server/src/main/content/global/handlers/scenery/FieldPickingPlugin.java | Black mushroom scenery 6311 yields 4620 after one tick; three-tick player picking delay; thirty-tick replenishment. |
| Server/src/main/content/global/skill/gather/mining/MiningNode.java | Ordinary clay node 2108: level 1 Mining, clay 434, 5 XP, one-tick replenishment. The native site is a curated location. |
| Server/data/configs/npc_spawns.json | Actor source coordinates: golem 1907 at 3488,3091; curator 646 at 3257,3447; phoenix 1911 at 3416,3155; Elissa 1912 at 3376,3429, all plane 0. |
| Server/data/configs/ground_spawns.json | Letter 4615 at 3479,3092,0 (timer 0), strange implement 4619 at 2713,4913,0 (timer 2). |
| Server/data/configs/shops.json | Ordinary existing shops: Shantay 836 sells water and empty vessels plus a hammer; Jatix 587 sells vials and pestle/mortar; Ali 1862 sells papyrus; Nurmof 594 sells pickaxes; general store 520 sells chisels. No free quest supply crate. |

## Native route and invariants

Talk to the golem to start. Mine clay at the curated rock at 3180,3372,
fill a vessel at the Varrock fountain at 3213,3424, and make four soft clay.
Apply each piece using the golem's repair menu, then hear its request to open
the portal. The original two skill requirements are checked when accepting.

Pick up and read Elissa's letter in Uzer. Search the Exam Centre bookcase
(3353,3334) and read all ten native notes screens, choosing Finish on the last.
The notes can be recovered from that bookcase if neither carried nor banked.
Pickpocket the curator through his menu, take the museum stairs and open the
display case with the tiny key. Descend the Uzer stairs, place the statuette
and turn the four statuettes until the door opens. Enter the portal to see
Thammaron's skeleton. Return, retrieve the strange implement north of the
door, and speak to the golem three more times.

After reading the notes, use the phoenix menu and remain nearby for three
ticks. Pick a black mushroom downstairs. Crush it with the mortar while
carrying an empty vial, dip the phoenix feather into the ink, then use the
quill on papyrus. At stage 7 use the golem's implement menu; at stage 8 use
its programme menu. The stage transition prevents repeat XP and QP rewards.
The throne gems remain a separate once-only reward before or after completion.

Every recipe and reward exchange checks backpack quantities and rolls the
entire inventory back on output-capacity failure. Banked/equipped supplies do
not authorize repair, recipes, tools, key use, the implement or the programme.
Bank ownership is used only to prevent duplicate recovery of unique quest
items. Unnoted source IDs are required. Reusable ink, quill, tools, key,
implement and final programme remain intact where the source leaves them.

NPC replies require the current dialogue tuple, source spawn, living actor,
nearby player, correct plane, expected quest stage and unchanged NPC generation.
Book and fountain replies also require the menu's opening position; each
reply consumes its dialogue token before acting. Starting another owned menu
invalidates the prior one. Delayed actions verify origin, range, health and
source actor generation/object availability again when due; movement, death,
logout and teleport cleanup invalidate pending work.

## Explicit native mapping limitations

* The native quest ID is 207. The pinned Kotlin quest constructor uses its own
  repository/client identifiers; native registration must replace the old 207
  objective list rather than create another quest.
* The native client has dialogue/object/item-pair packets but no general
  item-on-NPC or item-on-scenery packets. Repair, implement, programme,
  pickpocket, feather, insertion and throne tool actions use validated menus
  or object actions. No combat encounter is invented: the demon is dead.
* The native scene does not load source cache geometry, varbits, private loc
  transforms or NPC morphs 1908-1910. Golem 1907 stays visible; saved flags,
  text and movement boundaries represent repair and the sealed door. The
  four base statuette IDs 6303-6306 are directly interactive. The source
  registers wrapper IDs 6307/6308 and resolves the four base IDs internally.
* Except for actors, ground spawns and the documented Uzer stair destinations,
  the scenery coordinates are curated native placements. In particular the
  temple alcoves/portal/throne/mushroom, Exam Centre shelf, museum case,
  fountain and clay seam are not claimed as cache-extracted coordinates.
  Museum stairs 61670/61671 at 3258,3450 are native transport mappings;
  their source loc identity is unverified. The upstairs case uses plane 1.
* Ten native text screens paraphrase the source's ten two-page spreads;
  choosing Finish certifies reading. There is no source book interface 49,
  display-case model interface 534, animation, cutscene or audio rendering.
* Clay gathering has a fixed three-tick native action instead of the source
  Mining success formula/continuous pulse. It keeps the source item, level,
  XP and replenishment, and requires a level-appropriate carried pickaxe.
  Mushroom depletion occurs when its award succeeds; concurrent delayed
  pickups race for one live object and only one succeeds.
* Quest ground replenishment uses the native global tick: a missing letter is
  restored on the next tick; a missing implement is restored on the next even
  tick. This is not a timer measured from the exact pickup event. The hook
  does not add state to WorldState or to the saved quest record.
* Source addItemOrDrop recovery becomes a full-pack refusal, so no quest item
  is silently dropped. All resource and gem awards are atomic.

## Integrated shared hooks

The completed port includes DB/player persistence, protocol registration,
server/world dispatch and the native client journal. The integration covers:

1. Export/register the protocol Golem module and replace desert quest 207 with
   golem::QUEST. Include ACTORS/OBJECTS in actor/scenery indexes and in item
   labels where the existing source ItemDefs cannot supply names (4615-4624,
   434,1761,970,229,233 and water/empty vessel IDs).
2. Export the server module so its Encounter type is reachable by Player.
   Install sites(false), sites(true), ground_items() and the golem_tick hook.
   Exclude 207 from the generic adventure-site/talk/object/reply path so the
   original handlers are authoritative. Respect plane 1 museum scenery.
3. Provide saved Golem { source_stages, clay_used, letter_read, notes_read,
   statuette_placed, rotations: [u8;4], rotations_initialized, door_open,
   seen_demon, gems_taken } on Player and PlayerSave, plus transient
   Player.golem_trial: golem::Encounter. Copy all saved fields both ways.
   Preserve old completion 100; reset old partial stages once when
   source_stages is false, then set it true. Do not persist Encounter.
4. Provide Player::inventory_count(u16) -> u32 counting backpack contents
   only. Dispatch golem_talk(user,id,pos,index), golem_object(user,id,pos),
   golem_reply(user,index,node,choice), golem_items(user,a,b), and
   golem_read(user,slot). Route readable items through READ (and CHECK if
   needed by the native item affordance) before generic item fallbacks.
5. Enforce step_allowed(player,to) in ordinary movement. Call
   golem_cleanup(user) for movement initiation, logout, death, teleports,
   incompatible interactions and other generic dialogue/menu replacements.
   It clears only the Golem dialogue and transient action, retaining cooldowns.
6. Add Golem-specific journal rendering for saved source stages 0-8 and 100,
   plus clay count, letter/notes, statuette/rotations, door, demon and gems.
   Avoid treating steps.len() as the completion stage; completion is 100.

Validation covers protocol catalog/rewards and strict private GolemView decoding,
DB JSON defaults/roundtrip, server public routes and client journal/session state.
Server routes exercise ordinary shop supplies, mining, recipes, all stages,
all ten book screens, randomized statue turns, travel planes, relog persistence,
exact rewards, optional throne loot, migration, capacity rollback, backpack-only
requirements and stale/dead/moved/replaced interaction guards. The obsolete
shared Golem recovery test now follows the original clay/letter/bookcase route;
generic route replay excludes this custom quest.

Focused validation passed on January 1, 2027: 8 server Golem tests, 2 client
Golem tests, 2 protocol Golem tests, 1 DB save test, plus the updated shared
recovery/relogin regression (14 tests total; zero failures).
The full workspace suite is outside this slice's validation scope. No browser
or visual-runtime verification is claimed.


Exact focused Cargo command (exit 0):

    CARGO_TARGET_DIR=/tmp/rs-troll-target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path rust/Cargo.toml --config 'profile.test.package.bcrypt.opt-level=3' --config 'profile.test.package.blowfish.opt-level=3' -p rs2009-db -p rs2009-protocol -p rs2009-server -p rs2009-client golem -- --nocapture

The shared regression was run from a private copy of the server test executable
built by that command, preventing another worktree's Cargo from replacing its
artifact between compilation and execution (exit 0; 1 passed):

    /tmp/golem-tested-server --exact world::adventures::tests::gates_lost_items_and_weekly_reward_survive_relogin --nocapture

Future shared-target Cargo invocations should acquire
/tmp/rs2009-cargo-worktrees.lock with flock before touching this worktree's
changed DB/protocol/server source files and invoking Cargo; a Cargo lock alone
cannot prevent stale metadata across these worktrees. The final successful
run above compiled and tested this worktree's Golem-specific types and cases.

GolemView uses native opcode 135 and a three-byte payload (clay count, seven
saved boolean flags, four packed binary rotations). The native journal shows
these private saved flags; notes/letter inventory items expose Read. There is
no remaining shared integration prerequisite for this port.

## Integration review follow-up

The merged integration applies the sealed-chamber movement guard to combat
pursuit as well as walking and skilling. Opening a valid player trade cancels
pending Golem gathering for both participants. Separate regressions cover the
existing ghost pursuit at the chamber boundary and two pending phoenix-feather
actions interrupted by a trade. A second independent static review confirmed
both corrections. Source portal teleports retain their original quest guards.
