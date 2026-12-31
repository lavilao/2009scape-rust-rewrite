# Asgarnia adventures

These five native routes award eight quest points. The journal identifies the next objective. Two free inventory slots are needed for the Troll Stronghold lamps. The condensed routes still require the original revision 530 stages, maps and interactions before issue #83 can be closed.

| Quest | Start | Prerequisite | Reward |
| --- | --- | --- | --- |
| Death Plateau | Denulth at 2898, 3528 | None | 1 QP, 3,000 Attack XP and steel claws |
| Heroes' Quest | Achietties at 2898, 3510 | 55 QP, Shield of Arrav, Lost City, Merlin's Crystal, Dragon Slayer, 25 Herblore, 50 Mining, 53 Fishing and 53 Cooking | 1 QP and 29,700 XP across twelve skills |
| Recruitment Drive | Sir Tiffy Cashien at 2997, 3373 | Original prerequisite quests remain incomplete | 1 QP, 1,000 XP each in Prayer, Herblore and Agility, and an Initiate sallet |
| Troll Stronghold | Denulth at 2898, 3528 | Death Plateau and 15 Agility | 1 QP, two mysterious lamps and the native Trollheim pass unlock |
| Witch's House | Boy at 2929, 3456 | None | 4 QP and 6,325 Hitpoints XP |

## Route notes

- **Death Plateau**. Examine the guard's IOU, ask the archer about the stones and open the armoury. Take Dunstan's advice and scout the route past Tenzing's cairn.
- **Heroes' Quest**. Collect the broken shield from the guild chest and a clean harralander leaf from the drying rack. Polish the shield at the mortar and return it to Achietties. Look for its crest on three objects. Remember the order of the symbols.
- **Recruitment Drive**. Compare the duty roster with the evidence on the gauntlet. Identify the infiltrator, read the dispatch and work out the meeting time.
- **Troll Stronghold**. Search the abandoned pack. Defeat Dad in the ring, scout the lookout and defeat the general. Unlock Godric's cell and then Eadgar's. Report to Dunstan to open the pass.
- **Witch's House**. Search under the flowerpot and read the diary. Follow the mouse to the garden. After finding the key in the fountain, defeat all four forms of the experiment in order and search the shed.

These condensed routes do not reproduce the original quest stages. The armoury, stronghold cells and house use ground-level interactions. The map, keys and ball are tracked by quest stage. The shield and herb use inventory items. Special scenes and each form of the experiment have separate targets. Troll Stronghold ends with Dunstan at 2919, 3576.

## Reward verification

The numeric rewards follow HeroesQuest.kt and RecruitmentDrive.kt at 2009Scape revision 88f3482b0f86f9d8e22bab6172950c664d512d33. Heroes' Quest grants 3,075 XP each in Attack, Defence, Strength and Hitpoints, 2,075 Ranged, 2,725 Fishing, 2,825 Cooking, 1,575 each in Woodcutting and Firemaking, 2,725 Smithing, 2,575 Mining and 1,325 Herblore. The world XP multiplier applies at completion. Completed saves retain their previous rewards.

Death Plateau now directs the player to Dunstan, NPC 1082 at 2919, 3576, matching the upstream spawn configuration. DeathPlateau.kt awards steel claws, RecruitmentDrive.kt awards only the Initiate sallet and TrollStronghold.kt awards two mysterious lamps. Each lamp grants 10,000 XP in a chosen skill of at least level 30. Tests cover inventory rollback, level requirements, individual consumption, persistence across login and prevention of duplicate rewards. Historical issue descriptions contain some different rewards. The implementation follows the source reward calls.
