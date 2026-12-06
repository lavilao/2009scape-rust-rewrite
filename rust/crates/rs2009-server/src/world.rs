//! World state: players, NPC spawns, tick systems, GE engine wiring.

use crate::ge::GrandExchange;
use crate::player::Player;
use crate::skills::SkillGain;
use crate::ServerError;
use rs2009_config::WorldProps;
use rs2009_db::accounts::{LoginResult, Rights};
use rs2009_db::ge::GeSide;
use rs2009_db::saves::Position;
use rs2009_db::Db;
use std::collections::HashMap;

/// Handle type shared across tokio tasks.
pub type WorldStateHandle = std::sync::Arc<tokio::sync::RwLock<WorldState>>;

/// An NPC spawn (id, tile, wander radius).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcSpawn {
    pub npc_id: u16,
    pub position: Position,
    pub wander_radius: u8,
}

/// Seed NPC spawns around Lumbridge (home area) — an approximation of the
/// upstream spawn list until full spawn definitions land. NPC ids follow the
/// classic 317-era ids that the singleplayer edition reuses.
pub fn lumbridge_npc_spawns() -> Vec<NpcSpawn> {
    vec![
        NpcSpawn {
            npc_id: 0,
            position: Position {
                x: 3225,
                y: 3244,
                plane: 0,
            },
            wander_radius: 3,
        }, // Hans
        NpcSpawn {
            npc_id: 1,
            position: Position {
                x: 3218,
                y: 3242,
                plane: 0,
            },
            wander_radius: 4,
        }, // Man
        NpcSpawn {
            npc_id: 2,
            position: Position {
                x: 3235,
                y: 3237,
                plane: 0,
            },
            wander_radius: 4,
        }, // Man (Lumbridge east)
        NpcSpawn {
            npc_id: 3,
            position: Position {
                x: 3222,
                y: 3225,
                plane: 0,
            },
            wander_radius: 5,
        }, // Woman
        NpcSpawn {
            npc_id: 4,
            position: Position {
                x: 3223,
                y: 3229,
                plane: 0,
            },
            wander_radius: 4,
        }, // Woman
        NpcSpawn {
            npc_id: 5,
            position: Position {
                x: 3231,
                y: 3206,
                plane: 0,
            },
            wander_radius: 5,
        }, // Sheep
        NpcSpawn {
            npc_id: 6,
            position: Position {
                x: 3238,
                y: 3209,
                plane: 0,
            },
            wander_radius: 6,
        }, // Sheep
        NpcSpawn {
            npc_id: 7,
            position: Position {
                x: 3204,
                y: 3232,
                plane: 0,
            },
            wander_radius: 4,
        }, // Farmer
        NpcSpawn {
            npc_id: 8,
            position: Position {
                x: 3212,
                y: 3252,
                plane: 0,
            },
            wander_radius: 3,
        }, // Cook (castle kitchen area)
        NpcSpawn {
            npc_id: 9,
            position: Position {
                x: 3221,
                y: 3232,
                plane: 0,
            },
            wander_radius: 3,
        }, // Guard
    ]
}

/// Mutable world state.
pub struct WorldState {
    pub props: WorldProps,
    pub db: Db,
    pub tick_count: u64,
    /// Logged-in players by username (case preserved).
    pub players: HashMap<String, Player>,
    pub npcs: Vec<NpcSpawn>,
    pub ge: GrandExchange,
}

impl WorldState {
    pub fn new(props: WorldProps, db: Db) -> Self {
        let ge = GrandExchange::new(0);
        let npcs = if props.enable_bots {
            lumbridge_npc_spawns()
        } else {
            Vec::new()
        };
        Self {
            props,
            db,
            tick_count: 0,
            players: HashMap::new(),
            npcs,
            ge,
        }
    }

    // ---- ticking -----------------------------------------------------------

    /// One 600 ms tick: advances counters, regenerates energy, steps GE.
    pub fn step_tick(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
        let tick = self.tick_count;
        for player in self.players.values_mut() {
            player.energy_tick(tick);
        }
    }

    // ---- players -------------------------------------------------------------

    /// Logs a player in via the db (`login_or_create`), loads or makes a save,
    /// and inserts the live player. Returns (is_new_account, message).
    pub fn login_player(
        &mut self,
        username: &str,
        password: &str,
    ) -> Result<(LoginResult, String), ServerError> {
        let use_auth = self.props.use_auth;
        let result = rs2009_db::accounts::login_or_create(&self.db, username, password, use_auth)
            .map_err(ServerError::Db)?;
        match &result {
            LoginResult::Failed(_) => return Ok((result, String::new())),
            _ => {}
        }
        let account = match &result {
            LoginResult::LoggedIn(a) => a.clone(),
            LoginResult::AutoCreated(a) => a.clone(),
            LoginResult::Failed(_) => unreachable!(),
        };
        rs2009_db::accounts::touch_last_login(&self.db, account.uid).map_err(ServerError::Db)?;
        let save =
            match rs2009_db::saves::load_save(&self.db, account.uid).map_err(ServerError::Db)? {
                Some(save) => save,
                None => rs2009_db::saves::PlayerSave::default(),
            };
        // Singleplayer convenience: noauth_default_admin promotes the first player.
        let rights = match account.rights {
            Rights::Admin => Rights::Admin,
            Rights::Moderator => Rights::Moderator,
            Rights::Player if !use_auth && self.props.noauth_default_admin => Rights::Admin,
            r => r,
        };
        // The wire rights must reflect the effective promotion, so rewrite
        // the returned account's rights before it reaches the net layer.
        let mut account = account;
        account.rights = rights;
        let player = Player::from_save(
            account.uid,
            &account.username,
            rights,
            account.iron_man_mode,
            &save,
            self.tick_count,
        );
        let display_name = player.username.clone();
        let is_new = matches!(result, LoginResult::AutoCreated(_));
        let message = if is_new {
            format!("Welcome to {}, {}!", self.props.world_name, display_name)
        } else {
            format!("Welcome back, {}!", display_name)
        };
        self.players.insert(display_name.clone(), player);
        let result = match result {
            LoginResult::LoggedIn(_) => LoginResult::LoggedIn(account),
            LoginResult::AutoCreated(_) => LoginResult::AutoCreated(account),
            other => other,
        };
        Ok((result, message))
    }

    /// Saves one player's state to the db.
    pub fn save_player(&self, username: &str) -> Result<(), ServerError> {
        let Some(player) = self.players.get(username) else {
            return Ok(());
        };
        let save = player.to_save();
        rs2009_db::saves::store_save(&self.db, player.uid, &save).map_err(ServerError::Db)?;
        Ok(())
    }

    /// Saves everyone and removes them from the live map (shutdown).
    pub fn save_all(&self) -> Result<(), ServerError> {
        for player in self.players.values() {
            let save = player.to_save();
            rs2009_db::saves::store_save(&self.db, player.uid, &save).map_err(ServerError::Db)?;
        }
        Ok(())
    }

    /// Removes a player (logout), saving first. Returns true when the player
    /// was online.
    pub fn logout_player(&mut self, username: &str) -> Result<bool, ServerError> {
        let Some(player) = self.players.get(username) else {
            return Ok(false);
        };
        let save = player.to_save();
        let uid = player.uid;
        rs2009_db::saves::store_save(&self.db, uid, &save).map_err(ServerError::Db)?;
        self.players.remove(username);
        Ok(true)
    }

    pub fn player_count(&self) -> u32 {
        self.players.len() as u32
    }

    /// Adds XP to a player (world rate applied), returns the gain.
    pub fn add_player_xp(
        &mut self,
        username: &str,
        skill: usize,
        base_xp: f64,
    ) -> Option<SkillGain> {
        let rate = if self.props.xp_rates_enabled {
            self.props.default_xp_rate
        } else {
            1.0
        };
        let player = self.players.get_mut(username)?;
        Some(player.skills.add_xp(skill, base_xp, rate))
    }

    // ---- Grand Exchange ------------------------------------------------------

    /// Places a GE order through the engine (autostock on for singleplayer).
    pub fn ge_place_order(
        &mut self,
        username: &str,
        item_id: u16,
        side: GeSide,
        amount: u32,
        unit_price: u32,
    ) -> Option<Vec<crate::ge::Trade>> {
        let uid = self.players.get(username)?.uid;
        let trades = self
            .ge
            .place_order(uid, item_id, side, amount, unit_price, true);
        // Persist the order as a completed offer row (simplest honest model:
        // trades execute instantly against book/autostock).
        for trade in &trades {
            if trade.buyer_uid == uid || trade.seller_uid == uid {
                let _ = crate::ge::persist_offer(
                    &self.db,
                    uid,
                    item_id,
                    side,
                    amount,
                    unit_price,
                    trade.amount,
                    rs2009_db::ge::GeOfferState::Completed,
                );
                break;
            }
        }
        Some(trades)
    }

    // ---- persistence helpers ---------------------------------------------------

    /// Registers this world in the db `worlds` table (upstream row shape).
    pub fn register_world_row(
        &self,
        world_id: u16,
        players: u32,
    ) -> Result<(), rs2009_db::DbError> {
        rs2009_db::worlds::register_world(
            &self.db,
            &rs2009_db::WorldRegistration {
                id: world_id,
                revision: 530,
                activity: self.props.activity.clone(),
                country: 22,
                address: "127.0.0.1".into(),
                members: self.props.members,
                players,
            },
        )
    }

    /// Updates the live player count heartbeat.
    pub fn heartbeat_world_row(&self) -> Result<(), rs2009_db::DbError> {
        rs2009_db::worlds::update_player_count(&self.db, self.props.world_id, self.player_count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_config::WorldProps;

    fn test_world() -> WorldState {
        let db = Db::open_in_memory().unwrap();
        WorldState::new(WorldProps::default(), db)
    }

    #[test]
    fn tick_advances_and_regen_energy() {
        let mut world = test_world();
        let (result, msg) = world.login_player("ticktest", "pw").unwrap();
        assert!(matches!(result, LoginResult::AutoCreated(_)));
        assert!(msg.contains("Welcome"));

        world.players.get_mut("ticktest").unwrap().run_energy = 50;
        for _ in 0..29 {
            world.step_tick();
        }
        assert_eq!(world.players.get("ticktest").unwrap().run_energy, 50);
        world.step_tick(); // tick 30 -> +1
        assert_eq!(world.players.get("ticktest").unwrap().run_energy, 51);
        assert_eq!(world.tick_count, 30);
    }

    #[test]
    fn login_auto_creates_and_saves_round_trip() {
        let mut world = test_world();
        let (result, _) = world.login_player("saver", "pw").unwrap();
        assert!(matches!(result, LoginResult::AutoCreated(_)));
        // noauth_default_admin promotes
        let player = world.players.get("saver").unwrap();
        assert_eq!(player.rights, Rights::Admin);
        assert_eq!(player.position.x, 3222);

        // change something then save/logout
        world.players.get_mut("saver").unwrap().position.y = 9999;
        assert!(world.logout_player("saver").unwrap());

        // relogin loads the saved position
        let (_, _) = world.login_player("saver", "pw").unwrap();
        let player = world.players.get("saver").unwrap();
        assert_eq!(player.position.y, 9999);
    }

    #[test]
    fn use_auth_true_rejects_unknown_login() {
        let db = Db::open_in_memory().unwrap();
        let mut props = WorldProps::default();
        props.use_auth = true;
        let mut world = WorldState::new(props, db);
        let (result, _) = world.login_player("ghost", "pw").unwrap();
        assert!(matches!(result, LoginResult::Failed(_)));
        assert!(world.players.is_empty());
    }

    #[test]
    fn xp_rate_multiplies() {
        let mut world = test_world();
        world.login_player("xp", "pw").unwrap();
        // default props: rate 5.0
        let gain = world.add_player_xp("xp", 0, 10.0).unwrap();
        assert_eq!(gain.xp_gained, 50);
    }

    #[test]
    fn ge_order_via_world() {
        let mut world = test_world();
        world.login_player("trader", "pw").unwrap();
        let trades = world
            .ge_place_order("trader", 1511, GeSide::Buy, 3, 24)
            .unwrap();
        assert_eq!(trades.len(), 1, "autostock fills at guide price");
        assert_eq!(trades[0].amount, 3);
    }

    #[test]
    fn lumbridge_spawns_present_when_bots_enabled() {
        let world = test_world();
        assert!(!world.npcs.is_empty());
        assert!(world.npcs.iter().all(|n| n.position.plane == 0));
    }

    #[test]
    fn world_row_registered_and_heartbeat() {
        let world = test_world();
        world.register_world_row(1, 0).unwrap();
        world.heartbeat_world_row().unwrap();
        let worlds = rs2009_db::worlds::list_worlds(&world.db).unwrap();
        assert_eq!(worlds.len(), 1, "seed row reused via upsert");
    }
}
