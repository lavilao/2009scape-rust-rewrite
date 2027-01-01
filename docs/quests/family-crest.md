# Family Crest

This module ports the active 2009Scape implementation at
88f3482b0f86f9d8e22bab6172950c664d512d33. Source files are the fifteen files
under Server/src/main/content/region/misthalin/varrock/quest/familycrest,
GemTraderDialogue.kt, MiningListener.kt, Gems.java, the NPC spawn/combat
configs and Chronozon's drop table. Completion awards one quest point and
family gauntlets778, with no quest-completion XP. Starting requires
40Crafting,40Smithing,40Mining and59Magic, with no prerequisite quest.

## Playable actions and saved stages

Accept Dimintheis8171 at3281,3403 (0→10). Agree to Caleb666's fish request
in Catherby2819,3451 (10→11). Deliver one cooked shrimp315, salmon329,
tuna361, bass365 and swordfish373 together for Caleb's fragment780 (11→12).
Ask Gem Trader540 at3288,3212 about Avan (12→13). Talk to Avan663 by the
Al Kharid scorpion pit3290,3290 (13→14), then ask Boot665 in the dwarven
mine2986,9811 about perfect gold (14→15).

Work the Witchaven levers to enter the gold chamber. Mine two perfect
ore446 with a pickaxe and40Mining, smelt each into2365 at a normal furnace
(two ticks,22.5SmithingXP each). With two cut rubies1603 and retained ring
mould1592/necklace mould1597, make perfect ring773 and necklace774 through
the furnace menu. Avan takes both and gives fragment779 (15→16).

Visit Johnathon668 upstairs at the Jolly Boar Inn3284,3503,plane1 (16→17).
Offer one regular antipoison dose through dialogue (17→18); it returns the
next dose or vial along2446→175→177→179→229. Superantipoison does not qualify.
Continue the cured dialogue (18→19). Enter Chronozon's lair3086,9936 in
Edgeville dungeon and defeat him after landing all four elemental Blast
spells (19→20). Pick up his fragment781, use any two crest parts with all
three779/780/781 in your pack to form782, then deliver782 to Dimintheis
(20→100). No puzzle answer replaces a supply or combat action.

Caleb and Avan replace lost parts after their original hand-ins, including
stage20. Banked parts or an assembled crest prevent duplicates. A lost
Chronozon fragment can be recovered by fighting him again at20. Only a
stage20 assembled crest can be handed in; completion rewards never replay.

## Puzzle and native access

Bits are north A2421, south2423, north B2425 (false=down,true=up).
Door2431 requires !A&&(S||B),2430 requires A&&B&&!S,2427 requires A&&!S,
and2429 requires A&&S. After completion only2430 becomes unconditional.
Raise A and enter southwest, then raise S and leave southeast. Lower A, enter
north, raise B and leave north. Raise A, enter southeast, lower S, leave
southwest and enter2430.
Levers inside rooms cannot be pulled from the corridor. All three levers
reset with the runtime encounter on login, as upstream unsaved attributes.

The source scripts provide object IDs/formulas and ore bounds, not object
cache positions. The native room sites in the protocol module are explicitly
curated, retaining all lever and door dependencies. Its runtime room guard
prevents walking through missing native scenery from bypassing the puzzle.
Gold lies inside the source rectangle2733..2741,9683..9695. Native access
objects61480..61487 restore Witchaven entrance/exit, Boot's mine, inn stairs
and Edgeville dungeon. They are transport adapters, not added objectives.
The client has no item-on-NPC/scenery packets. The furnace and potion menus
offer the precise inventory items atomically. Smelting waits two ticks;
moving away cancels it before consuming ore.

## Ordinary supplies

Shrimp come from existing small-net fishing and cooking. Keepa Kettilon5487
at2417,3815 sells salmon329 and tuna361 (20stock each). Warriors' Guild
food merchant4293 at2840,3554 sells bass365 (10stock). Alfonse793 at2790,3189
sells swordfish373 (2stock). These native merchants already have source
spawns and positive normal stock. No extra quest or skill check is added.
Dommik545 at3322,3195 sells chisel1755 and both moulds. Jiminua560 at2767,3122
stocks antipoison175; ordinary5Herblore can alternatively produce it.
Aubury553 at3253,3403 sells death and elemental runes for the four Blast
spells. One cast each costs4death+13air+3water+4earth+5fire before staves,
retries or finishing damage. All runes use ordinary inventory checks.

Gem shop rubies have zero default stock: this port does not turn them into
free quest dispensers. Mining ordinary non-essence ores can uncover gems
using MiningListener's baseline1/282 discovery and16:8:4:1 sapphire/emerald/
ruby/diamond weights (ring/glory adjustments retained). Cut uncut ruby1619
with a retained chisel at34Crafting for85XP. The discovery hook runs on
successful ore production, never on a bare click. Thus ruby supply needs no
75Thieving or additional quest requirement. Full packs drop bonus gems using
the ordinary ground item lifecycle.

## Combat, ownership and rewards

Chronozon has source60HP,173Attack/Defence and172Strength. Each dynamic
encounter has its own owner/index/generation and four-element mask. Until
all four Blast hits cause positive damage, the source neutralizes nonmagic
and lethal hits BEFORE counting this impact. A lethal fourth elemental hit
therefore does not count. Splashes and other spells never set bits; other
nonlethal magic can damage him. After all four bits, any style can finish.
No weakness based on appearance or arbitrary style immunity is added.
The mask resets on leaving, death, logout or NPC replacement. Chronozon
restores one HP every101ticks following the source SkillRestore timer, allowing
a nonlethal missing Blast after his health has fallen too low.

Ashes592 are normal ground loot. Crest781 is a private ground spawn recorded
on its owner's encounter with a500tick expiry. It is sent only to that
player and never put in the global ground-item list. Its pickup checks
owner, tile, plane, stage, proximity, expiry, space and existing ownership.
Two owners can have fragments on the same tile independently. Cleanup or
expiry removes the private spawn; re-fighting remains possible. Other
players cannot steal or erase a fragment. Generic667 bones drops must be
suppressed by the integration hook.

Dimintheis replaces lost gauntlets only when none of775..778 exist in pack,
bank or equipment, remembering the last enchanted type. Caleb→775cooking,
Avan→776goldsmith, Johnathon→777chaos. First enchantment is free while saved
type is778; later changes cost25000coins. The actual gauntlets must be in
the inventory. Item/fee exchanges roll back completely on failure. Recovery
does not reset the free conversion or award another quest point.
Goldsmith helper supplies56.2XP for normal gold bar2357 only; perfect2365
stays22.5. Cooking helper supplies the four source success curves for
lobster/swordfish/monkfish/shark, not universal no-burn. Chaos gauntlets'
existing native +3Bolt max hit remains in the magic implementation.

## Shared integration contract

The integrated module uses the following shared hooks.

1. DB serde-default FamilyCrest{source_stages:bool,gauntlets:u16(default778)};
   Player.family_crest mirrors it. Player.crest_trial is the runtime
   Encounter from this module, initializedDefault and never serialized.
   Source-stage whitelist0/10..20/100. Reset unfinished condensed saves,
   preserve completed100/rewards and infer any existing gauntlet type.
2. Register protocol module/QUEST in Misthalin; ACTORS/OBJECTS in indices,
   DEMON in actor index (dynamic, NOT a static site). Register server module,
   ACTORS planes, OBJECTS, and exclude32 from every generic objective path,
   retry/reward/automatic site generation. Update journal source stages.
3. Route family_talk before ordinary shop priority (Gem Trader540); route
   qID32 dialogue to family_reply. Invoke family_object before generic
   objects; family_furnace on actual normal furnace handling; family_items
   before generic item pairs. family_pickup before generic ground lookup.
4. Call family_tick each tick. Call family_cleanup on logout, death and
   teleport outside encounter. Runtime fields are defined in Encounter,
   including private drop, smelt_due/smelt_ore and dialogue generation.
5. Check family_can_attack at attack entry AND swing/delayed impact. Apply
   family_impact BEFORE HP/XP/effect damage, with actual spell and is_magic.
   Nonmagic poison/familiar/recoil must also pass it or be suppressed for667
   until mask15. Do not mark Blast bits at cast launch. NPC generations
   already reject stale projectiles. Invoke family_defeat with actual dead
   index and suppress generic667 loot; do not invoke it twice per death.
6. Add source NPC667 stats60HP/173Defence/172Strength/173Attack/speed4;
   sequences64/65/67. family_tick supplies/chases the owned dynamic NPC.
   Give quest items446/2365/773..782 real names,775..778 equipment HANDS slot7
   (the old778 fallback incorrectly uses9). Registry item definitions need
   no invented requirements. Add private pickup support to RT4 transport if
   it bypasses native pickup_item.
7. On successful ordinary ore yield call family_mining_bonus(user,product).
   Integrate supplies::gold_xp and supplies::cooking_curve into real
   Smithing and cooking, preserving existing XP multipliers. Source cooking
   curve chance is the normal thieving::success_chance formula using its
   low/high endpoints and current Cooking level. This module adds a curated
   ordinary gold rock2098 at3292,3294 (40Mining,65XP) and ordinary gold444
   smelting to2357 (40Smithing,22.5XP or56.2 with goldsmith gauntlets) through
   its furnace handler; no extra general smelting recipe hook is needed.
8. Add recovery diary event mapping for source Varrock2/task9 if represented
   by the native diary catalog. The module does not invent a task ID.

Deliberate source bug fixes include fragment recovery checking part OR full
crest across owned containers and allowing stage20 recovery. Combining returns
success after mutation, NPC state is private to each player, and all item
exchanges are atomic. Quest dialogue is condensed at the same action/state
boundaries; decorative optional family history is omitted.

Validation currently covers the pure puzzle truth table/route, Blast impact
rules, separate encounters, private loot ownership/expiry, real supplier
stock, start/decline/missing items and an actual shop-bought antipoison
hand-in. No quest items are seeded to assert supply availability. The shared
registrations and hooks are integrated. The full public action route now
exercises ordinary supply acquisition and delayed Blast combat. Detailed final
validation is recorded in docs/validation-family-tears-kandarin.md.

## Integration review

Consumed ingredients are checked in the backpack, matching inventory removal. Worn gauntlets must be unequipped before conversion. This prevents retaining an equipped original while receiving a converted pair. The same backpack-only rule applies to Thormac's staff service.

Chronozon's private crest is included only in the authenticated owner's RT4 zone snapshot while unexpired. Native transport sends the same private spawn directly. Pickup removes the owner's drop, and another player cannot see or collect it.
