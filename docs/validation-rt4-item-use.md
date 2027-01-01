# Original 530 item-on-item requests

The previous RT4 transport discarded opcode 27. Native inventory recipes had
no corresponding path from an original-protocol request. The new adapter
routes a validated request into the same WorldState.use_item_on_item function
used by native sessions. The Rust client's RT4 mode emits this request too.

## Source contract

The field order follows USEWITH_ITEM in the pinned
Server/src/main/core/net/packet/in/Decoders530.kt at upstream commit
88f3482b0f86f9d8e22bab6172950c664d512d33. The source text SHA-256 is

e98d3d67cc804a9b379f717225cbb32db5405f817f6b4fbbf86e5281bf0057df

The fixed payload contains 16 bytes and has no variable-length prefix.

| Field | Encoding |
| --- | --- |
| Used slot | u16 big endian |
| Used interface hash | u32 little endian |
| Target slot | u16 little endian |
| Target interface hash | u32 little endian |
| Used item ID | u16 little endian with 128 added to the low byte |
| Target item ID | u16 little endian with 128 added to the low byte |

The server supports backpack interface 149, child zero, for both references.
It validates both currently occupied slot IDs and positive quantities before
calling a recipe. Slots must be below the original backpack capacity of 28, even when malformed
saved storage contains extra rows.
A same-slot request, foreign interface or stale/forged reference cannot consume
items. Truncated and oversized payloads are errors before any state mutation.
Replaying a consumed recipe packet cannot consume its output items.
Requests with remaining matching inputs can perform another normal recipe
step. No once-per-session or once-ever crafting restriction is added.

The client reads current slot IDs when encoding. Empty, absent, out-of-backpack and same-slot
references produce no packet. Recipe eligibility and output allocation continue
through the existing authoritative world code.

## Reference fixtures

ItemUse530Reference.java independently ports only the source field order and
buffer transforms. It generates three fixtures covering distinct bytes in every
field, the ordinary vinegar recipe, and boundary integer values. The Rust codec
checks those committed bytes alongside an independent literal byte array.

    bash rust/tests/item-use530-reference.sh

This is a source-port fixture comparison. It does not execute an original
client, capture a session, or establish frame-identical replay of gameplay.
No cache, music, audio or model archives are used.

## Validation and remaining scope

The final batch passed all 220 selected checks.

| Check | Result |
| --- | --- |
| Complete protocol library | 192 passed, 7 ignored |
| Server RT4 selection | 21 passed |
| Client RT4 selection | 7 passed |
| Independent Java source-port fixtures | All 3 matched |
| Formatting and whitespace | Passed |

The server cases include recipe success in either order, stale output-slot
requests, repeated ordinary stack recipes while inputs remain, forged IDs,
both interface hashes, zero quantities, nontruncating slots and malformed
payloads. The client case validates inventory-driven encoding and refuses
absent, empty and same-slot references. Logs retain both passing runs as
rt4-item-use-batch.log and rt4-item-use-final-batch.log.

The preceding complete workspace checkpoint at ff3b42b passed 1,182 tests.
That run predates this adapter. The table above records the focused checks for
the added functionality and does not claim a second complete workspace run.

Other interface containers, use-on-NPC, use-on-scenery and use-on-ground-item
requests remain outside this adapter. The RT4 transport still has broader
interface, mask and gameplay gaps. Issue 105 remains open.

## Backpack boundary follow-up

A regression added after the complete 1f01861 workspace checkpoint reproduced
an out-of-backpack request reaching a recipe when malformed saved inventory
contained extra matching rows. The previous absent-slot test did not cover
that state. Opcode 27 now rejects both slot references at 28 and above before
entering the shared recipe path. The client also rejects such references even
when its item views contain matching positive stacks.

The server regression checks each reference at 28, 255 and 256 with a populated
oversized inventory and existing stack recipes. The client regression checks
both reference orders at 28 and 255. Ordinary matching stack recipes remain
repeatable while supplies remain. The original packet layout is unchanged.

The corrected follow-up passed all 31 server RT4 tests and the complete
292-test client library, with 26 optional client cases ignored. All three
independent Java packet fixtures matched. Formatting and whitespace checks
passed. The new oversized-storage regression failed before the server fix,
then passed with both reference positions checked. The complete 1,214-test
workspace checkpoint predates this small correction.
