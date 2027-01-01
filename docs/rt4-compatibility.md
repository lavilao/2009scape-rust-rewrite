# RT4 compatibility

Original opcode 27 now carries backpack item-on-item recipes in both RT4
adapters. Both item identities, slots and interface hashes are checked before
the shared recipe operation. The focused reference and validation scope is
documented in [the item-use checkpoint](validation-rt4-item-use.md).

The five original inventory-option layouts share an eight-byte codec. Existing
backpack actions require a current positive stack, the original inventory
interface and a slot below 28 before dispatch. Third and fourth options have
verified layouts with gameplay behavior still pending. See
[the inventory-option checkpoint](validation-rt4-inventory-options.md).

Worn equipment uses original component 387 child 28 and its fourteen source
positions. Opcode 81 validates the current equipped item before shared removal.
The item-config loader also normalizes original equipment classifications into
the native constants. See [the equipment checkpoint](validation-rt4-equipment.md).
Equipment appearance masks and the original statistics screen remain pending.

The native client and server use port 43594 by default. The RT4 listener runs
alongside them on loopback. It shares the save database. For experiments use a
separate game directory and a new account with `GameSettings.tutorial_island`
set to `false`. The native character designer needs the native transport.

| Client | Server | Verified scope |
| --- | --- | --- |
| Rust | Rust | Native launcher and standalone sessions, plus a separate RT4 smoke test |
| RT4 Java | Rust | Original LoginManager and initial region rebuild in a headless harness with a matching public key. Java test peer for basic gameplay packets |
| Rust | Java | JVM test peer for login, initial scene, inventory, movement and logout. Full Java server still needs in-game testing |

## Running a mixed session

- For a Rust server, set `useRsa` to true in `game/worldprops/default.json` and
  place the matching PKCS#8 PEM private key in `game/data/rt4-private.pem`.
  Alternatively, pass `--rt4-key PATH` to the standalone server. The game and JS5
  listener uses the configured server port plus world ID (normally 43595).
  Use `--rt4-port` to override it. Keep private keys out of source control.
- For a Java client, configure its public key and point it at that listener.
  The launcher can start Java 8 when `game/client.jar` is present and RSA is enabled.
- For a Rust client, use `./rs2009-client --rt4 --host 127.0.0.1 --port 43595 --cache-dir game/data/cache`.
  The default public key matches the reference RT4 client. Pass
  `--rt4-public-key PATH` for an alternate SPKI public PEM.

The socket checks in `rust/tests/rt4.sh` use temporary keys and a disposable
save. They cover a subset of game packets. The shared-save check installs a
custom female appearance fixture, logs in through the native and RT4 Rust
clients, checks its exact RT4 bytes with a Java peer, and returns to the native
client before checking the persisted position and design. This fixture tests
save compatibility separately from the character designer. The Java peer also
checks duplicate logins, incorrect passwords, revision and seed mismatches,
and a truncated walk packet. A second Java connection observes player arrival,
the saved appearance, steps in both directions and departure through opcode 225.

Run `bash tests/rt4-mixed.sh` from `rust/` with the release binaries in `BIN_DIR`
and the packaged test executables in `CHECK_DIR`. This starts a disposable
Rust world and connects two Rust sessions, one native and one RT4. It checks
visibility, walking, running, departure, overhead speech and chat history in
both directions. CI uses a test dictionary and one walkable map square. Set `RS2009_CACHE` to the
directory containing `main_file_cache.dat2` to exercise a real dictionary.

The [offline length audit](rt4-audit.md) checks both framing tables. The
player and NPC mask readers decode hit, animation, forced chat, target and
spot effect fields. The client applies local and nearby player action animations,
including server delays in 20 ms client cycles and sequence cancellation. The
renderer applies the original priority comparison before replacing an action,
including a pending action. Same-ID requests use the cache's replay mode to
restart frames and delay, reset the loop count, or retain playback. The final
frame rewinds by the cache's replay offset up to its replay count. Delayed actions
use the movement pose until their delay expires. Nearby actions disappear with
their actors when they leave visibility. Invalid player frames leave the scene
and action state intact. These rules follow `Player.animate`, `SeqType.decode`
and `NpcList.method879` in original revision
`88f3482b0f86f9d8e22bab6172950c664d512d33`. Tests cover exact frame boundaries,
priority during delay, cancellation, tail rewinds, and replay modes 0, 1 and 2.
Sequence opcodes 9 and 10 retain the original movement modes, including the
post-decode defaults derived from frame-group presence. New steps and teleports
cancel actions whose opcode-10 mode is 1, even during a delay. The client keeps
movement and action request order between redraws, so an animation received
after a step remains active. Repeated position snapshots preserve the action.
The client also applies NPC type and health changes. Movement precedence while
an action is active, the remaining remote effects, full equipment, interface
coverage and extended gameplay with both original programs remain open in #105.

## Compare offline gameplay frames

Use two local binary files for the same direction and sequence of events. Each
file starts at a gameplay frame boundary after login. Concatenate plain opcode
bytes, their normal length prefixes (if any) and unchanged bodies in order.
Omit connection setup, credentials, timestamps and transport headers. Keep
personal data out of fixtures. The tool reads local files only.

From `rust/`, run the synthetic checks or compare a pair of files per direction.

```sh
bash tests/rt4-diff.sh
cargo run --locked -p rs2009-protocol --example rt4_diff -- from-client /tmp/reference.c2s /tmp/candidate.c2s
cargo run --locked -p rs2009-protocol --example rt4_diff -- from-server /tmp/reference.s2c /tmp/candidate.s2c
```

The comparator uses the same RT4 length tables and parser as the game. It
accepts nonempty streams of up to 16 MiB and 250,000 frames each. A match
prints the frame and byte counts and exits successfully. The first difference,
invalid frame or input error produces a nonzero exit. Frame numbers begin at
one. Byte offsets begin at zero and count from the start of the file or the
frame body as indicated. Diagnostics omit payload values. A match verifies only
the supplied bytes. A real revision 530 session comparison is still pending.
