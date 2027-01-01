# Kandarin services and reward audit (#80)

Reference: local bare /tmp/rs530-reference-lost-city, commit
88f3482b0f86f9d8e22bab6172950c664d512d33. References below are text
obtained with git show. K/ abbreviates Server/src/main/content/region/kandarin/.
R abbreviates Server/src/main/core/game/requirement/Requirement.kt.

The literal acceptance is: “quests are added in batches that reuse the existing
framework; QP gates and rewards match 2009”. Original maps, every original stage
and every branch are not additional requirements inferred by this audit.

## Services implemented in this batch

| Service | Native site | Gate | Result and pinned source |
| --- | --- | --- | --- |
| Bert |61918 at2549,3101; source3108|Hand in the Sand62 complete|84 buckets of sand1783 directly to bank per day. K/yanille/quest/thehandinthesand/dialogue/BertDialogue.kt:278–307,340–344 |
| Thormac |389 at2704,3405|Scorpion Catcher60 complete|40,000 coins plus one battlestaff: air1397→1405, water1395→1403, earth1399→1407, fire1393→1401. Server/src/main/content/global/handlers/iface/MysticStaffEnchantInterface.kt:13–40; gate K/dialogue/ThormacDialogue.kt:28–50 |
| Full cannon |61922 at3012,3451; source209|Dwarf Cannon64 complete|750,000 coins for one each6/8/10/12. K/quest/dwarfcannon/NulodionDialogue.java:21,193–235,282–295 |
| Cannon parts |Same|Same|Base187,500 each, shared shop stock and depletion pricing. Server/data/configs/item_configs.json records6/8/10/12 each have shop_price187500. Server/data/configs/shops.json shop138 gives each stock5/restock100. Server/src/main/core/game/shops/Shop.kt:262–273 defines stock pricing100–130% |
| Mountain tunnel |55 at2818,3485 ↔57 at2876,3479|Fishing Contest53 complete at both entrances|Source interaction IDs and completion gate: K/quest/fishingcontest/StairInteraction.java:19–31,49–52; reward FishingContest.java:70–81 |
| West Ardougne gates |9738 at2558,3301→2556,3301;9330 at2557,3301→2559,3301|Biohazard50 complete|K/ardougne/westardougne/handlers/MainGatesListener.kt:15–28 |

The tunnel is a surface-to-surface passage in the condensed native route. Gate
clicks cross the wall without the original swinging-door animation. These four
coordinates are explicit native integration sites, not claims to recreate
original underground maps or scenery placements. NPCs retain the existing
native quest actor IDs and coordinates.

Bert persists Activities.bert_next: u64 with serde(default), default0 for
legacy saves. The value is the next UTC midnight as Unix seconds, committed
only after a successful bank delivery. This is a
calendar reset, not a rolling24-hour cooldown. Server/src/main/core/ServerStore.kt:
91–94,158–185,199–209 maintains daily stock; core/worker/MajorUpdateWorker.kt:
56–62 clears it at midnight. UTC is this native server's selected boundary.
A full bank or amount overflow does not consume the day. An existing sand stack
accepts84 even with no free bank slot; a missing stack requires one free slot.
Inventory space is irrelevant. Backward clock movement cannot grant a claim.

Exchanges validate funds/materials, then clone the pack and commit all
removals/additions together. Full-pack failure restores the exact inventory.
Menus consume their exact pending dialogue before mutations and revalidate the
living NPC, ID, tile, distance3, plane, tutorial and quest gate at confirmation.
Repeated stale replies cannot purchase again; fresh paid purchases remain valid.

Individual cannon purchases apply source integer-percent pricing (187,500 at
stock5;198,750 at4;210,000 at3;221,250 at2;232,500 at1), and
share existing shop138 stock counters and100-tick
restocking. A complete set follows the separate source dialogue and does not
deplete shop stock. No free cannon is granted. Buying parts does not implement
cannon deployment, ammunition, firing or lost-cannon recovery. The existing
source209 shop must also use the completion/proximity guard to prevent bypass.

The source staff interface additionally lists lava3053→3054, mud6562→6563 and
steam11736→11738 at lines41–43. This batch implements the four requested
basic elements only; it does not claim all seven options. Bert NPC Contact is
also outside this batch.

## Integration contract for shared existing files

The parent owns shared existing files; the service agent creates only new files.

- Register pub(super) mod kandarin_unlocks and chain its sites(objects) registry.
- Add serde-default bert_next: u64 to the already persisted Activities struct;
  existing Player/PlayerSave activity copies preserve it. Default0 is eligible.
- Call kandarin_unlock_talk(user,id,pos,index) before generic adventures.
  Incomplete quests returnfalse and retain their quest conversations.
- Dialogue marker250: dispatch kandarin_unlock_reply(user,index,node,choice)
  before Adventure lookup, leaving the exact pending tuple intact for validation.
- Call kandarin_unlock_object(user,id,pos) before generic object/door logic,
  passing the authoritative registered object ID and position.
- Use kandarin_cannon_price(shop,item) as an optional override in global shop
  panels and buy transactions. Other shops/items keep existing pricing.
- Before source shop138 opening and every shop_action mutation, call
  kandarin_cannon_shop_allowed(user,index,shop). Unrelated shops returntrue;
  the cannon shop requires completion and a nearby living source209 or native61922.

## All25 packages

The25 issue packages use the shared Adventure framework in protocol/adventures/
kandarin.rs. Watchtower is an additional26th package outside the issue list.
The25 award48QP; with Watchtower the file awards52QP. All minQP values are0
except WGS270. XP here is base XP before configured world rates.

| Package | QP; quest and level gates | Reward/unlock comparison | Pinned source, relative toK/ unless qualified |
| --- | --- | --- | --- |
| Fight Arena |2;none|12,175Attack,2,175Thieving;1,000coins. Uniform during route. Matches.|ardougne/quest/arena/FightArena.kt:13,87–101 |
| Barbarian Training |0;independent lessons and per-action skills; spear uses Tai Bwo Wannai Trio requirement evaluator|Seven saved0–3 flags, native fishing/fire/mix/smith/pyre hooks, source XP/recipes/Prayer blessing, rod/book recovery. Absent Trio uses source fallback: base15Agility/30Cooking/65Fishing, Jungle Potion complete and6QP. All seven tracks reachable. See docs/quests/barbarian-training.md.|OttoGodblessedDialogue.kt; global skill listeners and PyreSiteListener.kt at the pin |
| Biohazard |3;Plague City|1,250Thieving. No active pinned finish class independently verifies payout. This batch supplies west gate.|R:104;ardougne/westardougne/handlers/MainGatesListener.kt:15–28 |
| Big Chompy Bird Hunting |2;Fletching5,Cooking30,Ranged30|1,470Cooking,735Ranged,262Fletching;bow2883,bellows2871. Ogre-arrow production pending.|feldip/quest/chompybird/ChompyBird.kt:112–125;R:118 |
| Clock Tower |1;none|500coins. Matches.|ardougne/quest/clocktower/ClockTower.kt:15,59–68 |
| Dwarf Cannon |1;none|750Crafting. Purchase supplied here; cannon operation is separate.|quest/dwarfcannon/DwarfCannon.java:44,89,101–109 |
| Elemental Workshop I |1;Mining20,Smithing20,Crafting20|5,000Smithing/Crafting;shield2890. Repeat production pending.|seers/quest/elementalworkshop/ElementalWorkshopQuest.kt:95–105;R:119 |
| Elemental Workshop II |1;EWI,Magic20,Smithing30|7,500Smithing/Crafting;helmet9733. Repeat mind production pending.|seers/quest/elementalworkshop2/ElementalWorkshop2.kt:268–281;R:175 |
| Fishing Contest |1;Fishing10|2,437Fishing. Tunnel supplied here.|quest/fishingcontest/FishingContest.java:70–81;R:89 |
| The Grand Tree |5;Agility25|18,400Attack,7,900Agility,2,150Magic. Existing glider gate matches.|quest/grandtree/TheGrandTree.kt:12,17–29;R:103 |
| Hazeel Cult |1;none|1,500Thieving;2,000coins. Valid selected Ceril route.|ardougne/quest/hazeelcult/HazeelCult.kt:48,171–181 |
| Merlin's Crystal |6;none|Excalibur35. Matches.|seers/quest/merlinsquest/MerlinCrystal.java:20,65–74 |
| Monk's Friend |1;none|2,000Woodcutting;8law runes. Matches.|ardougne/quest/monksfriend/MonksFriend.kt:19,57–67 |
| Murder Mystery |3;none|1,406Crafting;2,000coins. Fixed culprit does not change reward.|quest/murdermystery/MurderMystery.kt:22,129–140 |
| Observatory Quest |2;none|2,250Crafting;25water runes,uncut sapphire1623. Valid Aquarius outcome.|quest/observatoryquest/ObservatoryQuest.kt:115–129;ObservatoryProfessorDialogue.kt:365–376 |
| Plague City |1;none|2,425Mining;scroll1505,retained gas mask1506. Scroll learning,persistence,duplicate ashes,replacement already integrated.|ardougne/quest/plaguecity/PlagueCity.kt:101–112 |
| Scorpion Catcher |1;Prayer31|6,625Strength. Four staff upgrades supplied here.|quest/scorpioncatcher/ScorpionCatcher.kt:136–145;R:87 |
| Sea Slug |1;Firemaking30|7,175Fishing;oyster pearls413. Matches.|witchhaven/quest/seaslug/SeaSlug.kt:155–166;R:100 |
| Sheep Herder |4;none|3,100coins. Matches.|ardougne/quest/sheepherder/SheepHerder.java:109–120 |
| Temple of Ikov |1;Ranged40,Thieving42|10,500Ranged,8,000Fletching;Armadyl pendant87;Lucien pendant86/boots88 during route. Guardians ending.|quest/templeofikov/TempleOfIkov.kt:182–197;R:92 |
| The Hand in the Sand |1;Thieving17,Crafting49|1,000Thieving,9,000Crafting. Daily84sand supplied here.|yanille/quest/thehandinthesand/quest/TheHandintheSand.kt:225–243;R:159 |
| Tree Gnome Village |2;none|11,450Attack;amulet589. Existing spirit-tree gate matches.|quest/tree/TreeGnomeVillage.kt:14,19–29;Server/src/main/content/global/travel/trees/GnomeSpiritTreeListener.kt:49–55 |
| Waterfall Quest |1;none|13,750Attack/Strength;2cut diamonds1601,2gold bars2357,40mithril seeds299. Source1QP from constructor and reward panel, correcting the issue summary.|quest/waterfall/WaterfallQuest.kt:19,88–107 |
| While Guthix Sleeps |5;270QP;five native prerequisite packages;seven source levels|4×100,000XP lamps requiring65;5,000coins;outfits/broav representations;one random14472/14474/14476. Source limits below.|quest/whileguthixsleeps/WhileGuthixSleeps.kt:12–20,35–100;R:199 |
| Zogre Flesh Eaters |1;Chompy,Jungle Potion;Smithing4,Herblore8,Ranged30|2,000Fletching/Ranged/Herblore;3cooked chompy2878,2super restore(3)3026 only at admission. Brutal/comp-bow/Relicym production pending.|feldip/quest/zogreflesheaters/ZogreFleshEaters.kt:315–329;GrishDialogue.kt:89–94;R:152 |

Aquarius, Ceril and guardians are valid selected source branches. Adding every
alternate branch is not an additional acceptance requirement.

Biohazard has an active requirement entry and partial dialogues/listeners, but
no active payout class in the snapshot. Its3QP/1,250XP are retained existing
figures, not newly certified from unavailable finish code.

WGS explicitly says unfinished and disables its initialization annotation
(lines12–20). Its finish method only draws reward text:5QP,dragon metal,
5,000coins,four100,000XP awards,looting Movario's base. It does not pay coins/XP.
This neither justifies removing the native payment nor independently proves
all native rewards, lamp threshold65, chosen item representations or equal
fragment probabilities. Outfits/broav grouped at completion and one-third
fragment probabilities remain documented native choices.

WGS270QP is retained. The current native dependency fixture reaches147QP before WGS after the Waterfall and Rag and Bone Man corrections,
leaving124 missing. New global packages may change that total; lowering270 is
not a parity fix. Missing global packages in the audit snapshot were RFD,
Mourning's EndsII,Swan Song,Path of Glouphrie,Summer's End,Legends' Quest,Dream
Mentor,King's Ransom,Defender of Varrock. Warriors' Guild eligibility and Bork
are integration gaps too. Five represented checks are enforced:Ikov,What Lies
Below,Tears,Zogre,Hand. Ikov/What Lies Below are transitive prerequisites through
Defender of Varrock(R:194); five native checks are not the entire source chain.

## Validation status

Written tests use public talk/dialogue/object actions for quest gates, invalid
choices, changed-distance confirmation, all four staff transformations, funds,
rollback, cannon depletion/restocking, full-bank/overflow sand delivery,
duplicate clicks, save/relogin and next-day entitlement. Completed quests and
ordinary goods/coins are fixtures isolating services, not proof of original
quest scenes. Source-shop209 gating is also checked through public shop actions.
The integrated test results are recorded below once the parent suite finishes.

Validation update: the protocol catalog sorted/unique/search test passed (1/1),
and cargo check for rs2009-client passed. The initial server test build exposed
five legacy weekly_tears calls in shared tests; the Tears owner has removed
those retired API references. Focused service/journal tests are being rerun
after shared hooks are connected; no passing service result is claimed yet.

Family Crest integration also supplies source Chronozon667 stats60HP/173Defence
using the native Strength172-to-max-hit cap10. The four gauntlets775–778 use
native equipment hand slot7 in both fallback and loaded definitions, retaining
bundled bonuses. Post-completion journal entries describe the actual services.

## Integrated validation

The server library run passed all eleven Kandarin service regressions, including
displayed and charged cannon pricing, source-shop quest and proximity gates,
backpack-only staff consumption, bank delivery, replay and persistence. The
client journal regression passed. The full validation history and remaining
scope are recorded in docs/validation-family-tears-kandarin.md. WGS remains
unreachable through the available147QP dependency fixture at its retained270QP
gate, and the source implementation itself is inactive and incomplete. This
batch therefore leaves issue80 open.

## Waterfall reward correction

The issue summary listed two quest points, while its acceptance asks for original
rewards. The pinned WaterfallQuest.kt constructor at line 19 and completion
panel at lines 88–107 both specify one. New completions now award one quest
point. Existing saved quest-point balances are preserved because those saves
do not record which reward version produced their balance. This correction
does not certify the rest of the WGS gate or prerequisite implementation.
