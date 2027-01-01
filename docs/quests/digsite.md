# The Dig Site (native quest 29)

Authority: 2009Scape revision **88f3482b0f86f9d8e22bab6172950c664d512d33**.
The requested historical 2009scape/singleplayer project did not expose this
revision publicly. The parent confirmed that it belongs to
2009scape/2009scape; only individual Kotlin/Java source blobs were fetched
through that project's GitLab API. Ordinary NPC, ground and shop JSON text
came from the already authorized ~/.cache/rs2009-reference/golem directory.
The initial implementation used source text only. The later selected-map
checkpoint reads terrain, scenery placements and scenery definitions from the
pinned cache. No music, sound or model archives were fetched.

This replaces the old ten-objective generic native route. Source stage and
inventory progression are implemented; the limitations below distinguish the
native adaptation from a cache-accurate original client simulation.

## Source ledger

Paths in the first table are relative to
Server/src/main/content/region/misthalin/digsite/.

| Path | Git blob SHA-1 | Behavior |
| --- | --- | --- |
| quest/thedigsite/TheDigSite.kt | a32e9f6f8d4c1abce460aad640a401cb56e91ee5 | Source journal, saved student/rope/tea flags, 2 QP, 15,300 Mining XP, 2,000 Herblore XP, two gold bars. |
| dialogue/ExaminerDialogue.kt | d9f94dfbad1e11b1b508d46d5317c86a44562256 | Qualification letter and sealed recommendation, three exams with three questions each, learned-answer flags, certificates 691/692/693 and first-pass trowel 676, lost trowel recovery. |
| quest/thedigsite/StudentsDialogue.kt | 5ac84d0f589c260bd4e4c4aa37f6c788980238aa | Green 615 needs skull 671; purple 617 needs teddy 673 and a cut 1609 or uncut 1625 opal for exam three; orange 616 needs cup 672. Nine independent learned-note flags. |
| quest/thedigsite/PanningGuideDialogue.kt | c9a7d38eba5e32aaffefc1f2bde31fb4e4485bd5 | Guide 620 consumes tea 712 for permission to pan. Empty tray 677 -> full tray 679 -> search. |
| quest/thedigsite/TheDigSiteListeners.kt | a2db0db61b2e0a851e927b35606745edd968bf31 | Workman supplies, teddy bush 2358, pan 2363, soil/level gates, shafts 2350/2351, ropes 2352/2353, brick 2362, chest 2361, barrel 17296, tray 2375, cupboards, bookcase, chemical recipe, blast and tablet 17367. Volatile drops hurt for 25/35/45/55/65 HP. |
| quest/thedigsite/ArchaeologicalExpertListener.kt | 296e9fce0b0e75e1189d2749d277d70e7ae96d9e | Expert 619 consumes talisman 681 for invitation 696; identifies liquid 702 -> nitroglycerin 703 and powder 700 -> nitrate 701; accepts tablet 699 only at source stage 11. |
| quest/thedigsite/DigsiteWorkmanDialogue.kt | 38830c490aca152a50b9693315c7c1685629ed71 | Invitation hand-in grants shaft access at stage 8. |
| quest/thedigsite/DougDeepingDialogue.kt | 07564536fbe245f1709fd6d0ba7f34016613f189 | Doug 614 gives replaceable chest key 709 and hints at the chemistry book. It does not advance a quest stage. |
| dialogue/ChemicalsBook.kt | e8310e992eec50cb12a5935b427e6544fefe73b7 | Nitrate, nitroglycerin and ground charcoal recipe; the last ingredient is hinted as a local root. Native text summarizes the book and names arcenia. Reading is not a source quest flag. |

Other inspected source:

| Path | Git blob SHA-1 | Behavior |
| --- | --- | --- |
| Server/src/main/content/region/misthalin/varrock/quest/shieldofarrav/CuratorHaigHalenDialogue.kt | 67422ee21263264a970aae9759eaa77df4158a8f | Curator 646 stamps 682 -> 683 at stage 1; replaces a lost sealed letter at stage 2. Digsite reference has priority over his Golem menu. |
| Server/src/main/content/global/skill/herblore/GrindingItem.java | 6c04759f57d2daae1f2521d243def55a65c58950 | Charcoal 973 grinds to ground charcoal 704. |
| Server/src/main/content/global/skill/herblore/GrindItemPlugin.kt | b87ead3f43bfe5c971b8a71525eb63d28df49002 | Reusable pestle and mortar 233; consumes one charcoal, no level/XP requirement; native conversion is immediate rather than a two-tick source pulse. |

SHA-256 of reused ordinary text data under Server/data/configs/:

| File | SHA-256 |
| --- | --- |
| npc_spawns.json | afb8eaab5dd11809168441d8e6be44e82c540a8c05a9d74be959ac0ad34f8638 |
| ground_spawns.json | 64574716eccd27a252e4da28172a82eb127af219e1fb9b288c88946ab00e837d |
| shops.json | 211c09eb7ba40e401b2c1be0206f58e0a170e167271c38b45f828b0c87633ae1 |

## Stage and inventory mapping

| Saved stage | Next source action |
| --- | --- |
| 0 | Examiner 618/4566/4567; require 10 Agility, 10 Herblore, 25 Thieving; obtain unstamped letter 682. |
| 1 | Give curator 646 the carried letter; receive sealed letter 683. |
| 2 | Return carried sealed letter to examiner. |
| 3 | Ask all three students, recover skull/teddy/cup, learn three notes, pass exam one; receive certificate 691 and trowel 676. |
| 4 | Learn each student's second note and pass exam two; certificate 692. |
| 5 | Learn green/orange notes; ask purple student, give a carried opal, learn her note; pass final exam; certificate 693. |
| 6 | Use trowel and specimen brush at level 3 soil; give talisman 681 to expert for invitation 696. |
| 7 | Give carried invitation to a workman. |
| 8 | Attach separate ropes to the two winches, descend, inspect the blocked bricks. |
| 9 | Obtain Doug's key; unlock chest for powder, lever barrel with trowel and fill a vial, identify both chemicals with expert. Sift specimen tray with jar for charcoal, grind charcoal with mortar 233. Mix nitrate + nitroglycerin -> 705, add ground charcoal 704 -> 706, add arcenia 708 -> compound 707. Pour on bricks, retaining empty vial. |
| 10 | Use carried tinderbox on coated bricks; a guarded three-tick native fuse opens the altar cavern. |
| 11 | Take tablet 699, return to expert for the atomic reward hand-in. |
| 100 | Complete; no additional QP, XP or gold bars from repeated hand-ins/relogin. |

The header comments in TheDigSite.kt describe a stage 12 and claim Doug
advances stage 10. Actual listeners advance brick inspection 8 -> 9,
compound 9 -> 10, ignition 10 -> 11, and complete from **11**. The native
port follows executable source conditions, not those stale comments.

All nine questions use the original correct-option positions
[0,2,1, 2,0,1, 0,0,2] and source student mapping
[green,orange,purple, orange,purple,green, purple,green,orange].
Without a student's note the corresponding correct answer is replaced with
a wrong alternative, and even a forged choice cannot pass. Wrong answers
close the attempt; all three questions must be answered in one uninterrupted
attempt. Each stage changes only after certificate delivery succeeds.

Unnoted backpack contents authorize all hand-ins, tools and recipe inputs.
Bank/equipment ownership only prevents duplicate recovery of unique letters,
keys, invitations and trowels; it never substitutes for a carried supply.
All exchanges snapshot the entire backpack and roll back on output-capacity
failure. This includes two unstackable gold bars and first-exam certificate
plus trowel. State, XP and QP change only after the exchange succeeds.

## Source locations and native geometry

NPC positions come from the pinned npc_spawns.json, all plane 0:

* Examiners: 618 at 3364,3342; 4566 at 3360,3343; 4567 at 3364,3339.
* Curator 646 at 3257,3447; students 615 at 3363,3397, 617 at 3348,3424,
  616 at 3370,3416; guide 620 at 3376,3377.
* Workman 613 at 3370,3387 and 3362,3416; Doug 614 at 3351,9820 and
  3351,9756; expert 619 at 3355,3333. Other workman variants remain outside
  this native interaction mapping.

Source ground text supplies tray 677 at 3369,3378 and arcenia roots at
3363,9831; 3370,9826; 3368,9770; 3364,9764. Replenishment uses global
150/30-tick cadences rather than elapsed time since an exact pickup.
Tea comes from the ordinary tea shop, NPC 595, item 712. Mortar 233 and
empty vial 229 come from Jatix 587; tinderbox 590 from general store 520.
Workmen supply the required ropes and brush through native pickpocket menus.
Cupboards and specimen trays supply source tool/items, not a generic quest
supply crate.

The source winch return endpoints fix northeast surface 3370,3427 and west
3354,3417. The pre-blast underground destinations are source 3369,9827 and
3352,9818; after the blast they are source 3369,9763 and 3352,9753. The blast
lands at source 3366,9766. The source level-3 west zone contains native soil
3353,3408; level-1 zone contains 3361,3406; level-2 zone contains 3356,3426.
These three selected soil anchors are verified original scenery placements.

The teddy bush, selected pan/soil/tray tiles, cupboards, blocked bricks,
chemical chest, barrel, bookcase and tablet now share thirteen verified
original-map anchors. Closed/open cupboard aliases and the barrel/tablet
varbit relationships are checked independently. See
[the selected-map checkpoint](../validation-digsite-map-anchors.md).

The six native winch/rope sites now also use original cache placements while
retaining the pinned scripts' destinations by ID. Surface and underground
ordering differ, and the corresponding source return ropes lead back beside
the original surface winches. Both phases and all six local landing approaches
are checked in [the transport follow-up](../validation-digsite-transports.md).
The earlier geographic conflict assumption has been superseded by these checks.
Sealed cavern boundaries remain native rectangles that prevent walking/pursuit
from bypassing the shafts or blast. They do not reproduce original collision.

## Persistence, journal and interaction guards

Digsite persists student requests, all three note bitmasks, tea permission,
opal request, both ropes, chest and barrel state, deterministic pan sequence
and the source-stage migration marker. Legacy partial condensed stages reset
once; legacy completion 100 and its existing rewards remain intact. Other
quests' saved fields, hooks and stages are preserved.

The transient menu binds player origin, stage, source NPC spawn/generation
or ready scenery identity. Every reply consumes its token and rechecks health,
plane, distance, stage and target. Movement, death, logout, teleport, trade
and incompatible interactions cancel the pending fuse and stale Digsite
menus through the shared cleanup hooks. Fuse completion also rechecks the
bricks and carried tinderbox. Interrupted fuses remain safely retryable at
stage 10; they cannot open the altar remotely or across login.

Private **opcode 140** carries five strict-decoded bytes: requested mask,
three learned-note masks and six booleans. Opcodes 136-139 remain reserved
for the other ports. The client resets this snapshot on session loss, renders
source-stage journal steps and saved flags, and points the map to the next
student whose notes are missing or to the examiner when all are learned.
The source letters, certificates, tablet and chemical book expose Read; a
full panning tray exposes Search using the existing native item action packet.

## Explicit adaptation limits

* Dialogue and book wording is summarized. There are no original dialogue
  trees, certificate interfaces 440/441/444, cutscenes, animation timings,
  source varbit/model transforms or a full original-map walking route. The original
  sealed/open chest and barrel IDs are represented by saved state on their
  base scenery; alternate shaft regions are separately placed native sites.
* The native client has no general item-on-NPC/scenery packet. Validated
  contextual menus represent item presentation, workman stealing, tool use,
  rope attachment, compound application and ignition. Item-on-item recipes
  and inventory reading/searching use their ordinary public packet paths.
* Gathering preserves required source items and permissions but uses bounded
  deterministic quest finds: the workman menu chooses skull/brush/rope,
  panning alternates special cup and uncut opal, level-3 soil yields the
  talisman, and the specimen tray yields charcoal. A three-tick cooldown
  limits gathers. Full weighted junk/coin/gem tables, pickpocket success,
  stun and incidental XP are not simulated. Level-1/2 soil yields boots/clay.
  This deliberately does not claim source random-loot/economic fidelity.
* Trowel and brush must both be carried to excavate. The source soil listener
  directly validates trowel and exam stage, then describes cleaning with a
  brush without explicitly checking it. Requiring the described brush is a
  stricter native supply rule. Soil does not demand worn gloves/boots because
  the pinned listener does not enforce that exam answer as an equipment gate.
* The source identification listener replaces all carried powder/liquid
  instances; native presentation identifies one at a time, atomically.
  Source addItemOrDrop becomes full-pack refusal. Doug's consumed chest key
  is recoverable; the native unlocked chest remains unlocked for this player.
* The source fuse is a multi-step forced-walk/camera sequence. Native uses
  three guarded ticks, then teleports to the source destination. There is no
  invented mandatory combat encounter. Existing ordinary world NPC systems
  remain responsible for any skeletons at the site.

## Focused validation

The focused command is run under the outer shared worktree lock, with root
source timestamps refreshed inside it to avoid cross-worktree Cargo metadata:

    flock /tmp/rs2009-cargo-worktrees.lock bash -c '
      touch rust/crates/rs2009-{db,protocol,server,client}/src/lib.rs
      CARGO_TARGET_DIR=/tmp/rs-troll-target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 \
      CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
      cargo test --manifest-path rust/Cargo.toml \
        --config "profile.test.package.bcrypt.opt-level=3" \
        --config "profile.test.package.blowfish.opt-level=3" \
        -p rs2009-db -p rs2009-protocol -p rs2009-server -p rs2009-client digsite -- --nocapture
    '

Tests cover the public complete route and repeated relog, exact once-only
rewards, real ordinary tea/tool purchases, original exams and student gates,
missing/banked supplies, wrong answers, stale/moved/dead/replaced targets,
atomic capacity failures, migration, source volatile drops, shaft/rope/blast
rules, lost-item recovery, curator coexistence, private snapshot decoding,
client journal state/reset and map objectives. No full workspace suite or
browser verification is claimed for this slice.

January 1, 2027 results: the four-package Digsite filter passed **17 tests**
(12 server, 2 client, 2 protocol, 1 DB), zero failures. After the final
inventory early-return cancellation guards and inverse Golem/fuse assertions,
the same locked command restricted to -p rs2009-server passed **12 tests**,
zero failures. This repeat includes the public complete route, both directions
of Golem/Digsite interruption, curator coexistence and the existing pendant
regression. The final server log is /tmp/digsite-final-server.log; the earlier
four-package log is /tmp/digsite-focused.log. No full suite was run.
