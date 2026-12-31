# Treasure Trails and random events

Select **Read** on each clue to make it active. Use **Dig** on a spade at the exact destination. Check coordinates with ::pos. Redbeard Frank supplies a spade during Pirate's Treasure. Obli's General Store also stocks spades.

| Tier | Sources | Equipment | Casket |
| --- | --- | --- | --- |
| Easy | Men, goblins, pickpocketing H.A.M. members | Spade, studded body, bronze platelegs, staff | 2714 |
| Medium | Guards, hill giants | Spade, brown apron, leather boots, leather gloves | 2717 |
| Hard | Hellhounds, lesser demons, abyssal demons | Spade, combat gear | 2720 |

Buy a studded body and bronze platelegs from Horvik in Varrock and a normal staff from Zaff's Staff Shop. The original studded body requires level 20 Defence and Ranged. Thessalia in Varrock sells all three medium emote items.

## Routes

The native catalog combines original clue steps into one fixed route per tier.

| Tier | Scroll | Step |
| --- | --- | --- |
| Easy | 2679 | Blow a raspberry at the monkey cage in Ardougne Zoo, wearing a studded body, bronze platelegs and a normal staff with no orb. The original area spans (2597,3274) to (2609,3284). Talk to Uri. |
| Easy | 2745 | The map marks the Wizards' Tower island. Dig at (3110,3152) for the easy casket. |
| Medium | 3616 | **AHA JAR** identifies Jaraah in the Duel Arena hospital, near (3362,3276). |
| Medium | 2687 | Cheer in the Edgeville general store, wearing a brown apron, leather boots and leather gloves. After Uri appears, dance before speaking to him. The original area spans (3076,3507) to (3084,3513). |
| Medium | 2813 | **00 degrees 20 minutes south, 23 degrees 15 minutes east**. Dig at (3184,3150) for the medium casket. |
| Hard | 2835 | **03 degrees 45 minutes south, 22 degrees 45 minutes east**. Dig at (3168,3041), defeat the Saradomin wizard, then dig again. |
| Hard | 2795 | Solve the sliding puzzle for the next coordinate clue. |
| Hard | 3530 | **12 degrees 48 minutes north, 20 degrees 20 minutes east**. Dig at (3091,3571), defeat the Zamorak wizard, then dig again for the hard casket. |

Select gestures in the Emotes tab. Uri checks the complete outfit, clue, location and any second gesture. Other players cannot claim your encounter. Wizard victories apply to the clue that spawned the wizard and survive logout.

The numbered puzzle has **123 / 456 / 78_** as its goal. Select a tile adjacent to the blank to slide it. Choose **Put away** to resume later. Every move is saved.

Select **Open** on a casket. Native rewards give 250–500, 750–1,500 or 2,000–4,000 coins for easy, medium or hard clues, together with one cosmetic or equipment prize. If the pack cannot hold every reward, the entire exchange is rolled back and the casket remains available.

## Visitors while gathering

Woodcutting, mining and fishing advance a timer while you work within reach of the resource. After 300–600 active ticks, equivalent to 3–6 minutes, a visitor interrupts the action. Only the triggering player can claim a reward or fight the visitor.

- Pick the snack the Sandwich lady requests. A wrong choice lets you retry.
- Accept the Genie's lamp, then **Rub** it to choose a skill.
- The Drunken Dwarf brings beer and a kebab. The Mysterious Old Man offers coins.
- Fight the Evil Chicken for raw chicken or leave the area.

Visitors leave after 200 online ticks or when you move more than 12 tiles away. Idle time, travel and offline time do not advance the gathering timer. A full pack lets you retry before the visitor leaves.

The save keeps the timer, visitor and hitpoints, current clue, second emote, puzzle layout, defeated wizard's clue and completion counts. Previous native saves upgrade their old scroll and casket IDs once while preserving amounts, banked rewards, familiar cargo and progress. An old Uri encounter at a custom Lumbridge landmark is cleared so the original emote can summon him at its correct destination.

## Sources and native presentation

Coordinate text, destinations, emote text, equipment, areas, map destination, Uri quote, wizard IDs and casket IDs follow 2009scape commit 88f3482b0f86f9d8e22bab6172950c664d512d33.

- Server/src/main/content/global/activity/ttrail/EmoteCluePlugin.kt
- Server/src/main/content/global/activity/ttrail/CoordinateCluePlugin.kt
- Server/src/main/content/global/activity/ttrail/MapCluePlugin.kt
- Server/src/main/content/global/activity/ttrail/ClueLevel.java
- Server/src/main/content/global/activity/ttrail/UriNPC.java
- Server/src/main/content/region/desert/alkharid/dialogue/JaraahDialogue.kt

That revision does not register anagram clues. **AHA JAR** and item 3616 are cross-checked against RuneLite's AnagramClue.java and gameval/ItemID.java, retrieved on December 31, 2026. The same anagram and NPC appear in RuneLite release runelite-parent-1.6.0. The 2009scape source and supplied spawn data establish Jaraah's 2009 NPC ID 962 and location.

The native client displays a text description of the original map destination and a numbered 3×3 puzzle. The original graphical map and picture puzzle interfaces are not reproduced. Routes, drop rates, wizard combat statistics and reward tables are curated native content. Coordinate steps can be solved directly with a spade without the original navigation instruments. The catalog covers anagram, map, coordinate, emote, puzzle and hostile dig steps and does not include every original scroll.

## Verification

Focused tests cover the easy, medium and hard routes, incorrect equipment and
locations, both Uri emotes, puzzle persistence, encounter ownership, reward
rollback, save migration and visitor timing. The TCP test starts a saved player
at Ardougne Zoo with the required equipment, dismisses the restored Sandwich
lady, completes the easy emote, returns home through the public command and
walks to the map destination before opening the casket. It uses the cache-free
world and does not verify traversal against original terrain.
