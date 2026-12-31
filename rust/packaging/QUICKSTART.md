# 2009Scape Rust — Quickstart / Guía rápida

## What is in this zip / Qué contiene este zip

| File | What it is / Qué es |
| --- | --- |
| `rs2009-launcher` (`.exe` on Windows) | Optional all-in-one launcher for singleplayer. |
| `rs2009-server` (`.exe` on Windows) | Standalone Rust world server; it does not open a client window. |
| `rs2009-client` (`.exe` on Windows) | The native graphical client (Rust + software renderer, no Java). |
| `run-windows.cmd` / `run-linux.sh` / `run-macos.sh` | One-click launcher script for your OS. |
| `game/` | Runtime data: `config.json`, `worldprops/`, item definitions, XTEA keys, the 530 `data/cache/` (when included), and the SQLite database in `game/data/global.db` (created on first run). |
| `QUICKSTART.md`, `LICENSE` | This guide + AGPL-3.0 license. |

**Requirements / Requisitos:** none. No Java, no GPU drivers — the client
renders in software. / **Ninguno**: sin Java y sin drivers de GPU.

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
chmod +x run-*.sh rs2009-launcher rs2009-server rs2009-client
./run-linux.sh        # or ./run-macos.sh on macOS
```

The launcher starts the server on ports **43594** (game), **5555** (world
list) and **43593** (JS5), then opens the native client window. Stop with
`Ctrl+C` (or close the window).
El launcher arranca el servidor en los puertos **43594 / 5555 / 43593** y
abre la ventana del cliente nativo. Para con `Ctrl+C`.

## Main menu / Menú principal

Choose **Play** to sign in or **Create account** for an empty form. The
server creates a new character on first login with its default configuration.
**Settings** lets you select English or Spanish for the menu, set sound and
brightness, and choose a fixed 765 × 503 or resizable window. Use the mouse,
arrows and Enter. Esc goes back. F10 logs out without closing the window.

Elige **Jugar** para entrar o **Crear cuenta** para abrir el formulario vacío.
El servidor local crea el personaje al iniciar sesión por primera vez con la
configuración predeterminada. En **Ajustes** puedes cambiar el idioma del menú,
el sonido, el brillo y el tamaño de la ventana. Usa el ratón o las flechas e
Intro. Esc vuelve atrás y F10 cierra la sesión sin cerrar la ventana.

## Start each program separately / Ejecutar por separado

Run these in two terminals from the package directory:

```bash
./rs2009-server --game-dir game
./rs2009-client --host 127.0.0.1 --port 43594 --cache-dir game/data/cache
```

Stop the server with Ctrl+C. It listens on loopback and saves to the same
`game/data/global.db` as the launcher. The experimental RT4 client mode uses
the original server's game port (43595 by default).

~~~bash
./rs2009-client --rt4 --host 127.0.0.1 --port 43595 --cache-dir game/data/cache
~~~

## Log in / Entrar al juego

- **Auto-create:** with the default `useAuth: false`, the **first login with
  any username/password creates the account and promotes it to admin**.
  La primera vez que entras con cualquier usuario/contraseña, la cuenta se
  crea sola y queda como administrador.
- Seeded admin account / cuenta precreada: user `2009Scape`, password `2009scape`.
- More admins later / más admins después:
  `rs2009-launcher grant-admin <username>` (after that account has logged in once).

## Controls / Controles

| Input / Entrada | Action / Acción |
| --- | --- |
| Left click | Walk; attack an NPC; pick up a ground item; chop/mine/fish a tree/rock/spot |
| Shift + click | Run to the target |
| Right click (item panel) | Drop an inventory item |
| Mouse wheel / arrows / WASD | Zoom / pan the camera |
| Enter | Chat (`::pos`, `::energy`, `::npcs`, `::home`) |
| I | Toggle the inventory + equipment panel (click equips) |

## The cache / La caché

The zip may already contain the real 530 cache (`game/data/cache/`), which
gives you the real Lumbridge map with real walls and collisions. If it
does not, download it with:

```bash
./rs2009-launcher fetch-cache        # ~90 MB from the upstream distribution
```

Without the cache the game still runs on the procedural fallback world.
Sin caché el juego funciona igualmente en el mundo procedural de respaldo.

## Original Java client (optional) / Cliente Java original (opcional)

The native Rust client is the default. For experimental RT4 login, use Java 8,
place your matching Java client in `game/client.jar` and set `"useRsa": true`
in `game/worldprops/default.json`. Put the server's matching PKCS#8 private
key in `game/data/rt4-private.pem`. Keep the key private. Point the Java client
at the RT4 listener (normally `127.0.0.1` port `43595`). For a fresh test world,
disable `GameSettings.tutorial_island` because character setup uses native packets.
Full Java gameplay remains unverified.

## Useful commands / Comandos útiles

```bash
./rs2009-launcher validate-config    # check game/config.json + worldprops
./rs2009-launcher init-db            # create/reset data dirs + SQLite schema
./rs2009-launcher fetch-cache        # download the real 530 cache (~90 MB)
./rs2009-launcher sync-cache         # copy game/data/cache -> ~/.runite_rs/runescape
./rs2009-launcher reset-db --yes     # wipe accounts, saves and GE book
./rs2009-client                      # open the native client directly
```

## Troubleshooting / Problemas frecuentes

- **"Port 43594 is already in use"** — another server (or the original
  2009Scape) is running; close it first. / Otro servidor ocupa el puerto.
- **"path contains spaces"** — move the folder (e.g. not `C:\Program Files\...`)
  or pass `--allow-spaces-in-path` to `run`. / Mueve la carpeta o usa la flag.
- **No window opens** — run `./rs2009-client` directly to see the client
  error; the server keeps running headless in the meantime. / Ejecuta
  `rs2009-client` a mano para ver el error.
- **Database reset** — delete `game/data/global.db` (or `reset-db --yes`);
  everything is recreated on the next run. / Se recrea todo al arrancar.
