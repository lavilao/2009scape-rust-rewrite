# Priest in Peril

Quest 204 uses the original 2009Scape state machine, pinned to commit
88f3482b0f86f9d8e22bab6172950c664d512d33. This completes this quest's source
port within the larger, still open Misthalin work in #87.

## Playable route

1. Ask King Roald (3222,3473) for a quest and accept his request (0 → 10).
2. Click the temple door (3406,3488) and agree to the voice's request (10 → 11).
   Descend through the mausoleum entrance north of the temple (3405,3506).
3. Defeat the level 30 temple guardian underground (3405,9902; 11 → 12).
   It has the source 34 HP, 24 Defence and 24 Strength, converted to the native
   combat engine's max hit. Attacks are refused before the request and after
   its death. The stage, plane and location are checked again on each swing
   and delayed impact. No additional combat style immunity is invented.
4. Report to Roald (12 → 13). Open the temple door; use the stairs at
   3412,3489 twice. Drezel is upstairs on plane 2 at 3415,3489. Agree to help
   him (13 → 14). Stairs down are at 3411,3489 on each upper floor.
5. Kill a **Monk of Zamorak (1046)** inside the temple and pick up its golden
   key (2944). These monks have 25 HP, 25 Defence and 25 Strength; they occupy
   the source two ground-floor sites and one first-floor site.
6. Return beneath the mausoleum and open the forced monument gate at
   3405,9898. Click the key monument at 3436,9899 with the golden key in your
   pack. It is exchanged for the iron key (2945); the golden key cannot open
   Drezel's cell. Click his cell door at 3414,3489 on plane 2 with the iron key
   in your pack (14 → 15). Unlocking the cell consumes the iron key.
7. Bring an empty bucket (1925) to the well at 3438,9896 underground. Click
   it to fill the bucket with Salve water (2953). Ask Drezel **upstairs** to
   bless this water, receiving blessed water (2954). Click the coffin at
   3410,3487 on plane 2 to pour it over the vampire and recover the empty
   bucket (15 → 16). Ordinary bucket water and unblessed Salve water do not
   satisfy the coffin action.
8. Speak to Drezel upstairs once more (16 → 17), then meet his underground
   form (7707) at 3440,9895. Discuss the contamination and agree to bring
   essence (17 → 18).
9. Deliver a total of **50 unnoted rune or pure essence** through underground
   Drezel's dialogue (18 → 100). Any number of partial deliveries is accepted;
   the remaining amount persists across logouts. If carrying both kinds, one
   conversation takes rune essence first; speak again for the pure essence.
   Only the amount still needed is consumed; excess remains in your pack.
   Banked and noted essence are not accepted. Ordinary essence occupies one
   slot per piece, so a full 28-slot pack requires multiple journeys.

After Rune Mysteries, take a pickaxe to Sedridor at 3209,3162 for passage to
the essence mine. Rune Mysteries is a supply route, not a Priest in Peril
start requirement.

Completion awards **1 quest point, 1,406 base Prayer XP and Wolfbane (2952)**
exactly once, and opens the holy barrier at 3440,9887 to Canifis/Morytania.
The eastern trapdoor at 3425,3485 returns underground. The existing Morytania
travel shortcut also requires quest 204 to be complete.

## Monuments and recovery

The six optional substitutions preserve the source's once-per-character
flags. Click each monument with its matching ordinary item in your pack:

| Monument | Ordinary item | Golden replacement |
| --- | --- | --- |
| 3493 | Tinderbox 590 | Golden tinderbox 2946 |
| 3494 | Candle 36 | Golden candle 2947 |
| 3495 | Empty pot 1931 | Golden pot 2948 |
| 3496 | Hammer 2347 | Golden hammer 2949 |
| 3497 | Feather 314 | Golden feather 2950 |
| 3498 | Needle 1733 | Golden needle 2951 |

These substitutions are optional; they do not replace the key puzzle.
A lost iron key can be recovered with another monk's golden key while still
needed by stages 14–15. An iron key in the inventory, equipment or bank
prevents another replacement; withdraw a banked key first. Lost water can
be drawn and blessed again with another empty bucket. An interrupted or
full-pack exchange rolls back without consuming the offered item or setting
its monument flag. A full-pack final essence hand-in succeeds when the
consumed essence frees Wolfbane's slot; otherwise it asks for room without
consuming essence or awarding completion.

## Native interface and access adaptations

The authoritative source files are PriestInPeril.java,
PriestInPerilOptionPlugin.java, PriestInPerilUseListener.kt,
KingRoaldPIPDialogue.kt, DoorPerilDialogue.java, DrezelDialogue.java,
DrezelMonumentDialogue.java, TempleGuardianNPC.java and MonkOfZamorakNPC.java.
NPC coordinates and combat levels were also checked against the pinned
npc_spawns.json and npc_configs.json in the authorized local source library.

The native client has one object-click operation and no item-on-scenery
transport. Clicking a monument, well, cell door or coffin offers its exact
required inventory item atomically. Drezel's blessing and essence hand-ins
use dialogue. Missing or incorrect items never advance a stage. The native
monument interaction combines studying the gift with offering a matching
item; it does not expose a separate theft option or its source 2-damage
penalty. The source essence arithmetic is expressed as a bounded remaining
counter, avoiding its over-delivery bug while preserving the 50-piece cost.

The quest's long conversations and optional Salve history are condensed into
native dialogue panels at the same decision and state-transition points.
Accept/decline choices remain. Every original action between states is still
required; there is no route through the former condensed objectives.
Drezel's upstairs and underground forms are registered simultaneously;
per-player stage checks direct the player to the active form instead of
mutating shared NPC visibility. Roald retains the existing native palace
access tile. Other quest NPCs use the source coordinates and planes.

The native map needs explicit curated scenery access tiles: the original
mausoleum entrance/exit, temple door, prison door, coffin, monuments, well,
gates, barrier and eastern trapdoor are registered with their real object
IDs. Two native stairs IDs, 61605 and 61606, restore access one floor at a
time. Their coordinates, the monument arrangement and gate interaction
tiles are curated access points, not a claim to reproduce the source cache's
scenery layout. These adapters retain the source gate conditions: temple
entry after 12, monument gate after 13, inner gate from 17 and barrier only
at 100.

Replies consume a pending server conversation once, then verify its quest
stage, NPC identity, source spawn, live generation, current plane and range.
Object conversations bind to the fixed door tile. This rejects replay,
obsolete NPC conversations, death, remote replies and wrong-plane replies;
there is no additional quest dialogue timeout.

Legacy incomplete quest-204 stages reset once because the old condensed
route did not certify the original objectives. Completed saves remain
complete and keep their existing rewards and unlocks. New original stages,
monument flags and essence batches persist separately; the migration marker
prevents repeated resets.

This port does not implement the subsequent Nature Spirit quest, a complete
Morytania map, or source werewolf AI transformations. Wolfbane's source
anti-transformation property is described to the player; the native combat
engine has no such transformation mechanic to suppress yet.
