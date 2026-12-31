# 2009Scape — Rust Rewrite

A Rust rewrite of the [2009Scape Singleplayer Edition](https://gitlab.com/2009scape/singleplayer):
the full **game client + server + database** stack so you can play 2009Scape
offline on your PC — no Java, no MySQL, no GPU drivers.

```
┌────────────┐   43594 game      ┌──────────────┐
│  rs2009-   │◄─────────────────►│   rs2009-    │
│  client    │   5555 worldlist  │   server     │──► SQLite (accounts, saves,
│ (Rust GUI) │   43593 JS5 cache │ (600ms ticks)│    highscores, GE)
└────────────┘                   └──────┬───────┘
                                        └──► 530 cache (real Lumbridge map,
                                             terrain + wall collisions)
```

## Play / Jugar — 3 steps

1. **Download** a zip for your OS from
   [Releases](https://github.com/lavilao/2009scape-rust-rewrite/releases)
   (or the *Build binaries* workflow artifact under the repo's **Actions**
   tab if no Release is published yet). Descarga el zip de tu sistema.
2. **Unzip** into a folder **without spaces** in its path
   (e.g. `C:\Games\2009scape-rust`). Descomprime en una ruta sin espacios.
3. **Run**: double-click `run-windows.cmd`, or `./run-linux.sh` /
   `./run-macos.sh` in a terminal. Ejecuta el script de tu sistema.

The native client opens on the **main menu**. Choose **Play** to sign in,
**Create account** to start with a blank form, **Settings** for language,
sound, brightness and window size, or **Quit**. Use the mouse or the arrow
keys and Enter. Esc goes back. F10 logs out and returns to the menu. The
local server keeps your save in `game/data/global.db`. See the
[quickstart](rust/packaging/QUICKSTART.md) for the optional Java client.

El cliente abre el **menú principal**. Elige **Jugar**, **Crear cuenta**,
**Ajustes** o **Salir**. Puedes cambiar el idioma del menú en Ajustes.
Usa el ratón o las flechas e Intro. Esc vuelve atrás y F10 cierra la sesión.

**If your zip has no cache** (the download step can fail in CI), the game
still runs on the procedural world; get the real map with:

```bash
./rs2009-launcher fetch-cache     # ~90 MB from the upstream distribution
```

### Accounts / Cuentas

- Default `useAuth: false`: the **first login with any username/password
  auto-creates the account and makes it admin** (`noauthDefaultAdmin`).
  La primera cuenta que entra se crea sola y queda como administradora.
- Seeded admin: user `2009Scape`, password `2009scape`.
- Promote later accounts: `rs2009-launcher grant-admin <name>` (after they
  have logged in once).

With the 530 cache installed, a **new** character opens the character designer
on Tutorial Island. Choose your mouse, gender, head and body, then follow the
instructors. Skills begin at level 1 except Hitpoints (level 10, as in the
original). Existing characters keep their saved levels, items and positions.
The original Skippy is the shortcut to the final instructor. The native tutorial
uses the original map, stage numbers and objectives, but adapts dialogues and
interface actions to the Rust client rather than running the original CS2 VM.

### Run the client and server separately

The launcher is optional. From the extracted release directory, use separate
terminals (on Windows, add `.exe`):

```bash
./rs2009-server --game-dir game
./rs2009-client --host 127.0.0.1 --port 43594 --cache-dir game/data/cache
```

The server binds to loopback. `--game-port`, `--world-list-port`, and
`--js5-port` override the values from `game/config.json`; pass the matching
`--port` to the client. Stop the server with Ctrl+C. Don't start it and the
all-in-one launcher against the same ports and save directory.

**Experimental Java interoperability** is available through a separate RT4
listener and client mode. See the [configuration and tested features](docs/rt4-compatibility.md).

### Controls / Controles

| Input | Action |
| --- | --- |
| Left click | Walk (A* pathfinding around walls) · attack an NPC · pick up a drop · chop/mine/fish |
| Shift + click | Run to the target (uses run energy) |
| Right click (item panel) | Drop an inventory item |
| Arrows (3D) · mouse wheel | Orbit the camera (yaw/pitch) · zoom in/out |
| WASD · wheel · arrows (2D fallback) | Pan · zoom the top-down camera |
| Enter | Chat, or commands (see below) |
| I | Toggle inventory + equipment (left-click: eat / bury / light / cook / equip by item type, right-click: drop) |
| B | Bank panel (click withdraw 1, right-click take all; pack clicks deposit) |
| Q | Paged quest journal, requirements, objectives and rewards |
| 1–4 | Pick a dialogue option |
| X / Esc | Close the shop / panels |
| J | [Music](docs/jukebox.md) · unlocked tracks, manual selection, Auto and Stop |
| M | Mute / unmute music |
| F10 | Log out and return to the menu |
| Map beside the minimap | Pan, zoom, track your position and change floors. See [world map](docs/world-map.md). |

**Bank controls.** Press B or speak to a banker. Click an empty tab to name it. Right-click a tab to rename it or submit an empty name to remove it. Drag an item to a tab or another row. Scroll with the wheel. Insert mode keeps a placeholder when you withdraw the last item. Click a zero row to release it. Notes mode uses certificate pairs from index 19, with a fallback for matching adjacent entries in the bundled item data. A PIN prompts on login and stays active during a pending deletion.

**Chat commands:** `::pos` `::energy` `::npcs` `::home` `::bank` `::quest`
`::pray attack|strength|defence|off` (prayer boosts, drains points)
`::spell wind|water|earth|fire|off` (combat spell; runes consumed per cast).

The client renders in 3D (real terrain from the cache) whenever a GPU is
available; `--renderer sw` forces the software top-down view (what CI and
headless machines use).

### Friends, private messages and clans

Use **All**, **Game**, **Public**, **Private**, **Clan** or **Trade** below the chat
box to filter recent messages. Switching filters keeps the same history and
privacy settings. Assist and reporting are unavailable in the local world.

In the native client, open **Friends** to add a name, check the player's world or
send a private message by clicking a row. The private mode controls both presence
and incoming messages. **Split** shows whispers above the chatbox. **Ignore**
blocks public speech, private and clan messages, and new trade requests. Use the
x beside a contact to remove it. These settings are part of the character save.

Open **Clan** to create a channel or join by the owner's account name. Type
a slash (/) before a message to speak in the channel. The owner can
click a member to cycle ranks, use **Clan setup** to assign offline ranks and set
minimum talk and kick ranks, or remove a rank with the x in setup. The x in the
member list kicks a lower-ranked member for one hour of server uptime. Channels
remain usable while their owners are offline.

The chat commands also work directly. For example, use "::friend Alex", "::pm Alex:Hi",
"::private friends", "::split on", "::ignore Sam", "::create Owls", "::join Alex",
"::rank Captain Sam", "::talkrank Recruit", "::kickrank General", "::kick Sam" or "::leave".

### Grand Exchange

Talk to a clerk at the central desk northwest of Varrock. Pick **Buy** or
**Sell** in a free slot and search by name or item ID. Select the quantity or
price field to replace its value. The guide button resets the price, and the
percentage buttons adjust it. Confirm the offer to reserve coins or items.
Use **View / collect** to collect proceeds, recover a price difference or cancel
the unfilled part. If your pack fills up, the remainder stays in the slot.

## What works

| Piece | State | Issue |
| --- | --- | --- |
| Server | 600 ms tick engine, ISAAC login, JS5 fileserver, world list, movement (run energy), melee combat with real maxHit, XP + level-ups, NPC spawns/wander/retaliate/respawn | [#29](https://github.com/lavilao/2009scape-rust-rewrite/issues/29), [#30](https://github.com/lavilao/2009scape-rust-rewrite/issues/30) |
| Ground items | NPC drop tables, loot on the ground, click to pick up, 5-minute despawn | [#31](https://github.com/lavilao/2009scape-rust-rewrite/issues/31) |
| Item system | 11,958 definitions from the upstream `item_configs.json`, inventory + equipment on the wire, equip/unequip/drop, level requirements, strength bonuses feeding maxHit | [#32](https://github.com/lavilao/2009scape-rust-rewrite/issues/32) |
| Trainable skills | Woodcutting (tree/oak), mining (copper/tin/iron/clay), fishing (net), cooking (burn curve, fire or range), firemaking (fires burn out), smithing (smelt + anvil), crafting (spin wool) — tools, level gates, depletion/regrow, food heals, level-up messages | [#33](https://github.com/lavilao/2009scape-rust-rewrite/issues/33), [#44](https://github.com/lavilao/2009scape-rust-rewrite/issues/44) |
| [Slayer](docs/slayer.md) | Six masters, 48 task families, combat requirements, streak rewards, Slayer helmet and dungeon access | [#68](https://github.com/lavilao/2009scape-rust-rewrite/issues/68) |
| Bank | 250 slots, nine named tabs, drag to file or reorder, insert/swap, placeholders, notes, deposit boxes and a four-digit PIN with a seven-day removal delay | [#43](https://github.com/lavilao/2009scape-rust-rewrite/issues/43), [#94](https://github.com/lavilao/2009scape-rust-rewrite/issues/94) |
| Farming | 44 personal patches, offline growth, compost bins, disease and cures, protection payments, tool storage and harvest XP. See the [field guide](docs/farming.md) | [#69](https://github.com/lavilao/2009scape-rust-rewrite/issues/69) |
| Hunter | [Trap sites, falconry, butterflies and implings](docs/hunter.md) | [#74](https://github.com/lavilao/2009scape-rust-rewrite/issues/74) |
| Summoning | [Six familiars, scrolls, cargo, cats and dogs](docs/summoning.md) | [#76](https://github.com/lavilao/2009scape-rust-rewrite/issues/76) |
| Magic | [44 Standard, 24 Ancient and 17 Lunar spells](docs/magic.md), including teleports and item transformations | [#78](https://github.com/lavilao/2009scape-rust-rewrite/issues/78) |
| Construction | [Private houses](docs/construction.md) with four room types, furniture, flatpacks and a saved grid | [#72](https://github.com/lavilao/2009scape-rust-rewrite/issues/72) |
| World map | [Live marker, panning, zoom, floors, underground view and selected place labels](docs/world-map.md) | [#88](https://github.com/lavilao/2009scape-rust-rewrite/issues/88) |
| Preferences | Music and effects, brightness, roof visibility, fixed or resizable window, mouse controls, split chat and an emote tab | [#93](https://github.com/lavilao/2009scape-rust-rewrite/issues/93) |
| Fixed HUD | Interface 548 layout, chat, status orbs, minimap, compass and tab buttons, with a fallback when local sprites are unavailable | [#62](https://github.com/lavilao/2009scape-rust-rewrite/issues/62) |
| Effects | [Local sequence sounds and synthesized fallback effects](docs/effects.md) for doors, combat, gathering and level gains | [#64](https://github.com/lavilao/2009scape-rust-rewrite/issues/64) |
| [Town services](docs/towns.md) | Type **::town** for local shops and facilities. Sixteen locations with crafting, gathering and prayer sites. Wilderness teleports enforce level 20 or 30 before consuming charges. | #104 |
| [Achievement diaries](docs/diaries.md) | Open Quests and choose Diaries to track 48 tasks in six regions and claim tier rewards. | #79 |
| [Capes](docs/capes.md) | Skill masters, hoods, trimming, emotes and perks. The quest cape requires 270 points, beyond the current playable journal. | #96 |
| [Treasure Trails](docs/treasure-trails.md) | Three original clue routes, a sliding puzzle, reward caskets and five encounters while gathering. | #102 |
| Quests | **19 F2P quests** with dialogue trees, journal and rewards, all persisted. Batch 1-2 around Lumbridge: Cook's Assistant, Sheep Shearer, Romeo & Juliet, The Restless Ghost, Doric's Quest, Rune Mysteries (research relay with stage items), Imp Catcher (875 Magic XP + amulet of accuracy), Goblin Diplomacy (5 QP + gold bar; kill goblins, buy Aggie's dyes, dye the mail), Witch's Potion (325 Magic XP), Ernest the Chicken (4 QP + 300 coins), Pirate's Treasure (2 QP + the 450-coin treasure). Batch 3 (#58) at the real world locations: Myths of the White Lands (the yeti's antique lamp — rub it for 500 XP), Black Knights' Fortress (**12 QP gate**; spoil the cauldron with a cabbage), Vampire Slayer (beer → stake → Count Draynor), Shield of Arrav (Baraek's fee, the Black Arms' shield half, the museum's 1200 coins), Demon Slayer (Traiborn's 25 bones, Rovin's key, Silverlight — Delrith is immune without it), The Knight's Sword (**10 Mining gate**; blurite rock, Thurgo's sword, 12,725 Smithing XP), Prince Ali Rescue (Ned's wig and rope, 3 beers for Joe, tie up Keli, the bone key), Dragon Slayer (**33 QP gate** for the Champions' Guild; the Duke's anti-dragon shield, the Oracle's riddle, Melzar's map part, Wormbrain's 10,000-coin fee, Klarense's ship — Elvarg refuses combat without the shield equipped; 18,650 Strength + 18,650 Defence XP). The Blood Pact is 2010 content (Xenia and the Catacombs are post-530), so it is not part of this port — same as the Java 2009Scape | [#47](https://github.com/lavilao/2009scape-rust-rewrite/issues/47), [#53](https://github.com/lavilao/2009scape-rust-rewrite/issues/53), [#58](https://github.com/lavilao/2009scape-rust-rewrite/issues/58) |
| Regional adventures | 61 additional native routes across [Asgarnia](docs/asgarnia.md), [the desert](docs/desert.md), [Misthalin](docs/misthalin.md), [Kandarin](docs/kandarin.md) and [other regions](docs/islands.md). The journal tracks stages, requirements and rewards. | #80, #81, #83, #86, #87 |
| Minigames | [Barrows and the mage arenas](docs/arenas.md), [seven competition boards](docs/competition.md) and [eleven skilling games](docs/skilling-games.md). The guides explain the native rules and payouts. | #82, #84, #85 |
| [Activities](docs/activities.md) | Champion scrolls, weekly penguins, shooting stars, jobs, the barcrawl and seasonal visitors | #103 |
| Doors | Real Door/Gate locs from the cache l-files toggle open/closed (collision follows); you can walk into the castle | [#45](https://github.com/lavilao/2009scape-rust-rewrite/issues/45) |
| Combat styles | Melee, elemental strikes and ranged combat with tiered arrows, crossbow bolts, thrown weapons and Ava’s devices. Use **Combat** to choose Accurate, Rapid or Long range. Click the energy bar or type `::special` to activate the dragon dagger, magic shortbow or granite maul special. Quick Smash requires an active target. | [#48](https://github.com/lavilao/2009scape-rust-rewrite/issues/48), [#73](https://github.com/lavilao/2009scape-rust-rewrite/issues/73) |
| Prayer | Bury bones for XP; `::pray` attack/strength/defence boosts (+15%) drain prayer points | [#49](https://github.com/lavilao/2009scape-rust-rewrite/issues/49) |
| Minimap | Real terrain colours + player/NPC/loot dots, click-to-walk | [#50](https://github.com/lavilao/2009scape-rust-rewrite/issues/50) |
| Real map + pathfinding | XTEA-decrypted 530 cache: terrain **and** `l`-file walls/corners; A* with corner clipping — you cannot walk through the Lumbridge castle | [#34](https://github.com/lavilao/2009scape-rust-rewrite/issues/34) |
| 3D renderer (GPU) | wgpu backend (ADR 001): real 3D terrain mesh from the cache (heights + palette, per-face RS lighting), RS-style orbit camera (arrows/wheel), ray picking so click-to-walk/attack/pickup works on the 3D world, HUD alpha-composited on top; automatic software fallback (`--renderer sw`) | [#38](https://github.com/lavilao/2009scape-rust-rewrite/issues/38)–[#40](https://github.com/lavilao/2009scape-rust-rewrite/issues/40) |
| World objects in 3D | the region's `l`-file locs render as **real cache models** (castle walls, fences, scenery) — 45,460 of the cache's 45,469 model files decode byte-exactly; trees/rocks/fishing spots draw their true models, depleted trees become the real tree stump | [#41](https://github.com/lavilao/2009scape-rust-rewrite/issues/41) |
| Real models + animations | NPCs and the player are real composite models with recolours, animated with real cache sequences (skeletons + framemaps, upstream label transforms): idle/walk per NPC type, player attack animation, and RT4 eight-way facing with the cached player walk/turn/run sequences | [#42](https://github.com/lavilao/2009scape-rust-rewrite/issues/42) |
| Real 530 interfaces everywhere | The widget engine decodes the real IF definitions from cache index 3 — 834 groups / 31,622 components parse (IF1 + the 2008-HD IF3 format) — **and the real sprites from index 8** (the 435-series tail-first pack layout; all 1,709 packs decode). The quest journal draws through interface 275; **the bank renders behind the real interface 762 frame** ("Bank of RuneScape" header and stone interior sprites) and **the shop behind interface 60**; **the login screen shows the real 956x503 title artwork and the logo**; **the bottom tab strip shows the 14 real interface-746 tab icons** (follower, combat, skills, quest, inventory, equipment, prayer, magic, friends, ignore, clan, settings, emotes, and music; Tutorial Island still unlocks tabs as you progress); **the minimap shows the original compass, dots, and health/prayer/run/summoning orbs**; **right-click opens the Java-style context menu** ("Choose Option" header, Attack/Talk-to/Take/Walk here/Cancel with yellow targets). Custom panels remain as the no-cache fallback | [#56](https://github.com/lavilao/2009scape-rust-rewrite/issues/56), [#57](https://github.com/lavilao/2009scape-rust-rewrite/issues/57) |
| Native client | winit window, wgpu GPU renderer with software fallback, login screen, world render from cache with procedural fallback, HUD (chat, position, energy, FPS), NPC/ground-item/object overlays + labels, inventory panel | [#24](https://github.com/lavilao/2009scape-rust-rewrite/issues/24)–[#28](https://github.com/lavilao/2009scape-rust-rewrite/issues/28) |
| Launcher | `run / init-db / reset-db / grant-admin / validate-config / sync-cache / fetch-cache`; boots the native client (the legacy `client.jar` launch option does not imply wire compatibility) | [#35](https://github.com/lavilao/2009scape-rust-rewrite/issues/35) |
| Database | SQLite port of the MariaDB `global.sql`: bcrypt accounts, saves, 24-skill highscores, GE offers, world rows — no mysqld | [#3](https://github.com/lavilao/2009scape-rust-rewrite/issues/3) |
| Grand Exchange | Six persistent offer slots, price-time matching, singleplayer autostock and partial collection | [#4](https://github.com/lavilao/2009scape-rust-rewrite/issues/4) |
| Music | A GeneralUser GS SoundFont is included in the release packages, and the real 530 soundtrack plays: the packed-MIDI tracks of cache index 6 (668/668 decode — RuneLite TrackLoader format ported to Rust) synthesized through GeneralUser GS (SoundFont) and streamed via cpal; the login screen plays *Scape Main*, `--mute` disables it; `fetch-cache` downloads the soundfont (~31 MB) | [#54](https://github.com/lavilao/2009scape-rust-rewrite/issues/54) |
| [Area music and jukebox](docs/jukebox.md) | 643 regions, 15 special zones and saved discoveries. The local 530 catalogue lists 668 files, including 576 distinct tracks with nonblank titles from the button table. | #55, #89 |

## What is still ahead

- **Client comparisons** — verify the fixed HUD and action sounds against an
  installed revision 530 cache. The full map uses selected destination labels.
- **Quest progression** — the journal has 80 entries including miniquests. A new character can earn at most 144 points before While Guthix Sleeps, which requires 270. Several routes condense the original stages and locations.
- **RT4 gameplay** — the [length audit](docs/rt4-audit.md) checks all 512 table entries. Some actions, interface updates and equipment details still need support. A full reference gameplay session remains unverified.

## Build from source

```bash
cd rust
cargo build --release
./target/release/rs2009-launcher --game-dir game fetch-cache   # optional, real map
./target/release/rs2009-launcher --game-dir game run           # server + client
```

Ports come from `game/config.json`: game **43594**, world list **5555**,
JS5 **43593** (the real singleplayer defaults).

## Development

```bash
cd rust
cargo test --workspace        # Includes live client↔server tests
                              # login → walk → ::pos → kill a Man → loot →
                              # equip → chop a tree for logs + XP → logout,
                              # plus: a full Romeo & Juliet quest run,
                              # bank deposit surviving relogin, shop trade
# real-cache 3D terrain verification (needs a 530 cache dir):
RS2009_CACHE=/path/to/cache cargo test -p rs2009-client --test terrain3d -- --ignored
cargo fmt --all -- --check
cargo clippy --workspace
```

The e2e test doubles as the feature demo (`rust/crates/rs2009-client/tests/integration.rs`).

## Architecture

```
rust/
├── crates/
│   ├── rs2009-config/    # config.json + worldprops (JSON & INI) parsing
│   ├── rs2009-protocol/  # 530-era data + Rust-native wire protocol: buffers (BE/LE/ME,
│   │                     #   smart types, bit access), ISAAC (+50 rule),
│   │                     #   JS5, login blocks, world list, game packets,
│   │                     #   cache reader (XTEA, terrain, locs, models,
│   │                     #   definitions, animation frames)
│   ├── rs2009-db/        # SQLite port of global.sql; bcrypt auth, saves, GE
│   ├── rs2009-server/    # tick engine, net, login service, JS5 fileserver,
│   │                     #   world/combat/skills/skilling/movement (A*),
│   │                     #   items, ground items, GE order book
│   ├── rs2009-launcher/  # CLI: run / init-db / reset-db / grant-admin /
│   │                     #   validate-config / sync-cache / fetch-cache
│   └── rs2009-client/    # native graphical client (winit + wgpu with
│                         #   softbuffer fallback; 3D terrain + real
│                         #   objects/models/animations, RS-style camera +
│                         #   picking — see docs/adr/001) and the headless
│                         #   smoke paths for CI e2e
└── game/                 # real config.json, worldprops/, data/
                          #   (item_configs.json, xteas.json, cache/ opt.)
```

### Native protocol and experimental RT4 transport

RT4 uses a separate login, packet table and scene codec. The details below describe the native transport.

The native client and server share custom gameplay opcodes. An original
client must use the RT4 listener. See the [compatibility matrix](docs/rt4-compatibility.md)
for the tested clients, packets and limitations. The native implementation
uses the following reference formats.

- ISAAC session derivation (`session_seed = server_seed ^ client_key`) —
  matches Hyperion's `RS2LoginDecoder` bit-for-bit
- Cache format: 6-byte index records, 520-byte sectors, XTEA region
  decryption (upstream `XTEACryption`), the nested-loop `l`-file loc
  format (upstream `LandscapeParser`) and the wall-bit clipping layout
  (upstream `ChunkFlags`)
- Model/definition formats verified byte-exact against the real cache:
  both model generations in index 7 (the old 18-byte header and the
  `FF FF`-trailer type-1 format), loc/npc/sequence definitions in
  indexes 16/18/20 (packed /256 and /128), skeletons (idx 0) and
  framemaps (idx 1) — 45,460 of 45,469 models decode cleanly
- maxHit formula `(level+9) * (bonus+64) / 640` with Java integer division,
  pinned by anchors (1 str → 1, 99 str → 10)

## License

AGPL-3.0-or-later — same as upstream 2009Scape. See [LICENSE](LICENSE).
