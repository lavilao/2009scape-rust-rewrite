//! World state: players, live NPCs, tick systems, combat and session
//! broadcasting.
//!
//! Every 600 ms tick advances movement queues (1 tile walking / 2 running),
//! NPC wander, melee combat rounds (4-tick attack speed), respawns and HP
//! regeneration, and pushes wire frames to every connected session.

use crate::ge::GrandExchange;
use crate::items::ItemDefs;
use crate::movement::{OpenWorldMap, TileMap};
use crate::player::{Player, SkillAction};
use crate::skilling::{lumbridge_skill_objects, skill_object_def, SkillObjectDef};
use crate::skills::SkillGain;
use crate::ServerError;
use rand::Rng;
use rs2009_config::WorldProps;
use rs2009_db::accounts::{LoginResult, Rights};
use rs2009_db::ge::GeSide;
use rs2009_db::saves::Position;
use rs2009_db::Db;
use rs2009_protocol::packets::{self, skill_id, GroundItemView, NpcView};
use std::collections::HashMap;
use tokio::sync::mpsc;

/// Handle type shared across tokio tasks.
pub type WorldStateHandle = std::sync::Arc<tokio::sync::RwLock<WorldState>>;

/// Outbound frame channel for one connected session (frames carry the opcode
/// byte; ISAAC obfuscation happens in the writer task).
pub type SessionSender = mpsc::UnboundedSender<Vec<u8>>;

/// Lumbridge spawn tile (matches the upstream singleplayer default save).
pub const SPAWN: Position = Position {
    x: 3222,
    y: 3218,
    plane: 0,
};

/// Classic-era NPC stats for the seeded Lumbridge spawns (approximations of
/// the upstream values; item drops land with the ground-item system).
#[derive(Debug, Clone, Copy)]
pub struct NpcDef {
    pub name: &'static str,
    pub max_hp: i16,
    pub max_hit: u32,
    pub xp: f64,
    pub retaliates: bool,
}

pub fn npc_def(npc_id: u16) -> NpcDef {
    // npc ids verified against the real 530 cache definitions
    // (rs2009-protocol reads them from index 18)
    match npc_id {
        0 => NpcDef {
            name: "Hans",
            max_hp: 0,
            max_hit: 0,
            xp: 0.0,
            retaliates: false,
        },
        1 | 2 | 3 => NpcDef {
            name: "Man",
            max_hp: 7,
            max_hit: 1,
            xp: 24.0,
            retaliates: true,
        },
        4 | 5 | 6 => NpcDef {
            name: "Woman",
            max_hp: 7,
            max_hit: 1,
            xp: 24.0,
            retaliates: true,
        },
        7 => NpcDef {
            name: "Farmer",
            max_hp: 12,
            max_hit: 1,
            xp: 37.0,
            retaliates: true,
        },
        9 => NpcDef {
            name: "Guard",
            max_hp: 22,
            max_hit: 3,
            xp: 47.0,
            retaliates: true,
        },
        100 | 101 | 102 => NpcDef {
            name: "Goblin",
            max_hp: 5,
            max_hit: 1,
            xp: 20.0,
            retaliates: true,
        },
        42 | 43 => NpcDef {
            name: "Sheep",
            max_hp: 8,
            max_hit: 0,
            xp: 16.0,
            retaliates: false,
        },
        278 => NpcDef {
            name: "Cook",
            max_hp: 10,
            max_hit: 1,
            xp: 32.0,
            retaliates: true,
        },
        _ => NpcDef {
            name: "NPC",
            max_hp: 5,
            max_hit: 1,
            xp: 20.0,
            retaliates: true,
        },
    }
}

/// An NPC spawn (id, tile, wander radius).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcSpawn {
    pub npc_id: u16,
    pub position: Position,
    pub wander_radius: u8,
}

/// The live, mutable counterpart of a spawn.
#[derive(Debug, Clone)]
pub struct LiveNpc {
    pub index: u16,
    pub npc_id: u16,
    pub spawn: Position,
    pub position: Position,
    pub wander_radius: u8,
    pub hp: i16,
    /// Tick at which the NPC respawns (None while alive).
    pub respawn_at: Option<u64>,
    pub wander_cooldown: u8,
    /// Player this NPC is fighting (retaliation target).
    pub target: Option<String>,
}

impl LiveNpc {
    pub fn alive(&self) -> bool {
        self.respawn_at.is_none()
    }

    fn view(&self) -> NpcView {
        let hp_pct = if self.hp > 0 {
            ((self.hp as f32 / self.max_hp() as f32) * 100.0)
                .round()
                .clamp(1.0, 100.0) as u8
        } else {
            0
        };
        NpcView {
            index: self.index,
            npc_id: self.npc_id,
            x: self.position.x,
            y: self.position.y,
            plane: self.position.plane,
            hp_pct,
        }
    }

    fn max_hp(&self) -> i16 {
        npc_def(self.npc_id).max_hp
    }
}

/// Seed NPC spawns around Lumbridge (home area) — an approximation of the
/// upstream spawn list until full spawn definitions land. NPC ids follow the
/// classic 317-era ids that the singleplayer edition reuses.
pub fn lumbridge_npc_spawns() -> Vec<NpcSpawn> {
    vec![
        NpcSpawn {
            npc_id: 0,
            position: p(3225, 3244),
            wander_radius: 3,
        }, // Hans
        NpcSpawn {
            npc_id: 1,
            position: p(3218, 3242),
            wander_radius: 4,
        }, // Man
        NpcSpawn {
            npc_id: 2,
            position: p(3235, 3237),
            wander_radius: 4,
        }, // Man
        NpcSpawn {
            npc_id: 3,
            position: p(3222, 3225),
            wander_radius: 5,
        }, // Man
        NpcSpawn {
            npc_id: 4,
            position: p(3223, 3229),
            wander_radius: 4,
        }, // Woman
        NpcSpawn {
            npc_id: 6,
            position: p(3224, 3227),
            wander_radius: 4,
        }, // Woman
        NpcSpawn {
            npc_id: 42,
            position: p(3231, 3206),
            wander_radius: 5,
        }, // Sheep
        NpcSpawn {
            npc_id: 43,
            position: p(3238, 3209),
            wander_radius: 6,
        }, // Sheep
        NpcSpawn {
            npc_id: 7,
            position: p(3204, 3232),
            wander_radius: 4,
        }, // Farmer
        NpcSpawn {
            npc_id: 278,
            position: p(3212, 3252),
            wander_radius: 3,
        }, // Cook
        NpcSpawn {
            npc_id: 9,
            position: p(3221, 3232),
            wander_radius: 3,
        }, // Guard
        NpcSpawn {
            npc_id: 100,
            position: p(3246, 3212),
            wander_radius: 5,
        }, // Goblin
        NpcSpawn {
            npc_id: 101,
            position: p(3250, 3216),
            wander_radius: 5,
        }, // Goblin
    ]
}

const fn p(x: u16, y: u16) -> Position {
    Position { x, y, plane: 0 }
}

/// An item lying on a tile (NPC drop or player drop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroundItem {
    pub item_id: u16,
    pub amount: u32,
    pub position: Position,
    /// Tick at which the item despawns if nobody picks it up.
    pub despawn_at: u64,
}

impl GroundItem {
    pub fn view(&self) -> packets::GroundItemView {
        packets::GroundItemView {
            x: self.position.x,
            y: self.position.y,
            plane: self.position.plane,
            item_id: self.item_id,
            amount: self.amount,
        }
    }
}

/// Ground items disappear after 5 minutes of ticking.
pub const GROUND_ITEM_DESPAWN_TICKS: u64 = 500;

/// Classic item ids used by the seeded drop tables.
pub const ITEM_BONES: u16 = 526;
pub const ITEM_COINS: u16 = 995;

/// Rolls the drop table for a dying NPC (classic Lumbridge area loot).
/// Every seeded NPC always drops bones; humans carry some coins.
pub fn roll_npc_drops(npc_id: u16) -> Vec<(u16, u32)> {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let mut drops = vec![(ITEM_BONES, 1)];
    match npc_id {
        // Hans (0) never fights, so no table is needed there.
        1..=4 => {
            // men and women carry a little change
            if rng.gen_bool(0.6) {
                drops.push((ITEM_COINS, rng.gen_range(3..=24)));
            }
        }
        5..=6 => { /* sheep: bones only (raw lamb lands with cooking) */ }
        7 | 8 => {
            if rng.gen_bool(0.6) {
                drops.push((ITEM_COINS, rng.gen_range(8..=32)));
            }
        }
        9 => {
            if rng.gen_bool(0.6) {
                drops.push((ITEM_COINS, rng.gen_range(12..=48)));
            }
        }
        _ => {
            // goblins and the fallback table: small change
            if rng.gen_bool(0.6) {
                drops.push((ITEM_COINS, rng.gen_range(5..=24)));
            }
        }
    }
    drops
}

/// Classic item names for server messages (mirrored client-side for labels).
pub fn item_name(id: u16) -> &'static str {
    match id {
        995 => "Coins",
        526 => "Bones",
        1351 => "Bronze axe",
        1265 => "Bronze pickaxe",
        590 => "Tinderbox",
        303 => "Small fishing net",
        1205 => "Bronze dagger",
        1277 => "Bronze sword",
        1171 => "Wooden shield",
        841 => "Shortbow",
        882 => "Bronze arrows",
        554 => "Air rune",
        555 => "Water rune",
        556 => "Earth rune",
        557 => "Fire rune",
        558 => "Mind rune",
        559 => "Body rune",
        1511 => "Logs",
        1521 => "Oak logs",
        317 => "Raw shrimps",
        436 => "Copper ore",
        438 => "Tin ore",
        _ => "Item",
    }
}

/// A live interactive object (tree / rock / fishing spot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveObject {
    pub obj_id: u16,
    pub position: Position,
    /// None = ready, Some(tick) = depleted until that tick.
    pub respawn_at: Option<u64>,
}

impl LiveObject {
    pub fn view(&self) -> packets::ObjectView {
        packets::ObjectView {
            x: self.position.x,
            y: self.position.y,
            plane: self.position.plane,
            obj_id: self.obj_id,
            depleted: u8::from(!self.ready()),
        }
    }

    pub fn ready(&self) -> bool {
        self.respawn_at.is_none()
    }
}

/// Mutable world state.
pub struct WorldState {
    pub props: WorldProps,
    pub db: Db,
    pub tick_count: u64,
    /// Logged-in players by username (case preserved).
    pub players: HashMap<String, Player>,
    pub npcs: Vec<LiveNpc>,
    pub ge: GrandExchange,
    /// Outbound channels per logged-in player (username keyed).
    pub sessions: HashMap<String, SessionSender>,
    /// Items lying on the ground (NPC drops, player drops).
    pub ground_items: Vec<GroundItem>,
    /// Item definitions (upstream JSON data file or the classic fallback).
    pub item_defs: ItemDefs,
    /// Interactive skilling objects (trees, rocks, fishing spots).
    pub objects: Vec<LiveObject>,
    /// Terrain collision when a real 530 cache is available; otherwise the
    /// pass-all map keeps the game playable.
    pub terrain: Option<crate::movement::TerrainMap>,
}

impl WorldState {
    pub fn new(props: WorldProps, db: Db) -> Self {
        let ge = GrandExchange::new(0);
        let enable_bots = props.enable_bots;
        let mut npcs = Vec::new();
        if enable_bots {
            for (i, spawn) in lumbridge_npc_spawns().into_iter().enumerate() {
                npcs.push(LiveNpc {
                    index: i as u16 + 1,
                    npc_id: spawn.npc_id,
                    spawn: spawn.position,
                    position: spawn.position,
                    wander_radius: spawn.wander_radius,
                    hp: npc_def(spawn.npc_id).max_hp,
                    respawn_at: None,
                    wander_cooldown: rand::thread_rng().gen_range(3..10),
                    target: None,
                });
            }
        }
        let mut world = Self {
            props,
            db,
            tick_count: 0,
            players: HashMap::new(),
            npcs,
            ge,
            sessions: HashMap::new(),
            ground_items: Vec::new(),
            item_defs: ItemDefs::fallback(),
            objects: lumbridge_skill_objects()
                .into_iter()
                .map(|(obj_id, position)| LiveObject {
                    obj_id,
                    position,
                    respawn_at: None,
                })
                .collect(),
            terrain: None,
        };
        // Tests (and a cache-less install) can opt into terrain collisions via
        // RS2009_CACHE_DIR; the server wires the real cache dir in
        // `run_with_listeners`.
        if let Ok(dir) = std::env::var("RS2009_CACHE_DIR") {
            if let Some(mut map) = crate::movement::TerrainMap::open(std::path::Path::new(&dir)) {
                map.preload_around(&mut world.npcs, SPAWN);
                world.terrain = Some(map);
            }
        }
        world
    }

    fn tile_flags(&self, pos: Position) -> crate::movement::TileFlags {
        match &self.terrain {
            Some(map) => map.flags(pos.x, pos.y, pos.plane),
            None => OpenWorldMap.flags(pos.x, pos.y, pos.plane),
        }
    }

    // ---- sessions -----------------------------------------------------------

    /// Registers a session channel; returns whether the player was online.
    pub fn attach_session(&mut self, username: &str, sender: SessionSender) -> bool {
        if self.players.contains_key(username) {
            self.sessions.insert(username.to_string(), sender);
            true
        } else {
            false
        }
    }

    pub fn detach_session(&mut self, username: &str) {
        self.sessions.remove(username);
    }

    /// Queues a frame to every online player.
    pub fn broadcast(&self, frame: &[u8]) {
        for tx in self.sessions.values() {
            let _ = tx.send(frame.to_vec());
        }
    }

    /// Queues a frame to one player (no-op when offline).
    pub fn send_to(&self, username: &str, frame: &[u8]) {
        if let Some(tx) = self.sessions.get(username) {
            let _ = tx.send(frame.to_vec());
        }
    }

    pub fn message(&self, username: &str, text: &str) {
        self.send_to(username, &packets::encode_message(text));
    }

    /// Snapshot of every live NPC on the wire format.
    pub fn npc_list_frame(&self) -> Vec<u8> {
        let views: Vec<NpcView> = self
            .npcs
            .iter()
            .filter(|n| n.alive())
            .map(|n| n.view())
            .collect();
        packets::encode_npc_list(&views)
    }

    /// Snapshot of every ground item on the wire format.
    pub fn ground_item_list_frame(&self) -> Vec<u8> {
        let views: Vec<GroundItemView> = self.ground_items.iter().map(|i| i.view()).collect();
        packets::encode_ground_item_list(&views)
    }

    /// Snapshot of every interactive object on the wire format.
    pub fn object_list_frame(&self) -> Vec<u8> {
        let views: Vec<packets::ObjectView> = self.objects.iter().map(|o| o.view()).collect();
        packets::encode_object_list(&views)
    }

    /// Spawns an item on a tile and broadcasts the spawn to every session.
    pub fn spawn_ground_item(&mut self, item_id: u16, amount: u32, position: Position) {
        self.ground_items.push(GroundItem {
            item_id,
            amount,
            position,
            despawn_at: self.tick_count + GROUND_ITEM_DESPAWN_TICKS,
        });
        let view = GroundItemView {
            x: position.x,
            y: position.y,
            plane: position.plane,
            item_id,
            amount,
        };
        self.broadcast(&packets::encode_ground_item_spawn(&view));
    }

    // ---- ticking -----------------------------------------------------------

    /// One 600 ms tick.
    pub fn step_tick(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
        self.tick_players();
        self.tick_npcs();
        self.tick_combat();
        self.tick_ground_items();
        self.tick_objects();
        self.tick_skilling();
    }

    /// Regrows depleted objects.
    fn tick_objects(&mut self) {
        let tick = self.tick_count;
        let regrown: Vec<LiveObject> = self
            .objects
            .iter()
            .filter(|o| o.respawn_at.is_some_and(|at| tick >= at))
            .map(|o| LiveObject {
                respawn_at: None,
                ..*o
            })
            .collect();
        if regrown.is_empty() {
            return;
        }
        for obj in self.objects.iter_mut() {
            if obj.respawn_at.is_some_and(|at| tick >= at) {
                obj.respawn_at = None;
            }
        }
        for obj in regrown {
            self.broadcast(&packets::encode_object_update(&obj.view()));
        }
    }

    /// Advances every player's skilling action: chase to the object, roll
    /// success every few ticks, grant the product + XP, deplete.
    fn tick_skilling(&mut self) {
        let tick = self.tick_count;
        let usernames: Vec<String> = self.players.keys().cloned().collect();
        let mut chat: Vec<(String, String)> = Vec::new();
        let mut xp_gains: Vec<(String, usize, f64)> = Vec::new();
        let mut inventory_full: Vec<String> = Vec::new();
        let mut depletions: Vec<LiveObject> = Vec::new();
        let mut player_moves: Vec<(String, Position)> = Vec::new();
        let mut stop_action: Vec<String> = Vec::new();
        let mut panel_updates: Vec<String> = Vec::new();

        for name in usernames {
            let Some(player) = self.players.get_mut(&name) else {
                continue;
            };
            let Some(action) = player.skill_action else {
                continue;
            };
            // the object must still exist, be ready, and be a skilling object
            let Some(obj) = self
                .objects
                .iter()
                .find(|o| o.position == action.target && o.obj_id == action.obj_id)
            else {
                stop_action.push(name.clone());
                continue;
            };
            if !obj.ready() {
                chat.push((name.clone(), "This tree has no more logs left.".into()));
                stop_action.push(name.clone());
                continue;
            }
            let Some(def) = skill_object_def(obj.obj_id) else {
                stop_action.push(name.clone());
                continue;
            };
            // walk to the object first
            let dist = chebyshev(&player.position, &obj.position);
            if dist > 1 {
                if let Some(next) = player.chase_step(&obj.position) {
                    player_moves.push((name.clone(), next));
                }
                continue;
            }
            // roll on the cooldown
            if player.skilling_cooldown > 0 {
                player.skilling_cooldown -= 1;
                continue;
            }
            player.skilling_cooldown = def.roll_ticks;
            let level = player.skills.levels()[def.skill];
            let chance = crate::skilling::success_chance(level, def.req_level);
            if !rand::thread_rng().gen_bool(chance) {
                continue; // try again next roll
            }
            // success: product into the pack
            if !player.add_item(def.product, 1) {
                inventory_full.push(name.clone());
                stop_action.push(name.clone());
                continue;
            }
            chat.push((name.clone(), format!("You get some {}.", def.product_name)));
            xp_gains.push((name.clone(), def.skill, def.xp));
            panel_updates.push(name.clone());
            if def.respawn_ticks > 0 {
                depletions.push(LiveObject {
                    respawn_at: Some(tick + def.respawn_ticks),
                    ..*obj
                });
                stop_action.push(name.clone());
            }
            // fishing spots never deplete: keep going until the pack fills
        }

        for (name, pos) in player_moves {
            if let Some(player) = self.players.get_mut(&name) {
                player.position = pos;
            }
        }
        for name in stop_action {
            if let Some(player) = self.players.get_mut(&name) {
                player.skill_action = None;
                player.skilling_cooldown = 0;
            }
        }
        for (name, text) in chat {
            self.message(&name, &text);
        }
        for name in panel_updates {
            self.send_item_panels(&name);
        }
        for name in inventory_full {
            self.message(&name, "Your pack is too full to hold any more.");
        }
        // deplete: stamp the respawn tick + broadcast the stump
        for mut obj in depletions {
            if let Some(live) = self
                .objects
                .iter_mut()
                .find(|o| o.position == obj.position && o.obj_id == obj.obj_id)
            {
                live.respawn_at = obj.respawn_at;
                obj = *live;
            }
            self.broadcast(&packets::encode_object_update(&obj.view()));
        }
        for (name, skill, base_xp) in xp_gains {
            let Some(gain) = self.add_player_xp(&name, skill, base_xp) else {
                continue;
            };
            let xp_after = self
                .players
                .get(&name)
                .map(|p| p.skills.xp[skill])
                .unwrap_or(0);
            self.send_to(
                &name,
                &packets::encode_skill_update(skill, gain.new_level, xp_after as i32),
            );
            if gain.level_up {
                let label = crate::SKILL_NAMES.get(skill).copied().unwrap_or("skill");
                self.message(
                    &name,
                    &format!("Congratulations, you just advanced a {label} level."),
                );
            }
        }
    }

    /// Starts a skilling action on the object at a tile (click).
    pub fn object_action(&mut self, username: &str, x: u16, y: u16) -> bool {
        let Some(player) = self.players.get(username) else {
            return false;
        };
        let Some(obj) = self
            .objects
            .iter()
            .find(|o| o.position.x == x && o.position.y == y && o.ready())
        else {
            return false;
        };
        let Some(def) = skill_object_def(obj.obj_id) else {
            return false;
        };
        // tool gate: pack or worn
        let has_tool = player
            .inventory
            .iter()
            .chain(player.equipment.iter())
            .any(|s| s.id == def.tool);
        if !has_tool {
            self.message(username, &format!("You need {} to do that.", def.tool_name));
            return true; // handled: no action starts
        }
        // level gate
        let level = player.skills.levels()[def.skill];
        if level < def.req_level {
            let label = crate::SKILL_NAMES
                .get(def.skill)
                .copied()
                .unwrap_or("skill");
            self.message(
                username,
                &format!("You need {label} level {} to do that.", def.req_level),
            );
            return true;
        }
        let Some(player) = self.players.get_mut(username) else {
            return false;
        };
        player.skill_action = Some(SkillAction {
            obj_id: obj.obj_id,
            target: obj.position,
        });
        player.skilling_cooldown = 0;
        player.walk_target = None;
        player.combat_target = None;
        self.message(username, def.verb);
        true
    }

    /// Removes ground items past their despawn tick.
    fn tick_ground_items(&mut self) {
        let tick = self.tick_count;
        let expired: Vec<GroundItem> = self
            .ground_items
            .iter()
            .filter(|i| tick >= i.despawn_at)
            .copied()
            .collect();
        if expired.is_empty() {
            return;
        }
        self.ground_items.retain(|i| tick < i.despawn_at);
        for item in expired {
            self.broadcast(&packets::encode_ground_item_remove(
                item.position.x,
                item.position.y,
                item.item_id,
            ));
        }
    }

    fn tick_players(&mut self) {
        let tick = self.tick_count;
        let mut moved: Vec<(String, Position)> = Vec::new();
        let mut energy_frames: Vec<(String, u8)> = Vec::new();
        for (name, player) in self.players.iter_mut() {
            // energy + hp regen
            let before = player.run_energy;
            player.energy_tick(tick);
            if player.run_energy != before {
                energy_frames.push((name.clone(), player.run_energy));
            }
            if tick % 30 == 0 && player.current_hp < player.max_hp() {
                player.current_hp += 1;
            }
            if player.combat_cooldown > 0 {
                player.combat_cooldown -= 1;
            }

            // movement: follow the precomputed A* path, 1-2 tiles per tick
            let mut steps = if player.running { 2 } else { 1 };
            while steps > 0 {
                if player.running && player.run_energy == 0 {
                    player.running = false;
                }
                let Some(next) = player.walk_path.front().copied() else {
                    player.walk_target = None;
                    break;
                };
                if next == player.position {
                    player.walk_path.pop_front();
                    continue;
                }
                // re-validate (the world may have changed since planning)
                // disjoint field borrows: terrain (immutable) vs players (mutable)
                let ok = match &self.terrain {
                    Some(map) => crate::movement::step_allowed(map, player.position, next),
                    None => crate::movement::step_allowed(&OpenWorldMap, player.position, next),
                };
                if !ok {
                    player.walk_target = None;
                    player.walk_path.clear();
                    break;
                }
                if player.running {
                    player.drain_run_energy(1);
                }
                player.walk_path.pop_front();
                player.position = next;
                moved.push((name.clone(), player.position));
                if player.walk_path.is_empty() {
                    player.walk_target = None;
                }
                steps -= 1;
            }
        }
        for (name, pos) in moved {
            self.send_to(&name, &packets::encode_player_pos(pos.x, pos.y, pos.plane));
        }
        for (name, energy) in energy_frames {
            self.send_to(&name, &packets::encode_run_energy(energy));
        }
    }

    fn tick_npcs(&mut self) {
        let tick = self.tick_count;
        let mut updates: Vec<(NpcView,)> = Vec::new();
        let mut removals: Vec<u16> = Vec::new();
        for npc in self.npcs.iter_mut() {
            if let Some(at) = npc.respawn_at {
                if tick >= at {
                    npc.respawn_at = None;
                    npc.hp = npc.max_hp();
                    npc.position = npc.spawn;
                    npc.target = None;
                    updates.push((npc.view(),));
                }
                continue;
            }
            // wander only when not in a fight
            if npc.target.is_some() {
                continue;
            }
            if npc.wander_cooldown > 0 {
                npc.wander_cooldown -= 1;
                continue;
            }
            npc.wander_cooldown = rand::thread_rng().gen_range(4..12);
            let dx = rand::thread_rng().gen_range(-1i32..=1);
            let dy = rand::thread_rng().gen_range(-1i32..=1);
            if dx == 0 && dy == 0 {
                continue;
            }
            let next = Position {
                x: (npc.position.x as i32 + dx) as u16,
                y: (npc.position.y as i32 + dy) as u16,
                plane: npc.position.plane,
            };
            let too_far = (next.x as i32 - npc.spawn.x as i32).abs() > npc.wander_radius as i32
                || (next.y as i32 - npc.spawn.y as i32).abs() > npc.wander_radius as i32;
            if too_far || next.x < 3000 || next.y < 3000 {
                continue;
            }
            // disjoint field borrows: terrain vs npcs
            let flags = match &self.terrain {
                Some(map) => map.flags(next.x, next.y, next.plane),
                None => OpenWorldMap.flags(next.x, next.y, next.plane),
            };
            if !flags.blocks_entry() {
                npc.position = next;
                updates.push((npc.view(),));
            }
        }
        let _ = &removals;
        for (view,) in updates {
            self.broadcast(&packets::encode_npc_update(&view));
        }
    }

    fn tick_combat(&mut self) {
        let tick = self.tick_count;
        // player -> npc melee
        let mut npc_updates: Vec<NpcView> = Vec::new();
        let mut removals: Vec<u16> = Vec::new();
        let mut chat: Vec<(String, String)> = Vec::new();
        let mut xp_gains: Vec<(String, usize, f64)> = Vec::new();
        let mut dead_players: Vec<String> = Vec::new();
        let mut player_moves: Vec<(String, Position)> = Vec::new();

        let usernames: Vec<String> = self.players.keys().cloned().collect();
        for name in usernames {
            let Some(player) = self.players.get_mut(&name) else {
                continue;
            };
            let Some(target_idx) = player.combat_target else {
                continue;
            };
            let Some(npc) = self.npcs.iter().find(|n| n.index == target_idx) else {
                player.combat_target = None;
                continue;
            };
            if !npc.alive() {
                player.combat_target = None;
                continue;
            }
            let npc_pos = npc.position;
            let npc_id = npc.npc_id;
            let dist = chebyshev(&player.position, &npc_pos);
            if dist > 1 {
                // chase one tile toward the target
                if let Some(next) = player.chase_step(&npc_pos) {
                    player_moves.push((name.clone(), next));
                }
                continue;
            }
            if player.combat_cooldown > 0 {
                continue;
            }
            player.combat_cooldown = 4;
            let max = crate::combat::max_hit(
                player.skills.levels()[rs2009_protocol::packets::skill_id::STRENGTH],
                self.item_defs.strength_bonus(&player.equipment),
            );
            let dmg = if max == 0 {
                0
            } else {
                rand::thread_rng().gen_range(0..=max)
            };
            let def = npc_def(npc_id);
            // land the hit on the NPC
            let (npc_died, hp_after) = {
                let mut npc = self
                    .npcs
                    .iter_mut()
                    .find(|n| n.index == target_idx)
                    .expect("npc exists");
                npc.hp -= dmg as i16;
                if def.retaliates {
                    npc.target = Some(name.clone());
                }
                (npc.hp <= 0, npc.hp)
            };
            if dmg > 0 {
                chat.push((
                    name.clone(),
                    format!("You hit the {} for {dmg} damage.", def.name),
                ));
                xp_gains.push((
                    name.clone(),
                    rs2009_protocol::packets::skill_id::ATTACK,
                    dmg as f64 * 4.0,
                ));
                xp_gains.push((
                    name.clone(),
                    rs2009_protocol::packets::skill_id::HITPOINTS,
                    (dmg as f64 * 4.0) / 3.0,
                ));
            } else {
                chat.push((name.clone(), format!("You miss the {}.", def.name)));
            }
            if npc_died {
                chat.push((
                    name.clone(),
                    format!(
                        "The {} dies. You gain {} Attack XP.",
                        def.name,
                        def.xp as u32 * 4
                    ),
                ));
                xp_gains.push((
                    name.clone(),
                    rs2009_protocol::packets::skill_id::ATTACK,
                    def.xp * 4.0,
                ));
                xp_gains.push((
                    name.clone(),
                    rs2009_protocol::packets::skill_id::HITPOINTS,
                    def.xp * 4.0 / 3.0,
                ));
                let mut npc = self
                    .npcs
                    .iter_mut()
                    .find(|n| n.index == target_idx)
                    .expect("npc exists");
                npc.hp = 0;
                npc.respawn_at = Some(tick + 16);
                npc.target = None;
                removals.push(target_idx);
                // loot: bones (+ sometimes coins) land on the corpse tile
                for (item_id, amount) in roll_npc_drops(npc_id) {
                    self.spawn_ground_item(item_id, amount, npc_pos);
                }
            } else {
                let view = self
                    .npcs
                    .iter()
                    .find(|n| n.index == target_idx)
                    .map(|n| n.view())
                    .expect("npc alive");
                let _ = hp_after;
                npc_updates.push(view);
            }
            // any player whose NPC died stops fighting
            if npc_died {
                if let Some(player) = self.players.get_mut(&name) {
                    player.combat_target = None;
                }
            }
        }

        // npc -> player retaliation
        for npc in self.npcs.iter() {
            let Some(target) = npc.target.clone() else {
                continue;
            };
            if !npc.alive() {
                continue;
            }
            let Some(player) = self.players.get_mut(&target) else {
                continue;
            };
            if player.combat_target != Some(npc.index) && player.position != npc.position {
                // stop fighting if the player fled far
                if chebyshev(&player.position, &npc.position) > 6 {
                    continue;
                }
            }
            if chebyshev(&player.position, &npc.position) > 1 {
                continue;
            }
            if player.npc_hit_cooldown > 0 {
                player.npc_hit_cooldown -= 1;
                continue;
            }
            player.npc_hit_cooldown = 4;
            let def = npc_def(npc.npc_id);
            if def.max_hit == 0 {
                continue;
            }
            let dmg = rand::thread_rng().gen_range(0..=def.max_hit);
            player.current_hp -= dmg as i32;
            chat.push((
                target.clone(),
                if dmg > 0 {
                    format!("The {} hits you for {dmg} damage.", def.name)
                } else {
                    format!("The {} misses you.", def.name)
                },
            ));
            if player.current_hp <= 0 {
                player.current_hp = player.max_hp();
                player.position = SPAWN;
                player.walk_target = None;
                player.combat_target = None;
                chat.push((target.clone(), "Oh dear, you are dead!".to_string()));
                dead_players.push(target.clone());
            }
        }

        for (name, pos) in player_moves {
            if let Some(player) = self.players.get_mut(&name) {
                player.position = pos;
            }
        }

        for (name, text) in chat {
            self.message(&name, &text);
        }
        for (name, skill, base_xp) in xp_gains {
            if let Some(gain) = self.add_player_xp(&name, skill, base_xp) {
                let xp_after = self
                    .players
                    .get(&name)
                    .map(|p| p.skills.xp[skill])
                    .unwrap_or(0);
                self.send_to(
                    &name,
                    &packets::encode_skill_update(skill, gain.new_level, xp_after as i32),
                );
            }
        }
        for view in npc_updates {
            self.broadcast(&packets::encode_npc_update(&view));
        }
        for idx in removals {
            self.broadcast(&packets::encode_npc_remove(idx));
        }
        for name in dead_players {
            if let Some(player) = self.players.get(&name) {
                self.broadcast(&packets::encode_player_pos(
                    player.position.x,
                    player.position.y,
                    player.position.plane,
                ));
            }
        }
    }

    /// Sets a player's walk destination and plans the route with A*
    /// (walls, water and corners respected from the real cache locs).
    /// Returns true when the walk is reachable.
    pub fn set_walk_target(&mut self, username: &str, x: u16, y: u16, run: bool) -> bool {
        let from = {
            let Some(player) = self.players.get_mut(username) else {
                return false;
            };
            player.combat_target = None; // walking cancels combat
            player.skill_action = None; // ...and any skilling action
            player.skilling_cooldown = 0;
            player.running = run && player.run_energy > 0;
            player.position
        };
        if let Some(map) = &mut self.terrain {
            map.ensure_chunk(from.x as i32 / 64, from.y as i32 / 64);
            map.ensure_chunk(x as i32 / 64, y as i32 / 64);
        }
        let to = Position {
            x,
            y,
            plane: from.plane,
        };
        let path = match &self.terrain {
            Some(map) => crate::movement::find_path(map, from, to, 4_000),
            None => crate::movement::find_path(&OpenWorldMap, from, to, 4_000),
        };
        let Some(steps) = path else {
            self.message(username, "You can't reach that.");
            if let Some(player) = self.players.get_mut(username) {
                player.walk_target = None;
                player.walk_path.clear();
            }
            return false;
        };
        if let Some(player) = self.players.get_mut(username) {
            player.walk_target = Some(to);
            player.walk_path = steps.into();
        }
        true
    }

    /// Starts a melee fight with an NPC (click-attack).
    pub fn attack_npc(&mut self, username: &str, index: u16) -> bool {
        let Some(npc) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return false;
        };
        let def = npc_def(npc.npc_id);
        if def.max_hp == 0 {
            let _ = def;
            self.message(username, "You can't attack that.");
            return true; // handled, no combat
        }
        let Some(player) = self.players.get_mut(username) else {
            return false;
        };
        player.combat_target = Some(index);
        player.walk_target = None;
        true
    }

    /// Picks up a ground item (click on the tile). The player must stand on
    /// or next to the item. Returns true when the item moved to the pack.
    pub fn pickup_item(&mut self, username: &str, x: u16, y: u16, item_id: u16) -> bool {
        let Some(player) = self.players.get(username) else {
            return false;
        };
        // find the item on that tile
        let Some(pos) = self
            .ground_items
            .iter()
            .position(|i| i.position.x == x && i.position.y == y && i.item_id == item_id)
        else {
            return false; // already gone (or never existed)
        };
        let item = self.ground_items[pos];
        if chebyshev(&player.position, &item.position) > 1 {
            self.message(username, "You need to move closer to pick that up.");
            return false;
        }
        // make room first so a full pack leaves the item on the ground
        let Some(player) = self.players.get_mut(username) else {
            return false;
        };
        if !player.add_item(item.item_id, item.amount) {
            self.message(username, "You don't have enough inventory space.");
            return false;
        }
        self.ground_items.remove(pos);
        let label = item_name(item.item_id);
        let text = if item.amount > 1 {
            format!("You pick up the {label} ({})x.", item.amount)
        } else {
            format!("You pick up the {label}.")
        };
        self.message(username, &text);
        self.broadcast(&packets::encode_ground_item_remove(x, y, item.item_id));
        true
    }

    /// Builds the wire snapshot of a player's inventory.
    pub fn inventory_views(player: &Player, defs: &ItemDefs) -> Vec<packets::InvItemView> {
        player
            .inventory
            .iter()
            .enumerate()
            .map(|(slot, stack)| packets::InvItemView {
                slot: slot as u8,
                item_id: stack.id,
                amount: stack.amount,
                name: defs.name(stack.id).to_string(),
            })
            .collect()
    }

    /// Pushes the current inventory + equipment frames to one player.
    pub fn send_item_panels(&self, username: &str) {
        let Some(player) = self.players.get(username) else {
            return;
        };
        self.send_to(
            username,
            &packets::encode_inventory(&Self::inventory_views(player, &self.item_defs)),
        );
        self.send_to(
            username,
            &packets::encode_equipment(&Self::equipment_views(player, &self.item_defs)),
        );
    }

    pub fn equipment_views(player: &Player, defs: &ItemDefs) -> Vec<packets::InvItemView> {
        player
            .equipment
            .iter()
            .enumerate()
            .map(|(slot, stack)| packets::InvItemView {
                slot: slot as u8,
                item_id: stack.id,
                amount: stack.amount,
                name: defs.name(stack.id).to_string(),
            })
            .collect()
    }

    /// Announces the player's melee max hit after gear changes.
    fn announce_max_hit(&self, username: &str) {
        let Some(player) = self.players.get(username) else {
            return;
        };
        let bonus = self.item_defs.strength_bonus(&player.equipment);
        let str_level = player.skills.levels()[skill_id::STRENGTH];
        let max = crate::combat::max_hit(str_level, bonus);
        self.message(username, &format!("Your max hit is now {max}."));
    }

    /// Applies an inventory/equipment action (equip / unequip / drop).
    /// Returns true when something changed.
    pub fn item_action(&mut self, username: &str, slot: u8, action: u8) -> bool {
        match action {
            packets::item_action::EQUIP => self.equip_item(username, slot),
            packets::item_action::UNEQUIP => self.unequip_item(username, slot),
            packets::item_action::DROP => self.drop_item(username, slot),
            _ => false,
        }
    }

    fn equip_item(&mut self, username: &str, slot: u8) -> bool {
        // phase 1: validate against the definition + skill levels
        let (stack, def_slot, two_handed, item_name) = {
            let Some(player) = self.players.get(username) else {
                return false;
            };
            let Some(stack) = player.inventory.get(slot as usize).copied() else {
                return false;
            };
            let Some(def) = self.item_defs.get(stack.id) else {
                self.message(username, "You can't wear that.");
                return false;
            };
            if !def.equipable {
                self.message(username, "You can't wear that.");
                return false;
            }
            let levels = player.skills.levels();
            for (skill, level) in &def.requirements {
                if levels[*skill as usize] < *level {
                    let label = crate::SKILL_NAMES
                        .get(*skill as usize)
                        .copied()
                        .unwrap_or("that skill");
                    self.message(
                        username,
                        &format!("You need {label} level {level} to equip this."),
                    );
                    return false;
                }
            }
            (stack, def.equipment_slot, def.two_handed, def.name.clone())
        };
        // phase 2: mutate the pack / worn items
        let equipped = {
            let Some(player) = self.players.get_mut(username) else {
                return false;
            };
            // same-slot conflict (a 2h weapon also displaces the shield and
            // vice versa): the worn item returns to the pack
            let conflict = player.equipment.iter().position(|s| {
                let Some(d) = self.item_defs.get(s.id) else {
                    return false;
                };
                let same_slot = d.equipment_slot == def_slot;
                let shield_vs_2h = def_slot == crate::items::slot::SHIELD
                    && d.equipment_slot == crate::items::slot::WEAPON
                    && d.two_handed;
                let twoh_vs_shield = def_slot == crate::items::slot::WEAPON
                    && two_handed
                    && d.equipment_slot == crate::items::slot::SHIELD;
                same_slot || shield_vs_2h || twoh_vs_shield
            });
            let swap_ok = match conflict {
                Some(idx) => {
                    let removed = player.equipment.swap_remove(idx);
                    if player.add_item(removed.id, removed.amount) {
                        true
                    } else {
                        // no pack space: put the worn item back and refuse
                        player.equipment.push(removed);
                        false
                    }
                }
                None => true,
            };
            if !swap_ok {
                None
            } else {
                player.inventory.remove(slot as usize);
                player.equipment.push(stack);
                Some(())
            }
        };
        if equipped.is_none() {
            self.message(username, "You don't have enough inventory space.");
            return false;
        }
        self.message(username, &format!("You equip the {item_name}."));
        self.send_item_panels(username);
        self.announce_max_hit(username);
        true
    }

    /// Takes one equipped item off into the pack.
    fn unequip_item(&mut self, username: &str, slot: u8) -> bool {
        let outcome = {
            let Some(player) = self.players.get_mut(username) else {
                return false;
            };
            let Some(stack) = player.equipment.get(slot as usize).copied() else {
                return false;
            };
            if !player.add_item(stack.id, stack.amount) {
                None
            } else {
                player.equipment.remove(slot as usize);
                Some(stack)
            }
        };
        let Some(stack) = outcome else {
            self.message(username, "You don't have enough inventory space.");
            return false;
        };
        let name = self.item_defs.name(stack.id).to_string();
        self.message(username, &format!("You remove the {name}."));
        self.send_item_panels(username);
        self.announce_max_hit(username);
        true
    }

    /// Drops an inventory item onto the player's tile.
    fn drop_item(&mut self, username: &str, slot: u8) -> bool {
        let outcome = {
            let Some(player) = self.players.get_mut(username) else {
                return false;
            };
            let Some(stack) = player.inventory.get(slot as usize).copied() else {
                return false;
            };
            let tile = player.position;
            player.inventory.remove(slot as usize);
            (stack, tile)
        };
        let (stack, tile) = outcome;
        self.spawn_ground_item(stack.id, stack.amount, tile);
        let name = self.item_defs.name(stack.id).to_string();
        self.message(username, &format!("You drop the {name}."));
        self.send_item_panels(username);
        true
    }

    /// Handles a chat line (public chat or a `::` command).
    pub fn chat(&mut self, username: &str, text: &str) {
        let text = text.trim();
        if let Some(cmd) = text.strip_prefix("::") {
            let mut parts = cmd.split_whitespace();
            match (parts.next().unwrap_or(""), parts.next()) {
                ("pos", _) => {
                    let Some(player) = self.players.get(username) else {
                        return;
                    };
                    self.message(
                        username,
                        &format!(
                            "You are at {} {} (plane {})",
                            player.position.x, player.position.y, player.position.plane
                        ),
                    );
                }
                ("energy", _) => {
                    let Some(player) = self.players.get(username) else {
                        return;
                    };
                    self.message(username, &format!("Run energy: {}", player.run_energy));
                }
                ("npcs", _) => {
                    let alive = self.npcs.iter().filter(|n| n.alive()).count();
                    self.message(username, &format!("{alive} NPCs alive nearby."));
                }
                ("home", _) => {
                    if let Some(player) = self.players.get_mut(username) {
                        player.walk_target = None;
                        player.position = SPAWN;
                    }
                    self.broadcast(&packets::encode_player_pos(SPAWN.x, SPAWN.y, SPAWN.plane));
                }
                (unknown, _) => {
                    self.message(username, &format!("Unknown command: {unknown}"));
                }
            }
            return;
        }
        if text.is_empty() {
            return;
        }
        let line = format!("{username}: {text}");
        self.broadcast(&packets::encode_message(&line));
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
        // Make sure the spawn chunks are loaded for the fresh position.
        let (px, py) = (player.position.x, player.position.y);
        self.players.insert(display_name.clone(), player);
        if let Some(map) = &mut self.terrain {
            map.ensure_chunk(px as i32 / 64, py as i32 / 64);
        }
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
        self.sessions.remove(username);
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

/// Chebyshev (chessboard) distance between two tiles.
pub fn chebyshev(a: &Position, b: &Position) -> i32 {
    (a.x as i32 - b.x as i32)
        .abs()
        .max((a.y as i32 - b.y as i32).abs())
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

    #[test]
    fn walk_target_moves_player_over_ticks() {
        let mut world = test_world();
        world.login_player("walker", "pw").unwrap();
        assert!(world.set_walk_target("walker", 3227, 3218, false));
        // 5 tiles east (3222 -> 3227) with the pass-all map: 5 ticks walking
        for _ in 0..5 {
            world.step_tick();
        }
        let pos = world.players.get("walker").unwrap().position;
        assert_eq!((pos.x, pos.y), (3227, 3218));
        assert!(world.players.get("walker").unwrap().walk_target.is_none());
    }

    #[test]
    fn walk_sessions_receive_position_frames() {
        let mut world = test_world();
        world.login_player("mover", "pw").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        assert!(world.attach_session("mover", tx));
        assert!(world.set_walk_target("mover", 3224, 3218, false));
        for _ in 0..2 {
            world.step_tick();
        }
        let mut pos_frames = 0;
        while let Ok(frame) = rx.try_recv() {
            if frame[0] == packets::OPCODE_PLAYER_POS {
                pos_frames += 1;
            }
        }
        assert!(pos_frames >= 2, "one frame per step, got {pos_frames}");
        let pos = world.players.get("mover").unwrap().position;
        assert_eq!((pos.x, pos.y), (3224, 3218));
    }

    #[test]
    fn chat_command_pos_replies() {
        let mut world = test_world();
        world.login_player("cmdr", "pw").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        world.attach_session("cmdr", tx);
        world.chat("cmdr", "::pos");
        let mut saw = false;
        while let Ok(frame) = rx.try_recv() {
            if frame[0] == packets::OPCODE_MESSAGE {
                saw = true;
            }
        }
        assert!(saw);
    }

    #[test]
    fn attack_npc_kills_and_grants_xp() {
        let mut world = test_world();
        world.login_player("slayer", "pw").unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        world.attach_session("slayer", tx);
        // pick a Man (npc_id 1) spawn
        let man = world
            .npcs
            .iter()
            .find(|n| n.npc_id == 1 && n.alive())
            .expect("Man spawn exists");
        let idx = man.index;
        let pos = man.position;
        // teleport next to the Man
        world.players.get_mut("slayer").unwrap().position = Position {
            x: pos.x,
            y: pos.y + 1,
            plane: 0,
        };
        assert!(world.attack_npc("slayer", idx));
        // fight until dead (attack every 4 ticks; Man has 7 hp)
        let mut died = false;
        for _ in 0..200 {
            world.step_tick();
            if !world.npcs.iter().any(|n| n.index == idx && n.alive()) {
                died = true;
                break;
            }
        }
        assert!(died, "the Man should die eventually");
        let player = world.players.get("slayer").unwrap();
        assert!(player.skills.xp[packets::skill_id::ATTACK] > 0);
        // and it respawns after 16 ticks
        for _ in 0..20 {
            world.step_tick();
        }
        assert!(world.npcs.iter().any(|n| n.index == idx && n.alive()));
    }

    #[test]
    fn walking_cancels_combat() {
        let mut world = test_world();
        world.login_player("coward", "pw").unwrap();
        let man = world.npcs.iter().find(|n| n.npc_id == 1).unwrap();
        let idx = man.index;
        assert!(world.attack_npc("coward", idx));
        assert!(world.set_walk_target("coward", 3222, 3218, false));
        assert!(world.players.get("coward").unwrap().combat_target.is_none());
    }

    #[test]
    fn npc_death_drops_ground_items_and_frames() {
        let mut world = test_world();
        world.login_player("looter", "pw").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        world.attach_session("looter", tx);
        let man = world
            .npcs
            .iter()
            .find(|n| n.npc_id == 1 && n.alive())
            .unwrap();
        let idx = man.index;
        let pos = man.position;
        world.players.get_mut("looter").unwrap().position = Position {
            x: pos.x,
            y: pos.y + 1,
            plane: 0,
        };
        assert!(world.attack_npc("looter", idx));
        let mut died = false;
        for _ in 0..200 {
            world.step_tick();
            if !world.npcs.iter().any(|n| n.index == idx && n.alive()) {
                died = true;
                break;
            }
        }
        assert!(died, "the Man should die eventually");
        // bones always drop on the corpse tile
        assert!(world
            .ground_items
            .iter()
            .any(|i| i.item_id == ITEM_BONES && i.position == pos));
        // and a spawn frame reached the session
        let mut saw_spawn = false;
        while let Ok(frame) = rx.try_recv() {
            if frame[0] == packets::OPCODE_GROUND_ITEM_SPAWN {
                saw_spawn = true;
            }
        }
        assert!(saw_spawn, "sessions must hear about the drop");
    }

    #[test]
    fn pickup_moves_item_into_inventory() {
        let mut world = test_world();
        world.login_player("grabber", "pw").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        world.attach_session("grabber", tx);
        let drop_tile = Position {
            x: 3222,
            y: 3219,
            plane: 0,
        };
        world.spawn_ground_item(ITEM_BONES, 1, drop_tile);
        let before = world.players.get("grabber").unwrap().inventory.len();
        assert!(world.pickup_item("grabber", drop_tile.x, drop_tile.y, ITEM_BONES));
        assert!(world.ground_items.is_empty());
        let player = world.players.get("grabber").unwrap();
        assert_eq!(player.inventory.len(), before + 1);
        assert!(player.inventory.iter().any(|s| s.id == ITEM_BONES));
        // remove frame broadcast
        let mut saw_remove = false;
        while let Ok(frame) = rx.try_recv() {
            if frame[0] == packets::OPCODE_GROUND_ITEM_REMOVE {
                saw_remove = true;
            }
        }
        assert!(saw_remove);
        // picking up again finds nothing
        assert!(!world.pickup_item("grabber", drop_tile.x, drop_tile.y, ITEM_BONES));
    }

    #[test]
    fn pickup_requires_closeness_and_space() {
        let mut world = test_world();
        world.login_player("faraway", "pw").unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        world.attach_session("faraway", tx);
        // item 10 tiles away: refused
        world.spawn_ground_item(ITEM_COINS, 5, p(3232, 3218));
        assert!(!world.pickup_item("faraway", 3232, 3218, ITEM_COINS));
        assert_eq!(world.ground_items.len(), 1);
        // fill the pack (no coin stack in it, so coins cannot merge), then an
        // adjacent item must stay on the ground
        {
            let player = world.players.get_mut("faraway").unwrap();
            player.inventory.clear();
            while player.add_item(526, 1) {}
        }
        let nearby = p(3222, 3219);
        world.spawn_ground_item(ITEM_COINS, 5, nearby);
        assert!(!world.pickup_item("faraway", nearby.x, nearby.y, ITEM_COINS));
        assert!(world
            .ground_items
            .iter()
            .any(|i| i.item_id == ITEM_COINS && i.position == nearby));
    }

    #[test]
    fn ground_items_despawn_after_timeout() {
        let mut world = test_world();
        world.login_player("slowpoke", "pw").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        world.attach_session("slowpoke", tx);
        world.spawn_ground_item(ITEM_BONES, 1, p(3222, 3219));
        // tick past the despawn deadline
        for _ in 0..GROUND_ITEM_DESPAWN_TICKS + 1 {
            world.step_tick();
        }
        assert!(world.ground_items.is_empty());
        let mut saw_remove = false;
        while let Ok(frame) = rx.try_recv() {
            if frame[0] == packets::OPCODE_GROUND_ITEM_REMOVE {
                saw_remove = true;
            }
        }
        assert!(saw_remove, "despawn must broadcast a remove frame");
    }

    #[test]
    fn drop_table_always_contains_bones() {
        for id in 1..=9u16 {
            let drops = roll_npc_drops(id);
            assert!(drops.contains(&(ITEM_BONES, 1)), "npc {id} drops bones");
        }
    }

    #[test]
    fn equip_moves_item_and_boosts_strength() {
        let mut world = test_world();
        world.login_player("knight", "pw").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        world.attach_session("knight", tx);
        // find the bronze sword in the default starter pack
        let sword_slot = {
            let player = world.players.get("knight").unwrap();
            player
                .inventory
                .iter()
                .position(|s| s.id == 1277)
                .expect("starter pack has the bronze sword") as u8
        };
        // sword (+5 str) + shield (0): total bonus 5
        assert!(world.item_action("knight", sword_slot, packets::item_action::EQUIP));
        let player = world.players.get("knight").unwrap();
        assert!(player.equipment.iter().any(|s| s.id == 1277));
        assert!(!player.inventory.iter().any(|s| s.id == 1277));
        assert_eq!(world.item_defs.strength_bonus(&player.equipment), 5);
        // wire: inventory + equipment frames pushed
        let (mut saw_inv, mut saw_equip) = (false, false);
        while let Ok(frame) = rx.try_recv() {
            match frame[0] {
                packets::OPCODE_INVENTORY => saw_inv = true,
                packets::OPCODE_EQUIPMENT => saw_equip = true,
                _ => {}
            }
        }
        assert!(saw_inv && saw_equip);
        // unequip returns it to the pack
        assert!(world.item_action("knight", 0, packets::item_action::UNEQUIP));
        let player = world.players.get("knight").unwrap();
        assert!(player.inventory.iter().any(|s| s.id == 1277));
        assert_eq!(world.item_defs.strength_bonus(&player.equipment), 0);
    }

    #[test]
    fn equip_rejects_nonwearables_and_unknown() {
        let mut world = test_world();
        world.login_player("fashion", "pw").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        world.attach_session("fashion", tx);
        // bones (slot 0 after clearing? find bones if present; use tinderbox 590)
        let tinder = {
            let player = world.players.get("fashion").unwrap();
            player
                .inventory
                .iter()
                .position(|s| s.id == 590)
                .expect("starter pack has a tinderbox") as u8
        };
        assert!(!world.item_action("fashion", tinder, packets::item_action::EQUIP));
        // unknown slot
        assert!(!world.item_action("fashion", 27, packets::item_action::EQUIP));
        // unknown action id
        assert!(!world.item_action("fashion", 0, 99));
        let _ = &mut rx; // messages may be queued; nothing to assert
    }

    #[test]
    fn equip_respects_level_requirements() {
        let mut world = test_world();
        world.login_player("noob", "pw").unwrap();
        // rune axe 1359: str +29 but requires Mining/Axe... our fallback has
        // no rune axe, so use a custom defs table with requirements
        let mut defs = crate::items::ItemDefs::fallback();
        defs.insert(crate::items::ItemDef {
            id: 1359,
            name: "Rune axe".into(),
            examine: String::new(),
            equipable: true,
            equipment_slot: crate::items::slot::WEAPON,
            melee_strength: 29,
            two_handed: false,
            requirements: vec![(rs2009_protocol::packets::skill_id::MINING as u8, 41)],
        });
        world.item_defs = defs;
        {
            let player = world.players.get_mut("noob").unwrap();
            player.inventory.clear();
            player.inventory.push(rs2009_db::saves::ItemStack {
                id: 1359,
                amount: 1,
            });
        }
        assert!(!world.item_action("noob", 0, packets::item_action::EQUIP));
        assert!(
            world.players.get("noob").unwrap().equipment.is_empty(),
            "requirement blocks equipping"
        );
        // grant the level and it works
        world.players.get_mut("noob").unwrap().skills.add_xp(
            rs2009_protocol::packets::skill_id::MINING,
            50_000.0,
            1.0,
        );
        assert!(world.item_action("noob", 0, packets::item_action::EQUIP));
        assert_eq!(
            world
                .item_defs
                .strength_bonus(&world.players.get("noob").unwrap().equipment),
            29
        );
    }

    #[test]
    fn drop_item_spawns_ground_item_at_player_tile() {
        let mut world = test_world();
        world.login_player("litterbug", "pw").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        world.attach_session("litterbug", tx);
        let bones = {
            let player = world.players.get_mut("litterbug").unwrap();
            player.inventory.clear();
            player
                .inventory
                .push(rs2009_db::saves::ItemStack { id: 526, amount: 1 });
            player.position
        };
        assert!(world.item_action("litterbug", 0, packets::item_action::DROP));
        assert!(world
            .ground_items
            .iter()
            .any(|i| i.item_id == 526 && i.position == bones));
        assert!(world.players.get("litterbug").unwrap().inventory.is_empty());
        let mut saw_spawn = false;
        while let Ok(frame) = rx.try_recv() {
            if frame[0] == packets::OPCODE_GROUND_ITEM_SPAWN {
                saw_spawn = true;
            }
        }
        assert!(saw_spawn, "dropping broadcasts a ground item spawn");
    }

    #[test]
    fn chopping_yields_logs_xp_depletes_and_regrows() {
        let mut world = test_world();
        world.login_player("woodcutter", "pw").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        world.attach_session("woodcutter", tx);
        // the tutorial tree next to the spawn; the starter pack has an axe
        let tree_tile = world
            .objects
            .iter()
            .find(|o| o.obj_id == crate::skilling::OBJECT_TREE && o.ready())
            .expect("a ready tree exists")
            .position;
        // stand adjacent and start chopping
        world.players.get_mut("woodcutter").unwrap().position = Position {
            x: tree_tile.x,
            y: tree_tile.y + 1,
            plane: 0,
        };
        assert!(world.object_action("woodcutter", tree_tile.x, tree_tile.y));
        // run ticks until the tree depletes (~65% per roll, 4-tick rolls)
        let mut logs = false;
        for _ in 0..600 {
            world.step_tick();
            if world
                .players
                .get("woodcutter")
                .unwrap()
                .inventory
                .iter()
                .any(|s| s.id == 1511)
            {
                logs = true;
                break;
            }
        }
        assert!(logs, "chopping eventually yields logs");
        let player = world.players.get("woodcutter").unwrap();
        assert!(player.skills.xp[skill_id::WOODCUTTING] > 0);
        // the tree is depleted and a stump frame went out
        let tree_now = world
            .objects
            .iter()
            .find(|o| o.position == tree_tile)
            .unwrap();
        assert!(!tree_now.ready(), "the tree is a stump after a success");
        let mut saw_update = false;
        while let Ok(frame) = rx.try_recv() {
            if frame[0] == packets::OPCODE_OBJECT_UPDATE {
                saw_update = true;
            }
        }
        assert!(saw_update, "depletion broadcasts an object update");
        // and it regrows
        for _ in 0..20 {
            world.step_tick();
        }
        let tree_then = world
            .objects
            .iter()
            .find(|o| o.position == tree_tile)
            .unwrap();
        assert!(tree_then.ready(), "the tree regrows after its respawn");
    }

    #[test]
    fn skilling_gates_tool_and_level() {
        let mut world = test_world();
        world.login_player("barehands", "pw").unwrap();
        let tree_tile = world
            .objects
            .iter()
            .find(|o| o.obj_id == crate::skilling::OBJECT_TREE)
            .unwrap()
            .position;
        // remove the axe from the pack
        {
            let player = world.players.get_mut("barehands").unwrap();
            player
                .inventory
                .retain(|s| s.id != crate::skilling::TOOL_AXE);
        }
        assert!(world.object_action("barehands", tree_tile.x, tree_tile.y));
        assert!(
            world
                .players
                .get("barehands")
                .unwrap()
                .skill_action
                .is_none(),
            "no axe: the action never starts"
        );
        // oak requires level 15 woodcutting
        let oak_tile = world
            .objects
            .iter()
            .find(|o| o.obj_id == crate::skilling::OBJECT_OAK)
            .unwrap()
            .position;
        assert!(world.object_action("barehands", oak_tile.x, oak_tile.y));
        assert!(
            world
                .players
                .get("barehands")
                .unwrap()
                .skill_action
                .is_none(),
            "low level: the action never starts"
        );
    }

    #[test]
    fn fishing_repeats_until_pack_full() {
        let mut world = test_world();
        world.login_player("fisher", "pw").unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        world.attach_session("fisher", tx);
        let spot = world
            .objects
            .iter()
            .find(|o| o.obj_id == crate::skilling::OBJECT_FISHING_SPOT)
            .unwrap()
            .position;
        world.players.get_mut("fisher").unwrap().position = Position {
            x: spot.x - 1,
            y: spot.y,
            plane: 0,
        };
        assert!(world.object_action("fisher", spot.x, spot.y));
        // shrimp pile up; the spot never depletes
        let mut shrimps = 0;
        for _ in 0..2000 {
            world.step_tick();
            shrimps = world
                .players
                .get("fisher")
                .unwrap()
                .inventory
                .iter()
                .filter(|s| s.id == 317)
                .count();
            if shrimps >= 2 {
                break;
            }
        }
        assert!(shrimps >= 2, "multiple catches without depleting the spot");
        assert!(
            world
                .objects
                .iter()
                .find(|o| o.obj_id == crate::skilling::OBJECT_FISHING_SPOT)
                .unwrap()
                .ready(),
            "fishing spots never deplete"
        );
        // a full pack ends the action
        {
            let player = world.players.get_mut("fisher").unwrap();
            while player.add_item(526, 1) {}
        }
        for _ in 0..40 {
            world.step_tick();
        }
        assert!(
            world.players.get("fisher").unwrap().skill_action.is_none(),
            "a full pack stops fishing"
        );
    }

    #[test]
    fn walking_cancels_skilling() {
        let mut world = test_world();
        world.login_player("wanderer", "pw").unwrap();
        let tree_tile = world
            .objects
            .iter()
            .find(|o| o.obj_id == crate::skilling::OBJECT_TREE)
            .unwrap()
            .position;
        assert!(world.object_action("wanderer", tree_tile.x, tree_tile.y));
        assert!(world
            .players
            .get("wanderer")
            .unwrap()
            .skill_action
            .is_some());
        assert!(world.set_walk_target("wanderer", 3222, 3218, false));
        assert!(
            world
                .players
                .get("wanderer")
                .unwrap()
                .skill_action
                .is_none(),
            "walking cancels the skilling action"
        );
    }
}
