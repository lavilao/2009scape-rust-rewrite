# Original NPC action packet layouts

The five NPC option codecs follow Decoders530.NPC_ACTION_1 through _5 at
upstream revision 88f3482b0f86f9d8e22bab6172950c664d512d33.

| Option | Opcode | NPC index encoding |
| --- | --- | --- |
| First | 78 | Little-endian unsigned short |
| Second | 3 | Little-endian unsigned short, low byte offset by 128 |
| Third | 148 | Big-endian unsigned short, low byte offset by 128 |
| Fourth | 30 | Big-endian unsigned short |
| Fifth | 218 | Little-endian unsigned short |

Each payload is exactly two bytes. The shared decoder rejects every shorter
payload, trailing bytes and unrelated opcodes. The wire field is an NPC list
index. NPC definition identifiers are not substituted for that index.

The existing native-client talk and attack commands now use the shared first
and second option encoders. The server validates all five layouts before
existing first/second dispatch. Third, fourth and fifth options remain decoded
without a gameplay action. Their behavior requires original per-definition
option metadata and content dispatch. Pickpocket, trade and other NPC actions
are therefore still incomplete in the original-wire adapter.

Forty independent Java source-port fixtures cover all five layouts and eight
boundary indices, including 128 and 65535. Literal Rust fixtures independently
check index 0x1234 and all five packet sizes against the original framing table.
Server regressions reject malformed lengths before world dispatch.

These checks establish source-derived field layouts. A captured original-client
session and complete NPC interaction parity remain pending under issue 105.

## Focused validation

All 205 protocol library tests pass with seven optional cases ignored.
The three explicitly enabled original-metadata cases pass, including all
8,590 NPC definitions. The complete client library and the server's RT4 cases
pass. The separate final run checks all 40 Java NPC-option fixtures, packet
boundary regressions, strict server dispatch and native-client talk/attack
encoding. All 12 NPC-definition Java fixtures match. Formatting and whitespace
checks pass. Complete-workspace acceptance is tracked in the next checkpoint.

## Complete workspace checkpoint

The unchanged workspace at 950718398e3a9f99db88e97be9daefd245c432e1
passed with WORKSPACE_EXIT=0. All 1,225 tests passed, with 51 optional cases
ignored. The totals include 636 server, 294 client, 205 protocol, 40 database,
14 configuration, seven launcher, 26 TCP integration and three native-anchor
tests. Every documentation target passed. Formatting and whitespace checks
passed before the suite. Original-cache opt-in checks remain recorded separately
above and in the NPC definition and BAS validation records.

This completed run supersedes the interrupted full-workspace attempt at
a2a2bfe707cdd6a19350daa6480b048632945a73. It verifies the integrated source
without claiming a captured original-client session or complete game parity.

## Definition-based gameplay dispatch

The shared NPC decoder now retains all five original option slots. Opcodes 30
through 34 preserve gaps, and every case variant of Hidden becomes an empty
slot, matching NpcType.decode. The existing independent Java options fixture
now asserts the retained Talk-to, Attack, Pickpocket, empty and Trade slots.

When an original definition cache is configured, the native RT4 client resolves
its Talk-to, Attack and Pickpocket commands against that NPC's options. It sends
the original menu slot and the current live NPC index. Missing definitions,
absent actors and unavailable labels produce no action packet. The server
resolves the live actor's definition and selected slot before calling the shared
conversation, combat or thieving implementation. This follows the option lookup
in PacketProcessor.processNpcAction at pinned upstream 88f3482. Authenticated
actors must be alive, on the same floor and within the existing 15-tile player
view range. All five strict payload decoders remain in use.

This preserves the previous cache-free first/second adapter behavior. Cache-free
pickpocket remains unavailable because its original slot cannot be established.
With a configured cache, invalid or missing metadata fails closed. Unknown
labels, including Trade, remain inactive. Player-specific child selection,
other NPC actions, original dialogue interfaces and complete source content
remain outstanding.

The original cache confirms that Man 1 has Talk-to, Attack and Pickpocket in
slots zero through two. Farmer 7 and Guard 9 have an empty first slot, followed
by Attack and Pickpocket. Chicken 41 exposes only Attack in slot one. The client
regression selects the third option for Man pickpocket, preserves a live index
of 0x1234, and rejects talk and pickpocket requests for Chicken. A server check
feeds the original Farmer third-option packet through the authenticated command
handler and observes the existing level-10 thieving refusal without combat.

The shared conversation implementation previously fell through to attacking
when a conversation was unimplemented. This batch removes that fallback.
Unsupported Talk-to content stays unhandled and cannot start combat. Existing
quest, shop, bank and other implemented conversation branches remain in place.
Regressions exercise each of the five positions for combat, banking conversation
and deterministic thieving level refusal, plus unsupported labels, empty slots,
absent players, absent actors, dead actors, wrong floors and distant actors.

### Dispatch validation

The final focused run passed all 207 protocol library tests, all four explicitly
enabled original-metadata integration checks, ten client RT4 tests, the separate
original-cache client action test, 38 server RT4 tests and the separate original
Farmer command test. The 12 independent Java definition fixtures matched.
Formatting and whitespace checks passed. The run ended with
NPC_DISPATCH_EXIT=0. Compiler warnings remain. Full-workspace validation of this
follow-up is recorded separately after its source commit is frozen.

### Complete definition-dispatch checkpoint

The unchanged workspace at 44971c8e78c89418b1f2568f5c96ab4ae60fde27
passed all 1,234 tests with zero failures, 54 optional cases ignored and
WORKSPACE_EXIT=0. This includes 642 server, 295 client, 207 protocol,
40 database, seven launcher, 14 configuration, 26 TCP integration and three
native-anchor tests. All documentation targets passed. It validates the removal
of the unimplemented-talk combat fallback alongside the existing content.
The separately enabled original-cache checks are listed above.
