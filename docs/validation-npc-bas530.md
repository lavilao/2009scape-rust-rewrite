# Original NPC movement animation sets

NPC definition opcode 127 references a render animation set. The original
BasTypeList loads that set from config index 2, group 32. The previous client
discarded the reference and chose idle and walk sequences from a short native
NPC-ID table, defaulting many nonhuman actors to human poses.

The shared decoder now retains the original set ID. The BAS decoder reads
idle and walk sequences from opcode 1, preserves missing sequence 65535 as
None and accepts sequence zero. It consumes the remaining original fields
with their documented widths and rejects unknown or truncated fields.

ModelCache loads and caches the original set. EntityAnim uses its idle/walk
poses whenever present, including explicitly empty poses. Missing cache data
retains the existing native fallback. Accepted legacy sequence fields remain
available as a fallback. Existing authoritative attack/death events and their
priority, delay and cancellation handling are unchanged.

## Source and reference boundaries

The source revision is 88f3482b0f86f9d8e22bab6172950c664d512d33.
Both files are under Client reference/client/src/main/java/rt4.

| File | SHA-256 |
| --- | --- |
| BasType.java | 266ae40b0813d942a996c4e04550cf0e55a64d911902b318d15eafd0236e4a13 |
| BasTypeList.java | 33709bd0acdc94ed73d20dd21b9f9e35dc44baae99ad471275653ac88edc7e7e |

The selected original reference contains four index-18 metadata groups and
config group 32, plus their reference tables. Only 16,120 and 9,360 dat2 bytes
were transferred for those respective selections. No model, frame, music or
audio archives were fetched. Reading model and sequence identifiers does not
establish that their referenced assets were loaded or rendered.

Directional NPC poses, model rotations/translations, acceleration, child
selection and full original-cache graphical playback remain pending. This
change uses the primary idle and walk fields only. Seven broad issues remain
open.

## Validation

All 1,431 original group-32 definitions decoded successfully. Seven selected
NPCs resolve to exact source BAS IDs and idle/walk sequences, covering humans,
chickens, cows and greater demons. Bandit 1880 correctly has no BAS reference.
The client metadata test confirms the four distinct sets are cached once and
that no model, sequence or skeleton assets are loaded by pose lookup.

The focused protocol suite passed 202 cases with seven optional cases ignored.
The client suite passed 293 cases with 27 optional cases ignored. Both original
metadata integration cases and the client metadata case passed when explicitly
enabled. Fourteen offline downloader checks and all 11 independent Java NPC
fixtures passed. Formatting and whitespace checks passed. The first optional
run failed because the restart had removed its temporary cache. Restoring the
selected metadata under a persistent local cache resolved that failure.

To reproduce with an authorized local upstream checkout, fetch each metadata
selection into its own directory, then set both environment variables.

    python3 rust/tests/cache-hud-effects-fetch.py "$UPSTREAM_CHECKOUT" "$NPC_METADATA" --npc-definitions 1 613 1880 8368
    python3 rust/tests/cache-hud-effects-fetch.py "$UPSTREAM_CHECKOUT" "$BAS_METADATA" --base-animation-sets
    export RS2009_NPC_DEFINITION_CACHE="$NPC_METADATA" RS2009_NPC_BAS_CACHE="$BAS_METADATA"
    cargo test --manifest-path rust/Cargo.toml --locked -p rs2009-protocol --test npc_definition_reference -- --ignored
    cargo test --manifest-path rust/Cargo.toml --locked -p rs2009-client --lib npc_movement_reads_original_metadata -- --ignored
