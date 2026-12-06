# 2009Scape Singleplayer — Rust Workspace

Six-crate Rust workspace implementing the full offline 2009Scape stack.
See the root [README](../README.md) for status, playing instructions, and
the protocol honesty notes.

## Crates

| Crate | Purpose | Replaces |
| --- | --- | --- |
| `rs2009-config` | Typed parser for the real `config.json` (ports 43594/5555/43593, customization, debug flags) and `worldprops/default.json` (stringified numbers, `GameSettings`/`ServerSettings`/`PluginToggles`) plus the legacy `.conf` INI format | `game/config.json`, `game/worldprops/*` |
| `rs2009-protocol` | RS2 530-family wire protocol: buffers (BE/LE/middle-endian, smart types, bit access), ISAAC cipher with the verified +50 rule, JS5, login blocks (plain mode, RSA hook reserved), world list, game opcodes | `server.jar` network codec |
| `rs2009-db` | SQLite port of the original MariaDB `global.sql`: members (bcrypt `$2a$12$`), highscores (24 skills), worlds, GE offers; `use_auth` strict vs auto-create login | `mysqld` + `global.sql` |
| `rs2009-server` | tokio 600 ms tick engine; login service with ISAAC session ciphers; JS5 cache file server (dat2/idxN, 8-byte sector headers); world, players, movement, combat, skills; Grand Exchange order book with autostock | `server.jar` singleplayer core |
| `rs2009-launcher` | CLI: `run` / `init-db` / `reset-db` / `grant-admin` / `validate-config` / `sync-cache`; Java 8 precheck; cache sync to `~/.runite_rs/runescape` | `run-windows.cmd`, `run-linux.sh` |
| `rs2009-client` | Headless protocol smoke client; drives JS5 + world list + login/logout in CI against the live server | — (new; proves the server speaks the protocol) |

## Build & Test

```bash
cargo test --workspace        # 116 tests including client-vs-server e2e
cargo build --release
cargo run -p rs2009-launcher -- --game-dir game validate-config
cargo run -p rs2009-launcher -- --game-dir game init-db
cargo run -p rs2009-launcher -- --game-dir game run
```

The real config samples live in `game/` (`config.json`,
`worldprops/default.json`, and the legacy `worldprops/default.conf`); tests
parse all of them.
