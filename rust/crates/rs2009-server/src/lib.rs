//! 2009Scape singleplayer game server (rev 530 family) in Rust.
//!
//! Modules:
//! * [`skills`] — RS2 XP curve and skill book helpers
//! * [`combat`] — melee formulas (maxHit etc.)
//! * [`player`] — player model
//! * [`movement`] — walking/running with tile-flag hooks
//! * [`world`] — world state, players, NPC spawns, tick systems
//! * [`ge`] — Grand Exchange order book (price-time priority, autostock)
//! * [`login_service`] — login handshake + block handling, ISAAC session
//! * [`js5_fileserver`] — cache file server (dat2 + idxN)
//! * [`net`] — TCP listeners on the three ports (game 43594, wl 5555, JS5 43593)
//!
//! The tick engine runs at exactly **600 ms** with drift compensation
//! (interval is measured from tick *start*, matching upstream's schedule).

pub mod agility;
pub mod bosses;
pub mod combat;
pub mod conditions;
pub mod dyes;
pub mod fletching;
pub mod ge;
pub mod godbooks;
pub mod herblore;
pub mod items;
pub mod jewellery;
pub mod js5_fileserver;
pub mod lamps;
pub mod lights;
pub mod login_service;
pub mod movement;
pub mod net;
pub mod npcdata;
pub mod player;
pub mod quests;
pub mod ranged;
mod rt4;
pub mod runecrafting;
pub mod shops;
pub mod skilling;
pub mod skills;
pub mod thieving;
pub mod world;

use rs2009_config::{ClientConfig, WorldProps};
use rs2009_db::Db;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::{watch, RwLock};
use tracing::{error, info, warn};

pub use world::{WorldState, WorldStateHandle};

/// One game tick = 600 ms (rev 530).
pub const GAME_TICK_MS: u64 = 600;
/// Maximum XP per skill.
pub const MAX_SKILL_XP: u32 = 200_000_000;
/// Rev 530 has 24 skills (including Summoning).
pub const SKILL_COUNT: usize = 24;

pub const SKILL_NAMES: [&str; SKILL_COUNT] = [
    "Attack",
    "Defence",
    "Strength",
    "Hitpoints",
    "Ranged",
    "Prayer",
    "Magic",
    "Cooking",
    "Woodcutting",
    "Fletching",
    "Fishing",
    "Firemaking",
    "Crafting",
    "Smithing",
    "Mining",
    "Herblore",
    "Agility",
    "Thieving",
    "Slayer",
    "Farming",
    "Runecrafting",
    "Construction",
    "Hunter",
    "Summoning",
];

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Database error: {0}")]
    Db(#[from] rs2009_db::DbError),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Config validation error: {0}")]
    Config(#[from] rs2009_config::ConfigError),
    #[error("{0}")]
    Other(String),
}

/// Runs the whole server until `shutdown` flips to true.
///
/// Binds the three listeners (game 43594, wl 5555, JS5 43593), builds the
/// world and drives the 600 ms tick loop. `game_dir` is the directory that
/// contains `config.json` / `worldprops/`; the JS5 cache is resolved as
/// `game_dir/cache_path` (singleplayer layout: `game/data/cache`).
pub async fn run_singleplayer_server(
    client_cfg: ClientConfig,
    props: WorldProps,
    db: Db,
    shutdown: watch::Receiver<bool>,
    game_dir: PathBuf,
) -> Result<(), ServerError> {
    client_cfg.validate()?;
    let mut listeners = net::Listeners::bind_local(&client_cfg).await?;
    if props.use_rsa {
        let key = game_dir.join(&props.data_path).join("rt4-private.pem");
        let port = client_cfg
            .server_port
            .checked_add(client_cfg.world)
            .ok_or_else(|| ServerError::Other("RT4 port overflow".into()))?;
        listeners
            .enable_rt4(port, &key)
            .await
            .map_err(|e| ServerError::Other(e.to_string()))?;
    }
    let cache_dir = game_dir.join(&props.cache_path);
    run_with_listeners(listeners, props, db, shutdown, cache_dir).await
}

/// Runs the server on pre-bound listeners (tests use ephemeral ports).
pub async fn run_with_listeners(
    listeners: net::Listeners,
    props: WorldProps,
    db: Db,
    mut shutdown: watch::Receiver<bool>,
    cache_dir: PathBuf,
) -> Result<(), ServerError> {
    let world = WorldState::new(props.clone(), db);
    let world: WorldStateHandle = Arc::new(RwLock::new(world));

    // Terrain collisions from the real cache when present (game_dir/cache).
    {
        let mut w = world.write().await;
        if let Some(cache) = rs2009_protocol::DiskCache::open_optional(&cache_dir) {
            w.load_notes(&cache);
        }
        if let Some(mut map) = movement::TerrainMap::open(&cache_dir) {
            let npcs = w.npcs.clone();
            map.preload_around(&npcs, world::SPAWN);
            w.terrain = Some(map);
            // seed the real doors as interactive objects (issue #45)
            w.seed_doors_from_cache();
            if props
                .game_settings
                .entries
                .get("tutorial_island")
                .copied()
                .unwrap_or(true)
            {
                w.enable_tutorial();
            }
        }
        // Item definitions from the upstream data file when present
        // (singleplayer layout: game/data/item_configs.json).
        let defs_path = cache_dir
            .parent()
            .map(|data| data.join("item_configs.json"))
            .filter(|p| p.is_file());
        if let Some(path) = defs_path {
            match items::ItemDefs::load(&path) {
                Ok(defs) if !defs.is_empty() => {
                    info!(items = defs.len(), path = %path.display(), "item definitions loaded");
                    w.item_defs = defs;
                }
                Ok(_) => {
                    warn!(path = %path.display(), "item config file had no entries; using fallback");
                }
                Err(err) => {
                    warn!(error = %err, path = %path.display(), "item config file failed; using fallback");
                }
            }
        }
    }

    // Register the world row (upstream `worlds` table, revision 530).
    let world_handle = Arc::clone(&world);
    let (wid, players) = {
        let w = world_handle.read().await;
        (w.props.world_id, w.players.len() as u32)
    };
    world
        .read()
        .await
        .register_world_row(wid, players)
        .map_err(ServerError::Db)?;

    let cache_dir: Arc<Path> = Arc::from(cache_dir);
    let (game_port, wl_port, js5_port) = listeners.local_ports();
    let rt4_cache = listeners
        .rt4
        .as_ref()
        .and_then(|_| rs2009_protocol::DiskCache::open_optional(&cache_dir))
        .map(Arc::new);
    info!(
        world = %props.world_name,
        game_port, wl_port, js5_port,
        "2009Scape Rust singleplayer server listening"
    );

    // Tick loop with drift compensation: interval() keeps a steady 600 ms
    // cadence even if a tick's work overruns (catch-up), matching the
    // upstream server's `schedule` behavior.
    let mut tick_interval = tokio::time::interval(Duration::from_millis(GAME_TICK_MS));
    tick_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    info!("Shutdown signal received; flushing saves");
                    let w = world.read().await;
                    if let Err(err) = w.save_all() {
                        error!(error = %err, "save on shutdown failed");
                    }
                    break;
                }
            }
            _ = tick_interval.tick() => {
                let mut w = world.write().await;
                w.step_tick();
            }
            Ok((stream, peer, key)) = rt4::accept(listeners.rt4.as_ref()) => {
                let w=world.clone();
                let cache=rt4_cache.clone();
                tokio::spawn(async move {
                    if let Err(err)=rt4::serve(stream,w,key,cache).await {
                        tracing::warn!(error=%err,%peer,"RT4 session ended");
                    }
                });
            }
            Ok((stream, peer)) = listeners.game.accept() => {
                let w = Arc::clone(&world);
                tokio::spawn(async move {
                    if let Err(err) = net::handle_game_connection(stream, w).await {
                        tracing::warn!(error = %err, %peer, "game connection ended");
                    }
                });
            }
            Ok((stream, peer)) = listeners.wl.accept() => {
                let legacy=listeners.rt4.is_some();
                let w = Arc::clone(&world);
                tokio::spawn(async move {
                    if let Err(err) = if legacy {rt4::world_list(stream,w).await} else {net::handle_wl_connection(stream, w).await} {
                        tracing::warn!(error = %err, %peer, "world list connection ended");
                    }
                });
            }
            Ok((stream, peer)) = listeners.js5.accept() => {
                let cache_dir = Arc::clone(&cache_dir);
                tokio::spawn(async move {
                    if let Err(err) = js5_fileserver::handle_connection(stream, &cache_dir).await {
                        tracing::warn!(error = %err, %peer, "JS5 connection ended");
                    }
                });
            }
        }
    }

    Ok(())
}

/// Convenience: builds the world data directory paths next to the binary
/// (mirrors the singleplayer layout `data/players`, `data/cache`, ...).
pub fn data_root_from_props(props: &WorldProps) -> PathBuf {
    props.data_path.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_rev_530() {
        assert_eq!(GAME_TICK_MS, 600);
        assert_eq!(SKILL_COUNT, 24);
        assert_eq!(SKILL_NAMES.len(), 24);
        assert_eq!(SKILL_NAMES[20], "Runecrafting");
        assert_eq!(SKILL_NAMES[23], "Summoning");
    }
}
