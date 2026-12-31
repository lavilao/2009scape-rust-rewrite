Heroes' Quest (#83)
==================

The authorized text-only reference is 2009Scape revision
88f3482b0f86f9d8e22bab6172950c664d512d33, inspected with git show.
No cache or music assets were fetched. The primary files are
Server/src/main/content/region/asgarnia/burthorpe/quest/heroesquest/{HeroesQuest,
AchiettiesDialogue,GerrantDialogue,StravenDialogueFile,KatrineDialogueFile,
GruborDialogue,TrobertDialogue,GarvDialogue,GripDialogue,GripBehavior,
AlfonseTheWaiterDialogue,CharlieTheCookDialogue,HeroesQuestListener}.kt.
Supporting files include WhiteWolfMountainListener.kt, HeroGuildListeners.kt,
OilFishingRodListener.kt, FinishedPotion.kt, FishingOption.kt, Fish.kt,
CookableItems.java and npc_spawns/npc_configs.json at that revision.

Original rules implemented
--------------------------

Achietties (796) requires 55 QP, Shield of Arrav, Lost City, Merlin's Crystal,
Dragon Slayer, 25 Herblore, 50 Mining, 53 Fishing and 53 Cooking. Quest stage
1..6 represents the gang task, while feather and lava eel can be acquired at
any point after starting. All three proof items must be in inventory together:
1583 fire feather, 2149 cooked lava eel, 1579 thieves' armband. Completion consumes
one of each and awards exactly one QP and the twelve source XP amounts once.
The amounts total **29,700**. The source reward screen's prose says 29,232 but
its executable rewards total 29,700, which is used here. Normal world XP rates
apply. Guild doors 2624/2625 allow admission after completion.

Ice Queen 795 drops ice gloves 1580 after the player mines rock slide 2634
with a pickaxe and Mining 50. Completed players can return and recover lost
ice gloves, including older completed saves with no route flags. Entrana firebird 6108 drops feather 1583; taking
it without equipped ice gloves deals the source nine damage. Entrana boarding
rejects carried or equipped weapons/armour, except ice gloves. Gerrant 558 gives
source blamish slime 1581; harralander potion (unf) 97 plus slime makes oil 1582
at Herblore 25 for 80 XP; oil plus fishing rod 307 makes oily rod 1585 and empty
vial 229. Replacement slime, oily rod crafting and eel fishing/cooking remain
available after completion. Fishing spot 800 consumes bait 313 and awards raw eel 2148 plus 60 XP
at Fishing 53; cooking at 53 gives eel 2149 and 30 XP, never burning, as source.
Harralander remains an earned external supply (existing H.A.M. loot/farming),
not a quest grant. A native H.A.M. trapdoor/return ladder at (3165,3251) restores access to that existing supply table. Rod/bait, vial of water, black armour and ranged supplies
are available through existing shops. Champions' Guild stairs reach Valaine.

Native adaptations and limits
-----------------------------

The existing Shield of Arrav implementation has no saved gang allegiance or
partner-item transfer progression. This quest therefore explicitly requires a
single player to do **both** original gang roles. Straven and Katrine provide
the original passwords. Grubor, Trobert's ID papers, the equipped black full
helm/platebody/platelegs check at Garv, reporting to Grip, miscellaneous key,
Alfonse and Charlie, hidden kitchen wall/side door, drinks cupboard lure,
ranged Grip defeat, key ring, treasure door and two-candlestick chest all remain
required. Either leader exchanges an actually stolen candlestick for the
armband; only an earned, lost armband is replaced freely, as in source.
No partner reward or candlestick is granted without performing the heist.

Dialogue compresses source conversation trees into native choices; IDs and
quest-affecting item checks are retained. The cavern ladder follows the ice
tunnels as one reversible passage instead of implementing every intermediate
ladder. Kitchen wall follows the garden passage as one movement. Boats,
Phoenix basement and Champions' Guild stairs have native interaction scenery
(61504..61509) where the native world otherwise lacks navigation. Taverley
ladder reaches the existing eastern dungeon route. These are travel links,
not supply or completion grants. Grip's cupboard lure is a persistent flag
instead of a timed NPC walk, enabling the same solo player to switch roles;
Grip uses normal combat with a ranged weapon requirement. Fishing is one
successful catch per click rather than a repeating probabilistic fishing pulse.
Native collision does not provide per-player sealed rooms; the handlers check
saved prerequisites even when a test/open terrain permits walking around walls.
The journal shows all independent tasks and inventory proofs, plus the current
heist objective. It does not serialize every auxiliary heist flag to the client.

New saved auxiliary state defaults safely and is copied on save/relogin.
Legacy condensed quest stages restart at zero; legacy completed quests stay
completed, preserving rewards and guild access without paying again.

Validation
----------

Dedicated tests use public talk, dialogue, object, item-on-item, shops,
pickpocket, equipment, normal combat and ground-pickup paths. Account
qualifications/coins/skills are fixtures; no test sets quest 21's final stage.
They cover three independent tasks, prerequisite failure, wrong password,
wrong disguise, ranged requirement, full-pack rollback, disconnect/resume,
original XP/QP once, legacy migration and guild admission.

Review additionally checks Grip's actual ranged style at attack selection and
again on each swing, covering autocast or equipment changes after a click.
The Ice Queen walkthrough buys and eats ordinary food through world actions so
random combat damage does not make an unarmed fixture die intermittently.
