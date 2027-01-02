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
