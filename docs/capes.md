# Capes of accomplishment in the native client

Reach level 99 and right-click the skill master. Select **Cape shop**, then click the highlighted row to buy a cape and matching hood together for 99,000 coins. Leave two slots free. **Esc** closes the shop. A master who also offers quests, supplies or Slayer assignments keeps those actions under **Talk-to**.

Wear the cape and select **Skillcape** on page three of **Emotes**. The matching skill rises from 99 to 100 for one minute. Activated perks share a one-minute cooldown during the session. The hood is optional. Skill boosts leave XP and earned mastery unchanged. A second level 99 automatically trims existing skill capes in your pack, equipment and bank. Future purchases include the trimmed variant.

Three passive effects apply while wearing the corresponding cape. Cooking prevents burning, Firemaking lights dark zones and Hitpoints doubles natural healing. The max cape grants all three.

## Master locations

The coordinates are starting tiles. Masters may wander nearby. Sloane, Brother Jered, the robe store owner, Martin Thwait and Duradel also meet players on the ground floor because some stairs and entrances remain unavailable. The table lists their ground-level positions.

| Skill | Master | Coordinates |
| --- | --- | --- |
| Attack | Ajjat | 2851, 3554 |
| Strength | Sloane | 2869, 3542 |
| Defence | Harlan | 3208, 3252 |
| Ranged | Armour salesman | 2671, 3434 |
| Prayer | Brother Jered | 3052, 3486 |
| Magic | Robe Store owner | 2597, 3087 |
| Runecrafting | Aubury | 3215, 3161 |
| Hitpoints | Surgeon General Tafani | 3377, 3276 |
| Agility | Cap'n Izzy No-Beard | 2807, 3191 |
| Herblore | Kaqemeex | 2925, 3485 |
| Thieving | Martin Thwait | 2905, 3535 |
| Crafting | Master Crafter | 2936, 3288 |
| Fletching | Hickton | 2821, 3442 |
| Slayer | Duradel | 2868, 2982 |
| Construction | Estate agent | 2639, 3291 or 2981, 3370 or 3240, 3474 or 2737, 3500 |
| Mining | Mining Guild dwarf | 3020, 3337 |
| Smithing | Thurgo | 2998, 3130 |
| Fishing | Master fisher | 2611, 3393 |
| Cooking | Head chef | 3143, 3447 |
| Firemaking | Ignatius Vulcan | 2721, 3432 |
| Woodcutting | Wilfred | 3028, 3437 |
| Farming | Martin the Master Gardener | 3077, 3257 |
| Hunter | Hunting expert | 2525, 2916 |
| Summoning | Pikkupstix | 2926, 3443 |

## Completion rewards

| Cape | Requirement | Master | Price with hood | Activated perk |
| --- | --- | --- | ---: | --- |
| Quest point | 270 quest points | Wise Old Man at 3088, 3255 | 99,000 | Restore up to 20 run energy |
| Diary | Complete all tasks in all diary regions | Twiggy O'Korn at 3099, 3225 | 99,000 | Restore up to 10 Prayer points |
| Max | Earn 99 in all 24 skills, totalling 2,376 | Max at 3252, 3421 | 2,376,000 | Boost all undrained skills to 100 |

The available quests award fewer than 270 points. The 270-point check works with existing progress and test saves. New accounts need further quest content to earn this cape.

## Native implementation

The server checks permanent XP, progress, proximity, pack space and payment before dispensing the pair. The native shop request uses opcode 122 with a two-byte NPC index. Purchases, equipment and animations use the existing shop, item and emote actions. The optional RT4 bridge does not expose this shop request.

The diary and max sets use native item IDs 61300–61303. Their emotes use the client's Explore and Freeze sequences. The client draws original inventory icons if the cache has no art. Wilfred, Twiggy and Max use native actor IDs 61304–61306. Locations for those actors, the special emotes, completion prices and perk effects are native design choices.

All cape emotes display an animated crest over the local player in both renderers, even without a cache. A compatible cache also enables skeletal playback in 3D. Level 100 appears in the skill panel while the boost lasts. The level total and saved highscores exclude the extra level.
