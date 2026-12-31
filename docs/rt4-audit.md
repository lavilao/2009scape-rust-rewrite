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

## Compare both directions in order

Use the comparator's `trace` mode to check the order of requests and responses
alongside the bytes of each frame. Supply two local, sanitized gameplay traces
covering the same events. Start after login. Exclude credentials, personal data,
timestamps and transport headers. Use a single line for each complete frame,
with `C` for a frame sent by the client or `S` for a frame sent by the server,
one space, then the plain opcode, any length prefix and the body in contiguous
hexadecimal. The synthetic example below contains four frames and 13 bytes.

```text
C 5d
S 0b01
C d705810c960c12
S e10000
```

From `rust/`, run the synthetic tests and compare a pair of local files.

```sh
bash tests/rt4-diff.sh
cargo run --locked -p rs2009-protocol --example rt4_diff -- trace /tmp/reference.trace /tmp/candidate.trace
```

The parser accepts either hex case, LF or CRLF and an optional final newline.
It rejects empty traces, blank lines, incomplete frames, multiple frames per
line and invalid hex. Each input is limited to 16 MiB of text and 250,000 frames.
Stream offsets count decoded bytes across both directions from zero. Line
numbers start at one. The first discrepancy returns a nonzero exit code and
reports its location without printing body values. For instance, changing the
last byte on line three gives the following diagnostic.

```text
line 3 (from-client) at stream offset 3: opcode 215 differs at body offset 4 (stream offset 9)
```

Reordering lines two and three also fails even though each direction separately
would match. Use the [binary modes](rt4-compatibility.md#compare-offline-gameplay-frames)
when only the order within each direction is known. The synthetic checks verify
the comparator. A real revision 530 trace comparison remains pending.
