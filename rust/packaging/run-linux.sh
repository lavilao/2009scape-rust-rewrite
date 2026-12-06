#!/usr/bin/env bash
# 2009Scape Rust — singleplayer launcher (Linux)
# Starts the Rust game server and, when present, launches game/client.jar
# through Java 8 (same flow as the original run-linux.sh).
cd "$(dirname "$0")"
exec ./rs2009-launcher run "$@"
