export type ActiveTab = 'workspace' | 'runner' | 'config' | 'emulator';

export interface RustFileMeta {
  path: string;
  size: number;
  lines: number;
  crate: string;
}

export interface TileCoord {
  x: number;
  y: number;
  plane: number;
}

export interface ClientConfig {
  ip_management: string;
  ip_address: string;
  world: number;
  server_port: number;
  wl_port: number;
  js5_port: number;
  ui_scale: number;
  fps: number;
}

export interface WorldProps {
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

export interface ItemStack {
  itemId: number;
  name: string;
  quantity: number;
}

export interface PlayerSave {
  username: string;
  rights: number;
  isHardcoreIronman: boolean;
  xpRate: number;
  location: TileCoord;
  locationName: string;
  skillsXp: Record<string, number>;
  coins: number;
  inventory: ItemStack[];
  bank: ItemStack[];
}

export interface GrandExchangeOffer {
  offerId: number;
  itemId: number;
  itemName: string;
  isBuy: boolean;
  unitPrice: number;
  quantity: number;
  completed: number;
  createdAt: string;
}

export interface LauncherLogEntry {
  id: number;
  timestamp: string;
  level: 'INFO' | 'WARN' | 'ERROR';
  component: string;
  message: string;
}

export interface SingleplayerState {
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

export interface PreflightChecks {
  hasSpaces: boolean;
  gamePortFree: boolean;
  js5PortFree: boolean;
  dbInitialized: boolean;
  xpRateValid: boolean;
}

export interface EncodedFrameResponse {
  frameType: string;
  port: number;
  hex: string;
  bytes: number[];
  fields: Array<{ name: string; type: string; value: string }>;
}

export function xpForLevel(level: number): number {
  if (level <= 1) return 0;
  const clamped = Math.min(99, level);
  let points = 0;
  for (let l = 1; l < clamped; l++) {
    points += Math.floor(l + 300 * Math.pow(2, l / 7));
  }
  return Math.floor(points / 4);
}

export function levelForXp(xp: number): number {
  for (let lvl = 99; lvl >= 1; lvl--) {
    if (xp >= xpForLevel(lvl)) return lvl;
  }
  return 1;
}
