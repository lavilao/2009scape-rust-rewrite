# Subagent integration inventory

Audit on January 1, 2027. Published main d25c9f3 and the subsequent integration
batch were checked against the author worktrees. Historical worktree
branches remain on their author commits after integration by cherry-pick or a
combined parent commit. A branch being outside main's ancestry alone does not
establish that its changes are absent. The following main commits contain the
corresponding implementations.

| Completed author work | Author commit | Main integration |
| --- | --- | --- |
| Source-backed Kandarin rewards | 4a6bba7 | 42ff22c |
| Plague City scroll and learned teleport | 0f260d8 | 873538c |
| WGS dragon-metal selection | 98fc1e3 | f0af81c |
| Zogre admission supplies | 1557f17 | 6c0a0b1 |
| Cancellable action sounds | 86f3bbc | f3864c5 |
| Intrinsic sound delay and pending limits | 88d0231 | 66211be |
| Death Plateau | c77265f | 1a5b8cd |
| Witch's House | dfadfbc | 894806b |
| Recruitment Drive | 5b9b7ef | a33ca34 |
| Troll Stronghold | 070d4bd | f161546 |
| Heroes' Quest | e2c406c | 65f38a1 |
| Original NPC action masks and reference harness | Author and review working changes | b261d23 |
| Golem | bfcfe6b | 25201a9 |
| Nature Spirit | 32fcfa2 | 5b9b6fb |
| Jungle Potion | 620b109 | a117955 |
| Tribal Totem | b4bca47 | 6893102 |
| Curse of Zaros | 094c14a | a507523 |
| Authoritative NPC impacts | ef0daa9 | 9e3174d |
| Selected terrain/location reference fetcher | a4f4539 | a8b1e6d |
| Digsite | b75f464 | 07443d5 |
| Independent Barbarian Training lessons | 3a28762 | 440fcfd |
| Selected real scenery collision definitions | eacd783 | 8d2c41d |
| Persistent NPC impact queues | b3d9978 | a94a655 |
| Terminal quest-death cleanup | 624668a | 8578c7f |
| Barbarian review fixes and journal pagination | 253c8a2 | 7847510 |
| Rag and Bone Man main collection | 09ab177 | 61fc53a |

Parent follow-up commits contain additional fixes. In particular 0049bdc fixes
Digsite post-blast access and carried map objectives. 6dbe86b corrects the
independent Waterfall payout assertion, and d25c9f3 rejects malformed sparse
reference indexes.

## Review working copies

The inventory inspected all 35 registered worktrees. Three historical NPC-mask
worktrees retain the same eight untracked deliverable files. Every one is
tracked in main, including the Java byte-reference harness and fixtures. The
later review copy's 34 added nonblank lines also occur in main. These older
working copies must not be reapplied wholesale over later implementations.

The Golem review's combat boundary and both-player trade cancellation tests
are present in main. Its boundary check now also includes Digsite and Tribal
Totem. The Nature Spirit review's sickle Wield action, ordinary shop access,
shared furnace operations and public supply regression are present. The local
smelting call is explicitly qualified in the integrated implementation.

## Combined integration follow-up

The parent integrated both NPC commits, the Barbarian review corrections and
Rag and Bone Man. Shared journal conflicts retain both test modules and the
font-measured pagination. Regional protocol checks validate the source Digsite
and Rag scenery IDs. Parent commits 6752b34 and 05cc621 add the persistent
impact preparation boundary to the Rag combat fixture and fix two test-module
access errors found during the first combined compilation.

This inventory distinguishes committed implementations from verification.
The first combined compilation failed on those two test-module errors before
running the affected tests. The corrected combined check passed 288 client, 40 save and 186 protocol tests.
Its server filter passed 237 tests and found four stale timing or payout
expectations. Commit d263a99 corrects those expectations and all four pass on
rerun. No production code was changed by that correction. Together these
runs cover the 241 selected server tests. See
[the validation checkpoint](validation-npc-barbarian-rag.md).

The previous complete workspace run started from d25c9f3 and passed 286 client
library tests, 26 TCP integration tests, 598 server library tests and all save,
configuration and documentation targets. Its protocol library had 184 passes
and one failure from the obsolete Digsite route contract. Commit 0f95439 fixes
that contract using the original object catalog. The run's exit code was 101.
This records that historical failure. The later complete run below validates
the integrated code successfully.

Passing focused checks and delivered code do not establish complete regional
or revision-530 acceptance. Seven broad issues remain open with source,
geometry, protocol and gameplay work. Rag and Bone Man's wish-list progression
and additional events remain unsupported by the available pinned content.

## Original boiler anchor follow-up

The parent checked square 52,54 and its used scenery definitions, corrected
the Rag boiler from 3359,3505 to the original 3360,3505 anchor, and retained
the original varbit/child metadata in the shared scenery decoder. The batch
passed 189 protocol, eight Rag server, one client, two anchor/reference and
one original-map approach checks. See
[the reference checkpoint](validation-rag-boiler-map.md). This improves the
delivered Rag integration and leaves its broader regional acceptance open.

## Complete workspace verification

The full workspace at ff3b42bd19283acf3e9c77bba2744aa26d0a5189 passed with
WORKSPACE_EXIT=0, 1,182 passing tests and 43 optional cases ignored. It includes
617 server, 288 client, 189 protocol, 47 database, 14 configuration, 26 TCP and
one native-anchor test. All documentation targets passed. The repository
remained unchanged throughout this run. This supersedes the earlier aggregate
coverage for that source commit without claiming full regional acceptance.

## Complete inventory and Digsite follow-up

The complete workspace at 6006f158177df499b303f3b8ae204059498fb2a3 passed with
WORKSPACE_EXIT=0, 1,200 passing tests and 45 optional cases ignored. It includes
all previously inventoried author integrations, the original Digsite anchors,
opcode 27 recipes and the five original inventory-option layouts. The source
remained unchanged throughout this run. See
[the complete checkpoint](validation-integrated-inventory.md). Later equipment
adapter work is separate from this source commit.

## Complete equipment and transport verification

The unchanged workspace at 1f01861bc9800ccdd0f72313fffe04fe882cc7aa passed
with WORKSPACE_EXIT=0, 1,214 passing tests and 47 optional cases ignored. This
includes 634 server, 291 client, 199 protocol, 40 database, seven launcher,
14 configuration, 26 TCP and three native-anchor tests. All documentation
targets passed. See the [combined checkpoint](validation-integrated-equipment-transports.md).
Original-cache opt-in checks are recorded separately in their focused batches.
Seven broad issues remain open.

## Complete NPC definition follow-up

The unchanged workspace at b4382fd6e4089f493ee81a3ca38898d997b9a1ca
passed all 1,217 tests with 47 optional cases ignored and exit zero. This
includes the oversized-backpack recipe correction and original NPC definition
alignment. All documentation targets passed. A separate metadata-only original
cache check decoded all 512 selected NPC definitions. See
[the NPC definition checkpoint](validation-npc-definition530.md).

## Complete NPC metadata and action verification

The unchanged workspace at 950718398e3a9f99db88e97be9daefd245c432e1
passed all 1,225 tests with zero failures, 51 optional cases ignored and
WORKSPACE_EXIT=0. Every documentation target passed. It includes the original
BAS idle/walk metadata, all five NPC option layouts and the original unknown-byte
NPC definition behavior. Separately enabled metadata checks decode 8,590 original
NPC definitions and 1,431 BAS entries. See the
[NPC action checkpoint](validation-npc-options530.md).

The delayed completion notification for author commit b3d9978 was checked again.
Its persistent queues are already integrated as a94a655, and its later terminal
quest-death cleanup is integrated as 8578c7f. The author working tree is clean.
No duplicate cherry-pick or replacement of later parent changes was needed.
Seven broad issues remain open with their acceptance work outstanding.

## Complete NPC option dispatch checkpoint

The unchanged workspace at 44971c8e78c89418b1f2568f5c96ab4ae60fde27
passed 1,234 tests with zero failures, 54 optional cases ignored and exit zero.
The five NPC slots retain original metadata, supported conversation/combat/steal
actions resolve through those slots, and an unsupported conversation cannot
fall through to combat. All documentation targets passed. Separately enabled
original-cache client and server command tests also passed. See the
[NPC action validation](validation-npc-options530.md). Seven broad issues remain
open with their remaining acceptance requirements intact.

## Complete local appearance checkpoint

The unchanged workspace at fa0b8e698f3f53a56ddf28fd6203a44f942dd55e
passed 1,237 tests with zero failures, 54 optional cases ignored and exit zero.
It contains all previously integrated author work, the original NPC option
dispatch and the local appearance refresh correction. All documentation targets
passed. Three independent Java appearance frames also match. See the
[appearance validation record](validation-local-appearance530.md).


## Complete workspace checkpoint

The unchanged workspace at b656cada3d84d94bb927419601e5f4ff1df7b3aa
passed 1,243 tests with zero failures, 56 optional cases ignored and
WORKSPACE_EXIT=0. All 26 TCP tests and every documentation target passed.
This includes the original dictionary verification additions and permanent
combat-level appearance changes. Seven broad issues remain open.
