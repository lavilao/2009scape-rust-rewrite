use rand::Rng;
use rs2009_config::{ClientConfig, TileCoord, WorldProps};
use rs2009_protocol::{
    decode_handshake, encode_singleplayer_world_list, HandshakeFrame, PacketWriter,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, RwLock};
use tracing::{info, warn};

pub const GAME_TICK_MS: u64 = 600;
pub const MAX_SKILL_XP: u32 = 200_000_000;

pub const SKILL_NAMES: [&str; 24] = [
    "Attack", "Defence", "Strength", "Hitpoints", "Ranged", "Prayer", "Magic", "Cooking",
    "Woodcutting", "Fletching", "Fishing", "Firemaking", "Crafting", "Smithing", "Mining",
    "Herblore", "Agility", "Thieving", "Slayer", "Farming", "Runecrafting", "Hunter",
    "Construction", "Summoning",
];

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Config validation error: {0}")]
    Config(#[from] rs2009_config::ConfigError),
}

/// Official RuneScape 2 cumulative XP required for levels 1..=99.
pub fn xp_for_level(level: u8) -> u32 {
    if level <= 1 {
        return 0;
    }
    let clamped = level.min(99) as f64;
    let mut points = 0.0;
    for l in 1..(clamped as u32) {
        let lf = l as f64;
        points += (lf + 300.0 * 2.0_f64.powf(lf / 7.0)).floor();
    }
    (points / 4.0).floor() as u32
}

pub fn level_for_xp(xp: u32) -> u8 {
    for lvl in (1..=99).rev() {
        if xp >= xp_for_level(lvl) {
            return lvl;
        }
    }
    1
}

/// Revision 581 Runecrafting probabilistic multiple-rune multiplier used in 2009Scape.
pub fn runecraft_multiplier(level: u8, threshold_per_extra: u8, rng_roll: f64) -> u32 {
    if threshold_per_extra == 0 || level < threshold_per_extra {
        return 1;
    }
    let extra = (level as f64 / threshold_per_extra as f64).floor() as u32;
    let remainder = (level % threshold_per_extra) as f64 / threshold_per_extra as f64;
    1 + extra + if rng_roll < remainder { 1 } else { 0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerRights {
    Standard = 0,
    Moderator = 1,
    Administrator = 2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemStack {
    pub item_id: u16,
    pub name: String,
    pub quantity: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerSave {
    pub username: String,
    pub rights: PlayerRights,
    pub is_hardcore_ironman: bool,
    pub xp_rate: f64,
    pub location: TileCoord,
    pub skills_xp: [u32; 24],
    pub coins: u64,
    pub inventory: Vec<ItemStack>,
    pub bank: Vec<ItemStack>,
}

impl PlayerSave {
    pub fn new_default(username: impl Into<String>, props: &WorldProps) -> Self {
        let mut skills_xp = [0_u32; 24];
        skills_xp[3] = xp_for_level(10); // Hitpoints starts at level 10 (1154 XP)
        Self {
            username: username.into(),
            rights: if !props.use_auth && props.noauth_default_admin {
                PlayerRights::Administrator
            } else {
                PlayerRights::Standard
            },
            is_hardcore_ironman: false,
            xp_rate: props.default_xp_rate,
            location: props.new_player_location,
            skills_xp,
            coins: 25,
            inventory: vec![
                ItemStack { item_id: 1351, name: "Bronze axe".into(), quantity: 1 },
                ItemStack { item_id: 1265, name: "Bronze pickaxe".into(), quantity: 1 },
                ItemStack { item_id: 303, name: "Small fishing net".into(), quantity: 1 },
                ItemStack { item_id: 590, name: "Tinderbox".into(), quantity: 1 },
            ],
            bank: Vec::new(),
        }
    }

    pub fn add_xp(&mut self, skill_idx: usize, base_xp: f64) -> u32 {
        if skill_idx >= self.skills_xp.len() {
            return 0;
        }
        let gained = (base_xp * self.xp_rate).round().max(1.0) as u32;
        self.skills_xp[skill_idx] = self.skills_xp[skill_idx]
            .saturating_add(gained)
            .min(MAX_SKILL_XP);
        gained
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrandExchangeOffer {
    pub offer_id: u64,
    pub item_id: u16,
    pub item_name: String,
    pub is_buy: bool,
    pub unit_price: u64,
    pub quantity: u32,
    pub completed: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GrandExchangeDb {
    pub next_offer_id: u64,
    pub offers: Vec<GrandExchangeOffer>,
    pub guide_prices: HashMap<u16, u64>,
}

impl GrandExchangeDb {
    pub fn seeded_default() -> Self {
        let mut guide_prices = HashMap::new();
        guide_prices.insert(1511, 24);    // Logs
        guide_prices.insert(436, 55);     // Copper ore
        guide_prices.insert(317, 18);     // Raw shrimps
        guide_prices.insert(556, 12);     // Air rune
        guide_prices.insert(4151, 1_650_000); // Abyssal whip
        Self {
            next_offer_id: 1,
            offers: Vec::new(),
            guide_prices,
        }
    }

    pub fn place_offer(
        &mut self,
        item_id: u16,
        item_name: String,
        is_buy: bool,
        unit_price: u64,
        quantity: u32,
    ) -> GrandExchangeOffer {
        let id = self.next_offer_id.max(1);
        self.next_offer_id = id + 1;
        let guide = *self.guide_prices.get(&item_id).unwrap_or(&unit_price);
        let instant_fill = if (is_buy && unit_price >= guide) || (!is_buy && unit_price <= guide) {
            quantity
        } else {
            0
        };
        let offer = GrandExchangeOffer {
            offer_id: id,
            item_id,
            item_name,
            is_buy,
            unit_price,
            quantity,
            completed: instant_fill,
        };
        self.offers.push(offer.clone());
        offer
    }
}

pub struct WorldState {
    pub tick_count: u64,
    pub props: WorldProps,
    pub players: HashMap<String, PlayerSave>,
    pub ge: GrandExchangeDb,
    pub active_bots: usize,
}

impl WorldState {
    pub fn new(props: WorldProps) -> Self {
        let active_bots = if props.enable_bots {
            props.max_adv_bots.min(25)
        } else {
            0
        };
        Self {
            tick_count: 0,
            props,
            players: HashMap::new(),
            ge: GrandExchangeDb::seeded_default(),
            active_bots,
        }
    }

    pub fn step_tick(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
    }

    pub fn save_all(&self, root: &Path) -> Result<(), ServerError> {
        let save_dir = root.join(&self.props.save_path);
        let eco_dir = root.join(&self.props.grand_exchange_data_path);
        fs::create_dir_all(&save_dir)?;
        fs::create_dir_all(&eco_dir)?;

        for (name, player) in &self.players {
            let file_path = save_dir.join(format!("{name}.json"));
            fs::write(file_path, serde_json::to_string_pretty(player)?)?;
        }

        let ge_path = eco_dir.join("grandexchange.db");
        fs::write(ge_path, serde_json::to_string_pretty(&self.ge)?)?;
        Ok(())
    }
}

pub async fn run_singleplayer_server(
    client_cfg: ClientConfig,
    props: WorldProps,
    workspace_root: PathBuf,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), ServerError> {
    client_cfg.validate()?;
    let state = Arc::new(RwLock::new(WorldState::new(props.clone())));

    let game_addr = format!("0.0.0.0:{}", client_cfg.server_port);
    let js5_addr = format!("0.0.0.0:{}", client_cfg.js5_port);

    let game_listener = TcpListener::bind(&game_addr).await?;
    let js5_listener = TcpListener::bind(&js5_addr).await?;

    info!(
        world = %props.world_name,
        game_port = client_cfg.server_port,
        js5_port = client_cfg.js5_port,
        "2009Scape Rust Singleplayer server listening"
    );

    let tick_state = Arc::clone(&state);
    let mut tick_interval = tokio::time::interval(Duration::from_millis(GAME_TICK_MS));

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    info!("Shutdown signal received; flushing singleplayer saves");
                    let guard = state.read().await;
                    guard.save_all(&workspace_root)?;
                    break;
                }
            }
            _ = tick_interval.tick() => {
                let mut guard = tick_state.write().await;
                guard.step_tick();
            }
            Ok((stream, _peer)) = game_listener.accept() => {
                let s = Arc::clone(&state);
                tokio::spawn(async move {
                    if let Err(err) = handle_client_socket(stream, s).await {
                        warn!(error = %err, "Game socket closed");
                    }
                });
            }
            Ok((stream, _peer)) = js5_listener.accept() => {
                let s = Arc::clone(&state);
                tokio::spawn(async move {
                    if let Err(err) = handle_client_socket(stream, s).await {
                        warn!(error = %err, "JS5/WorldList socket closed");
                    }
                });
            }
        }
    }

    Ok(())
}

async fn handle_client_socket(
    mut stream: TcpStream,
    state: Arc<RwLock<WorldState>>,
) -> Result<(), ServerError> {
    let mut buf = [0_u8; 64];
    let n = stream.read(&mut buf).await?;
    if n == 0 {
        return Ok(());
    }
    match decode_handshake(&buf[..n]) {
        Ok(HandshakeFrame::Js5Update { .. }) => {
            stream.write_all(&[0]).await?; // JS5 status OK
        }
        Ok(HandshakeFrame::LoginChallenge) => {
            let mut resp = PacketWriter::new();
            resp.write_u8(0); // exchange OK
            let server_key: u64 = rand::thread_rng().gen();
            resp.write_u64(server_key);
            stream.write_all(resp.as_bytes()).await?;
        }
        Ok(HandshakeFrame::WorldListQuery) => {
            let guard = state.read().await;
            let bytes = encode_singleplayer_world_list(
                guard.props.world_id,
                &guard.props.activity,
                guard.props.members,
                guard.players.len() as u16,
            );
            stream.write_all(&bytes).await?;
        }
        Err(_) => {
            stream.write_all(&[6]).await?; // Outdated client / bad opcode
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xp_curve_matches_rs2_level_99() {
        assert_eq!(xp_for_level(1), 0);
        assert_eq!(xp_for_level(2), 83);
        assert_eq!(xp_for_level(99), 13_034_431);
        assert_eq!(level_for_xp(13_034_431), 99);
    }

    #[test]
    fn grand_exchange_instant_fills_at_guide_price() {
        let mut ge = GrandExchangeDb::seeded_default();
        let offer = ge.place_offer(4151, "Abyssal whip".into(), true, 1_650_000, 1);
        assert_eq!(offer.completed, 1);
    }
}
