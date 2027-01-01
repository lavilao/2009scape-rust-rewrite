# Tribal Totem (native quest 39)

Source baseline: 2009Scape revision
88f3482b0f86f9d8e22bab6172950c664d512d33. Relevant authorized text was read
with git show from /tmp/rs530-source-golem. No cache, music or audio assets
were retrieved.

## Source ledger

Paths are relative to the pinned repository. Quest scripts live in
Server/src/main/content/region/karamja/quest/tribaltotem/.

| Source | Behavior ported |
| --- | --- |
| TribalTotemQuest.kt | 21 base Thieving requirement; completion grants 1 QP, 1,775 Thieving XP and five cooked swordfish 373. Clear saved stair and door flags. |
| KangaiMauDialogue.kt | Kangai 846 starts stage 10; carried totem 1857 is consumed for completion 100. Completed saves cannot claim again. |
| TribalTotemListeners.kt | Crate 2708 supplies address label 1858; apply to wizard crate 2707 for stage 20. Front door 2706 stays locked below 35. Door 2705 checks saved unlock. Investigate stair 2711 at base Thieving 21 to save trap knowledge; unchecked climbing falls to 2641,9721,0; checked climbing arrives at 2629,3324,1. Open chest 2709 becomes 2710; search supplies totem and stage 35. |
| RPDTEmployeeDialogue.kt | Employee 843 delivers at stage 20, setting 25. |
| CrompertyDialogue.kt | Cromperty 844 locates his block while active below 50. Before delivery teleport to 2649,3272,0; after delivery to 2642,3321,0 and stage 30. Counter 2 teleports; counter 3 ends pulse. |
| HoracioDialogue.kt | Gardener 845 hints the combination is Handelmort's middle name. |
| TTDoorCodeInterfaceListener.kt | Four independent letters start at AAAA, wrap A-Z forwards/backwards, and unlock with KURT. Every incorrect code falls to 2641,9721,0. |
| ArdougneGuideBook.kt | Guide 1856 has four two-page spreads: introduction/shopping, entertainment/sewers, history naming Lord Francis Kurt Handelmort, nearby sights/Brimhaven boats. |
| Server/data/configs/npc_spawns.json | Kangai 846 at 2787,3184,0; Cromperty 844 at 2683,3323,0; Horacio 845 at 2635,3311,0; employees 843 at 2644,3274,0; 2644,3276,0; 2647,3271,0. |
| Server/data/configs/ground_spawns.json | Public guide spawn 1856 at 2638,3292,0 with timer 150. |

## Route and invariants

Accept Kangai's request with 21 Thieving. Pick up the public guide, read four
spreads and finish to save its read flag. Ask Horacio for the middle-name
hint. Investigate the Handelmort crate, apply its carried label through the
wizard crate menu, request employee delivery, and ask Cromperty to teleport.
Stay at the casting origin for three ticks. Before delivery this reaches the
depot without advancing; after delivery it reaches the mansion at stage 30.

Select each lock letter, use Previous/Next and Back, then Submit. Correct
submission saves the unlock; interact again to pass through. Investigate the
stairs before climbing. Open then search the upstairs chest, descend, leave
by the now unlocked front door, and return the carried totem to Kangai.
Reward exchange needs room for all five fish after consuming the totem.
Failure leaves inventory, stage, QP and XP unchanged.

PlayerSave/Player persist source migration, book-read, door-unlocked,
stairs-checked and chest-open flags. Private one-byte journal opcode 136
rejects incorrect lengths and unknown bits. Transient menus, code letters
and delayed casts do not survive logout. Legacy completion 100 preserves
existing rewards and QP; legacy condensed partial stages reset once, removing
old totems/labels from every container. Legacy partial players inside the
mansion move outside.

Replies consume the current token, checking opening position, health,
tutorial state, quest stage, live scenery/actor identity, spawn and NPC
generation. Required items must be carried; bank ownership only prevents
duplicate recovery. Completed players cannot regress or reclaim rewards.
Repeat lost-totem casts retain stage 35. Ordinary movement, gathering movement
and combat pursuit cannot enter the sealed mansion, combination door or upper
floor. Shared cleanup hooks cancel pending casts.

## Native mappings and fidelity limits

* NPC coordinates and guide spawn are verified above. Quest scenery IDs are
  real, but their protocol catalog coordinates are curated native placements.
  No cache map parity is claimed. Access rectangles compensate for the native
  open scene instead of loading source collision geometry.
* The client has no item-on-scenery packet or interface 369. Crate menus map
  label application. A six-option code menu and three-option per-letter menu
  preserve all four wrapped controls, submission and exit. A new lock
  interaction resets letters.
* Four native screens summarize the four source two-page spreads. Reading
  is optional for solving the password. The saved read flag is a native
  journal addition, not a source attribute.
* Stairs investigation and climbing are separate menu actions. Native stairs
  down 61672 at 2629,3325,1 and sewer ladder 61673 at 2641,9720,0 supply escape
  routes; source loc identities are unverified. They lead to 2629,3324,0 and
  outside at 2646,3320,0 respectively.
* Chest opening/closing transforms shared scenery globally. Each player's
  last action is saved for the journal. Restart recreates a closed chest;
  reopening loses no totem or stage. No private persistent loc is claimed.
* Recovery checks inventory/bank duplicates and refuses full packs atomically
  instead of dropping items. Label use requires stage 10, chest recovery
  requires 30/35, and repeat casts retain 35. These deliberately close source
  progression holes.
* Three native ticks represent source pulse counter 2. There is no separate
  fourth-tick unlock, animation, projectile, cutscene or audio. Movement cancels
  the cast instead of locking controls. Guide replenishment uses global tick
  multiples of 150 rather than elapsed time since pickup. Rune-essence travel
  is outside this quest port.

## Validation

Focused validation passed: 11 server tests plus one each for DB persistence,
protocol catalog/snapshot and client journal/session state (14 total). The exact
command and acceptance coverage are recorded in the acceptance audit. The parent
integration owns final full workspace validation. No browser/visual runtime
verification or source cache geometry comparison is claimed.

### Integration review

Independent review found that guide respawns were absent from connected clients and source stage numbers hid the journal map control. The integration broadcasts each permanent guide respawn and maps active source stages to their current objectives. Added connected-session and client map-control regressions. Integrated test execution is pending.
