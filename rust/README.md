# 2009Scape Singleplayer — Rust Workspace

Six-crate Rust workspace implementing the full offline 2009Scape stack.
See the root [README](../README.md) for status, playing instructions, and
the protocol honesty notes.

## Crates

| Crate | Purpose | Replaces |
| --- | --- | --- |
| `rs2009-config` | Typed parser for the real `config.json` (ports 43594/5555/43593, customization, debug flags) and `worldprops/default.json` (stringified numbers, `GameSettings`/`ServerSettings`/`PluginToggles`) plus the legacy `.conf` INI format | `game/config.json`, `game/worldprops/*` |
| `rs2009-protocol` | RS2 530-family wire protocol: buffers (BE/LE/middle-endian, smart types, bit access), ISAAC cipher with the verified +50 rule, JS5, login blocks (native plain mode and opt-in RT4 RSA), world list, gameplay opcodes (NPC/ground-item/inventory/equipment/object frames), the on-disk cache reader (XTEA region decryption, terrain (`mX_Y`) and loc (`lX_Y`) decoding, both model generations — 45,460/45,469 decode byte-exactly, loc/npc/sequence definitions — indexes 16/18/20, animation frames + framemaps), and the packed-MIDI music decoder (index 6, RuneLite TrackLoader format → standard SMF) | `server.jar` network codec |
| `rs2009-db` | SQLite port of the original MariaDB `global.sql`: members (bcrypt `$2a$12$`), highscores (24 skills), worlds, GE offers; `use_auth` strict vs auto-create login | `mysqld` + `global.sql` |
| `rs2009-server` | tokio 600 ms tick engine; login service with ISAAC session ciphers; JS5 cache file server; world, players, movement (A* with real wall collisions + openable doors), combat (melee/ranged/magic + prayer boosts), skills, skilling actions, items (11,958 upstream definitions), bank, ground items, NPCs with drops; shops, quests, Grand Exchange order book with autostock | `server.jar` singleplayer core |
| `rs2009-launcher` | CLI: `run` / `init-db` / `reset-db` / `grant-admin` / `validate-config` / `sync-cache` / `fetch-cache` (downloads the real 530 cache); boots the native client (Java client stays opt-in via `client.jar`) | `run-windows.cmd`, `run-linux.sh` |
| `rs2009-client` | Native graphical client: winit window + **wgpu 3D renderer** (real terrain, objects and animated entity models from the cache — ADR 001; RS-style orbit camera, ray picking) with a software top-down fallback (`--renderer sw`), login screen, HUD/chat, minimap, inventory + equipment + bank + shop + quest-journal panels, NPC dialogue with numbered choices; plus headless smoke paths that drive JS5 + world list + login/logout in CI | the Java `client.jar` |

## Build & Test

```bash
cargo test --workspace        # 295 tests including client-vs-server e2e:
                              # login → walk → ::pos → kill a Man → loot →
                              # equip → chop a tree for logs + XP → logout
cargo build --release
cargo run -p rs2009-launcher -- --game-dir game validate-config
cargo run -p rs2009-launcher -- --game-dir game init-db
cargo run -p rs2009-launcher -- --game-dir game fetch-cache   # real 530 map
cargo run -p rs2009-launcher -- --game-dir game run           # server + client
```

The real config samples live in `game/` (`config.json`, `worldprops/`,
`data/item_configs.json`, `data/xteas.json`); tests parse all of them.
