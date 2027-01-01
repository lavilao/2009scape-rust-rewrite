# Barbarian Training (native miniquest 68)

Baseline: **88f3482b0f86f9d8e22bab6172950c664d512d33**, public repository
2009scape/2009scape on GitLab. The earlier singleplayer repository name in the
brief is not the repository serving this commit. Individual code/config text
blobs were read from a blob-filtered bare repository. No cache, music, MIDI,
audio or media assets were fetched.

## Source ledger

Paths below start at Server/src/main/ unless otherwise marked.

| Source text | Behavior used |
| --- | --- |
| content/region/kandarin/quest/barbariantraining/BarbarianTraining.kt | Seven independent persistent stages: rod, fist, herblore, spear, hasta, bowfire, pyreship. 0=unstarted, 1=instructed, 2=demonstrated, 3=reported. Separate spear rejection, pyre Prayer charges and whirlpool warning. |
| Same directory, OttoGodblessedDialogue.kt | No global skill admission gate. Menu priority: fist→spear→hasta, rod→herblore, bowfire→pyreship; predecessor must be reported. Spear calls hasRequirement(TAI_BWO), even when reporting. The source explicitly falls back to prerequisites when that quest is absent (details below). Herblore report consumes carried attack mix(2)11429. No fixed XP, QP or completion items. Books11340 and, after starting pyres,11339 are recoverable when not carried/banked. |
| core/game/requirement/Requirement.kt; core/api/ContentAPI.kt; core/game/node/entity/player/link/quest/QuestRepository.java | Registered quests require actual completion and contribute their QP. Absent quests recursively evaluate prerequisites and add5 cumulative soft QP. The final QP threshold is min(max(softQP,hardQP), total available repository QP). SkillReq uses base levels even when marked soft. |
| Same directory, BarbarianSkillsBook.kt | Instructions/completion notes depend on independent attributes. Native journal/book reading renders all seven. |
| content/global/skill/gather/fishing/barbfishing/BarbFishInteractionListeners.kt, BarbFishingPulse.kt; content/global/skill/fishing/Fish.kt | Bed25268 supplies rod11323 only after rod training starts, checking carried ownership. Spot2722 uses the rod. Minimum48 Fishing,15 Strength/Agility. One bait per catch, priority offcuts11334,feather314,bait313,roe11324,caviar11326. Pulse itself has no training-flag gate: traded rods work without advancing stage0. First success advances only rod1→2. Five-tick repeating rolls use source species order and linear low/high chances. |
| content/global/skill/gather/fishing/FishingListener.kt; content/global/skill/fishing/FishingOption.kt and Fish.kt | Barehanding requires fist≥1 and no harpoon311/10129 in inventory/equipment. Tuna359 requires55 Fishing/35 Strength, awards80+8XP; swordfish371 requires70/50, awards100+10; shark383 requires96/76, awards110+11. With a harpoon: ordinary35/50/76 Fishing requirements, no Strength XP or fist progress. |
| content/global/skill/gather/fishing/barbfishing/KnifeWithFish.kt, FishCuttingPulse.kt | Knife946 cuts leaping fish. Offcut roll <50 out of100/85/70 for trout/salmon/sturgeon; independent egg roll <50 out of100. Eggs alone possible; offcuts alone discarded. Roe+10 Cooking XP from trout/salmon; caviar+15 from sturgeon. Knife retained, no training prerequisite, source pre-cut space check retained. |
| content/global/skill/firemaking/FiremakingListener.kt, BarbFirePulse.kt, Log.java | Ordinary strung bows839/841 through859/861 only. Bowfire≥1 and dynamic Firemaking requirement. Only successful oak advances1→2. Three-tick source success formula; source XP and lifetime. Normal/achey21; oak35; willow50; teak55; arctic pine62; maple65; mahogany70; eucalyptus78; yew80; magic95; colored logs21. Cursed magic/jogre bones excluded. |
| content/global/skill/smithing/BarbSpearListener.kt, BarbSpearPulse.kt | Anvil25349; carried hammer, one bar and matching logs, dynamic Smithing requirement, corresponding lesson≥1. Only its own stage1→2 advances. No black/dragon recipe. |
| content/global/handlers/item/equipment/HastaEquipListener.kt | Any equippable hasta requires hasta stage≥2 before applying ordinary item/skill rules. No need to report before equipping the first manufactured hasta. |
| content/global/skill/herblore/BarbarianMixListener.kt, BarbarianPotion.kt | All24 source two-dose mixes transcribed with exact IDs, base Herblore levels and XP in native tables.rs. Roe works for first five only: attack4/8XP, antipoison6/12, Relicym9/14, strength14/17, restore24/21; caviar works for all24. Mix lesson≥1. Only manufacturing11429 advances1→2; a bought mix cannot demonstrate the skill. |
| content/global/handlers/npc/DecantListener.kt; content/data/consumables/Consumables.java | Corresponding24 source dose families. Matching1–3 dose potions combine into full/remainder/vial while conserving doses. After starting mix training, four-dose potion+vial→two two-dose potions. Three-dose+vial is not a supported split. Two ordinary three-dose attack potions thus provide a usable two-dose potion. |
| content/region/kandarin/handlers/PyreSiteListener.kt | Pyre25286; lesson≥1, level-appropriate axe, carried tinderbox/bow, log and bones. Chewed11338 preferred over mangled11337. After24 ticks, consume one log and one bones. Chewed advances1→2, adds Prayer charges and loot. Mangled releases hostile spirit752 and gives no progress/blessing. Reject simultaneous use of a site and another ritual while own spirit active. Source LogType.level is declared but never checked: no invented Crafting/Firemaking gate. |
| Same source, getRandomItem; core/tools/RandomFunction.java | Independent1/256 dragon full helm11335; otherwise all22 weighted source rewards and quantity ranges. Total normal weight256, matching the source comment. Includes exact source diamond1602. |
| content/global/skill/prayer/BoneBuryListener.kt | Each successful burial consumes one available charge for four times base XP. Charges accumulate and persist. Native ordinary burial currently supports regular/big bones only. |
| content/global/skill/slayer/dungeon/AncientCavern.java | Whirlpool25274: pyre started→1763,5365,1; otherwise2531,3446,0 and ceil(12% current HP) damage. Exit log25216→2532,3412,0. Warning state saved. |
| Server/data/configs/drop_tables.json, record5363; core/api/utils/NPCDropTable.kt, WeightBasedTable.kt | Mithril dragon: guaranteed536×1 and2359×3; weighted source main roll including chewed11338 at weight25; separate source charm roll. All main/charm IDs, weights and quantities transcribed. Suppress ID0. Chewed bones are reachable through native combat/ground pickup. |
| Server/data/configs/npc_configs.json,752/5363 | Spirit190HP, Strength/Defence76; dragon254HP, Strength/Defence268. Retain existing native combat max-hit/XP conversion. |

## Exact recipe and XP values

| Leaping fish | Fishing / Strength / Agility | Product | Fishing + Strength + Agility XP |
| --- | --- | --- | --- |
| Trout |48 /15 /15|11328|50 +5 +5|
| Salmon |58 /30 /30|11330|70 +6 +6|
| Sturgeon |70 /45 /45|11332|80 +7 +7|

| Bar + logs | Smithing | Spear / hasta | Smithing XP |
| --- | --- | --- | --- |
| Bronze2349 + logs1511 |5|1237 /11367|25|
| Iron2351 + oak1521 |20|1239 /11369|50|
| Steel2353 + willow1519 |35|1241 /11371|75|
| Mithril2359 + maple1517 |55|1243 /11373|100|
| Adamant2361 + yew1515 |75|1245 /11375|125|
| Rune2363 + magic1513 |90|1247 /11377|150|

| Pyre logs | Crafting XP | Firemaking XP | Chewed-bone Prayer charges |
| --- | --- | --- | --- |
| Normal / achey |10|40|1|
| Oak |15|60|2|
| Willow |22.5|90|2|
| Teak |26.2|105|3|
| Arctic pine |31.2|125|3|
| Maple |33.7|135|3|
| Mahogany |39.3|157.5|4|
| Eucalyptus |48.4|193.5|4|
| Yew |50.6|202.5|4|
| Magic |75.9|303.8|5|

Native XP storage rounds each award to an integer after applying configured
rates, consistently with existing skilling. Above values are source base XP.

## Native route and persistence

Talk to Otto2725 at2500,3488. Select Fishing, Smithing or Firemaking, then a
lesson to learn it or report progress. Search the bed, fish with rod and bait,
use a knife on catches, combine potion doses, and mix eggs with a two-dose
potion. Use a bow on logs (or Light with a bow and no tinderbox). Report oak
bow firemaking to unlock pyres. Take axe, ignition tool, logs and chewed bones
to the pyre site. Completed lessons leave their repeatable techniques usable.

Placements are curated native integration sites, not cache-derived geography:
bed2498,3487; anvil2503,3486; leaping spot2504,3494; pyre2503,3498;
whirlpool2511,3516; tuna/swordfish2925,3176; shark2603,3422;
dragon1770,5355,1; exit1763,5366,1. IDs are source identities. The source travel
destinations listed above are retained. Menus map item-on-scenery/NPC operations
to existing native public packets. Invented scenery61878–61882 is removed.

PlayerSave.barbarian_training uses serde defaults and saves seven stages,
source-version marker, rejection/warning and Prayer charges. Legacy bundled
stages, including100, cannot prove demonstrations: reset once to independent
unstarted lessons while retaining items, XP and QP. Subsequent loads preserve
source stages. Summary quest stage is0/1/100 for none/partial/all seven reported;
individual unlocks never rely on it. Private opcode139 has a strict12-byte
payload; existing136–138 are untouched. Login/update sends the private view;
client disconnect resets it.

Replies consume the exact pending tuple and origin/stage snapshot. Revalidate
living player, plane, NPC index/ID/location/life generation/range or current
ready scenery at its registered site. Delayed work repeats these checks and
current skill/material/tool checks when due. Movement, death, logout,
teleport, combat and incompatible interactions cancel work. Fishing uses
five-tick continuing source success rolls and spends bait only when catching.
Bow fires retry every three ticks. Smithing creates one item per choice.
Exchanges/book recovery are atomic; full packs refuse instead of dropping.

## Source prerequisite fallback

Tai Bwo Wannai Trio has no native package at this baseline. Otto's explicit
hasRequirement(TAI_BWO) call invokes the source missing-quest fallback, rather
than an unconditional completion check. TAI_BWO requires base15 Agility,
30 Cooking,65 Fishing, and QuestReq(POTION). Jungle Potion is registered as
native38, so it must be complete and contributes its1 QP; its own prerequisites
are not recursively rechecked for a registered quest. The missing outer Trio
adds5 soft QP. With the current catalog the required QP is therefore6, capped
at the total QP of registered quests as in the source. This chain has no hard
QPReq. Native code derives both quest identity and QP from the actual catalog;
if Trio is registered later it requires that real quest's completion instead.
No fictional quest ID or completion is awarded. Eligibility is rechecked when
learning/reporting spears; previously learned smithing remains usable as in
the source pulse. A deterministic public-action route completes all seven
lessons through these prerequisites without a Trio completion marker.

## Remaining fidelity limits
* Dialogue/books are paraphrased. My Notes is a readable route/progress aid;
  the26 collectible cavern research pages and original book spreads are absent.
* Compact cavern travel and chewed-bone acquisition do not implement the whole
  cavern, rummaging skeletons, encounter AI, dragonfire/ranged attacks, follower
  restrictions, source animations, spirit ascent, news or ship transforms.
  Native spirit ownership/death/flee cleanup prevents repeat mangled rituals.
  Ritual aftermath has no additional busy time. Physical transport ignores
  magical Tele Block, as other physical native transport does.
* Native movement cancels the24-tick ritual before materials commit, replacing
  source cutscene locking. Full-pack refusal replaces source addItemOrDrop.
  Source spot wandering, familiar success boosts, skillcape perks, large-fish
  rolls and bonus-equipment effects remain outside this adapter.
* Source fires2732/colored variants map to native fire3775 for cooking/burnout.
  Distinct colored models and stepping off the fire tile are absent.
* Mix creation/dose handling does not replace the consumable engine. Existing
  curative mix effects remain; full stat-boost/drink/dose-depletion effects for
  all potion mixes are outside this training port.

Validation covers public talk/dialogue/object/item-pair/item-action/tick/relog
paths with deterministic success-roll fixtures; seeded source loot tables;
strict protocol decoding; save defaults/roundtrip; client journal/session
snapshot; ordinary harpoon/tinderbox preservation; missing-Trio fallback with
met/unmet base skills, Jungle Potion and QP; all-seven completion; exact
XP/materials; hand-in possession; stale/invalid/moved/dead/replaced actions;
and capacity failure.

Follow-up review fixes: font-measured detail pages expose every journal line,
including later lessons and Prayer charges, with wheel and footer navigation.
An untrained whirlpool dive that reduces HP to zero invokes native death at
the dive origin (inventory loss, respawn and status cleanup); surviving dives
retain the downstream destination. Exchanges preflight aggregate output
quantities with checked arithmetic before taking materials, so full rune
stacks cannot silently absorb pyre rewards. Focused tests cover these paths.
