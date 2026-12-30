# RT4 compatibility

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

Extended player and NPC masks, equipment rendering, interface coverage and
extended gameplay with both original programs remain open in #105.
