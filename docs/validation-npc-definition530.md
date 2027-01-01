# Revision-530 NPC definition field alignment

The shared NPC definition decoder is used by DiskCache.npc_def and the client
mesh loader. A source-only audit against NpcType.decode at upstream commit
88f3482b0f86f9d8e22bab6172950c664d512d33 found several field-width errors.
An independent fixture reproduced an error on opcode 52 after the decoder
consumed only one byte of a two-byte head icon. Such misalignment prevented
otherwise valid definitions from reaching their later model and name fields.

| Field | Corrected behavior |
| --- | --- |
| 102 head icon | Consume two bytes |
| 103 rotation speed | Consume two bytes |
| 115 unused pair | Consume both bytes |
| 109 rotation flag and 111 shadow flag | Recognize zero-payload flags |
| 118 child definitions | Consume varbit, varp, explicit fallback, count and children |
| 126 minimap marker | Consume two bytes |
| 249 parameters | Read the string flag independently of the three-byte key |
| 40 recolors | Retain source color followed by destination color |

The recolor correction matches NpcType's call to model.recolor with recol_s
and recol_d. The native mesh loader already expects source/destination pairs.
The decoder previously reversed that pair. Existing optional legacy sequence
opcodes remain accepted to preserve compatibility with current callers.

NpcDefinition530Reference.java independently constructs eleven small metadata
fixtures from the source field layouts. Each fixture appends a name, combat
level and model ID. Rust checks these following fields and rejects every
truncated prefix. The recolor fixture also checks both exact pairs. The
parameter fixture uses a string with a key ending in zero and an integer with
a key ending in one, so the key's last byte cannot stand in for its type flag.

    bash rust/tests/npc-definition530-reference.sh

The source NpcType.java SHA-256 is
450fa0e2fd38a5e0c1c5e710125d1575c4f599bac1d2d54888504b0b9a46afc4.
Only already available source text and synthetic fixtures were used. No cache,
model, audio or music archives were fetched or read for this audit.

These changes preserve definition alignment and recolor metadata. Runtime NPC
child selection, base-animation-set loading, palette recolors, head icons,
model offsets and the other skipped rendering fields still require work.
This batch does not establish an original-cache graphical playthrough or
complete revision-530 parity. The regional and protocol issues remain open.

## Validation

The new regression failed against the previous decoder on the head-icon
fixture, then passed after the corrections. The complete protocol library
passed all 200 tests with seven optional cases ignored. All eleven independent
Java metadata fixtures matched, including all truncated-prefix checks in Rust.
Formatting and whitespace checks passed. Logs are retained locally as
npc-definition530-before.log and npc-definition530-after.log. The earlier
complete 1,214-test workspace checkpoint predates this batch.

## Complete workspace follow-up

The unchanged workspace at b4382fd6e4089f493ee81a3ca38898d997b9a1ca
passed with exit zero, 1,217 passing tests, zero failures and 47 optional
cases ignored. This includes 292 client, 635 server, 200 protocol, 40 database,
seven launcher, 14 configuration, 26 TCP and three native-anchor tests.
All documentation targets passed. Formatting and whitespace checks passed.
The complete log is retained locally as workspace-backpack-npc-definitions.log.

A separate check read four selected original index-18 groups, numbered 0, 4,
14 and 65, plus their reference table. It decoded all 512 definitions without
errors. The previous built decoder failed on 23 of the same definitions.
Names, combat levels and model identifiers were checked for the Man, Guard,
Chicken, Cow, Greater demon, Digsite workman, Examiner and Bandit. No models
were loaded. The selected transfer used 16,120 dat2 bytes plus index metadata.
This establishes selected original-definition coverage, leaving graphical
appearance and full-cache coverage pending.

## Complete original NPC metadata selection

A follow-up selection downloads all 68 index-18 groups and their reference
table, using 237,640 dat2 bytes plus the two small index files. No models,
frames or audio archives are selected. The cache contains 8,590 NPC definitions.
The previous corrected decoder accepted 8,589 and rejected Ak-Haranu, NPC 1688.
Its trailing opcode bytes include 138, 255, 159 and 165. The original
NpcType.decode ignores unknown opcode bytes and continues until opcode zero.
The shared reader now follows that source behavior. Known-field payloads
remain bounds checked, and a missing terminator still fails.

A twelfth independent Java fixture covers ignored opcode bytes followed by
known fields. The opt-in all-metadata test checks all original groups, including
Ak-Haranu's name, nine model identifiers and BAS reference 4. This coverage is
limited to metadata. Model appearance, personal morph selection and graphical
playback still require further implementation and original-asset verification.

The full workspace run for a2a2bfe was interrupted during server tests by the
session cutoff, without a final result. It is superseded by the next complete
checkpoint when that checkpoint has an explicit successful exit.
