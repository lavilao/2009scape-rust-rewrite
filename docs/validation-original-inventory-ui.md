# Original inventory menu integration

The original transport now uses the selected item definitions for its backpack
controls when the graphical client has a local cache. The native transport and
the existing cache-free fallback retain their prior controls.

The original client reference is MiniMenu.java in pinned upstream revision
88f3482b0f86f9d8e22bab6172950c664d512d33. The source inserts the last two item
operations before Use and then inserts the first three operations. Reversing
that insertion order for display places the first three operations above Use
and the last two below it. Its SHA-256 is
c0bc3aac381f43b8c4f9e27fc6706d16e47c1fddfbc7d0ab6a7f560ec47bba9c.

The menu displays the supported Wear, Wield, Equip, Eat, Drink, Bury, Clean and
Drop labels with canonical capitalization and the original definition name when
present. Missing definitions and raw lent templates provide no item-operation
entry. Unsupported labels remain omitted. Destroy never acquires Drop behavior.
The existing native examine description remains in use, with a name-based
fallback. Full component permissions, script-specific options and unsupported
item operations remain outside this batch.

The main click resolves the first original operation among slots zero through
two. If that operation is unsupported it remains inactive, including when a
later slot supports equipment. With no primary operation the main click selects
Use. A coins stack therefore remains selected for use, while Drop stays a
secondary menu operation. Using an item on another item keeps the existing
validated current-reference transport. Right-click menu selection also keeps
the existing shared native operation commands, resolved back to original slots
by the original transport.

The original container decoder now supplies definition names to inventory,
equipment and bank views. Null or absent names keep the readable native
fallback. Certificate and lent-name link postprocessing remains outside this
batch. No models or audio are needed for these selected metadata checks.

## Focused verification

The two menu-order and unsupported-operation unit tests passed. The explicitly
enabled original-metadata graphical-state test passed for Bronze sword, Bones,
Grimy guam and coins. It checked the main click, right-click labels and names,
and coins selecting Use. The separately enabled container test passed for
inventory, equipment and bank names without models. The full client library
passed 298 tests with zero failures and 32 optional cases ignored. Formatting
and whitespace checks passed. This is control-state verification and does not
claim a graphical playthrough of the full quest routes.
