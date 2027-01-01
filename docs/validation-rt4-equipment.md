# Original worn equipment slots and removal

Checked on January 1, 2027 against 2009scape/2009scape source commit
88f3482b0f86f9d8e22bab6172950c664d512d33. The reference files are
Decoders530.kt, EquipmentTabInterface.kt, EquipmentContainer.java and
ContainerPacket.java.

## Source behavior

EquipmentTabInterface handles removal from component 387 child 28 through
opcode 81. Decoders530.IF_ITEM_OPT_1 reads slot BE16+A, item ID BE16, child
BE16 and interface BE16. The eight-byte codec retains all four fields.
The worn equipment snapshot uses container 94, interface 387 child 28 and
fourteen source equipment positions.

| Equipment | Native classification | Original position |
| --- | --- | --- |
| Head | 0 | 0 |
| Cape | 1 | 1 |
| Neck | 2 | 2 |
| Weapon | 3 | 3 |
| Chest | 4 | 4 |
| Shield | 5 | 5 |
| Legs | 6 | 7 |
| Hands | 7 | 9 |
| Feet | 8 | 10 |
| Ring | 9 | 12 |
| Ammunition | 13 | 13 |

Source positions 6, 8 and 11 are hidden positions. The item-config loader now
normalizes every supported source equipment position into the native
classification. Previously only Family Crest gloves had a dedicated
normalization, leaving other original gloves, legs, feet and rings with
inconsistent native classifications. Saved equipment remains a vector of item
stacks. Its format and native action indices are unchanged.

The RT4 snapshot maps equipped item definitions into original positions. A
removal request resolves the supplied original position and current item ID
to the corresponding native vector index before calling the shared unequip
operation. This remains correct after vector removal changes later indices.
The Rust RT4 client retains original positions internally and supplies compact
rows to its native panel. Removing a panel row emits opcode 81 with the
current original position and item ID.

## Validation boundaries

The server requires the exact payload length, component 387 child 28, a
position below fourteen, an existing player and a matching positive equipped
stack. Native vector positions, hidden positions, wrong item IDs, foreign
components, zero stacks and oversized positions cannot remove equipment.
Full-backpack rejection uses the shared native operation and retains both
containers unchanged. Consumed request replay cannot remove the remaining
piece after vector indices change.

The text-only Java source port generates four independent fixtures, including
an exact fourteen-position container with a multi-byte ammunition count.
These are source-port fixtures. They do not constitute an original-client
session capture. No cache, model, sound or music data is loaded.

    bash rust/tests/equipment530-reference.sh

The targeted checks cover source-slot normalization, fallback equipment,
source-loaded legs/gloves/rings worn together, physical-slot snapshots,
shared removal, stale/forged requests, full-backpack recovery, malformed
lengths and client rows after partial container updates. The combined batch
exited successfully. The protocol library passed 199 tests with seven optional
cases ignored. All 34 selected server RT4 tests, seven item-definition tests
and 22 equipment-related tests passed. These filtered server selections overlap
and are reported separately. The full client library passed 291 tests with
26 optional cases ignored. All four Java source-port fixtures matched.

The preceding complete workspace at
6006f158177df499b303f3b8ae204059498fb2a3 passed 1,200 tests with 45 optional
cases ignored. It completed before this batch was applied. See
[the complete checkpoint](validation-integrated-inventory.md). The complete
workspace has not yet been rerun with these equipment changes.

Equipment appearance update masks, the original equipment statistics screen,
Operate actions and full interface parity remain outside this checkpoint.
The native panel's existing display limits also remain. Issue 105 stays open.
