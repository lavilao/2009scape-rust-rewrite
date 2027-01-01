# Tribal Totem source audit

The remaining native quest 39 route was compared with the text source at
2009Scape revision 88f3482b0f86f9d8e22bab6172950c664d512d33 on January 1,
2027. This document records work still required. It does not claim a completed
source port.

The source files are under
Server/src/main/content/region/karamja/quest/tribaltotem.

| File | Verified behavior |
| --- | --- |
| TribalTotemQuest.kt | Completion gives 1 QP, 1,775 Thieving XP and five cooked swordfish, item 373. The current condensed native definition omits the fish. Completion clears the saved stair and door flags. |
| KangaiMauDialogue.kt | Accepting starts stage 10. Returning the carried totem, item 1857, consumes it before finishing. Completed quests cannot finish again. |
| TribalTotemListeners.kt | Real crate 2708 supplies address label 1858 while the quest stage is 1 through 19. Applying it to wizard crate 2707 consumes the label and sets stage 20. |
| RPDTEmployeeDialogue.kt | Delivery dialogue at stage 20 advances to 25. |
| CrompertyDialogue.kt | The teleport selects its destination from the delivery state. Before delivery it goes to (2649,3272,0). After delivery it sets stage 30 and goes to (2642,3321,0). The pulse performs this at counter 2 and unlocks the player at counter 3. |
| TTDoorCodeInterfaceListener.kt | Four independently wrapped A–Z controls begin at AAAA. KURT saves the unlocked-door flag. An incorrect submission drops the player into the sewer at (2641,9721,0). |
| TribalTotemListeners.kt | Front door 2706 stays locked below stage 35. Locked door 2705 uses the saved code flag. Stair 2711 investigation requires base Thieving 21 and saves its trap-check flag. Unchecked climbing drops into the sewer. Checked climbing goes to (2629,3324,1). |
| TribalTotemListeners.kt | Opening chest 2709 transforms it to 2710. Searching the open chest supplies the totem when none is carried and sets stage 35. |
| ArdougneGuideBook.kt | Readable guide book 1856 contains four two-page spreads. The history section supplies Handelmort’s full name and therefore the door-code clue. |

## Integration work remaining

Replace the condensed route while retaining native quest identifier 39 and
existing dependencies. Supply the actual parcel-delivery and teleport stages,
saved door and stair flags, book acquisition and reading, the code interface
or a documented native control mapping, source travel destinations and chest
state. Verify scenery and NPC positions against available source data before
claiming map parity.

The full public route needs once-only reward and full-pack handling tests,
relogin tests for the saved flags, every wrong-code and trap branch, and delayed
teleport cancellation checks. Consumed items must be checked in the backpack.
Native staging and transaction guards should prevent the unrestricted source
label listener from being used to regress a completed quest. Legacy completion
must survive migration without granting its reward again.

No source code or gameplay implementation was changed by this audit. No cache,
music or audio assets were read or retrieved.
