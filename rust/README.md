# 2009Scape Singleplayer — Rust Rewrite

A modular Rust workspace rewriting the **2009Scape Singleplayer** launcher, configuration parser, Revision 530 RS2 protocol framing, and local singleplayer world server originally shipped across `launch.sh`, `launch.bat`, `run-linux.sh`, `config.json`, `worldprops/default.conf`, and `server.jar` in `gitlab.com/2009scape/singleplayer`.

## Workspace Crates

| Crate | Purpose | Replaces |
| --- | --- | --- |
| `rs2009-config` | Typed parser & validator for `config.json` and `worldprops/default.conf` (`@data` path expansion, XP rate bounds, port validation) | `game/config.json`, `game/worldprops/default.conf` |
| `rs2009-protocol` | RS2 Revision `530` byte buffer, ISAAC stream cipher, JS5 archive handshake (`0x0F`), World List, and Login block codec | `server.jar` network codec |
| `rs2009-server` | Async `tokio` 600ms tick engine, RS2 XP curve, Runecrafting rev 581 formula, player save profiles, and local Grand Exchange order matcher | `server.jar` singleplayer core |
| `rs2009-launcher` | Cross-platform CLI launcher with port preflight, space-in-path checks, first-run DB/cache sync, admin promotion, and signal-safe process supervision | `launch.sh`, `launch.bat`, `run-linux.sh` |

## Build & Run

```bash
cargo test --workspace
cargo build --release
cargo run -p rs2009-launcher -- validate-config
cargo run -p rs2009-launcher -- run --embedded-server
```
