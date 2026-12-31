# Activities and seasonal visitors

Talk to these characters in the native world. After Tutorial Island, each activity works independently. The server saves your badges, assignments, weekly sightings, points, signatures and reward claims with your character.

| Activity | Where to start | What you earn |
| --- | --- | --- |
| Champion's Challenge | Larxus at the Champions' Guild, 3191, 3356 | A scroll for a qualifier, 128–592 base XP each in Hitpoints and Slayer per champion, then a wearable champion's cape |
| Penguin Hide and Seek | Penguin spotter at Ardougne Zoo, 2592, 3270 | Up to 10 points a week, or 15 after Cold War |
| Shooting Star | Star sprite at the Lumbridge mine, 3229, 3201 | Mining XP and stardust to exchange for coins, runes and noted gold ore |
| Jobs | Job steward in Lumbridge, 3224, 3227 | 5,000 coins for 20 logs, 5,500 for 22 raw shrimps, or 2,500 for ten grain |
| Barcrawl | Barbarian Outpost guard, 2544, 3568 | A card to collect signatures and permanent passage through the guard |
| Holidays | Seasonal visitor at Lumbridge Castle, 3224, 3216 | One wearable gift per event season |

## Champion's Challenge

Defeat an earth warrior, ghoul, giant, goblin, hobgoblin, imp, jogre, lesser demon, skeleton or zombie for a 1 in 5,000 chance of a matching challenge scroll. Larxus also offers a qualifying fight for a guaranteed invitation if you have no usable scroll in your pack. Keep the scroll with you through the champion fight. Each win retires that invitation. Speak to Larxus for your cape after the tenth banner.

Fights use the same personal encounters as [Treasure Trails](treasure-trails.md). Stay within 12 tiles and finish in 200 ticks. You keep the invitation if the opponent leaves. The ten champions use standard combat with different health totals. Win a qualifier to guarantee an invitation. Champion XP follows the individual revision 530 reward rates. The supplied item table has scrolls but lacks the cape, so the native cape uses item 62490.

## Penguin reports

Ask the spotter for a lead, then click the disguised penguin. Each of the ten stationary spies counts once per character until Wednesday at 00:00 UTC. The five more distant spies give an extra point after [Cold War](islands.md). Spend up to 50 saved points with the spotter. Exchange your balance for 6,500 coins per point or spend it on any skill. Choose a category, then a skill. Each point pays 25 times the chosen skill level in base XP. Leaving the picker keeps your points. Unspent points carry over.

## Mining the star

A new star lands every two hours, starting at midnight UTC. The sites rotate between Lumbridge at 3230, 3201, southeast Varrock at 3285, 3368 and the Asgarnian mine at 2974, 3243. The sprite and old craters identify the active location. Bring a pickaxe and level 10 Mining. Each click can yield one stardust and 14 base Mining XP every four ticks. The star holds 400 dust shared by the world. The personal limit of 200 includes banked dust.

Exchange dust from your pack once per UTC day. A full 200 pays 50,000 coins, 152 cosmic runes, 52 astral runes and 20 noted gold ores. Smaller exchanges scale down and round each amount up. Leave room for all four stacks. Restarting the world replenishes the current star. The daily claim stays on your save.

## Jobs and barcrawl

Choose one job, gather the goods and talk to the steward again to deliver or cancel it. Any matching goods in your pack count. Pick grain at the mill field near 3215, 3236. The steward requests fixed quantities and pays 250 coins per unit on delivery.

For the barcrawl, take your card and 212 coins, plus travel fares. Check your card for a missing pub and its price. Talk to each pub’s named attendant in any order. A repeat visit costs nothing. The guard can replace a lost card without erasing signatures. Return the signed card to the guard, then talk again to enter.

| Pub | Attendant tile | Coins |
| --- | --- | --- |
| Blue Moon Inn | 3226, 3398 | 50 |
| Blurberry's Bar | 2480, 3490 | 10 |
| Jolly Boar Inn | 3277, 3487 | 10 |
| Rising Sun Inn | 2955, 3367 | 70 |
| Rusty Anchor Inn | 3045, 3255 | 8 |
| Karamja Spirits Bar | 2926, 3144 | 7 |
| Dead Man's Chest | 2794, 3155 | 15 |
| Flying Horse Inn | 2573, 3319 | 12 |
| Dragon Inn | 2554, 3079 | 12 |
| Forester's Arms | 2690, 3492 | 18 |

## Seasonal visitors

The native calendar keeps one guest available year-round, using UTC. Santa gives a reindeer hat from November through February, the Easter Bunny offers bunny ears from March through June, and the Grim Reaper gives a hood from July through October. The same Christmas season spans New Year's Day. Speak to the visitor and accept the gift with a free pack slot. These are direct gift events with the wearable items from the supplied definitions.

## Reference checks

The numeric rewards were checked against the 2009Scape GitLab project at revision `88f3482b0f86f9d8e22bab6172950c664d512d33`. Under `Server/src/main/content/global/activity` the relevant files are the ten handlers in `cchallenge/npc`, `penguinhns/LarryHandler.kt`, `shootingstar/StarSpriteDialogue.kt` and `jobs/JobManager.kt`. Character movement, star schedule, qualifier fights and seasonal gifts follow the native rules described above.
