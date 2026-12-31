# Recruitment Drive source coverage

Quest 22 replaces the condensed messenger route with the original Temple Knight recruitment structure. This implements Recruitment Drive toward issue #83; it does not claim the other regional quests in that issue are finished.

## Authority

Pinned local repository /tmp/rs530-reference-quests, revision 88f3482b0f86f9d8e22bab6172950c664d512d33, read with git show. No external assets, music, or recordings were fetched or played. Quest source root: Server/src/main/content/region/asgarnia/falador/quest/recruitmentdrive/.

| Source | Implemented behavior |
| --- | --- |
| RecruitmentDrive.kt, SirAmikVarzeDialogueFile.kt | Original stages 0 → 1 → 2 → 3 → 100; Amik 608 upstairs at 2962,3337,2; completion of Black Knights' Fortress and Druidic Ritual required; original gender captured on acceptance. |
| SirTiffyCashienDialogueFile.kt, RecruitmentDriveListeners.kt | Tiffy 2290 at 2997,3373,0; empty inventory/equipment and no familiar; five different randomly shuffled trials from seven; solving a room only enables its exit; exit changes room; quitting or logging out resets the entire attempt; completing five returns to Tiffy for certification. |
| SirSpishyusDialogue.kt | NPC 2282; fox/chicken/grain river crossing, one charge carried at a time; unattended predator/prey pairs fail. Both banks offer pickup/drop markers. Cargo positions and bridge bank are personal state. |
| LadyTableDialogue.kt | NPC 2283; eleven statues shown for seventeen 600ms ticks (approximately ten seconds), then all twelve; select the added material and weapon, or touch the corresponding statue; wrong answer fails. |
| SirKuamFerentseDialogue.kt, SirLeyeBehavior.kt, npc_configs.json | Examiner 2284; private Sir Leye 2285, 21 HP, Defence 15, Strength/Attack 18; 400-tick timeout; a male character's lethal melee strike restores Leye to full HP; no combat XP or loot; owner restriction; death/exit/logout/timeout cleanup. Native max-hit conversion gives 2. |
| SirTinleyDialogue.kt | NPC 2286; wait fifteen ticks without moving or speaking again. |
| SirRenItchwoodDialogue.kt | NPC 2287; six randomized acrostic clues and corresponding BITE/FISH/LAST/MEAT/RAIN/TIME answers. Wrong word fails. This is the quest's word puzzle. |
| MsHynnTerprettDialogue.kt | NPC 2289; all five source riddles: product containing zero, three false statements, daughter aged ten, starved wolves, freezing-point bucket. Wrong answer fails. |
| MissCheeversDialogue.kt, AlchemicalNotes.kt | NPC 2288; limited shelf/crate/tool supplies; gypsum + liquid in tin → key impression → both ore powders in either order → burner → prise bronze key with knife/chisel/wire. Burn the spade handle, fit it into the stone door, add liquid and cupric sulphate, pull the expanded handle. Both stone door and bronze key required. |
| RecruitmentDrive.kt | 1 QP, 1,000 base XP each in Prayer/Herblore/Agility, Initiate sallet 5574; if current gender differs from acceptance, 3,000 coins plus makeover voucher 5606. Atomic rewards remain claimable with a full pack and cannot be repeated. Native configured XP rates apply. |
| falador/dialogue/SirTiffyCashienDialogue.kt | Initiate equipment access and Gaze of Saradomin: Tiffy toggles Falador (2971,3340,0) / Lumbridge death respawn. Unlock and selected respawn persist independently. |
| falador/dialogue/MakeOverMageDialogue.java, global/handlers/iface/MakeOverInterface.kt, npc_spawns.json | Mage 2676 at 2914,3322,0; requires unequipped character, costs 3,000 coins or voucher; native menu selects male/female appearance using legal rev-530 identity kits. A same-gender request costs nothing. |

The original requirements do not specify a minimum combat/Prayer/Herblore/Agility level or a separate 12-QP gate. Black Knights' Fortress itself has a 12-QP requirement. Sir Leye still requires winning an actual unarmed fight with the native combat system.

## Reachable prerequisite

Druidic Ritual was absent from this checkout, so it is added as quest 19 (previously unused save key) to avoid an impossible Recruitment Drive gate. Source files: taverley/quest/DruidicRitual.kt, taverley/dialogue/KaqemeexDialogue.java and SanfewDialogue.java, global/handlers/item/withobject/CauldronOfThunderListener.kt, plus npc_spawns.json.

Kaqemeex 455 at 2925,3485,0 starts stage 10; Sanfew 454 at 2899,3430,1 advances to 20; raw beef 2132, rat meat 2134, bear meat 2136 and chicken 2138 become enchanted 522–525 in Cauldron 2142; Sanfew consumes all four at once (stage 99); Kaqemeex awards 4 QP and 250 base Herblore XP (stage 100). Stairs, dungeon ladder and cauldron gate provide native access and return trips. The existing upstream animal population is used, with guaranteed meat drops added for cow 81, chicken 41, giant rats 86/87 and bears 105/106. The native game already permits Herblore training; introducing a new global skill lock is outside this prerequisite port. Cauldron gate combat/armoured-suit choreography is not reproduced.

## Native adaptations and limitations

NPC coordinates come from pinned npc_spawns.json. Trial entry coordinates come from RecruitmentDriveListeners.kt, except Tinley's entry is moved to 2474,4958, inside his test area. Native seeded scenery and the additional source-room NPCs are exposed through normal world menus; no developer command, item grant menu or direct quest stage shortcut is needed during play. The old ground-floor BKF Amik remains for compatibility with the existing BKF implementation; Recruitment Drive's journal directs players to the original upstairs actor.

Scenery IDs retain source identities. Their placements are curated native access sites, not independently verified original cache-map placements. The exact sites are centralized in protocol/adventures/recruitment_drive.rs (OBJECTS and ROOMS). Main access points: castle stair 2960,3338 (planes 0/1/2), Sanfew stair 2898,3429 (planes 0/1), Taverley ladder 2884,3397 ↔ 2884,9798, cauldron chamber 2890,9808 and cauldron 2892,9810. Each room has a quit portal and guarded exit door at the listed curated tiles. Source NPC/entry locations and room extents are retained; exit/portal tiles, statue arrangement, shelf/bridge charge markers and access stairs are authored. These are state-checked native transitions, not full original dynamic-region/cutscene instances.

The client does not expose item-on-scenery or equipment cargo protocols. The fox/chicken/grain are personal carried-state markers instead of worn items; clicks pick up/drop them and bridge clicks make the crossing. Spade 5586 is supplied once via a clickable laboratory marker (source ground spawn is 2473,4941,0); all supplies reset only with a new attempt. Clicking the chained key uses wet gypsum; the burner offers a short menu; the stone door applies the next relevant carried reagent, then pulls the handle. Item-on-item still performs the full tin/key recipe. Alchemical notes have a native Read action and explain both solutions. Cosmetic distraction reagents/tools are obtainable but do not destroy supplies in unimplemented wrong mixtures.

Lady Table's study display uses a timed dialogue list; the display changes to material/weapon choices when its timer expires. The permanent scene models are markers, not private disappearing statues; material/weapon labels and marker order are curated for this native presentation. Sir Ren's four-line clue is delivered through normal dialogue/chat and a six-word menu replaces the four-letter tumbler interface. The riddle answers are choices instead of free numeric input. Conversations are condensed; original fades, minimap hiding, sounds, scripted camera, exact combat formula and full makeover sliders are outside this port. The lab stone-door and key conditions remain enforced even if a player walks around the visible scenery.

Deliberate source fixes: a bronze key cannot certify an unrelated room (the upstream shared-door handler tests only inventory key); cargo checks evaluate unattended animals consistently; finite supplies are personal and transactional; rewards have an inventory rollback; discarded private Sir Leye indices invalidate pending hits before reuse. The active room must match every examiner/exit, and dedicated quest IDs cannot use the generic adventure reply path.

## Saves and verification

Recruitment stage, original gender, Gaze unlock and selected respawn are durable. The trial order, room flags, cargo, laboratory supplies, timer and private combat actor are session-only, matching the source requirement to finish an attempt in one sitting. Logout clears trial items, removes Leye, returns to Falador Park and leaves stage 2 available for retry; stage 3 survives logout for reward claiming. A crash/autosave loaded inside the trial area also returns the stage-2 character to the park and clears trial supplies. No pre-trial personal items are cleared because entry requires empty inventory/equipment. Unfinished condensed quest-22 saves reset once to stage 0; completed legacy saves retain stage 100/QP/items and gain the Gaze unlock without a second reward.

Focused server tests exercise all seven trials across two five-room orders through public talk/dialogue/scenery/Read/item-combination/combat/logout actions. The room order is fixed in a test fixture after validating five generated distinct entries. Tests reposition the player adjacent to sites and boost combat stats; they do not prove an uninterrupted normal-walking journey over original cache clipping. Druidic tests provision animal drops after checking live-world animals and drop tables; they do not claim the test character hunted those animals. Separate assertions cover gates, full inventory (including rollback after partial reimbursement insertion), inability to skip an exit, generic handler bypass, quitting/retrying, Tinley movement, failed riddles/cargo, private Leye ownership and male immunity, no melee or spell-launch combat XP, conditional reimbursement, one-time QP/XP/items, legacy saves, stage-3 reconnect and selectable Falador respawn. Client checks cover original journal requirements, trial directions, rewards and Read action.

Run tests in the isolated target:

    CARGO_TARGET_DIR=/tmp/rs-recruitment-target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --manifest-path rust/Cargo.toml -p rs2009-server --lib recruitment --config 'profile.dev.package.bcrypt.opt-level=3' --config 'profile.dev.package.blowfish.opt-level=3'

Additional focused commands replace the package/filter with rs2009-server/druidic, rs2009-server/world::adventures, rs2009-protocol/adventures, rs2009-db/recruitment and rs2009-client/recruitment.
