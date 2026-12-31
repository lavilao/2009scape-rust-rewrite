# Achievement diaries

Open **Quests → Diaries** in the native client after Tutorial Island. **Prev** and **Next** switch regions. Each region has two tasks per tier. Tasks can be completed in any order. Claim **Easy**, **Medium**, **Hard**, then **Elite** within each region. A completed tier marked **Locked** is waiting for an earlier claim.

For a first reward, stay near Lumbridge Castle. Carry a tinderbox, regular logs and bones. **Light** the logs and **Bury** the bones. Select **Claim** on Lumbridge Easy with two inventory spaces free. You receive an Explorer's ring 1, a 500 XP lamp and 100 Cooking XP at the standard rate. Equip the ring and **Rub** the lamp to choose a skill. You can log out between tasks or before using the lamp.

## Tasks

For fires, burials, cooking, carving, alchemy and Superheat, stand on the ground floor within the local area below. The range applies on both axes. Use `::pos` to check your coordinates. A walk counts when a step takes you within eight tiles of the listed landmark. After a ferry, disembark and take a step on shore. Travel tasks use the named transport destination. Teleport tasks require the spell. Previously finished quests count automatically.

| Region | Local centre and range | Easy | Medium | Hard | Elite |
| --- | --- | --- | --- | --- | --- |
| Lumbridge | 3222, 3218 ±45 | Light logs and bury bones | Cook food and finish Cook's Assistant | Teleport to Lumbridge and carve an oak shortbow | Cast High Alchemy and finish Rune Mysteries |
| Karamja | 2855, 3120 ±125 | Travel to Karamja and walk by Musa Point dock | Travel to Brimhaven and cook food | Cast Superheat and finish Pirate's Treasure | Cast High Alchemy and walk to Shilo Village |
| Fremennik | 2658, 3680 ±82 | Walk to Rellekka docks and light logs | Cook food and carve a longbow | Carve an oak longbow and cast Superheat | Cast High Alchemy and walk to the lighthouse |
| Varrock | 3213, 3424 ±70 | Walk to the fountain and the Exchange | Finish Romeo & Juliet and cast Low Alchemy | Teleport to Varrock and finish Demon Slayer | Cast High Alchemy and finish Shield of Arrav |
| Falador | 2965, 3378 ±58 | Walk to the park and bury bones | Finish Doric's Quest and carve a wooden stock | Teleport to Falador and finish The Knight's Sword | Cast Superheat and finish Black Knights' Fortress |
| Seers' Village | 2724, 3488 ±50 | Walk to the bank and carve arrow shafts | Carve a shortbow and light logs | Teleport to Camelot and carve an oak stock | Cast High Alchemy and travel to Catherby |

## Rewards

Head-start XP is granted immediately on claiming a tier. The base amounts are 100, 500, 1,000 and 2,500 XP respectively. Lamps grant additional XP in one eligible skill. Choosing a skill below the minimum keeps the lamp. Both awards use the world's XP rate.

| Region | Head-start skill | Gear for Easy, Medium and Hard | Lamp XP for Easy, Medium and Hard | Minimum skill levels |
| --- | --- | --- | --- | --- |
| Lumbridge | Cooking | Explorer's ring 1–3 | 500 / 1,000 / 1,500 | 1 / 30 / 35 |
| Karamja | Fishing | Karamja gloves 1–3 | 1,000 / 5,000 / 10,000 | 30 / 40 / 50 |
| Fremennik | Agility | Fremennik sea boots 1–3 | 5,000 / 10,000 / 15,000 | 30 / 40 / 50 |
| Varrock | Magic | Varrock armour 1–3 | 1,000 / 5,000 / 10,000 | 30 / 40 / 50 |
| Falador | Mining | Falador shield 1–3 | 1,000 / 5,000 / 10,000 | 30 / 40 / 50 |
| Seers' Village | Fletching | Seer's headband / none / Enhanced excalibur | 1,000 / 5,000 / 10,000 | 30 / 40 / 50 |

All Elite tiers award a 10,000 XP mysterious lamp requiring level 30. Leave one space for the lamp and a second space if gear is listed. Earlier gear stays with you. Claims are permanent even if you lose the reward. Finishing all 48 tasks qualifies you for the [diary cape](capes.md).

## Native implementation

The six task lists, local boundaries, Elite rewards and head-start XP are original choices for the Rust world. Gear uses the item definitions and ordinary equipment actions. The native diary does not add special item powers or an RT4 interface.

The server sends journal snapshots on login and after progress or claims (opcode 125). The client sends only a tier ID (opcode 124). The server checks task progress, previous claims and pack space before granting anything. The save stores task and claimed tier IDs under `diaries`. Existing saves default to empty sets and retain quest credit.
