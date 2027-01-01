# Misthalin adventures

Talk to the first character in each row and choose **Start**. Follow the next location in chat. Use **::pos** to check your tile. Stand next to scenery to inspect it. After an incorrect answer, speak to the character again. Bring supplies in your pack and leave room for the rewards.

Gertrude's Cat, Lost City and Priest in Peril use dedicated source quest stages. The other routes remain condensed. The table shows base XP before the world's multiplier.

| Quest | Start | Entry requirements and supplies | QP | Completion rewards |
| --- | --- | --- | --- | --- |
| Gertrude's Cat | Gertrude, 3150, 3413 | 100 coins, a bucket of milk, raw sardine and doogle leaves | 1 | Kitten, chocolate cake, stew and 1,525 Cooking XP |
| Lost City | Warrior, 3148, 3205 | 31 Crafting to carve the staff, 36 Woodcutting to cut its branch | 3 | Access to Zanaris. The staff is crafted during the quest |
| Priest in Peril | King Roald, 3222, 3473 | Defeat the guardian and monks; golden/iron key exchange, empty bucket, well water/blessing; 50 unnoted rune or pure essence in partial deliveries | 1 | Wolfbane, 1,406 Prayer XP and passage to Canifis |
| The Digsite | Examiner, 3362, 3344 | 10 Agility, 10 Herblore and 25 Thieving | 2 | Two gold bars, 15,300 Mining XP and 2,000 Herblore XP |
| The Lost Tribe | Sigmund, 3210, 3220 | Rune Mysteries, Goblin Diplomacy, 13 Agility, 13 Thieving and 17 Mining | 1 | Ring of life, 3,000 Mining XP and the treaty with the cave goblins |
| Tears of Guthix | Juna, 3251, 9518 | 43 QP, 49 Firemaking, 20 Crafting and 20 Mining | 1 | Stone bowl and 1,000 Crafting XP. Revisit Juna for 1,000 XP in the skill with the least XP once per week. |
| Family Crest | Dimintheis, 3280, 3403 | 40 Mining, 40 Smithing, 40 Crafting, 59 Magic and cooked shrimps | 1 | Family gauntlets |
| A Soul's Bane | Launa, 3309, 3452 | Combat supplies | 1 | 500 Hitpoints XP, 500 Defence XP and 500 coins |
| What Lies Below | Rat Burgiss, 3267, 3334 | Rune Mysteries, 35 Runecrafting and 15 chaos runes | 1 | Beacon ring, 8,000 Runecrafting XP and 2,000 Defence XP |
| Garden of Tranquility | Queen Ellamaria, 3228, 3478 | 25 Farming | 2 | Activated ring of Charos, compost potion, fruit tree and herb seeds, and 5,000 Farming XP |
| Rag and Bone Man | Odd Old Man, 3361, 3505 | Combat supplies, vinegar, pots, logs, tinderbox and passage to Karamja | 2 | 500 Prayer XP and 500 Cooking XP |
| A Tail of Two Cats | Unferth, 2916, 3558 | Gertrude's Cat and Icthlarin's Little Helper | 2 | Two antique lamps and an enchanted catspeak amulet |

## First route

Ask Gertrude to help find Fluffs, then pay Shilop or Wilough 100 coins in Varrock market. Squeeze under the lumber yard fence and climb upstairs to Fluffs. Offer milk through her dialogue, then a seasoned sardine: use doogle leaves from the bush behind Gertrude's house on a raw sardine. Search the downstairs crates until you hear mewing, then search again to recover the kitten. Reunite it with Fluffs through her dialogue and return to Gertrude. A lost kitten can be recovered from the crates; withdraw a banked kitten first. See [source coverage](quests/gertrudes-cat.md).

## Native content

The supplied files contain actor locations and item data. Gertrude's Cat, Lost City, Priest in Peril and Rag and Bone Man have dedicated source state machines. Fluffs is upstairs in the lumber yard, and the dramen tree is in Entrana Dungeon at 2861,9734. The remaining quests retain condensed objectives and routes, including surface rift encounters. Narrative props such as the brooch and crest pieces are recorded as stages, so they cannot be lost. Supplies listed above are removed at their respective hand-ins. Rag and Bone Man tracks and prepares the initial eight specimens independently, using owner-only normal monster drops and a saved personal boiler. See [source coverage and limits](quests/rag-and-bone-man.md). Optional follow-up collections remain unsupported.

## Actor definitions

The native routes use revision 530 NPC definitions for Gertrude, Shamus, the
Lost City tree spirit, King Roald, the Digsite examiner, Mistag, Dimintheis,
Caleb, Avan, Johnathon, Chronozon, Launa, Queen Ellamaria, the Odd Old Man
and Unferth. These IDs were checked against npc_configs.json and the quest
dialogue handlers in 2009Scape commit
88f3482b0f86f9d8e22bab6172950c664d512d33. Their original models can now
be resolved by the installed cache. The condensed locations and objectives
remain in use for quests without dedicated source state machines.

Priest in Peril preserves stages 0/10–18/100 and the guardian, monument, prison, coffin and Salve purification sequence. Native object clicks offer the exact required item from your pack; Drezel is on temple plane 2 and later at the underground monument. See the [playable route and source adaptations](quests/priest-in-peril.md).
