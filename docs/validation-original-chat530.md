# Original revision-530 chat dictionary verification

The existing chat implementation had synthetic dictionary coverage and an
ignored original-cache vector. This batch adds a reproducible narrow selection
of the original Huffman dictionary and exercises that vector through both
adapters. No chat protocol bytes or gameplay rules are changed.

The reference downloader's chat-dictionary mode fetches only index 10 and its
reference table in index 255. It resolves the group named huffman from the table,
requires exactly one matching group with one file, and fetches only that group's
sectors. It preserves the existing strict HTTP Range guard. Other selection
modes are mutually exclusive. Neither music nor model archives are selected.

    python3 rust/tests/cache-hud-effects-fetch.py AUTHORIZED_CHECKOUT OUTPUT \
      --chat-dictionary

At pinned upstream revision 88f3482b0f86f9d8e22bab6172950c664d512d33,
the group is 1 and contains exactly 256 Huffman code lengths. The decoded
reference table is 30 bytes. The two dat2 sectors total 1,040 bytes, plus the
small index files. The sparse output and manifest remain local reference data.

The independent existing hello-world vector passes using that original
dictionary. A client regression encodes the normal Chat command as opcode 237
and checks the exact source vector. It also checks that the explicit command
path retains opcode 44. A server regression feeds the same literal vector into
the authenticated command handler, observes shared-world chat and speech on
another session, and rejects command-prefixed text on the public-chat path.
These opt-in checks use RS2009_CACHE pointing to the selected dictionary cache.

    cargo test --manifest-path rust/Cargo.toml -p rs2009-protocol --lib \
      real_cache_chat_matches -- --ignored
    cargo test --manifest-path rust/Cargo.toml -p rs2009-client --lib \
      original_chat_dictionary -- --ignored
    cargo test --manifest-path rust/Cargo.toml -p rs2009-server --lib \
      original_chat_dictionary -- --ignored

This verifies original dictionary compatibility and adapter routing. It does
not replace the captured original-client session and frame-replay acceptance
under issue 105. The dictionary is external reference data and is not committed.

## Validation

The original vector passes in the protocol, native-client command encoder and
authenticated server dispatcher. All three opt-in checks were explicitly enabled.
The full protocol library passed 209 tests with seven optional cases ignored.
The client RT4 filter passed ten tests with two optional cases ignored, and the
server RT4 filter passed 39 with two optional cases ignored. The run finished
with ORIGINAL_CHAT_EXIT=0. All 16 selected-sector downloader, 17 map downloader
and 12 scenery-definition downloader offline tests passed. Formatting and
whitespace checks passed. The complete 1,237-test workspace checkpoint at
fa0b8e6 precedes these additional optional tests. Compiler warnings remain.

The selected dictionary SHA-256 is
779460467727aac19739d70d6b21afa911f01e1a66f7d826a2f0b79836111620.
