# Local player appearance updates

The original PlayerRenderer at upstream commit
88f3482b0f86f9d8e22bab6172950c664d512d33 sends a stationary player's changed
appearance through update type zero. It reserves type three for scene changes
or teleports. The shared broadcast writer previously selected type three
whenever it received a local appearance payload. The original-wire server also
sent that payload only at login, so later character-design changes stayed stale.

The broadcast writer now selects movement from its explicit movement flag.
A stationary appearance update uses the ordinary mask-only header. The server
compares the currently encoded appearance with the previous snapshot, sends
changed body data once and forces the original login update when appropriate.
Mouse preferences do not change that body and do not cause repeated masks.

LocalAppearance530Reference.java independently encodes three source-derived
frames, covering default login appearance, a stationary hairstyle change and
a stationary color change. The bytes include PlayerFlags530.Appearance's mask
4, length offset by 128, body-slot order, name and combat fields. Rust compares
each entire frame and rejects every truncated prefix. Separate assertions check
the stationary header and the unchanged scene position.

    bash rust/tests/local-appearance530-reference.sh

A server regression completes the existing shared character-design flow after
an initial snapshot, decodes the next original-wire player frame and checks the
new design without relogging or a teleport. A later preference-only snapshot
must carry no appearance change. Existing login, forced speech, nearby-player,
movement and animation tests remain enabled.

This fixes local appearance refresh and its update header. Equipped body models,
player transformations, combat-level calculation, the original character-design
interface and other appearance fields remain separate work. The existing body
encoder still uses the adapter's level-3 value and base render-animation ID 1.
The independent fixtures explicitly preserve those existing values. They are
source-port checks and do not constitute captured original-client traffic or
a graphical playthrough. Issue 105 remains open.

## Source evidence

The pinned source files are PlayerRenderer.kt, PlayerFlags530.kt, the reference
client's Protocol.java and Buffer.java. PlayerRenderer.updateLocalPosition
selects teleport/scene updates separately from renderLocalPlayer's mask-only
case. PlayerFlags530.Appearance writes the existing appearance field order and
IoBuffer.psizeadd adds 128 to its byte length. Protocol.readExtendedPlayerInfo
reads that field using Buffer.g1add, which subtracts 128.

## Validation

All three independent Java frames matched. The complete protocol library passed
209 tests with seven optional cases ignored. The complete client library passed
295 tests with 28 optional cases ignored. All 39 enabled server RT4 tests passed,
with one original-cache opt-in case ignored in this filter. The focused run ended
with LOCAL_APPEARANCE_EXIT=0. Formatting and whitespace checks passed. Compiler
warnings remain. The preceding unchanged full-workspace checkpoint at 44971c8
passed 1,234 tests. It predates this appearance correction.

The SHA-256 of the inspected PlayerRenderer.kt is
49e92dea48da4bf8a1de758a4593ebbc30472facf05ae1b129b979c6addf0c8d.
The inspected PlayerFlags530.kt SHA-256 is
0290fd92bf7f840d38156f15ed085bcf7a0fe086eb4803d2cf9d6cb8fbb5ca95.

## Complete workspace checkpoint

The unchanged workspace at fa0b8e698f3f53a56ddf28fd6203a44f942dd55e
passed all 1,237 tests with zero failures, 54 optional cases ignored and
WORKSPACE_EXIT=0. This includes 643 server, 295 client, 209 protocol,
40 database, seven launcher, 14 configuration, 26 TCP integration and three
native-anchor tests. Every documentation target passed. This supersedes the
preceding 1,234-test checkpoint for the local appearance changes.
