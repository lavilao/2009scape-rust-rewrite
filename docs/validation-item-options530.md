# Definition-based original inventory actions

The five original inventory action layouts already had strict codecs. Their
runtime interpretation still assumed the first slot meant food, herbs or bones,
the second slot meant equipment and the fifth slot meant dropping. The original
ObjType.iops array assigns the meaning of each slot for each item.

The shared item decoder now retains the original name, ground operations and
five inventory operations. Defaults preserve Take in the third ground slot and
Drop in the fifth inventory slot. Only ground operations discard the source
Hidden marker. Inventory strings retain their exact original positions and
values. Existing projection, recolor, stack-variant and parameter parsing is
preserved.

With a definition cache configured, the server resolves the selected slot from
the current item's definition. Supported labels enter the shared equipment,
food and curative-drink, bones, herb-cleaning and drop operations. The client
resolves the same labels before encoding a current inventory reference. This
allows supported behavior in any original slot, including slots three and four.
The existing cache-free transport keeps its prior fallback behavior.

The current backpack reference must still match interface 149 child zero, a
slot below 28, the current item ID and a positive quantity. Unknown or absent
metadata is inactive when a cache is configured. Empty, unsupported and wrong
slots do not acquire a default action. Destroy and Discard are inactive. The
native shared operations retain their equipment and skill requirements.

## Source and scope

The pinned reference is ObjType.java at upstream revision
88f3482b0f86f9d8e22bab6172950c664d512d33. Its constructor initializes the
operation defaults, opcodes 30 through 34 decode ground operations and 35
through 39 decode inventory operations. The original lent-item postprocessing
replaces its operations from another definition. Raw lent templates therefore
remain inactive until that postprocessing and lending behavior are implemented.
Certificates preserve their own inventory operations as in generateCertificate.

This batch supports Wear, Wield, Equip, Drop, Eat, Drink, Bury and Clean through
the existing shared implementations. Other original item labels, interfaces,
use-on-target actions and captured original-session replay remain outstanding.
An encoded action does not establish that every original item's content is
implemented. The native operation may reject unsupported content or unmet gates.

The downloader's mutually exclusive item-definition mode requests index 19 and
its index-255 reference table, followed only by the groups containing selected
item IDs. Item groups use ID divided by 256. It retains strict HTTP Range
validation. No models, music archives, MIDI or audio are selected.

    python3 rust/tests/cache-hud-effects-fetch.py AUTHORIZED_CHECKOUT OUTPUT \
      --item-definitions 526 1277 199 379 995 590 12047 4155 405 1931 3002

The selected reference contains nine groups and 38,480 downloaded dat2 bytes.
The sparse cache and extracted definitions remain local reference data.

The inspected ObjType.java SHA-256 is
66b49eab3380522d4bc98d0424d38cc41a4f7c2439a4c5f06d625c94ebbc60dc.
Invalid backpack references are rejected before a definition lookup.

## Verification

The protocol library passed 212 tests with seven optional cases ignored.
The separately enabled original metadata integration test decoded all 2,304
selected definitions and checked the real Bury, Wield, Clean, Eat and Drop slots.
The original-cache client encoder and authenticated server command tests both
passed when explicitly enabled. The client library passed all 296 regular tests
with 30 optional cases ignored. The server RT4 selection passed 42 regular tests
with three optional cases ignored. No test failed.

The two synthetic server regressions cover supported labels in every original
slot and rejection of unsupported labels, mismatched slots, interfaces and stale
item references. The offline downloader selections passed 18 item/HUD tests,
17 map tests and 12 scenery tests. Formatting and whitespace checks passed.
The complete workspace validation is recorded separately after this source
batch has been committed. These results establish the stated selected scope,
with the remaining original item content and interfaces described above.
