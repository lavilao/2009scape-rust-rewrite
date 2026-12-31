# Magic in the native client

Open the Magic tab and use the arrows to change pages. Hover over a spell to see its base rune cost. An equipped elemental staff can cover its matching runes. The server checks the active book, level and supplies on every cast.

- **Combat** — Select a spell and attack an NPC. Damage spells repeat until combat ends or you select **Autocast off**. Standard curses and binds stop after one cast. Running out of runes stops the attack.
- **Items** — Select a spell such as High Alchemy, then click an item in the backpack. Right-click to cancel. The client sends the slot and expected item ID so a moved item cannot turn a different item into coins.
- **Orbs** — Stand beside the matching obelisk with an unpowered orb, three cosmic runes and 30 elemental runes. Click the obelisk or select the corresponding spell.
- **Travel** — Click a destination. Tutorial Island, teleblock and deep Wilderness restrictions are checked before any runes are taken.

| Standard destination | Magic | Runes | Quest |
| --- | ---: | --- | --- |
| Varrock | 25 | 1 law, 3 air, 1 fire | |
| Lumbridge | 31 | 1 law, 3 air, 1 earth | |
| Falador | 37 | 1 law, 3 air, 1 water | |
| Camelot | 45 | 1 law, 5 air | |
| Ardougne | 51 | 2 law, 2 water | Plague City |
| Watchtower | 58 | 2 law, 2 earth | Watchtower |

Chat commands use the same checks. For example, `::spell Varrock` travels, `::spell Fire Wave` selects autocast, and `::spell High Alchemy 3` targets the third backpack slot. High Alchemy requires level 55, five fire runes and one nature rune. It turns a single eligible item into its configured high-alchemy value in coins.

## Switching books

Pray at the ancient altar at (3233, 9315) with 50 Magic and Desert Treasure complete, or the astral altar at (2157, 3863) with 65 Magic and Lunar Diplomacy complete. The ancient altar drains prayer. Praying at the active book's altar returns to Standard. The book persists across logins.

The native catalogue contains 44 Standard, 24 Ancient and 17 Lunar spells. Combat uses a single NPC target, including Ancient bursts and barrages. Lunar covers individual teleports and utility spells. Group and player-targeted spells are outside this catalogue. As with [travel](travel.md), quests missing from the journal require an existing completion flag in the save. Tests set these stages explicitly.
