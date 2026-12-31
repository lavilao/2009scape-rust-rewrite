# RT4 gameplay framing audit

From the repository root, point Python 3 at a local 2009Scape source tree
containing both `Server` and `Client reference`. The script reads source files
offline and requires only the Python standard library.

```sh
python3 rust/tests/rt4-audit.py /path/to/2009scape
```

The audit compares all 256 entries in each direction in
`rs2009-protocol/src/rt4/sizes.rs`. Client messages use the server's
`GameReadEvent.PACKET_SIZES`. Server messages use the Java client's
`Protocol.PACKET_LENGTHS`. Values of -1 and -2 mean a one-byte or two-byte
length prefix. The server uses -3 for unassigned input slots.

At revision `88f3482b0f86f9d8e22bab6172950c664d512d33` all 512 entries
matched. All 83 opcodes named by `Decoders530.kt` had valid lengths. Another
16 input slots have a length but no entry in that enum. The script lists them
for review. It exits with code 1 for discrepancies and 2 for unreadable or
malformed input.

This check covers frame boundaries. To compare field order, values and
observed sequences of frames, use the [gameplay stream comparator](rt4-compatibility.md).
