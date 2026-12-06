# 2009Scape Rust — Quickstart / Guía rápida

## What is in this zip / Qué contiene este zip

| File | What it is / Qué es |
| --- | --- |
| `rs2009-launcher` (`.exe` on Windows) | Game server + launcher (Rust). The only program you need to start. |
| `rs2009-client` (`.exe` on Windows) | Headless protocol smoke client — a quick test that the server works. |
| `run-windows.cmd` / `run-linux.sh` / `run-macos.sh` | One-click launcher script for your OS. |
| `game/` | Runtime data: `config.json`, `worldprops/`, and (after first run) the SQLite database in `game/data/global.db`. |
| `QUICKSTART.md`, `LICENSE` | This guide + AGPL-3.0 license. |

**Requirements / Requisitos:** none for the server itself. Java 8 is only
needed if you want the original graphics client (see below).
**Ninguno** para el servidor; Java 8 solo si quieres el cliente gráfico.

## Run it / Ejecutarlo

### Windows
1. Unzip to a folder **without spaces in the path** (e.g. `C:\Games\2009scape-rust`),
   then double-click **`run-windows.cmd`**.
   Descomprime en una carpeta **sin espacios en la ruta** y haz doble clic en
   `run-windows.cmd`.

### Linux / macOS
```bash
unzip 2009scape-rust-*.zip -d 2009scape-rust
cd 2009scape-rust
chmod +x run-*.sh rs2009-launcher rs2009-client
./run-linux.sh        # or ./run-macos.sh on macOS
```

The server starts on ports **43594** (game), **5555** (world list) and
**43593** (JS5). Keep them free. Stop with `Ctrl+C` (or close the window).
El servidor usa los puertos **43594 / 5555 / 43593**; déjalos libres. Para
con el `Ctrl+C` o cerrando la ventana.

## Log in / Entrar al juego

- **Auto-create:** with the default `useAuth: false`, the **first login with
  any username/password creates the account and promotes it to admin**.
  La primera vez que entras con cualquier usuario/contraseña, la cuenta se
  crea sola y queda como administrador.
- Seeded admin account / cuenta precreada: user `2009Scape`, password `2009scape`.
- More admins later / más admins después:
  `rs2009-launcher grant-admin <username>` (after that account has logged in once).

## Graphics client (original Java client) / Cliente gráfico

The Rust graphics client does not exist yet; this build boots the **original
`client.jar`** (Java 8) against the Rust server:

1. Install a **Java 8 JRE** / instala un JRE de Java 8.
2. Put the original 2009Scape `client.jar` into `game/` — details in
   `game/PLACE_CLIENT_JAR_HERE.txt`.
3. (Recommended) put the original cache files into `game/data/cache/` —
   the launcher syncs them to `~/.runite_rs/runescape` on each run.
4. Run the launcher again; it now starts server + client window together.
   Vuelve a ejecutar el launcher: arranca servidor y cliente juntos.

Without a cache/client.jar the server still runs headless — everything in
this README's "log in" section applies via any RS2 protocol client.

## Useful commands / Comandos útiles

```bash
./rs2009-launcher validate-config   # check game/config.json + worldprops
./rs2009-launcher init-db           # create/reset data dirs + SQLite schema
./rs2009-launcher sync-cache        # copy game/data/cache -> ~/.runite_rs/runescape
./rs2009-launcher reset-db --yes    # wipe accounts, saves and GE book
./rs2009-client                     # headless smoke test against a running server
```

Example smoke test / ejemplo:
```bash
./run-linux.sh &          # server in background
sleep 2 && ./rs2009-client
# expect the last line: SMOKE TEST PASSED
```

## Troubleshooting / Problemas frecuentes

- **"Port 43594 is already in use"** — another server (or the original
  2009Scape) is running; close it first. / Otro servidor ocupa el puerto.
- **"path contains spaces"** — move the folder (e.g. not `C:\Program Files\...`)
  or pass `--allow-spaces-in-path` to `run`. / Mueve la carpeta o usa la flag.
- **Java 8 not found** — install Java 8 or skip the graphics client; the
  headless server does not need Java. / El servidor no necesita Java; solo
  el cliente gráfico.
- **Database reset** — delete `game/data/global.db` (or `reset-db --yes`);
  everything is recreated on the next run. / Se recrea todo al arrancar.
