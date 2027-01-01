# Curse of Zaros (native miniquest 26)

Baseline: 2009Scape commit 88f3482b0f86f9d8e22bab6172950c664d512d33.
Relevant source text was inspected using git show from the supplied
/tmp/rs530-source-golem repository. No music/audio assets were fetched.

## Source ledger

Paths are relative to that pinned revision.

| Source | Behavior retained |
| --- | --- |
| Server/src/main/content/region/desert/quest/curseofzaros/CurseOfZaros.kt | Persistent path number and six independent spoke flags. No XP, QP or final reward dialogue. Shared no-ghostspeak and wrong-path responses. |
| Same directory, MysteriousGhostValdezDialogue.kt | NPC 2381; equipped ghostspeak amulet 552 or 4250. Story acceptance sets Valdez flag, assigns random path 1–3 and gives robe top 6107. Subsequent visits retain path and offer directions or replacement. |
| MysteriousGhostRennardDialogue.kt | NPC = 2381 + path; gloves 6110. Rennard stole the staff and hired Kharrim to find a buyer. |
| MysteriousGhostKharrimDialogue.kt | NPC = 2387 + path; boots 6106. Kharrim sold the staff to Zamorak and names Lennissa as Saradomin's spy. |
| MysteriousGhostLennissaDialogue.kt | NPC = 2390 + path; robe bottom 6108. Lennissa passed intelligence to Dhalak instead of Saradomin. |
| MysteriousGhostDhalakDialogue.kt | NPC = 2384 + path; hood 6109. Dhalak concealed the staff's power to aid the rebellion. |
| MysteriousGhostViggoraDialogue.kt | NPC = 2393 + path; cloak 6111. Identifies Zaros; the curse is not lifted. |
| All six dialogue files | Story / goodbye choice; individual first-time reward. Replacement checks inventory and equipment only; banked clothing deliberately does not block replacement. Later witnesses check path, not previous spoke flags: the native route preserves independent flags and permits out-of-order stories after Valdez. |
| Server/data/configs/npc_spawns.json | All sixteen ghost coordinates and planes below; Abbot Langley 801 at (3058,3485,0). |
| Server/src/main/content/region/desert/quest/deserttreasure/DiamondOfShadowListeners.kt | Ring 4657 controls source visibility varbit. Equip hook requires DT shadow substage >=3 and main stage >=9, or main stage >=10. See native prerequisite limitation below. |
| Server/src/main/content/region/misthalin/monastery/handlers/MonasteryPlugin.java and dialogue/AbbotLangleyDialogue.java | Upstairs requires saved membership; join with static 31 Prayer. Native Abbot menu implements joining and persists membership. Source ladder at (3057,3483,0). |
| Server/src/main/content/region/misthalin/edgeville/handlers/EdgevilleNodePlugin.java | Edgeville dungeon access. Native route reuses existing Family Crest entrance/exit. |

## Paths, locations and rewards

Coordinates are (x,y,plane) from the spawn file, including Kharrim's third
location on the surface: its underground dialogue clue does not relocate him.

| Witness | Path 1 | Path 2 | Path 3 | Reward |
| --- | --- | --- | --- | --- |
| Valdez 2381 | (2555,3444,0) | same | same | Top 6107 |
| Rennard 2382–2384 | (3022,3946,0) | (3034,3701,0) | (3162,2982,0) | Gloves 6110 |
| Kharrim 2388–2390 | (2950,3820,0) | (3218,3677,0) | (3068,3858,0) | Boots 6106 |
| Lennissa 2391–2393 | (2850,3348,0) | (3044,3204,0) | (2396,3481,0) | Bottom 6108 |
| Dhalak 2385–2387 | (3112,3158,0) | (3052,3496,1) | (3053,3378,1) | Hood 6109 |
| Viggora 2394–2396 | (3294,3934,1) | (3448,3550,1) | (3119,9996,0) | Cloak 6111 |

Wear ring 4657 and amulet 552 or 4250. Speak to Valdez and choose his story.
Each witness points to the next witness on the saved path; journal and Show
objective use that path. Return to the same witness to replace lost clothing.
Carrying or wearing the piece blocks replacement; banking it permits it.
Replacements never reroll the path or repeat first-story progress. No batch
reward, staff puzzle or combat is added.

For Dhalak path 2, join Abbot Langley's order and use the native ladder
(3057,3483). Party room stairs: (3051,3377); Rogues' Castle: (3293,3933).
Each provides a plane-1 return action. Viggora path 2 uses existing Slayer
Tower stairs (3434,3537); path 3 uses existing Edgeville entrance (3096,3468).
Surface sites use ordinary travel/walking, without a quest teleport circuit.

## Persistence and validation

Save curse_of_zaros contains a version marker, path, six spoke bits and
monastery membership. Journal snapshot packet 137 carries path/spoke bits
with strict length/domain decoding and session reset. Stage 100 summarizes
all six tales heard. Other stages point to the first unheard tale; independent
bits remain authoritative for out-of-order visits.

Legacy condensed partial stages reset once because those stages certified
neither a source path nor individual rewards. Items, XP and QP are untouched.
Completed saves remain stage 100 with all six flags and stable path 1 for
replacement visits; migration grants no items. Native progress persists.

Replies consume the current menu and validate source NPC/spawn, generation,
living player/NPC, opening position, range, plane, current path/flags and
worn equipment again. Trade blocks acceptance. Replacement ownership is
rechecked. Full inventory rejects without changing path, flags or inventory;
native retry semantics replace source addItemOrDrop ground overflow.

## Declared native differences

* Narration is paraphrased into story screens and directions. Source multi-page
  narration, chat animations and randomized idle ghost exchanges are absent.
  Clues become explicit journal coordinates.
* Ghosts remain rendered/targetable without the ring; server dialogue requires
  worn ring and amulet. Source cache visibility varbits/morphs are unavailable.
* Desert Treasure remains condensed and has no original shadow substage.
  This port requires the worn ring; it does not fabricate missing DT shadow
  progression or impose the former full-DT-completion gate. Ordinary ring
  acquisition remains with the existing DT route. A faithful partial-DT ring
  equip gate awaits that port.
* IDs 62470–62475 are native upstairs/return controls. Monastery uses the source
  ladder coordinate; party room/castle stairs use curated adjacent tiles because
  source cache location geometry is not supplied as script text. Existing
  Slayer Tower/Edgeville controls are reused. Terrain, doors, collision and
  Wilderness hazards retain the existing native world's behavior.
* Monastery membership lives in this feature's save state instead of Java
  global-data. The Abbot's join menu is implemented; unrelated services such
  as healing are outside this miniquest port.
* No XP/QP completion event is emitted. Stage 100 is a native journal summary
  of six source flags, not an invented source finale.

Focused regressions cover three paths, independent flags, clothing equips,
wrong paths, equipment at both phases, inventory rollback, replacement rules,
stale/invalid replies, generations, death/range/plane, trade/menu replacement,
relogs, migration, membership/floors and unique source spawns. DB roundtrip,
packet validation and client journal/reset checks exercise the wiring.

### Integration review

Independent review found that all six native stair controls consumed distant clicks before route planning. The integration invokes the shared approach handler before the proximity gate and adds a public click-to-walk-then-climb regression for every control using a synthetic collision region. Integrated execution is pending.
