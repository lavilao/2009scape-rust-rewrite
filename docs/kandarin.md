# Kandarin adventures

These ground-level routes use the shared quest journal. Talk to the listed starter, then follow the named objectives in order. A failed dialogue puzzle leaves the stage unchanged. Bring ordinary supplies in your pack. Quest clues such as the clock cogs and warrant are recorded by stage.

The 25 Kandarin packages and Watchtower award 53 quest points in total. Barbarian Training is a miniquest. The dependency/QP progression test reaches 143 quest points before While Guthix Sleeps, assuming all skill requirements can be trained. Its historical 270-point gate leaves a shortfall of 127 points, so the quest is currently inaccessible through normal progression. The earlier 144-point figure was incorrect.

| Quest | Start | Level and quest gates | QP | Completion rewards and route notes |
| --- | --- | --- | ---: | --- |
| Plague City | Edmond 2569,3335 | — | 1 | 2,425 Mining XP, gas mask and magic scroll (1505). Read the scroll to learn Ardougne Teleport. |
| Biohazard | Elena 2591,3336 | Plague City | 3 | 1,250 Thieving XP, prerequisite for Regicide |
| Waterfall Quest | Almera 2521,3495 | — | 1 | 13,750 Attack and Strength XP each, two cut diamonds, two gold bars and 40 mithril seeds |
| Tree Gnome Village | King Bolren 2542,3169 | — | 2 | 11,450 Attack XP, gnome amulet and spirit trees. Bring six logs. |
| The Grand Tree | King Narnode 2465,3496 | 25 Agility | 5 | 18,400 Attack, 7,900 Agility and 2,150 Magic XP, glider access |
| Merlin's Crystal | King Arthur 2761,3512 | — | 6 | Excalibur |
| Fishing Contest | Mountain Dwarf 2818,3483 | 10 Fishing | 1 | 2,437 Fishing XP |
| Watchtower | Watchtower Wizard 2547,3117 | 15 Magic, 15 Thieving, 25 Agility, 14 Herblore, 40 Mining | 4 | 15,250 Magic XP, 5,000 coins and Watchtower teleport unlock |
| Clock Tower | Brother Kojo 2569,3250 | — | 1 | 500 coins |
| Monk's Friend | Brother Omad 2604,3209 | — | 1 | 2,000 Woodcutting XP and eight law runes. Bring a log. |
| Murder Mystery | Sinclair guard 2740,3561 | — | 3 | 1,406 Crafting XP and 2,000 coins |
| Observatory Quest | Professor 2440,3188 | — | 2 | 2,250 Crafting XP, 25 water runes and one uncut sapphire (fixed Aquarius branch). Bring a bronze bar. |
| Hazeel Cult | Ceril 2565,3271 | — | 1 | 1,500 Thieving XP and 2,000 coins |
| Sheep Herder | Councillor Halgrive 2616,3302 | — | 4 | 3,100 coins |
| Scorpion Catcher | Thormac 2704,3405 | 31 Prayer | 1 | 6,625 Strength XP |
| Temple of Ikov | Lucien 2574,3320 | 40 Ranged, 42 Thieving | 1 | 10,500 Ranged and 8,000 Fletching XP, Armadyl pendant. Collect Lucien's pendant and boots of lightness along the way. |
| The Hand in the Sand | Bert 2549,3101 | 17 Thieving, 49 Crafting | 1 | 1,000 Thieving and 9,000 Crafting XP |
| Sea Slug | Caroline 2716,3303 | 30 Firemaking | 1 | 7,175 Fishing XP and one oyster pearls item (413) |
| Dwarf Cannon | Captain Lawgof 2568,3459 | — | 1 | 750 Crafting XP |
| Elemental Workshop I | Seers' blacksmith 2711,3490 | 20 Mining, 20 Smithing, 20 Crafting | 1 | 5,000 Smithing and Crafting XP each, elemental shield |
| Elemental Workshop II | Digsite scholar 3363,3344 | Workshop I, 20 Magic, 30 Smithing | 1 | 7,500 Smithing and Crafting XP each, mind helmet |
| Big Chompy Bird Hunting | Rantz 2631,2982 | 5 Fletching, 30 Cooking, 30 Ranged | 2 | 1,470 Cooking, 735 Ranged and 262 Fletching XP, ogre bow and bellows. Bring four feathers. |
| Zogre Flesh Eaters | Grish 2445,3051 | Big Chompy Bird Hunting, Jungle Potion, 4 Smithing, 8 Herblore, 30 Ranged | 1 | 2,000 Fletching, Ranged and Herblore XP each. Admission supplies: three cooked chompies (2878) and two super restore(3) potions (3026), granted once. Leave five pack slots free to accept. |
| Barbarian Training | Otto 2500,3488 | Independent lessons and per-action skills; spear uses source absent-Trio fallback: 15 Agility, 30 Cooking, 65 Fishing, Jungle Potion and 6 QP | 0 | Seven saved training tracks and repeatable techniques. Rod under bed; books from Otto. See quests/barbarian-training.md. |
| Fight Arena | Lady Servil 2565,3197 | — | 2 | 12,175 Attack and 2,175 Thieving XP, 1,000 coins. Collect the uniform along the way. |
| While Guthix Sleeps | Radimus 2725,3348 | 270 QP, Temple of Ikov, What Lies Below, Tears of Guthix, Zogre Flesh Eaters, The Hand in the Sand, 23 Summoning, 55 Hunter, 60 Thieving, 65 Defence, 65 Herblore, 65 Farming, 75 Magic | 5 | 5,000 coins (see source limitation below), four 100,000-XP lamps requiring level 65 in the chosen skill, Dagon'hai and elite black sets, broav and one ruined dragon armour piece |

## Scope of the native routes

The routes condense interiors, cutscenes and scripted activities into inspectable sites, fights and conversations. Murder Mystery and the Observatory have fixed outcomes. Hazeel Cult follows Ceril and Temple of Ikov follows the guardians. WGS grants one server-selected random dragon metal fragment: lump (14472), slice (14474) or shard (14476). Each has a one-third probability in the native implementation; equal probabilities are an explicit native assumption because the reference does not establish a distribution. Synthetic actors 61900–61938 are native integration adaptations; remapping them requires a separate collision audit.

The native WGS route grants its Dagon'hai outfit, elite black outfit and Broav inventory representations at completion. Their original acquisition occurs during the quest; grouping them into the final payout is a native timing adaptation. This batch preserves that adaptation.

The final conversation offers Continue or Not now, with no metal selection. A failed inventory transaction grants no items, QP or XP and reveals no random result. A retry samples again; no pending fragment is stored before a successful claim. Once paid, the actual fragment persists in inventory and cannot be rerolled through duplicate replies or relog.

WGS now checks all five prerequisite packages currently represented in its native dependency list, including Zogre Flesh Eaters and The Hand in the Sand. The pinned upstream journal additionally names Recipe for Disaster, Mourning's Ends Part II, Swan Song, The Path of Glouphrie, Summer's End, Legends' Quest, Dream Mentor, King's Ransom and Defender of Varrock, whose quest packages are absent here. Warriors' Guild eligibility and defeating Bork also remain integration gaps. The five native checks do not represent the complete source prerequisites.

Quest completion alone does not provide repeatable services such as daily sand delivery, battlestaff upgrades, cannon use or ongoing barbarian training. Existing spell level and rune checks still apply to unlocked teleports.

Grish grants Zogre Flesh Eaters admission supplies only when its first step succeeds. The three cooked chompies and two three-dose super restores require five slots together; insufficient space leaves the inventory and stage unchanged for retry. The saved stage prevents repeating the grant through duplicate replies, relog, or returning after the supplies have been used or discarded. Completion awards only the listed XP and QP; it does not grant Relicym's balm or repeat the admission supplies.

Plague City awards a consumable magic scroll with a Read action. Reading has no quest-stage or Magic-level requirement in the source, so a legitimately obtained scroll teaches the spell even before quest completion. Casting still requires level 51 Magic and two water/two law runes. A second scroll read after learning becomes ashes. Edmond replaces a lost unread scroll after completion if none is held, equipped or banked; this does not repeat XP, QP or other rewards.

The learned teleport flag is saved independently of quest completion. New saves explicitly store false until the scroll is read. Legacy saves without the field retain the previous direct unlock only if Plague City was already complete, then persist an explicit true. Older incomplete characters remain locked; new completed characters keep their explicit false through relog until they read the scroll. This compatibility migration preserves access previously granted by the native implementation.

## Verified corrections and limits

The reference for this batch is the upstream quest snapshot at commit `88f3482b0f86f9d8e22bab6172950c664d512d33`. The following source paths are relative to `Server/src/main/content/region/kandarin/`.

- `ardougne/quest/plaguecity/PlagueCity.kt:109–111` grants magic scroll 1505. `PlagueCityListeners.kt:90–112` consumes it to set the saved teleport flag (or grants ashes if already learned); `dialogue/EdmondDialogue.kt:246–261` replaces lost unread scrolls. `Server/src/main/content/global/skill/magic/modern/ModernListeners.kt:75–86` checks the learned flag, then level 51 and runes when casting. The gas mask remains the native route's existing equipment grant.

- `quest/observatoryquest/ObservatoryProfessorDialogue.kt:365–376` grants 25 water runes and one uncut sapphire for Aquarius. Only that selected branch is implemented here.
- `quest/waterfall/WaterfallQuest.kt:89–107` grants two cut diamonds (1601), two gold bars and 40 mithril seeds. The pinned quest constructor and reward panel both award one QP. The native reward now follows that source value and retains 13,750 Attack/Strength XP each. The issue summary listed two QP. Previously awarded legacy points are preserved.
- `quest/tree/TreeGnomeVillage.kt:19–29` grants the gnome amulet and 11,450 Attack XP, with no gold bars.
- `witchhaven/quest/seaslug/SeaSlug.kt:155–166` grants one oyster pearls item (413) and 7,175 Fishing XP.
- `feldip/quest/zogreflesheaters/GrishDialogue.kt:89–94` grants three cooked chompies (2878) and two super restore(3) potions (3026) on acceptance only while the quest stage is zero, then advances to stage one. `ZogreFleshEaters.kt`'s finish method grants 1 QP and 2,000 Fletching, Ranged and Herblore XP each, without any completion items.
- `quest/whileguthixsleeps/WhileGuthixSleeps.kt:35–85` lists skill, quest and 270-QP requirements; lines 94–100 display 5,000 coins and four 100,000-XP awards. This class says it is unfinished and has its initialization annotation disabled. Its finish method draws rewards without actually paying coins or XP. The native 5,000-coin payout follows that displayed amount as a selected implementation choice; this incomplete source is not independent proof of the historical payout. The existing native lamp and item representations are retained.

The RuneHQ guide at `https://www.runehq.com/quest/while-guthix-sleeps` was directly retrieved on December 31, 2026. Its reward summary supports a randomly awarded metal fragment, 5,000 coins and four 100,000-XP awards. The page records initial publication on November 28, 2008 and an update on March 17, 2024; its current text includes later-game features. It is supporting evidence rather than an immutable 2008/2009 snapshot. It does not establish the metal probabilities or conclusively settle whether the XP threshold is strictly above 65; the native level-65 minimum remains pending stronger boundary evidence.

Focused server tests verify actual final-dialogue payouts and XP, full-pack failure and retry after relog, rejection of duplicate claims, all three random metal outcomes through an injected server selector, all four lamp claims and the native level-65 boundary, plus the 269/270-QP boundary and each of the five native prerequisite checks. Invalid replies and declining the reward do not invoke the selector. They seed quest stages to isolate reward behavior. The broader route test exercises the production random selector and checks exactly one fragment, while seeding 270 QP and prerequisite completions, teleporting beside each objective and reducing enemies to one HP; it verifies world-action routing and saved progression, not map traversal, original NPC parity or normal WGS reachability.

For issue #80, the existing routes define all 25 named packages through the shared framework, and this batch corrects the identified reward/prerequisite defects. This satisfies package delivery and the specifically checked reward figures. Full acceptance of “QP gates and rewards match 2009” remains unproven for the entire batch, especially WGS's incomplete reward source; this change alone does not justify certifying that broader claim. Missing global prerequisites, normal WGS reachability and full scene/NPC parity remain separate integration work.
