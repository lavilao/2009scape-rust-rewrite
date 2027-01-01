# Nature Spirit

Quest **40** uses the original stages from 2009Scape commit
`88f3482b0f86f9d8e22bab6172950c664d512d33`. The old condensed quest numbered
40 is replaced; 19 belongs to another native quest. This module covers Nature
Spirit in regional issue #81.

## Playable route

1. Complete **The Restless Ghost (3)** and **Priest in Peril (204)**. Speak to
   underground Drezel (7707) at 3440,9895. Accept three meat pies and three
   apple pies (0 → 5), then agree to find Filliman (5 → 10). The food is
   supplied only once. A full pack leaves the entire handout pending.
2. Find Filliman Tarlock (1050) at 3440,3336. Discover his apparition
   (10 → 15); wear a ghostspeak amulet and speak through it (15 → 20). The
   amulet must remain equipped whenever speaking to his ghost.
3. Lift the washing bowl at 3437,3337 to recover the bowl (2964) and mirror
   (2966). Show the mirror to Filliman (20 → 25). He keeps neither item.
4. Search the knot in the grotto tree at 3440,3337 for journal 2967, then
   give it to Filliman (25 → 30). Offer to help him become a nature spirit
   and receive druidic spell 2968 (30 → 35). CHECK reads the journal.
5. Ask Drezel to bless you (35 → 40), then finish hearing his blessing
   (40 → 45). Stand beside a rotting plant in Mort Myre, for example near
   3447,3402, and CHECK the druidic spell to cast bloom. A successful cast
   replaces the scroll with used spell 2969. Pick fungus from the log and
   show it to Filliman (45 → 50). Showing the fungus does not consume it.
6. Click the nature stone at 3439,3336 and offer one Mort Myre fungus
   (2970). Click the spirit stone at 3441,3336 and offer used spell 2969.
   Stand **exactly at 3440,3335, plane 0**, then ask Filliman to cast the
   ritual (50 → 55). The blessed player is the component with faith. Both
   placed-item flags persist across logout. A component is consumed once.
7. Enter the grotto at 3439,3337. Search its altar at 3440,9738, plane 0,
   then watch the transformation (55 → 60); the interior becomes plane 1.
   Talk to the nature spirit (1051) on plane 1 (60 → 65).
8. Bring an unblessed silver sickle (2961) in your inventory and ask the
   nature spirit to bless it (65 → 70). Speak again to receive an empty
   druid pouch (2957) and the instruction to kill three ghasts (70 → 75).
9. CHECK the blessed sickle (2963) beside swamp plants to cast bloom. Pick
   the harvest, then CHECK a pouch: three pears (2974) give nine charges,
   three stems (2972) give six, or three fungi give three. The source
   priority is pears, stems, fungi. Charges are stackable item 2958;
   spending the last charge returns an empty pouch.
10. Talk to a hidden ghast (1052) at 3420,3442, 3429,3436 or 3439,3437 and
    offer one pouch charge. Attack the resulting revealed ghast (1053).
    It has **45 HP** and grants **30 base Prayer XP** when released. Reveal
    and kill three ghasts, then report to the nature spirit (75 → 100).

Completion gives **2 QP, 3,000 Crafting XP, 2,000 Hitpoints XP and 2,000
Defence XP**, once. Combat and crafting supply XP is separate. A fourth
ghast cannot increase the capped quest counter or repeat completion.

## Normal supplies and recovery

Dommik (545), at the source spawn 3322,3195, sells a sickle mould (2976)
for the pinned item config price of **10 coins**. Mine a silver rock at the
curated 3298,3290 site with a usable pickaxe and 20 Mining (40 XP), then
use the Lumbridge furnace at 3225,3199 to smelt silver ore 442 into bar
2355 with 20 Smithing (13.7 XP). Its menu also casts a bar into a sickle
with the mould and 18 Crafting (50 XP). Using a bar on a mould beside any
native furnace invokes the same recipe. The mould remains in inventory.
Level 18 Crafting is useful for this route, not a quest start requirement.

A lost mirror or journal can be retrieved from the same sites while needed.
A banked or equipped unique item blocks duplicate recovery. Filliman's
replacement-scroll choice works during stages 35–50. The nature spirit
replaces a lost empty pouch during stage 75 and after completion. At
stage 70 onward, click the plane-1 altar to dip another unblessed sickle
into the grotto waters; it can also recharge Prayer from stage 60.
The exit at 3442,9733 returns to 3439,3337.

All consumed inputs use `inventory_count`, never inventory-plus-equipment
counts. Exchanges roll back inventory completely if any output will not
fit. In particular, a worn sickle cannot be used to duplicate a blessed
sickle; withdraw or unequip it first. A last pouch charge frees the slot
needed for its empty pouch even in a full pack.

## Native transport and source limits

The consulted pinned files are the seven files under
`Server/src/main/content/region/morytania/quest/naturespirit/`,
`MortMyreGhastNPC.kt`, `MorytaniaListeners.kt`, `SilverSicklePlugin.java`,
`SilverProduct.kt`, `MiningNode.java`, FatherUhrneyDialogue.java, and text JSON configs for NPCs, ground items, item
prices and Dommik's shop. Source was read with `git show` from the authorized
local library. No cache, recordings, audio or music was read or added.

The native wire format provides an object click, NPC dialogue, inventory
CHECK and item-on-item. It has no item-on-NPC/scenery packet. Therefore:

| Source action | Native mapping |
| --- | --- |
| Take bowl to expose ground mirror | Click curated washing-bowl scenery 62300 at the source ground-item tile |
| Show mirror, give journal/sickle | Actor's validated dialogue choice |
| Scroll cast / sickle cast bloom | Inventory CHECK |
| Fill pouch | Inventory CHECK on empty or charged pouch |
| Put fungus/used spell on stones | Correct stone's validated menu |
| Use charged pouch on hidden ghast | Hidden ghast's validated menu |
| Dip replacement sickle | Nature altar's validated menu |
| Cast silver at furnace | Furnace menu or bar-on-mould beside a furnace |

The source has a transient 50-tick outdoor Filliman spawn and timed
projectile scenes. Native Filliman remains a fixed actor, dialogue
condenses the speeches, and the transformation resolves when its locally
validated menu is accepted. Plant IDs 3508/3510/3512 transform into
3509/3511/3513 within two tiles; their three native positions are curated
because cache map extraction was outside this task. Harvest restores the
unbloomed plant immediately. Bloom costs 1–3 Prayer even if it finds no
unbloomed plant; an unsuccessful scroll cast retains the scroll.

For multiplayer ownership, revelation creates a separate 1053 incarnation
while retaining the shared hidden spawn. The incarnation is visible to
nearby players but only its owner and generation can receive or deal
combat through the quest guard. It is removed when its owner dies, logs
out, teleports or flees beyond 15 tiles. Source background random
food-decay/life-siphon, the swamp bridge failure animation, the wishing-well
shop gated by Wolf Whistle, and Fairy Tale secateurs conversion are not
implemented by this quest module. Neither those unrelated systems nor
optional lore bypasses an objective. The source's pouch dialogue shows an
empty pouch without actually adding it; this port supplies the item so
the intended three-ghast route is playable. It also prevents the source
ghost dialogue's accidental stage regression when the amulet is removed.

Legacy partial native saves reset quest 40 and its puzzle props once.
Completed native saves keep their quest and rewards. The source-stage
marker, placed components and bounded kill count survive later logouts.
Runtime actor generations and owned NPC handles are never persisted.

## Installed integration hooks

The shared protocol, save, player, server, combat and client integration
uses these hooks:

1. Add `pub mod nature_spirit` to protocol adventures. Replace the old
   `islands.rs` quest-40 entry with `nature_spirit::QUEST`. Keep the native
   ID 40 in dependencies. Add ACTORS + OBJECTS to the protocol index, plus
   definition-only `REVEALED` and `TRANSFORMS`. Include ITEMS in item-name
   lookup. Do not spawn REVEALED or TRANSFORMS. Exempt quest 40 from old
   condensed scenery-range tests. The definition has 76 journal slots.
2. Add a DB `NatureSpiritState` deriving Debug, Clone, Default, PartialEq,
   Eq, Serialize, Deserialize with `#[serde(default)]` and fields
   `source_stages: bool`, `fungus_placed: bool`, `card_placed: bool`,
   `ghasts_killed: u8`. Add defaulted `PlayerSave.nature_spirit`, its default
   initializer, and Player/load/save copying. Add runtime
   `nature_spirit_dialogue_generation: u64 = 0` and
   `nature_spirit_ghast: Option<(u16,u64)> = None` to Player. Call
   `Player::migrate_nature_spirit(&mut save)` in `from_save` after cloning
   the save. Preserve the existing `inventory_count` API.
3. Add the server module and `sites` chain, exclude ID 40 from every
   generic condensed adventure scan, and include its actors in the curated
   world spawn chain and `on_site`. Route `Kind::Talk` to
   `nature_spirit_talk(user,id,pos,index)` **before `priest_talk`**, so
   completed Priest in Peril Drezel can start and bless for this quest.
   Route dialogue quest 40 to `nature_spirit_reply(user,index,node,choice)`.
4. Route object clicks to `nature_spirit_object(user,id,pos)` before the
   generic furnace/scenery handling. Route item actions to
   `nature_spirit_item(user,slot,action)`. Route supported item pairs to
   `nature_spirit_items(user,a,b)` before generic recipes. Unrelated pairs
   return false before state guards; tutorial recipes retain their path.
5. Register `combat_def` **before the generic talk-actor NPC definition**,
   since hidden 1052 is talkable in native controls. Register 2958 as
   stackable in Player and item metadata. Register 552 as an equipable
   neck item and 2961/2963 as weapon-slot items if absent. Source sickles
   have melee strength 1. Populate client inventory CHECK controls for
   2967, 2968, 2963, 2957 and 2958.
6. Call `nature_spirit_can_attack(user,index)` at attack entry and at the
   start of **every swing and delayed spell-hit action**, before borrowing
   players mutably, using pending hit target or current combat target.
   A rejection skips the attack and clears only current attack selection,
   not a different pending projectile's target. Apply the same check to
   revealed-ghast NPC retaliation, so another player's bound NPC cannot
   harm anyone else through a forged target.
7. Lethal hits: after setting HP to zero and incrementing the core NPC
   generation, invoke
   `nature_spirit_defeat(user,npc_id,pos,index,pre_death_generation)`. The
   captured generation is the generation used by the lethal hit; the
   method requires current generation = captured + 1. It returns true
   for 1052/1053; suppress generic adventure kills and generic loot for
   those IDs. A valid 1053 kill removes that incarnation immediately,
   so call after finishing direct mutable NPC access. Add actual NPC
   index and pre-death generation to poison death records as well; the
   existing poison hook's sentinel index 0 cannot safely credit the kill.
8. Call `nature_spirit_cleanup(user)` before logout removes a player,
   before death/teleport/reset drops runtime ownership, and
   `nature_spirit_tick()` before combat/ordinary NPC respawns to clean
   orphaned or fled incarnations. The cleanup is generation-checked.

The supplied tests exercise the public talk/object/item/combat route,
source prerequisites, normal silver supplies, relogged puzzle flags,
legacy migration, exact once-only quest rewards, full-pack transactions,
worn-input rejection, charge values, stale replies, foreign owners,
stale swings/projectiles and NPC index reuse. Focused validation commands and results are recorded below.

## Focused validation

The integrated server command passed **9 tests, 0 failures**, including
public quest completion and relog, migration, full inventory rollback,
source charge values, worn-input rejection, stale actor replies, foreign
ownership, stale swings/projectiles, reused NPC indices, poison death
credit, and world-rate completion XP without replay:

    CARGO_TARGET_DIR=/tmp/rs-troll-target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path rust/Cargo.toml --config 'profile.test.package.bcrypt.opt-level=3' --config 'profile.test.package.blowfish.opt-level=3' -p rs2009-server nature_spirit --lib

Only focused commands were run; this change does not claim a full-suite
validation. Source files were touched before Cargo to invalidate shared
target fingerprints, and the shared target was not cleaned.

## Shared supply controls

Dommik’s quest dialogue also offers access to his ordinary crafting shop. The
silver furnace menu retains access to ordinary ore smelting and the Family
Crest gold and jewellery controls. The blessed sickle retains its primary Cast
bloom action and has a secondary Wield action. These controls preserve normal
shop and furnace reachability while carrying Nature Spirit supplies.
