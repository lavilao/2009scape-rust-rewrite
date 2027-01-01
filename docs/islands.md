# Island and borderland adventures

These twelve routes award 21 quest points in total, including three for Regicide. The table shows base XP before the world's multiplier. Talk to the named character at the starting tile and follow the next objective in chat. Stand next to scenery to inspect it. After a wrong answer, talk to the character again.

| Quest | Start | Entry requirements | QP | Completion rewards |
| --- | --- | --- | --- | --- |
| [Jungle Potion](quests/jungle-potion.md) | Trufitus at 2808, 3086 | Druidic Ritual and 3 Herblore to clean herbs | 1 | 775 Herblore XP |
| Tribal Totem | Kangai Mau at 2787, 3184 | 21 Thieving | 1 | 1,775 Thieving XP and five cooked swordfish |
| Nature Spirit | Drezel at 3439, 3486 | Priest in Peril | 2 | 3,000 Crafting XP, 2,000 Hitpoints XP, 2,000 Defence XP and access to the southern swamp quests |
| Creature of Fenkenstrain | Town crier at 3495, 3495 | Nature Spirit, 20 Crafting, 25 Thieving | 2 | 1,000 Thieving XP |
| Haunted Mine | Zealot at 3442, 3238 | Nature Spirit, 15 Agility, 35 Crafting | 2 | 22,000 Strength XP and a salve amulet |
| Lair of Tarn Razorlor | Odovacar at 3451, 3230 | Haunted Mine, 40 Slayer | 0 | 5,000 Slayer XP and an enchanted salve amulet. You keep the original. |
| The Fremennik Trials | Brundt at 2658, 3673 | None | 3 | 2,812.4 XP each in Strength, Defence, Attack, Hitpoints, Fishing, Thieving, Agility, Crafting, Fletching and Woodcutting, and Fremennik membership in the story |
| Horror from the Deep | Larrissa at 2509, 3635 | 35 Agility | 2 | 4,662 XP each in Ranged, Magic and Strength, and one damaged prayer book dedicated to Saradomin, Zamorak or Guthix |
| Cold War | Larry at 2594, 3269 | 30 Agility, 30 Crafting, 34 Construction, 10 Hunter, 15 Thieving | 1 | Clockwork penguin suit |
| Regicide | King Lathas at 2577, 3298 | Biohazard, 56 Agility | 3 | 13,750 Agility XP, 15,000 coins and the Port Tyras charter route |
| Roving Elves | Islwyn at 2214, 3156 | Regicide and Waterfall Quest | 1 | 10,000 Strength XP and a new crystal bow or shield |
| Monkey Madness | King Narnode Shareen at 2465, 3496 | The Grand Tree and Tree Gnome Village | 3 | Permission to wield a dragon scimitar. Obtain the weapon separately. |

## Route notes

- **Karamja**. Bring each clean herb to Trufitus before collecting the next. For Tribal Totem, use the [Brimhaven ferry](travel.md) to reach Ardougne. Read the guide book, relabel the depot crate, request delivery and teleport with Cromperty. Solve the combination lock and investigate the trapped stairs. Return the totem to Kangai Mau. See the [source ledger](quests/tribal-totem.md).
- **Morytania**. After Priest in Peril, cross at 3403, 3487. Follow Filliman's diary, then defeat the three marked ghasts in order. Nature Spirit opens the Mort Myre trail at 3427, 3482. The castle investigation leads from the library to the graves and back to the lightning conductor. At the mine, note the two turns in the track diagram. Defeat Treus Dayth and collect the shard before seeking Tarn. Read his diary after defeating both forms.
- **Fremennik coast**. Earn seven votes in order. Borrow the axe and carve a lyre for Olaf. Bring the unstrung lyre and Lalli's fleece to the sea altar. Take the enchanted lyre to Olaf and the low-alcohol keg to Manni. Hunt the Draugen, trade for a flower, solve Swensen's route, face Koschei and answer Peer. At the lighthouse, read the manual before lighting the beacon and fighting both dagannoths. For Cold War, remember the sentry's signal and follow the agents from the zoo to the farm and back north.
- **Tirannwn**. Investigate the western pass, take the trail at 2435, 3314 and follow the tracker. Bring the distilling notes to the chemist in Rimmington. Distract the camp guard before using the catapult. After Regicide, Eluned sends you to Glarial's tomb for a seed. Return it to her for enchantment before planting it at the waterfall.
- **Monkey Madness**. Visit the Karamja shipyard and return to Narnode. Solve Daero's panel and speak to Waydar. Use the glider at 2478, 3482, speak to Lumdo on Crash Island and board the boat at 2897, 2720. Escape prison and find Garkor. Take the dentures to Zooknock and bring the enchanted bar and mould to the temple. Return the child's talisman to Zooknock. After meeting the monkey king, take the boat back at 2800, 2707 and the glider at 2893, 2724. Rescue the monkey from Ardougne Zoo, return to the king, and use the squad sigil at the rally point. Defeat the demon and report to Garkor and Narnode.

Leave two pack spaces for quest supplies. If you lose a required hand-in, revisit its source. Retrieve banked or equipped items first. Jungle Potion uses the original herb stages and pothole cavern access; see its source ledger. The other native routes use original dialogue and condensed ground-level objectives for tunnels, towers, cages and remote interiors. Several story props, including the sickle, ring, monkey amulet and greegree, are tracked by stage. Disguises and prison scenes use dialogue and inspection steps. The jungle demon and the other marked fights use the standard combat system.

## Reward verification

Nature Spirit follows the XP calls in NatureSpiritQuest.kt at 2009Scape revision 88f3482b0f86f9d8e22bab6172950c664d512d33. Issue #81 lists 3,000 Defence XP. The script assigns 3,000 to Crafting and 2,000 each to Defence and Hitpoints. HauntedMine.kt, TarnNPC.kt and RovingElves.java supply the other verified XP amounts. The native route grants Tarn's Slayer XP at the final hand-in, after the fight and diary. Completed saves retain their previous rewards.

FremennikTrials.kt and HorrorFromTheDeep.kt at the same revision supply the coast quest rewards. The Trials' fractional base XP is preserved until the world multiplier has been applied. The server then rounds the result to its saved integer XP representation. For example, a 2× world awards 5,625 XP in each of the ten skills. The journal displays the unmultiplied 2,812.4 amount.
