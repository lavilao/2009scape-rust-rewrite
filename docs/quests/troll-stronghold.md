# Troll Stronghold native progression (#83)

Source pin: 2009Scape commit 88f3482b0f86f9d8e22bab6172950c664d512d33,
read with git show from the authorized local reference checkout. No cache,
recordings or music assets were imported.

Scoped source proof (paths relative to Server/):

- src/main/content/region/asgarnia/burthorpe/dialogue/DenulthDialogue.kt:
  Death Plateau completion gates the rescue offer; accepting sets stage 1.
- src/main/content/region/asgarnia/burthorpe/quest/trollstronghold/:
  TrollStronghold.kt defines 1 QP and two item 13227 lamps, not direct quest
  XP; journal distinguishes stage 9 (Eadgar safe), 10 (Godric safe), 11
  (both safe), and 100. Existing Lamps.java-backed lamp handling provides
  10,000 XP each with level 30 minimum and independent inventory slots.
- DadDialogueFile.kt and DadNpc.kt: arena warning sets 3, challenge resets
  Dad to 120 HP and starts 4; below 30 HP he surrenders; mercy or continuing
  the fight sets 5. A killing blow during 4 also sets 5.
- TrollGeneralsNpc.kt: NPCs 1115/1116/1117 drop prison key 3135 during stages
  1..7. TrollStrongholdListeners.kt consumes that key at door 3780 to set 8,
  gives key 3136 from pickpocketing Twig 1128 and 3137 from Berry 1129,
  requires 30 Thieving, retains cell keys when unlocking 3765/3767, supports
  either rescue order, and supplies secret exit 3761/reentry door 3762.
- data/configs/drop_tables.json: awake and sleeping Twig (1128/1126) always
  drop 3136; Berry (1129/1127) always drops 3137. Thus Thieving is optional.
- data/configs/npc_spawns.json: actual Dad, three generals, awake guards,
  Eadgar 1113 and Godric 1114 coordinates/floors are retained. The existing
  combat statistics retain generals (92 HP). A scoped npcdata correction uses
  the pinned Dad (120 HP, strength 120, defence 50), Twig (90 HP, strength 90,
  defence 25) and Berry (90 HP, strength 90, defence 40) records instead of the
  stale bundled extract. Native max-hit and combat-XP formulas still apply.
- src/main/content/region/asgarnia/trollheim/handlers/TrollheimPlugin.java:
  equipped climbing boots 3105, level 15 rocks at 2857,3612, arena/cave IDs,
  cave destinations, stronghold entrance, and native ladders 18833/18834.
- DunstanDialogueFile.kt: stage 11 hands out the lamps and finishes; while
  rescuing he can trade climbing boots plus an iron bar for spiked boots.

Client and map adaptations:

- Existing public talk, attack, object and dialogue packets drive the quest.
  Shift-click or the NPC Talk option opens a combat NPC's menu; guards offer
  pickpocket and recovery there. Twig and Berry also expose the existing
  Pickpocket packet directly, with the source three-tick interaction lock.
  Dad's attack click first opens his challenge.
  After surrender, talk to Dad to choose mercy or continued combat.
- The map is a curated native world, not a decoded full original collision
  map. Door tiles are explicit, and 18834/18833 provide a direct bidirectional
  link between floor 0 and the generals' original floor 2, skipping the
  intermediate stairs. Cave routes, prison and secret exits have return trips.
  This is a functional access adaptation; the original staircase layout and
  all scenery placements are not claimed as reproduced. The arena and prison
  progression gates are server authoritative even without original collision.
- Kill keys are collected into the owner's pack. A full pack preserves a
  private saved claim, recoverable through that troll's menu after respawn.
  This replaces the source's ground drop/add-or-drop; another player cannot
  take a quest key, nor can a failed inventory addition lose it. Repeating a
  claim while the item is owned in pack, bank or equipment gives no duplicate.
- Escape is immediate with original prisoner dialogue messages; original NPC
  autowalk, cinematics, Dad knockback, sleeping transformations and warning
  rockthrower scene are not recreated. NPC combat itself uses the native
  shared combat system, including ranged/magic damage and ordinary retaliation.
- Rewards need two free inventory slots. Inventory, QP and completion commit
  together; failed claims can be retried. Quest completion grants no direct
  XP; each existing level-30 lamp can be spent separately after reconnecting.
- Source-stage marker and unclaimed keys/surrender choice are persisted.
  Legacy unfinished condensed stages restart at 0 because they certify none
  of these objectives. Legacy completed characters keep stage 100, their
  QP, remaining lamps and previously awarded XP; nothing is retroactively
  reissued. Other quests and the Death Plateau boot shop are unchanged.

Verification uses the public WorldState actions with actual full-HP NPC combat,
boot buying/equipping, both rescue orders, combat and pickpocket keys, save/login,
full-pack rollback, failed remote reply and independent lamp consumption. Tests
position the character at interaction sites and use trained skill fixtures;
the harness replenishes player HP between ticks to make combat tests stable.
A separate route test walks between the curated sites and uses public object
and dialogue actions, covering boot purchase through the final reward on the
cacheless map. Client tests select the combat NPC Talk and Pickpocket menu
entries; a combat regression checks delayed hits during surrender and the
continued-fight choice. They do not claim combat-balance validation, a graphical
playthrough or a collision-accurate walking route with the original cache.
