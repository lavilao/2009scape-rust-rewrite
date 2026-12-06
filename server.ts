import express from 'express';
import fs from 'fs';
import net from 'net';
import path from 'path';
import { fileURLToPath } from 'url';
import zlib from 'zlib';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const RUST_ROOT = path.resolve(__dirname, 'rust');
const STATE_DIR = path.resolve(__dirname, 'data');
const STATE_FILE = path.join(STATE_DIR, 'singleplayer-state.json');

interface TileCoord {
  x: number;
  y: number;
  plane: number;
}

interface ClientConfig {
  ip_management: string;
  ip_address: string;
  world: number;
  server_port: number;
  wl_port: number;
  js5_port: number;
  ui_scale: number;
  fps: number;
}

interface WorldProps {
  log_level: string;
  secret_key: string;
  preload_map: boolean;
  use_auth: boolean;
  persist_accounts: boolean;
  noauth_default_admin: boolean;
  world_name: string;
  name_ge: string;
  world_id: number;
  members: boolean;
  activity: string;
  new_player_location: string;
  home_location: string;
  enable_bots: boolean;
  max_adv_bots: number;
  revenant_population: number;
  xp_rates_enabled: boolean;
  default_xp_rate: number;
  ironman_enabled: boolean;
  runecrafting_formula_revision: number;
  data_path: string;
}

interface ItemStack {
  itemId: number;
  name: string;
  quantity: number;
}

interface PlayerSave {
  username: string;
  rights: number; // 0 = Standard, 1 = Mod, 2 = Admin
  isHardcoreIronman: boolean;
  xpRate: number;
  location: TileCoord;
  locationName: string;
  skillsXp: Record<string, number>;
  coins: number;
  inventory: ItemStack[];
  bank: ItemStack[];
}

interface GrandExchangeOffer {
  offerId: number;
  itemId: number;
  itemName: string;
  isBuy: boolean;
  unitPrice: number;
  quantity: number;
  completed: number;
  createdAt: string;
}

interface LauncherLogEntry {
  id: number;
  timestamp: string;
  level: 'INFO' | 'WARN' | 'ERROR';
  component: string;
  message: string;
}

interface SingleplayerState {
  dbInitialized: boolean;
  cacheSynced: boolean;
  serverRunning: boolean;
  tickCount: number;
  installPath: string;
  clientConfig: ClientConfig;
  worldProps: WorldProps;
  player: PlayerSave;
  grandExchange: {
    nextOfferId: number;
    guidePrices: Record<string, { itemId: number; name: string; price: number }>;
    offers: GrandExchangeOffer[];
  };
  launcherLogs: LauncherLogEntry[];
}

const SKILL_NAMES = [
  'Attack',
  'Defence',
  'Strength',
  'Hitpoints',
  'Ranged',
  'Prayer',
  'Magic',
  'Cooking',
  'Woodcutting',
  'Fletching',
  'Fishing',
  'Firemaking',
  'Crafting',
  'Smithing',
  'Mining',
  'Herblore',
  'Agility',
  'Thieving',
  'Slayer',
  'Farming',
  'Runecrafting',
  'Hunter',
  'Construction',
  'Summoning',
] as const;

function xpForLevel(level: number): number {
  if (level <= 1) return 0;
  const clamped = Math.min(99, level);
  let points = 0;
  for (let l = 1; l < clamped; l++) {
    points += Math.floor(l + 300 * Math.pow(2, l / 7));
  }
  return Math.floor(points / 4);
}

function levelForXp(xp: number): number {
  for (let lvl = 99; lvl >= 1; lvl--) {
    if (xp >= xpForLevel(lvl)) return lvl;
  }
  return 1;
}

function createInitialSkills(): Record<string, number> {
  const skills: Record<string, number> = {};
  for (const name of SKILL_NAMES) {
    skills[name] = name === 'Hitpoints' ? xpForLevel(10) : 0;
  }
  return skills;
}

function createDefaultState(): SingleplayerState {
  const now = new Date().toISOString();
  return {
    dbInitialized: true,
    cacheSynced: true,
    serverRunning: false,
    tickCount: 0,
    installPath: '/opt/2009scape-singleplayer-rust',
    clientConfig: {
      ip_management: 'localhost',
      ip_address: 'localhost',
      world: 1,
      server_port: 43594,
      wl_port: 43595,
      js5_port: 43595,
      ui_scale: 1,
      fps: 60,
    },
    worldProps: {
      log_level: 'silent',
      secret_key: '2009scape_development',
      preload_map: false,
      use_auth: false,
      persist_accounts: false,
      noauth_default_admin: true,
      world_name: '2009Scape',
      name_ge: 'Grand Exchange',
      world_id: 1,
      members: true,
      activity: '2009Scape Classic.',
      new_player_location: '2524,5002,0',
      home_location: '3222,3218,0',
      enable_bots: true,
      max_adv_bots: 100,
      revenant_population: 30,
      xp_rates_enabled: true,
      default_xp_rate: 5.0,
      ironman_enabled: true,
      runecrafting_formula_revision: 581,
      data_path: 'data',
    },
    player: {
      username: 'adventurer',
      rights: 2,
      isHardcoreIronman: false,
      xpRate: 5.0,
      location: { x: 3222, y: 3218, plane: 0 },
      locationName: 'Lumbridge Courtyard',
      skillsXp: createInitialSkills(),
      coins: 25000,
      inventory: [
        { itemId: 1351, name: 'Bronze axe', quantity: 1 },
        { itemId: 1265, name: 'Bronze pickaxe', quantity: 1 },
        { itemId: 303, name: 'Small fishing net', quantity: 1 },
        { itemId: 1436, name: 'Rune essence', quantity: 14 },
      ],
      bank: [
        { itemId: 995, name: 'Coins', quantity: 150000 },
        { itemId: 4151, name: 'Abyssal whip', quantity: 1 },
        { itemId: 1511, name: 'Logs', quantity: 24 },
      ],
    },
    grandExchange: {
      nextOfferId: 2,
      guidePrices: {
        '1511': { itemId: 1511, name: 'Logs', price: 24 },
        '436': { itemId: 436, name: 'Copper ore', price: 55 },
        '317': { itemId: 317, name: 'Raw shrimps', price: 18 },
        '556': { itemId: 556, name: 'Air rune', price: 12 },
        '4151': { itemId: 4151, name: 'Abyssal whip', price: 1650000 },
      },
      offers: [
        {
          offerId: 1,
          itemId: 556,
          itemName: 'Air rune',
          isBuy: true,
          unitPrice: 12,
          quantity: 100,
          completed: 100,
          createdAt: now,
        },
      ],
    },
    launcherLogs: [
      {
        id: 1,
        timestamp: now,
        level: 'INFO',
        component: 'rs2009_launcher',
        message: 'Loaded config.json and worldprops/default.conf (World 1, ports 43594/43595)',
      },
      {
        id: 2,
        timestamp: now,
        level: 'INFO',
        component: 'rs2009_server',
        message: 'Grand Exchange local database ready at data/eco/grandexchange.db',
      },
    ],
  };
}

function loadState(): SingleplayerState {
  if (!fs.existsSync(STATE_DIR)) {
    fs.mkdirSync(STATE_DIR, { recursive: true });
  }
  if (!fs.existsSync(STATE_FILE)) {
    const initial = createDefaultState();
    fs.writeFileSync(STATE_FILE, JSON.stringify(initial, null, 2));
    return initial;
  }
  try {
    const raw = fs.readFileSync(STATE_FILE, 'utf8');
    return JSON.parse(raw) as SingleplayerState;
  } catch {
    const initial = createDefaultState();
    fs.writeFileSync(STATE_FILE, JSON.stringify(initial, null, 2));
    return initial;
  }
}

function saveState(state: SingleplayerState): void {
  if (!fs.existsSync(STATE_DIR)) {
    fs.mkdirSync(STATE_DIR, { recursive: true });
  }
  fs.writeFileSync(STATE_FILE, JSON.stringify(state, null, 2));
}

function appendLog(
  state: SingleplayerState,
  level: 'INFO' | 'WARN' | 'ERROR',
  component: string,
  message: string,
): void {
  const nextId = state.launcherLogs.length > 0
    ? state.launcherLogs[state.launcherLogs.length - 1].id + 1
    : 1;
  state.launcherLogs.push({
    id: nextId,
    timestamp: new Date().toISOString(),
    level,
    component,
    message,
  });
  if (state.launcherLogs.length > 80) {
    state.launcherLogs = state.launcherLogs.slice(-80);
  }
}

function parseCoord(raw: string): TileCoord | null {
  const parts = raw.split(',').map((s) => s.trim());
  if (parts.length !== 3) return null;
  const x = Number(parts[0]);
  const y = Number(parts[1]);
  const plane = Number(parts[2]);
  if (!Number.isInteger(x) || !Number.isInteger(y) || !Number.isInteger(plane)) return null;
  if (x < 0 || x > 16383 || y < 0 || y > 16383 || plane < 0 || plane > 3) return null;
  return { x, y, plane };
}

function checkPortAvailable(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const server = net.createServer();
    server.once('error', () => resolve(false));
    server.once('listening', () => {
      server.close(() => resolve(true));
    });
    server.listen(port, '127.0.0.1');
  });
}

interface RustFileMeta {
  path: string;
  size: number;
  lines: number;
  crate: string;
}

function walkRustFiles(dir: string, relBase = ''): RustFileMeta[] {
  if (!fs.existsSync(dir)) return [];
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  const results: RustFileMeta[] = [];
  for (const entry of entries) {
    if (entry.name === 'target') continue;
    const full = path.join(dir, entry.name);
    const rel = relBase ? `${relBase}/${entry.name}` : entry.name;
    if (entry.isDirectory()) {
      results.push(...walkRustFiles(full, rel));
    } else if (entry.isFile()) {
      const content = fs.readFileSync(full, 'utf8');
      const parts = rel.split('/');
      const crate = parts[0] === 'crates' && parts[1] ? parts[1] : 'workspace';
      results.push({
        path: rel,
        size: Buffer.byteLength(content, 'utf8'),
        lines: content.split('\n').length,
        crate,
      });
    }
  }
  return results.sort((a, b) => a.path.localeCompare(b.path));
}

function createUstarTarGz(rootDir: string, prefix: string): Buffer {
  const files = walkRustFiles(rootDir);
  const chunks: Buffer[] = [];

  for (const file of files) {
    const fullPath = path.join(rootDir, file.path);
    const data = fs.readFileSync(fullPath);
    const archivePath = `${prefix}/${file.path}`;
    const header = Buffer.alloc(512, 0);

    header.write(archivePath.slice(0, 100), 0, 'utf8');
    header.write('0000644\0', 100, 'ascii');
    header.write('0000000\0', 108, 'ascii');
    header.write('0000000\0', 116, 'ascii');
    header.write(`${data.length.toString(8).padStart(11, '0')}\0`, 124, 'ascii');
    header.write(`${Math.floor(Date.now() / 1000).toString(8).padStart(11, '0')}\0`, 136, 'ascii');
    header.write('        ', 148, 'ascii');
    header.write('0', 156, 'ascii');
    header.write('ustar\0', 257, 'ascii');
    header.write('00', 263, 'ascii');

    let checksum = 0;
    for (let i = 0; i < 512; i++) {
      checksum += header[i];
    }
    header.write(`${checksum.toString(8).padStart(6, '0')}\0 `, 148, 'ascii');

    chunks.push(header);
    chunks.push(data);
    const remainder = data.length % 512;
    if (remainder !== 0) {
      chunks.push(Buffer.alloc(512 - remainder, 0));
    }
  }

  chunks.push(Buffer.alloc(1024, 0));
  return zlib.gzipSync(Buffer.concat(chunks));
}

function addInventoryItem(inv: ItemStack[], itemId: number, name: string, qty: number): void {
  const existing = inv.find((item) => item.itemId === itemId);
  if (existing) {
    existing.quantity += qty;
  } else {
    inv.push({ itemId, name, quantity: qty });
  }
}

async function startServer() {
  const app = express();
  app.use(express.json());

  app.get('/api/rust/files', (_req, res) => {
    const files = walkRustFiles(RUST_ROOT);
    res.json({ files });
  });

  app.get('/api/rust/file', (req, res) => {
    const rel = String(req.query.path ?? '');
    if (!rel || rel.includes('..') || path.isAbsolute(rel)) {
      res.status(400).json({ error: 'Invalid file path' });
      return;
    }
    const target = path.resolve(RUST_ROOT, rel);
    if (!target.startsWith(RUST_ROOT + path.sep) || !fs.existsSync(target)) {
      res.status(404).json({ error: 'Rust source file not found' });
      return;
    }
    const content = fs.readFileSync(target, 'utf8');
    res.json({ path: rel, content });
  });

  app.get('/api/rust/bundle.tar.gz', (_req, res) => {
    const archive = createUstarTarGz(RUST_ROOT, '2009scape-singleplayer-rust');
    res.setHeader('Content-Type', 'application/gzip');
    res.setHeader(
      'Content-Disposition',
      'attachment; filename="2009scape-singleplayer-rust.tar.gz"',
    );
    res.send(archive);
  });

  app.get('/api/state', (_req, res) => {
    const state = loadState();
    res.json(state);
  });

  app.post('/api/config', (req, res) => {
    const state = loadState();
    const { clientConfig, worldProps, installPath } = req.body as {
      clientConfig?: Partial<ClientConfig>;
      worldProps?: Partial<WorldProps>;
      installPath?: string;
    };

    const nextClient: ClientConfig = { ...state.clientConfig, ...clientConfig };
    const nextWorld: WorldProps = { ...state.worldProps, ...worldProps };

    if (
      !Number.isInteger(nextClient.server_port) ||
      nextClient.server_port <= 0 ||
      nextClient.server_port > 65535 ||
      !Number.isInteger(nextClient.wl_port) ||
      nextClient.wl_port <= 0 ||
      nextClient.wl_port > 65535
    ) {
      res.status(400).json({ error: 'TCP ports must be integers between 1 and 65535.' });
      return;
    }

    if (nextClient.server_port === nextClient.wl_port) {
      res.status(400).json({
        error: `server_port (${nextClient.server_port}) must not collide with wl_port (${nextClient.wl_port}).`,
      });
      return;
    }

    const maxRate = state.player.isHardcoreIronman ? 10.0 : 5.0;
    if (
      typeof nextWorld.default_xp_rate !== 'number' ||
      nextWorld.default_xp_rate <= 0 ||
      nextWorld.default_xp_rate > maxRate
    ) {
      res.status(400).json({
        error: `default_xp_rate (${nextWorld.default_xp_rate}) exceeds maximum (${maxRate}x) for ${
          state.player.isHardcoreIronman ? 'Hardcore Ironman' : 'Standard'
        } mode.`,
      });
      return;
    }

    if (!parseCoord(nextWorld.new_player_location) || !parseCoord(nextWorld.home_location)) {
      res.status(400).json({
        error: 'Coordinates must follow RS2 triple format "x,y,plane" (e.g. 3222,3218,0).',
      });
      return;
    }

    state.clientConfig = nextClient;
    state.worldProps = nextWorld;
    state.player.xpRate = nextWorld.default_xp_rate;
    if (typeof installPath === 'string' && installPath.trim().length > 0) {
      state.installPath = installPath.trim();
    }

    appendLog(
      state,
      'INFO',
      'rs2009_config',
      `Validated & persisted config.json (ports ${nextClient.server_port}/${nextClient.wl_port}) and worldprops/default.conf (xp_rate=${nextWorld.default_xp_rate.toFixed(1)}x)`,
    );
    saveState(state);
    res.json(state);
  });

  app.post('/api/launcher/action', async (req, res) => {
    const state = loadState();
    const { action, username } = req.body as { action: string; username?: string };

    if (action === 'preflight') {
      const hasSpaces = state.installPath.includes(' ');
      const gamePortFree = await checkPortAvailable(state.clientConfig.server_port);
      const js5PortFree = await checkPortAvailable(state.clientConfig.js5_port);
      appendLog(
        state,
        hasSpaces ? 'WARN' : 'INFO',
        'rs2009_launcher',
        `Preflight: path_spaces=${hasSpaces}, port_${state.clientConfig.server_port}_free=${gamePortFree}, port_${state.clientConfig.js5_port}_free=${js5PortFree}, ge_db=${state.dbInitialized}`,
      );
      saveState(state);
      res.json({
        state,
        checks: {
          hasSpaces,
          gamePortFree,
          js5PortFree,
          dbInitialized: state.dbInitialized,
          xpRateValid:
            state.worldProps.default_xp_rate <= (state.player.isHardcoreIronman ? 10.0 : 5.0),
        },
      });
      return;
    }

    if (action === 'init-db') {
      state.dbInitialized = true;
      state.cacheSynced = true;
      appendLog(
        state,
        'INFO',
        'rs2009_launcher',
        'Initialized local singleplayer data store (data/eco/grandexchange.db) and synced cache to ~/.runite_rs/runescape',
      );
      saveState(state);
      res.json({ state });
      return;
    }

    if (action === 'reset-db') {
      const preservedCfg = state.clientConfig;
      const preservedWorld = state.worldProps;
      const preservedPath = state.installPath;
      const fresh = createDefaultState();
      fresh.clientConfig = preservedCfg;
      fresh.worldProps = preservedWorld;
      fresh.installPath = preservedPath;
      fresh.player.xpRate = preservedWorld.default_xp_rate;
      appendLog(
        fresh,
        'WARN',
        'rs2009_launcher',
        'Reset local singleplayer database, Grand Exchange offers, and player save profile',
      );
      saveState(fresh);
      res.json({ state: fresh });
      return;
    }

    if (action === 'grant-admin') {
      const targetName = (username || state.player.username).trim().toLowerCase() || 'adventurer';
      state.player.username = targetName;
      state.player.rights = 2;
      appendLog(
        state,
        'INFO',
        'rs2009_launcher',
        `Granted Administrator rights (rights=2) to player '${targetName}'`,
      );
      saveState(state);
      res.json({ state });
      return;
    }

    if (action === 'start-server') {
      if (state.installPath.includes(' ')) {
        appendLog(
          state,
          'ERROR',
          'rs2009_launcher',
          `Aborted launch: installation path '${state.installPath}' contains spaces`,
        );
        saveState(state);
        res.status(400).json({
          error: 'Installation path contains spaces. Move directory to a space-free path before launching.',
          state,
        });
        return;
      }
      state.serverRunning = true;
      state.dbInitialized = true;
      state.tickCount += 1;
      appendLog(
        state,
        'INFO',
        'rs2009_server',
        `Started singleplayer server on 127.0.0.1:${state.clientConfig.server_port} (JS5/WL :${state.clientConfig.js5_port}) — 600ms tick loop active`,
      );
      saveState(state);
      res.json({ state });
      return;
    }

    if (action === 'stop-server') {
      state.serverRunning = false;
      appendLog(
        state,
        'INFO',
        'rs2009_launcher',
        'Sent graceful shutdown signal; flushed player save and grandexchange.db',
      );
      saveState(state);
      res.json({ state });
      return;
    }

    res.status(400).json({ error: `Unknown launcher action: ${action}` });
  });

  app.post('/api/emulator/action', (req, res) => {
    const state = loadState();
    const body = req.body as {
      type: string;
      skill?: string;
      locationName?: string;
      coords?: string;
      toggleHcim?: boolean;
      offer?: {
        itemId: number;
        itemName: string;
        isBuy: boolean;
        unitPrice: number;
        quantity: number;
      };
      itemId?: number;
    };

    if (body.type === 'tick') {
      if (state.serverRunning) {
        state.tickCount += 1;
      }
      saveState(state);
      res.json(state);
      return;
    }

    if (body.type === 'toggle-hcim') {
      const nextHcim = Boolean(body.toggleHcim);
      state.player.isHardcoreIronman = nextHcim;
      const cap = nextHcim ? 10.0 : 5.0;
      if (state.player.xpRate > cap) {
        state.player.xpRate = cap;
        state.worldProps.default_xp_rate = cap;
      }
      appendLog(
        state,
        'INFO',
        'rs2009_server',
        `Player mode set to ${nextHcim ? 'Hardcore Ironman (max 10.0x XP)' : 'Standard (max 5.0x XP)'}`,
      );
      saveState(state);
      res.json(state);
      return;
    }

    if (body.type === 'move' && body.coords && body.locationName) {
      const parsed = parseCoord(body.coords);
      if (!parsed) {
        res.status(400).json({ error: 'Invalid coordinate triple' });
        return;
      }
      state.player.location = parsed;
      state.player.locationName = body.locationName;
      state.tickCount += 1;
      appendLog(
        state,
        'INFO',
        'rs2009_server',
        `Player '${state.player.username}' teleported to ${body.locationName} (${parsed.x},${parsed.y},${parsed.plane})`,
      );
      saveState(state);
      res.json(state);
      return;
    }

    if (body.type === 'skill' && body.skill) {
      const mult = state.player.xpRate;
      let baseXp = 25;
      let itemProduced: { id: number; name: string; qty: number } | null = null;

      if (body.skill === 'Woodcutting') {
        baseXp = 25;
        itemProduced = { id: 1511, name: 'Logs', qty: 1 };
      } else if (body.skill === 'Mining') {
        baseXp = 17.5;
        itemProduced = { id: 436, name: 'Copper ore', qty: 1 };
      } else if (body.skill === 'Fishing') {
        baseXp = 10;
        itemProduced = { id: 317, name: 'Raw shrimps', qty: 1 };
      } else if (body.skill === 'Runecrafting') {
        baseXp = 5;
        const rcLevel = levelForXp(state.player.skillsXp['Runecrafting'] ?? 0);
        const threshold = 11; // Air runes extra every 11 levels under rev 581
        const extra = Math.floor(rcLevel / threshold);
        const rem = (rcLevel % threshold) / threshold;
        const runesPerEssence = 1 + extra + (Math.random() < rem ? 1 : 0);
        itemProduced = { id: 556, name: 'Air rune', qty: runesPerEssence };
      } else if (body.skill === 'Attack') {
        baseXp = 48;
      }

      const gained = Math.max(1, Math.round(baseXp * mult));
      const prevXp = state.player.skillsXp[body.skill] ?? 0;
      const nextXp = Math.min(200_000_000, prevXp + gained);
      state.player.skillsXp[body.skill] = nextXp;
      if (itemProduced) {
        addInventoryItem(state.player.inventory, itemProduced.id, itemProduced.name, itemProduced.qty);
      }
      state.tickCount += 1;
      saveState(state);
      res.json(state);
      return;
    }

    if (body.type === 'ge-offer' && body.offer) {
      const { itemId, itemName, isBuy, unitPrice, quantity } = body.offer;
      if (unitPrice <= 0 || quantity <= 0) {
        res.status(400).json({ error: 'Price and quantity must be positive integers' });
        return;
      }
      const totalCost = unitPrice * quantity;
      if (isBuy && state.player.coins < totalCost) {
        res.status(400).json({ error: 'Insufficient coins in pouch for Grand Exchange buy offer' });
        return;
      }
      const guide = state.grandExchange.guidePrices[String(itemId)]?.price ?? unitPrice;
      const instantFill = (isBuy && unitPrice >= guide) || (!isBuy && unitPrice <= guide)
        ? quantity
        : 0;
      if (isBuy) {
        state.player.coins -= totalCost;
        if (instantFill > 0) {
          addInventoryItem(state.player.inventory, itemId, itemName, instantFill);
        }
      } else if (instantFill > 0) {
        state.player.coins += totalCost;
      }

      const offerId = state.grandExchange.nextOfferId;
      state.grandExchange.nextOfferId += 1;
      state.grandExchange.offers.unshift({
        offerId,
        itemId,
        itemName,
        isBuy,
        unitPrice,
        quantity,
        completed: instantFill,
        createdAt: new Date().toISOString(),
      });
      appendLog(
        state,
        'INFO',
        'grand_exchange',
        `GE Offer #${offerId}: ${isBuy ? 'BUY' : 'SELL'} ${quantity}x ${itemName} @ ${unitPrice} gp (${instantFill}/${quantity} filled)`,
      );
      saveState(state);
      res.json(state);
      return;
    }

    if (body.type === 'bank-deposit-all') {
      for (const item of state.player.inventory) {
        addInventoryItem(state.player.bank, item.itemId, item.name, item.quantity);
      }
      state.player.inventory = [];
      saveState(state);
      res.json(state);
      return;
    }

    res.status(400).json({ error: 'Unsupported emulator action' });
  });

  app.post('/api/protocol/encode', (req, res) => {
    const state = loadState();
    const { frameType } = req.body as { frameType: 'js5' | 'world_list' | 'login' };

    if (frameType === 'js5') {
      const buf = Buffer.alloc(5);
      buf.writeUInt8(15, 0); // OPCODE_JS5_HANDSHAKE
      buf.writeUInt32BE(530, 1); // CLIENT_REVISION 530
      res.json({
        frameType: 'JS5 Handshake (0x0F)',
        port: state.clientConfig.js5_port,
        hex: buf.toString('hex').match(/.{1,2}/g)?.join(' ') ?? '',
        bytes: Array.from(buf),
        fields: [
          { name: 'opcode', type: 'u8', value: '15 (0x0F — JS5_HANDSHAKE)' },
          { name: 'revision', type: 'u32 BE', value: '530 (0x00000212)' },
        ],
      });
      return;
    }

    if (frameType === 'login') {
      const buf = Buffer.alloc(2);
      buf.writeUInt8(14, 0); // OPCODE_LOGIN_HANDSHAKE
      buf.writeUInt8(0x1f, 1); // name hash
      res.json({
        frameType: 'Login Handshake (0x0E)',
        port: state.clientConfig.server_port,
        hex: buf.toString('hex').match(/.{1,2}/g)?.join(' ') ?? '',
        bytes: Array.from(buf),
        fields: [
          { name: 'opcode', type: 'u8', value: '14 (0x0E — LOGIN_HANDSHAKE)' },
          { name: 'name_hash', type: 'u8', value: '31 (0x1F)' },
        ],
      });
      return;
    }

    const activity = Buffer.from(state.worldProps.activity, 'utf8');
    const host = Buffer.from(state.clientConfig.ip_address, 'utf8');
    const country = Buffer.from('Localhost', 'utf8');
    const payload = Buffer.concat([
      Buffer.from([1, 1, 0]),
      country,
      Buffer.from([0]),
      Buffer.from([
        state.worldProps.world_id,
        state.worldProps.world_id,
        1,
        state.worldProps.world_id,
        0,
        0,
        0,
        0,
        state.worldProps.members ? 1 : 0,
      ]),
      activity,
      Buffer.from([0]),
      host,
      Buffer.from([0, 1, state.worldProps.world_id, 0, 1]),
    ]);

    const header = Buffer.alloc(3);
    header.writeUInt8(0, 0);
    header.writeUInt16BE(payload.length, 1);
    const full = Buffer.concat([header, payload]);

    res.json({
      frameType: 'World List Frame (wl_port)',
      port: state.clientConfig.wl_port,
      hex: full.toString('hex').match(/.{1,2}/g)?.join(' ') ?? '',
      bytes: Array.from(full),
      fields: [
        { name: 'status', type: 'u8', value: '0 (OK)' },
        { name: 'payload_len', type: 'u16 BE', value: `${payload.length} bytes` },
        { name: 'world_id', type: 'smart', value: String(state.worldProps.world_id) },
        { name: 'members', type: 'u32 BE', value: state.worldProps.members ? '0x00000001' : '0x00000000' },
        { name: 'activity', type: 'cstr', value: state.worldProps.activity },
      ],
    });
  });

  if (process.env.NODE_ENV !== 'production') {
    const { createServer: createViteServer } = await import('vite');
    const vite = await createViteServer({
      server: { middlewareMode: true },
      appType: 'spa',
    });
    app.use(vite.middlewares);
  } else {
    const distDir = path.resolve(__dirname, 'dist');
    app.use(express.static(distDir));
    app.get('*', (_req, res) => {
      res.sendFile(path.join(distDir, 'index.html'));
    });
  }

  app.listen(3000, '0.0.0.0', () => {
    console.log('2009Scape Singleplayer Rust Workbench listening on http://0.0.0.0:3000');
  });
}

startServer();
