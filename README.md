# 2009Scape — Rust Rewrite

A Rust rewrite of the [2009Scape Singleplayer Edition](https://gitlab.com/2009scape/singleplayer):
the full **game client + server + database** stack so you can play 2009Scape
offline on your PC without Java servers or MySQL.

## Status

**What works today (116 tests green):**

| Piece | State |
| --- | --- |
| Game server (Rust) | 600 ms tick engine, login flow with ISAAC session keys, JS5 cache file server, world list, players, movement, melee combat formulas, skill XP, Grand Exchange order book, account persistence |
| Database (Rust + embedded SQLite) | Port of the original MariaDB `global.sql` — accounts with bcrypt `$2a$12$` passwords, player saves, highscores (24 skills), GE offers, world rows. **No mysqld needed.** |
| Launcher (Rust) | Mirrors `run-windows.cmd`: preflight checks, Java 8 detection, cache sync to `~/.runite_rs/runescape`, starts the server, launches `client.jar` |
| Headless client (Rust) | Protocol smoke client used in CI: JS5 handshake + file requests, world list, full login/logout round trip |
| Config (Rust) | Parses the real historical `config.json` (ports 43594/5555/43593) and `worldprops/default.json` (stringified numbers, `GameSettings`/`ServerSettings`/`PluginToggles`), plus the older `.conf` INI format |

**What is deliberately not in this repo yet:**

- **Graphics client.** Reimplementing the RuneScape client renderer is a
  multi-year effort. Until a Rust client exists, the launcher boots the
  *original* `client.jar` (Java 8) against this Rust server — that is the
  playable path today.
- **RSA login encryption.** The client's RSA login block needs the private
  key pair baked into the original client. This server uses the documented
  plain-text mode (fine for offline single-player); the RSA hook point is
  reserved in the protocol crate.
- **Full map/definition data.** Tile-flag pathfinding hooks, item bonuses,
  and NPC behaviors are stubbed with real interfaces; content data lands
  with the map system.

## Architecture

```
rust/
├── crates/
│   ├── rs2009-config/    # config.json + worldprops (JSON & INI) parsing
│   ├── rs2009-protocol/  # RS2 530-family wire protocol: buffers (BE/LE/ME,
│   │                     #   smart types, bit access), ISAAC (+50 rule),
│   │                     #   JS5, login blocks, world list, opcodes
│   ├── rs2009-db/        # SQLite port of global.sql; bcrypt auth, saves, GE
│   ├── rs2009-server/    # tick engine, net, login service, JS5 fileserver,
│   │                     #   world/combat/skills/movement, GE order book
│   ├── rs2009-launcher/  # CLI: run / init-db / reset-db / grant-admin /
│   │                     #   validate-config / sync-cache
│   └── rs2009-client/    # headless protocol smoke client (CI e2e tests)
└── game/                 # real config.json + worldprops/ samples
```

### Protocol line (honesty note)

The rev 530 client's exact wire layout is not fully documented publicly.
Where a layout could not be verified against upstream bytes, this rewrite
follows the **documented 508 family** (which 530 descends from) and says so
in code comments. Verified against real references:

- ISAAC session derivation (`session_seed = server_seed ^ client_key`,
  decode ints `[hi, lo, hi, lo]`, encode ints `+50`) — matches Hyperion's
  `RS2LoginDecoder` bit-for-bit
- Cache format (`main_file_cache.dat2` + `.idxN`): 6-byte index records,
  520-byte sectors with 8-byte headers `[file u16][chunk u16][next u24][idx u8]`
- maxHit formula `(level+9) * (bonus+64) / 640` with Java integer division,
  pinned by anchors (1 str → 1, 99 str → 10)

## Download & run on your PC (prebuilt binaries)

You do not need Rust installed. The **Build binaries** GitHub Actions workflow
compiles release packages for **Windows x64**, **Linux x64** and **macOS arm64**:

- **Releases** (recommended): https://github.com/lavilao/2009scape-rust-rewrite/releases
  Every `v*` tag publishes a Release with `2009scape-rust-<platform>.zip` files
  plus SHA256 checksums. Tag `v0.1.0` is the first published build.
- **Any build from any commit**: the repo's **Actions** tab →
  *Build binaries* → pick a run → download the artifact zip for your OS.

Each zip contains `rs2009-launcher` (server + launcher), `rs2009-client`
(headless smoke test), a one-click run script (`run-windows.cmd` /
`run-linux.sh` / `run-macos.sh`), the `game/` config tree and
`QUICKSTART.md` (bilingual English/Spanish). Unzip to a space-free path and
double-click the run script; the SQLite database is created on first start.

## Playing offline

```bash
# build
cd rust && cargo build --release

# validate configs, initialize the SQLite database, sync the cache
./target/release/rs2009-launcher --game-dir game validate-config
./target/release/rs2009-launcher --game-dir game init-db
./target/release/rs2009-launcher --game-dir game sync-cache

# run (add the original client.jar into the game dir for the graphics client)
./target/release/rs2009-launcher --game-dir game run
```

Ports come from `game/config.json`: game **43594**, world list **5555**,
JS5 **43593** (the real singleplayer defaults).

Accounts: with `useAuth: false` (default), the first login auto-creates the
account and promotes it to admin (`noauthDefaultAdmin: true`). The seeded
`2009Scape` account uses password `2009scape` (rights 2). `grant-admin`
promotes any account that has logged in at least once.

## Development

```bash
cd rust
cargo test --workspace     # 116 tests, includes client-vs-server e2e
cargo fmt --all -- --check
cargo clippy --workspace
```

## Roadmap

Tracked as GitHub issues:

1. ~~rs2009-config v2~~ (#1)
2. ~~rs2009-protocol v2~~ (#2)
3. ~~rs2009-db crate~~ (#3)
4. ~~rs2009-server v2~~ (#4)
5. ~~rs2009-launcher v2~~ (#5)
6. ~~headless rs2009-client~~ (#6)
7. ~~remove TypeScript workbench~~ (#7)
8. CI workflow (#8)
9. README + LICENSE (#9)

Next up (new issues to open): item/NPC definition tables, map region
loading with tile flags, more packet handlers (inventory, bank, interfaces),
RSA login mode option, Rust graphics client research.

## License

AGPL-3.0-or-later — same as upstream 2009Scape. See [LICENSE](LICENSE).
