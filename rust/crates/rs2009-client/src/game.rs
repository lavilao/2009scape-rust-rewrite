//! Game state: local player, NPCs, chat, camera — and the software renderer
//! that draws the world + HUD into the screen buffer.

use crate::camera3::Camera3;
use crate::mesh;
use crate::render::{pack, Font, Screen, BLACK, CYAN, DARK, GOLD, GRAY, GREEN, RED, WHITE};
use crate::world::{Camera, WorldMap};
use rs2009_protocol::packets::{item_action, GroundItemView, InvItemView, NpcView, ObjectView};
use std::collections::{HashMap, VecDeque};

/// Commands the UI wants the session to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Walk { x: u16, y: u16, run: bool },
    Chat(String),
    AttackNpc(u16),
    Pickup { x: u16, y: u16, item_id: u16 },
    ItemAction { slot: u8, action: u8 },
    ObjectAction { x: u16, y: u16 },
    Logout,
}

/// Events produced by the network session.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionEvent {
    Connected,
    LoginOk { rights: u8, message: String },
    LoginFailed(u8),
    Message(String),
    RunEnergy(u8),
    Skill { skill: u8, level: u8, xp: i32 },
    Region { x: u16, y: u16, plane: u8 },
    PlayerPos { x: u16, y: u16, plane: u8 },
    NpcList(Vec<NpcView>),
    NpcUpdate(NpcView),
    NpcRemove(u16),
    GroundItemList(Vec<GroundItemView>),
    GroundItemSpawn(GroundItemView),
    GroundItemRemove { x: u16, y: u16, item_id: u16 },
    Inventory(Vec<InvItemView>),
    Equipment(Vec<InvItemView>),
    ObjectList(Vec<ObjectView>),
    ObjectUpdate(ObjectView),
    Disconnected(String),
}

/// Classic NPC id → display name (client-side mirror of the server table).
pub fn npc_name(npc_id: u16) -> &'static str {
    // ids verified against the real 530 cache npc definitions (index 18)
    match npc_id {
        0 => "Hans",
        1 | 2 | 3 => "Man",
        4 | 5 | 6 => "Woman",
        7 => "Farmer",
        9 => "Guard",
        100 | 101 | 102 => "Goblin",
        42 | 43 => "Sheep",
        278 => "Cook",
        _ => "NPC",
    }
}

/// Classic item id → label (client-side mirror of the server names).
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

/// Interactive object id → label (client-side mirror of the server table).
pub fn object_name(obj_id: u16) -> &'static str {
    match obj_id {
        1276 => "Tree",
        1278 => "Oak",
        316 => "Fishing spot",
        2090 => "Copper rock",
        2094 => "Tin rock",
        _ => "Object",
    }
}

/// Attack level for the HUD label (updated by skill packets).
#[derive(Debug, Clone)]
pub struct LocalPlayer {
    pub x: u16,
    pub y: u16,
    pub plane: u8,
    pub attack_level: u8,
    pub hitpoints_level: u8,
}

impl Default for LocalPlayer {
    fn default() -> Self {
        Self {
            x: 3222,
            y: 3218,
            plane: 0,
            attack_level: 1,
            hitpoints_level: 10,
        }
    }
}

/// Everything the playing screen needs.
pub struct GameState {
    pub camera: Camera,
    /// GPU mode: the 3D camera + world rendering (ADR 001).
    pub cam3: Camera3,
    pub mode3d: bool,
    /// Region anchor of the uploaded terrain mesh, to rebuild on region
    /// change only (mirrors the period clients' static region meshes).
    pub terrain_anchor: Option<(i32, i32, u8)>,
    pub map: WorldMap,
    pub player: LocalPlayer,
    pub npcs: HashMap<u16, NpcView>,
    pub ground_items: Vec<GroundItemView>,
    /// Interactive objects (trees, rocks, fishing spots) by tile.
    pub objects: Vec<ObjectView>,
    /// Backpack contents (slot, id, amount, name).
    pub inventory: Vec<InvItemView>,
    /// Worn equipment (slot, id, amount, name).
    pub equipment: Vec<InvItemView>,
    /// Whether the inventory panel is visible (I toggles).
    pub inv_open: bool,
    pub chat: VecDeque<String>,
    pub chat_input: String,
    pub chat_open: bool,
    pub run_energy: u8,
    pub click_marker: Option<(u16, u16)>,
    pub fps: u32,
    pub world_name: String,
    pub username: String,
}

impl GameState {
    pub fn new(cache_dir: Option<&std::path::Path>, world_name: String, username: String) -> Self {
        let mut camera = Camera::default();
        camera.center_x = 3222.0;
        camera.center_y = 3218.0;
        Self {
            camera,
            cam3: Camera3::default(),
            mode3d: false,
            terrain_anchor: None,
            map: WorldMap::open(cache_dir),
            player: LocalPlayer::default(),
            npcs: HashMap::new(),
            ground_items: Vec::new(),
            objects: Vec::new(),
            inventory: Vec::new(),
            equipment: Vec::new(),
            inv_open: true,
            chat: VecDeque::new(),
            chat_input: String::new(),
            chat_open: false,
            run_energy: 100,
            click_marker: None,
            fps: 0,
            world_name,
            username,
        }
    }

    /// Applies a network event to the state.
    pub fn handle_event(&mut self, event: SessionEvent) {
        match event {
            SessionEvent::LoginOk { message, .. } => {
                self.push_chat(&message);
            }
            SessionEvent::Message(text) => self.push_chat(&text),
            SessionEvent::RunEnergy(e) => self.run_energy = e,
            SessionEvent::Skill { skill, level, .. } => {
                if skill == 0 {
                    self.player.attack_level = level;
                } else if skill == 3 {
                    self.player.hitpoints_level = level;
                }
            }
            SessionEvent::Region { x, y, plane } => {
                self.player.x = x;
                self.player.y = y;
                self.player.plane = plane;
                self.camera.center_x = x as f32;
                self.camera.center_y = y as f32;
            }
            SessionEvent::PlayerPos { x, y, plane } => {
                self.player.x = x;
                self.player.y = y;
                self.player.plane = plane;
            }
            SessionEvent::NpcList(npcs) => {
                self.npcs = npcs.iter().map(|n| (n.index, *n)).collect();
            }
            SessionEvent::NpcUpdate(npc) => {
                self.npcs.insert(npc.index, npc);
            }
            SessionEvent::NpcRemove(index) => {
                self.npcs.remove(&index);
            }
            SessionEvent::GroundItemList(items) => {
                self.ground_items = items;
            }
            SessionEvent::GroundItemSpawn(item) => {
                self.ground_items.push(item);
            }
            SessionEvent::GroundItemRemove { x, y, item_id } => {
                self.ground_items
                    .retain(|i| !(i.x == x && i.y == y && i.item_id == item_id));
            }
            SessionEvent::Inventory(items) => {
                self.inventory = items;
            }
            SessionEvent::Equipment(items) => {
                self.equipment = items;
            }
            SessionEvent::ObjectList(objects) => {
                self.objects = objects;
            }
            SessionEvent::ObjectUpdate(obj) => {
                if let Some(slot) = self
                    .objects
                    .iter_mut()
                    .find(|o| o.x == obj.x && o.y == obj.y && o.plane == obj.plane)
                {
                    *slot = obj;
                } else {
                    self.objects.push(obj);
                }
            }
            SessionEvent::LoginFailed(_)
            | SessionEvent::Connected
            | SessionEvent::Disconnected(_) => {}
        }
    }

    pub fn push_chat(&mut self, line: &str) {
        if self.chat.len() >= 10 {
            self.chat.pop_front();
        }
        self.chat.push_back(line.to_string());
    }

    /// Types one character into the chat input (when open).
    pub fn type_char(&mut self, ch: char) {
        if self.chat_open && self.chat_input.len() < 80 {
            self.chat_input.push(ch);
        }
    }

    pub fn backspace(&mut self) {
        if self.chat_open {
            self.chat_input.pop();
        }
    }

    /// Confirms the chat input: returns the Chat command (or None for a
    /// local echo-only line).
    pub fn submit_chat(&mut self) -> Option<Command> {
        self.chat_open = false;
        let text = std::mem::take(&mut self.chat_input);
        if text.trim().is_empty() {
            return None;
        }
        Some(Command::Chat(text))
    }

    /// Left-click: walk, attack an NPC, or pick up a ground item.
    pub fn click(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        sx: f32,
        sy: f32,
        shift: bool,
    ) -> Option<Command> {
        if let Some(index) = self.npc_at(screen_w, screen_h, sx, sy) {
            self.click_marker = None;
            return Some(Command::AttackNpc(index));
        }
        if let Some(item) = self.ground_item_at(screen_w, screen_h, sx, sy) {
            self.click_marker = None;
            return Some(Command::Pickup {
                x: item.x,
                y: item.y,
                item_id: item.item_id,
            });
        }
        if let Some(obj) = self.object_at(screen_w, screen_h, sx, sy) {
            self.click_marker = None;
            return Some(Command::ObjectAction { x: obj.x, y: obj.y });
        }
        let Some((tx, ty)) = self.unproject_tile(screen_w, screen_h, sx, sy) else {
            // 3D: the ray missed the ground (sky / over the horizon)
            return None;
        };
        if self.map.blocked(tx, ty, self.player.plane) {
            self.push_chat("You can't walk there.");
            return None;
        }
        self.click_marker = Some((tx, ty));
        Some(Command::Walk {
            x: tx,
            y: ty,
            run: shift,
        })
    }

    /// Screen-space radius of entity hit-tests in 3D mode: at the default
    /// distance one tile is ~70 px, so 24 px covers a ground marker diamond.
    const HIT_RADIUS_3D: f32 = 24.0;

    /// Projects the center of a tile to screen pixels for hit-tests,
    /// dispatching between the 2D minimap camera and the 3D orbit camera
    /// (`mode3d`). Off-screen 3D entities project to a far-away sentinel so
    /// distance checks fail naturally.
    pub fn project(&mut self, screen_w: f32, screen_h: f32, x: u16, y: u16) -> (f32, f32) {
        if !self.mode3d {
            return self.camera.world_to_screen(screen_w, screen_h, x, y);
        }
        let ground = self.map.corner_height(x, y, self.player.plane);
        match self.cam3.world_to_screen(
            screen_w,
            screen_h,
            [x as f32 + 0.5, ground + 0.05, y as f32 + 0.5],
        ) {
            Some((sx, sy)) => (sx, sy),
            None => (-10000.0, -10000.0),
        }
    }

    /// The tile under a screen point (2D inverse projection, or the 3D
    /// ray-ground intersection). `None` when the 3D ray misses the ground.
    pub fn unproject_tile(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        sx: f32,
        sy: f32,
    ) -> Option<(u16, u16)> {
        if !self.mode3d {
            return Some(self.camera.screen_to_world(screen_w, screen_h, sx, sy));
        }
        let ground = self.cam3.target[1];
        let hit = self
            .cam3
            .screen_to_ground(screen_w, screen_h, sx, sy, ground)?;
        Some((
            (hit[0].floor().clamp(0.0, 30000.0)) as u16,
            (hit[2].floor().clamp(0.0, 30000.0)) as u16,
        ))
    }

    /// NPC hit test: the closest NPC whose tile contains the point.
    fn npc_at(&mut self, screen_w: f32, screen_h: f32, sx: f32, sy: f32) -> Option<u16> {
        let plane = self.player.plane;
        let candidates: Vec<(u16, u16, u16)> = self
            .npcs
            .values()
            .filter(|n| n.plane == plane)
            .map(|n| (n.index, n.x, n.y))
            .collect();
        let radius = if self.mode3d {
            Self::HIT_RADIUS_3D
        } else {
            self.camera.zoom * 0.7
        };
        let mut best: Option<(u16, f32)> = None;
        for (index, x, y) in candidates {
            let (nx, ny) = self.project(screen_w, screen_h, x, y);
            let dist_sq = (nx - sx) * (nx - sx) + (ny - sy) * (ny - sy);
            if dist_sq <= radius * radius {
                if best.map(|(_, d)| dist_sq < d).unwrap_or(true) {
                    best = Some((index, dist_sq));
                }
            }
        }
        best.map(|(idx, _)| idx)
    }

    /// Ground-item hit test: the closest item tile under the cursor.
    fn ground_item_at(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        sx: f32,
        sy: f32,
    ) -> Option<GroundItemView> {
        let plane = self.player.plane;
        let candidates: Vec<GroundItemView> = self
            .ground_items
            .iter()
            .copied()
            .filter(|i| i.plane == plane)
            .collect();
        let radius = if self.mode3d {
            Self::HIT_RADIUS_3D * 0.85
        } else {
            self.camera.zoom * 0.6
        };
        let mut best: Option<(GroundItemView, f32)> = None;
        for item in candidates {
            let (ix, iy) = self.project(screen_w, screen_h, item.x, item.y);
            let dist_sq = (ix - sx) * (ix - sx) + (iy - sy) * (iy - sy);
            if dist_sq <= radius * radius {
                if best.map(|(_, d)| dist_sq < d).unwrap_or(true) {
                    best = Some((item, dist_sq));
                }
            }
        }
        best.map(|(item, _)| item)
    }

    /// Interactive-object hit test (depleted objects are skipped so clicks
    /// fall through to walking).
    fn object_at(&mut self, screen_w: f32, screen_h: f32, sx: f32, sy: f32) -> Option<ObjectView> {
        let plane = self.player.plane;
        let candidates: Vec<ObjectView> = self
            .objects
            .iter()
            .copied()
            .filter(|o| o.plane == plane && o.depleted == 0)
            .collect();
        let radius = if self.mode3d {
            Self::HIT_RADIUS_3D
        } else {
            self.camera.zoom * 0.7
        };
        let mut best: Option<(ObjectView, f32)> = None;
        for obj in candidates {
            let (ox, oy) = self.project(screen_w, screen_h, obj.x, obj.y);
            let dist_sq = (ox - sx) * (ox - sx) + (oy - sy) * (oy - sy);
            if dist_sq <= radius * radius {
                if best.map(|(_, d)| dist_sq < d).unwrap_or(true) {
                    best = Some((obj, dist_sq));
                }
            }
        }
        best.map(|(obj, _)| obj)
    }

    // ---- item panels (inventory + equipment) --------------------------------

    /// Panel geometry: (x, y, w, h) on a screen of the given width. Contains
    /// an equipment strip (5 cells) and a 4x7 inventory grid.
    pub fn panel_rect(screen_w: i32) -> (i32, i32, i32, i32) {
        let w = 250;
        let h = 330;
        (screen_w - w - 8, 30, w, h)
    }

    /// Handles a click on the item panel: left click equips a pack item (or
    /// takes an equipped item off), right click drops a pack item. Returns
    /// None when the click misses the panel so the caller can fall through
    /// to the world click.
    pub fn click_panel(
        &mut self,
        screen_w: f32,
        sx: f32,
        sy: f32,
        right_click: bool,
    ) -> Option<Command> {
        if !self.inv_open {
            return None;
        }
        let (px, py, pw, ph) = Self::panel_rect(screen_w as i32);
        let (sx, sy) = (sx as i32, sy as i32);
        if !(px..px + pw).contains(&sx) || !(py..py + ph).contains(&sy) {
            return None;
        }
        let cell = 44;
        // equipment strip: one row of cells under the "Equipment" caption
        let strip_y = py + 26;
        if (strip_y..strip_y + cell).contains(&sy) {
            let col = (sx - px - 4) / cell;
            let Some(item) = self.equipment.iter().find(|i| i.slot as i32 == col) else {
                return None;
            };
            if right_click {
                return None; // equipped items are not dropped
            }
            return Some(Command::ItemAction {
                slot: item.slot,
                action: item_action::UNEQUIP,
            });
        }
        // inventory grid: 4 columns below the strip
        let grid_y = strip_y + cell + 26;
        if sy < grid_y {
            return None;
        }
        let col = (sx - px - 4) / cell;
        let row = (sy - grid_y) / cell;
        let slot = row * 4 + col;
        let Some(item) = self.inventory.iter().find(|i| i.slot == slot as u8) else {
            return None;
        };
        Some(Command::ItemAction {
            slot: item.slot,
            action: if right_click {
                item_action::DROP
            } else {
                item_action::EQUIP
            },
        })
    }

    /// Draws the equipment strip + inventory grid when the panel is open.
    fn draw_item_panel(&mut self, screen: &mut Screen, font: &mut Font) {
        if !self.inv_open {
            return;
        }
        let (px, py, pw, _ph) = Self::panel_rect(screen.width as i32);
        screen.blend_rect(px, py, pw, 330, BLACK, 200);
        screen.rect_outline(px, py, pw, 330, GRAY);
        font.draw(screen, px + 8, py + 6, 13, GOLD, true, "Equipment");
        let cell = 44;
        let strip_y = py + 26;
        for col in 0..5u8 {
            let cx = px + 4 + col as i32 * cell;
            screen.rect_outline(cx, strip_y, cell, cell, GRAY);
            if let Some(item) = self.equipment.iter().find(|i| i.slot == col) {
                font.draw(
                    screen,
                    cx + 3,
                    strip_y + 4,
                    9,
                    WHITE,
                    false,
                    first_word(&item.name),
                );
                font.draw(screen, cx + 3, strip_y + 16, 9, GRAY, false, "worn");
            }
        }
        let grid_y = strip_y + cell + 26;
        font.draw(
            screen,
            px + 8,
            strip_y + cell + 6,
            13,
            GOLD,
            true,
            "Inventory",
        );
        for row in 0..7i32 {
            for col in 0..4i32 {
                let slot = (row * 4 + col) as u8;
                let cx = px + 4 + col * cell;
                let cy = grid_y + row * cell;
                screen.rect_outline(cx, cy, cell, cell, DARK);
                if let Some(item) = self.inventory.iter().find(|i| i.slot == slot) {
                    font.draw(
                        screen,
                        cx + 3,
                        cy + 3,
                        10,
                        WHITE,
                        false,
                        first_word(&item.name),
                    );
                    if item.amount > 1 {
                        font.draw(
                            screen,
                            cx + 3,
                            cy + 15,
                            10,
                            CYAN,
                            false,
                            &item.amount.to_string(),
                        );
                    }
                }
            }
        }
    }

    // ---- rendering --------------------------------------------------------

    /// Terrain mesh around the player, anchored to the 16-tile region block
    /// (see [`GameState::terrain_anchor`]).
    pub fn terrain_mesh(&mut self) -> mesh::MeshBuilder {
        let ax = (self.player.x as i32 / 16) * 16;
        let ay = (self.player.y as i32 / 16) * 16;
        mesh::build_terrain(&mut self.map, self.player.plane, ax, ay, 64)
    }

    /// The current terrain anchor (rebuild trigger for the caller).
    pub fn current_anchor(&self) -> (i32, i32, u8) {
        (
            (self.player.x as i32 / 16) * 16,
            (self.player.y as i32 / 16) * 16,
            self.player.plane,
        )
    }

    /// Per-frame marker mesh: ground diamonds for the local player, NPCs,
    /// ground items and interactive objects (same colors as the 2D blips).
    pub fn marker_mesh(&mut self) -> mesh::MeshBuilder {
        let plane = self.player.plane;
        let mut b = mesh::MeshBuilder::new();
        for item in &self.ground_items {
            if item.plane == plane {
                let y = self.map.corner_height(item.x, item.y, plane);
                b.ground_marker(item.x, item.y, y, [0.4, 1.0, 1.0], 0.55);
            }
        }
        for obj in &self.objects {
            if obj.plane == plane {
                let y = self.map.corner_height(obj.x, obj.y, plane);
                let color = if obj.depleted != 0 {
                    [0.2, 0.2, 0.2]
                } else {
                    [0.12, 0.48, 0.12]
                };
                b.ground_marker(obj.x, obj.y, y, color, 0.85);
            }
        }
        for npc in self.npcs.values() {
            if npc.plane == plane {
                let y = self.map.corner_height(npc.x, npc.y, plane);
                b.ground_marker(npc.x, npc.y, y, [0.85, 0.1, 0.1], 0.7);
            }
        }
        let y = self.map.corner_height(self.player.x, self.player.y, plane);
        b.ground_marker(self.player.x, self.player.y, y, [1.0, 0.84, 0.0], 0.8);
        b
    }

    /// Draws the full playing screen.
    pub fn draw(&mut self, screen: &mut Screen, font: &mut Font) {
        if self.mode3d {
            self.draw_3d(screen, font);
            return;
        }
        let (w, h) = (screen.width as f32, screen.height as f32);
        // terrain tiles
        let zoom = self.camera.zoom;
        let tiles_x = (w / zoom).ceil() as i32 + 2;
        let tiles_y = (h / zoom).ceil() as i32 + 2;
        let (center_tx, center_ty) = (
            self.camera.center_x.floor() as i32,
            self.camera.center_y.floor() as i32,
        );
        for dy in -tiles_y / 2 - 1..=tiles_y / 2 + 1 {
            for dx in -tiles_x / 2 - 1..=tiles_x / 2 + 1 {
                let tx = center_tx + dx;
                let ty = center_ty + dy;
                if !(0..=30000).contains(&tx) || !(0..=30000).contains(&ty) {
                    continue;
                }
                let (sx, sy) = self.camera.world_to_screen(
                    w,
                    h,
                    tx.clamp(0, u16::MAX as i32) as u16,
                    ty.clamp(0, u16::MAX as i32) as u16,
                );
                let (r, g, b) = self.map.tile_color(tx as u16, ty as u16, self.player.plane);
                let (x0, y0) = (sx - zoom / 2.0, sy - zoom / 2.0);
                screen.fill_rect(
                    x0.floor() as i32,
                    y0.floor() as i32,
                    zoom.ceil() as i32 + 1,
                    zoom.ceil() as i32 + 1,
                    pack(r, g, b),
                );
                if zoom >= 18.0 {
                    screen.px(
                        x0.floor() as i32,
                        y0.floor() as i32,
                        blend_rect_alpha(0.25, r, g, b),
                    );
                }
            }
        }

        // click marker
        if let Some((mx, my)) = self.click_marker {
            let (sx, sy) = self.camera.world_to_screen(w, h, mx, my);
            screen.line(
                (sx - 6.0) as i32,
                (sy - 6.0) as i32,
                (sx + 6.0) as i32,
                (sy + 6.0) as i32,
                GOLD,
            );
            screen.line(
                (sx - 6.0) as i32,
                (sy + 6.0) as i32,
                (sx + 6.0) as i32,
                (sy - 6.0) as i32,
                GOLD,
            );
        }

        // NPCs: red dot + hp bar + label
        for npc in self.npcs.values() {
            if npc.plane != self.player.plane {
                continue;
            }
            let (sx, sy) = self.camera.world_to_screen(w, h, npc.x, npc.y);
            let rad = (zoom * 0.3).max(3.0) as i32;
            screen.fill_rect(sx as i32 - rad, sy as i32 - rad, rad * 2, rad * 2, RED);
            screen.rect_outline(sx as i32 - rad, sy as i32 - rad, rad * 2, rad * 2, BLACK);
            if npc.hp_pct < 100 {
                let bar_w = rad * 2;
                screen.fill_rect(sx as i32 - rad, sy as i32 - rad - 6, bar_w, 4, DARK);
                screen.fill_rect(
                    sx as i32 - rad,
                    sy as i32 - rad - 6,
                    ((bar_w as f32 * npc.hp_pct as f32 / 100.0) as i32).max(0),
                    4,
                    GREEN,
                );
            }
            if zoom >= 14.0 {
                let label = npc_name(npc.npc_id);
                let tw = font.width(11, label);
                font.draw(
                    screen,
                    sx as i32 - tw / 2,
                    sy as i32 - rad - 22,
                    11,
                    WHITE,
                    false,
                    label,
                );
            }
        }

        // ground items: small cyan diamond + label
        for item in &self.ground_items {
            if item.plane != self.player.plane {
                continue;
            }
            let (sx, sy) = self.camera.world_to_screen(w, h, item.x, item.y);
            let rad = (zoom * 0.22).max(2.5) as i32;
            let (cx, cy) = (sx as i32, sy as i32);
            // diamond outline
            for (dx, dy) in [(-rad, 0), (rad, 0), (0, -rad), (0, rad)] {
                screen.px(cx + dx, cy + dy, CYAN);
                screen.px(cx + dx / 2, cy + dy / 2, CYAN);
            }
            if zoom >= 14.0 {
                let label = item_name(item.item_id);
                let tw = font.width(10, label);
                font.draw(screen, cx - tw / 2, cy + rad + 3, 10, CYAN, false, label);
            }
        }

        // interactive objects: green squares (dimmed when depleted)
        for obj in &self.objects {
            if obj.plane != self.player.plane {
                continue;
            }
            let (sx, sy) = self.camera.world_to_screen(w, h, obj.x, obj.y);
            let size = ((zoom * 0.8).ceil() as i32).max(4);
            let (x0, y0) = (sx as i32 - size / 2, sy as i32 - size / 2);
            let color = if obj.depleted != 0 {
                0x35_35_35 // stump / empty rock: dark grey
            } else {
                0x1F_7A_1F // healthy tree / rock / spot: deep green
            };
            screen.fill_rect(x0, y0, size, size, color);
            screen.rect_outline(x0, y0, size, size, BLACK);
            if zoom >= 14.0 {
                let label = object_name(obj.obj_id);
                let tw = font.width(10, label);
                let ty = if obj.depleted != 0 {
                    y0 + size + 2
                } else {
                    y0 - 14
                };
                font.draw(
                    screen,
                    x0 + size / 2 - tw / 2,
                    ty,
                    10,
                    if obj.depleted != 0 { GRAY } else { GREEN },
                    false,
                    label,
                );
            }
        }

        // local player: gold dot with outline + name
        let (px, py) = self
            .camera
            .world_to_screen(w, h, self.player.x, self.player.y);
        let rad = (zoom * 0.32).max(4.0) as i32;
        screen.fill_rect(px as i32 - rad, py as i32 - rad, rad * 2, rad * 2, GOLD);
        screen.rect_outline(
            px as i32 - rad - 1,
            py as i32 - rad - 1,
            rad * 2 + 2,
            rad * 2 + 2,
            WHITE,
        );
        let uname = self.username.as_str();
        let tw = font.width(11, uname);
        font.draw(
            screen,
            px as i32 - tw / 2,
            py as i32 - rad - 20,
            11,
            GOLD,
            true,
            uname,
        );

        self.draw_hud(screen, font);
        self.draw_item_panel(screen, font);
    }

    /// 3D mode: the wgpu backend draws the world (terrain mesh + markers);
    /// the software screen only carries the alpha-composited HUD layer:
    /// projected labels/bars for entities plus the usual chat/panels.
    fn draw_3d(&mut self, screen: &mut Screen, font: &mut Font) {
        let (w, h) = (screen.width as f32, screen.height as f32);
        screen.clear_transparent();
        let plane = self.player.plane;

        // click marker cross at the walked tile
        if let Some((mx, my)) = self.click_marker {
            let y = self.map.corner_height(mx, my, plane) + 0.1;
            if let Some((sx, sy)) =
                self.cam3
                    .world_to_screen(w, h, [mx as f32 + 0.5, y, my as f32 + 0.5])
            {
                let (sx, sy) = (sx as i32, sy as i32);
                screen.line(sx - 6, sy - 6, sx + 6, sy + 6, GOLD);
                screen.line(sx - 6, sy + 6, sx + 6, sy - 6, GOLD);
            }
        }

        // NPCs: hp bar + label over the marker
        for npc in self.npcs.values() {
            if npc.plane != plane {
                continue;
            }
            let y = self.map.corner_height(npc.x, npc.y, plane) + 1.0;
            let Some((sx, sy)) =
                self.cam3
                    .world_to_screen(w, h, [npc.x as f32 + 0.5, y, npc.y as f32 + 0.5])
            else {
                continue;
            };
            let (sx, sy) = (sx as i32, sy as i32);
            if npc.hp_pct < 100 {
                screen.fill_rect(sx - 12, sy - 4, 24, 4, DARK);
                screen.fill_rect(
                    sx - 12,
                    sy - 4,
                    ((24.0 * npc.hp_pct as f32 / 100.0) as i32).max(0),
                    4,
                    GREEN,
                );
            }
            let label = npc_name(npc.npc_id);
            let tw = font.width(11, label);
            font.draw(screen, sx - tw / 2, sy - 22, 11, WHITE, false, label);
        }

        // ground items: label under the marker
        for item in &self.ground_items {
            if item.plane != plane {
                continue;
            }
            let y = self.map.corner_height(item.x, item.y, plane);
            let Some((sx, sy)) =
                self.cam3
                    .world_to_screen(w, h, [item.x as f32 + 0.5, y, item.y as f32 + 0.5])
            else {
                continue;
            };
            let label = item_name(item.item_id);
            let tw = font.width(10, label);
            font.draw(
                screen,
                sx as i32 - tw / 2,
                sy as i32 + 4,
                10,
                CYAN,
                false,
                label,
            );
        }

        // interactive objects: label above
        for obj in &self.objects {
            if obj.plane != plane {
                continue;
            }
            let y = self.map.corner_height(obj.x, obj.y, plane) + 1.0;
            let Some((sx, sy)) =
                self.cam3
                    .world_to_screen(w, h, [obj.x as f32 + 0.5, y, obj.y as f32 + 0.5])
            else {
                continue;
            };
            let label = object_name(obj.obj_id);
            let tw = font.width(10, label);
            font.draw(
                screen,
                sx as i32 - tw / 2,
                sy as i32 - 16,
                10,
                if obj.depleted != 0 { GRAY } else { GREEN },
                false,
                label,
            );
        }

        // local player name
        let y = self.map.corner_height(self.player.x, self.player.y, plane) + 1.0;
        if let Some((sx, sy)) = self.cam3.world_to_screen(
            w,
            h,
            [self.player.x as f32 + 0.5, y, self.player.y as f32 + 0.5],
        ) {
            let uname = self.username.as_str();
            let tw = font.width(11, uname);
            font.draw(
                screen,
                sx as i32 - tw / 2,
                sy as i32 - 20,
                11,
                GOLD,
                true,
                uname,
            );
        }

        self.draw_hud(screen, font);
        self.draw_item_panel(screen, font);
    }

    fn draw_hud(&mut self, screen: &mut Screen, font: &mut Font) {
        let w = screen.width as i32;
        let h = screen.height as i32;

        // top status bar
        let status = format!(
            "2009Scape ({} FPS) | at {}, {} p{} | energy {} | atk {} | HP {}",
            self.fps,
            self.player.x,
            self.player.y,
            self.player.plane,
            self.run_energy,
            self.player.attack_level,
            self.player.hitpoints_level,
        );
        screen.blend_rect(4, 4, w - 8, 20, BLACK, 200);
        font.draw(screen, 10, 7, 13, WHITE, false, &status);

        // chat history box
        let chat_h = 22 * 8 + 6;
        screen.blend_rect(4, h - chat_h - 24, w - 8, chat_h, BLACK, 170);
        let mut y = h - chat_h - 20;
        for line in self.chat.iter().rev().take(8).rev() {
            font.draw(screen, 10, y, 14, WHITE, false, line);
            y += 22;
        }

        // chat input line
        let prompt = if self.chat_open {
            format!("> {}_", self.chat_input)
        } else {
            "> [Enter] chat | [I] items | click walk/NPC/item | shift+click run".to_string()
        };
        screen.blend_rect(4, h - 22, w - 8, 20, DARK, 220);
        font.draw(
            screen,
            10,
            h - 19,
            14,
            if self.chat_open { GOLD } else { GRAY },
            false,
            &prompt,
        );
    }
}

/// Darkened tile edge color for the subtle grid.
fn blend_rect_alpha(alpha: f32, r: u8, g: u8, b: u8) -> u32 {
    let f = 1.0 - alpha;
    pack(
        (r as f32 * f) as u8,
        (g as f32 * f) as u8,
        (b as f32 * f) as u8,
    )
}

/// The first word of an item name (fits the panel cells).
fn first_word(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Screen;

    fn state() -> GameState {
        GameState::new(None, "Test".into(), "tester".into())
    }

    #[test]
    fn events_update_state() {
        let mut s = state();
        s.handle_event(SessionEvent::Region {
            x: 3230,
            y: 3225,
            plane: 0,
        });
        assert_eq!((s.player.x, s.player.y), (3230, 3225));
        assert_eq!(s.camera.center_x as u16, 3230);
        s.handle_event(SessionEvent::PlayerPos {
            x: 3231,
            y: 3226,
            plane: 0,
        });
        assert_eq!(s.player.x, 3231);
        s.handle_event(SessionEvent::Skill {
            skill: 0,
            level: 5,
            xp: 100,
        });
        assert_eq!(s.player.attack_level, 5);
        s.handle_event(SessionEvent::RunEnergy(42));
        assert_eq!(s.run_energy, 42);
        s.handle_event(SessionEvent::Message("hello".into()));
        assert_eq!(s.chat.back().unwrap(), "hello");
    }

    #[test]
    fn npc_events_update_list() {
        let mut s = state();
        let npc = NpcView {
            index: 1,
            npc_id: 1,
            x: 3223,
            y: 3219,
            plane: 0,
            hp_pct: 100,
        };
        s.handle_event(SessionEvent::NpcList(vec![npc]));
        assert!(s.npcs.contains_key(&1));
        let mut hurt = npc;
        hurt.hp_pct = 40;
        s.handle_event(SessionEvent::NpcUpdate(hurt));
        assert_eq!(s.npcs[&1].hp_pct, 40);
        s.handle_event(SessionEvent::NpcRemove(1));
        assert!(!s.npcs.contains_key(&1));
    }

    #[test]
    fn chat_input_flow() {
        let mut s = state();
        s.chat_open = true;
        s.type_char('h');
        s.type_char('i');
        s.type_char('!');
        s.backspace();
        assert_eq!(s.chat_input, "hi");
        let cmd = s.submit_chat().unwrap();
        assert_eq!(cmd, Command::Chat("hi".into()));
        assert!(s.chat_input.is_empty());
        assert!(!s.chat_open);
        assert!(s.submit_chat().is_none(), "empty input sends nothing");
    }

    #[test]
    fn click_walks_to_tile() {
        let mut s = state();
        // camera centered on the player: clicking bottom-right of center
        let cmd = s
            .click(640.0, 480.0, 320.0 + 40.0, 240.0 + 20.0, false)
            .unwrap();
        match cmd {
            Command::Walk { x, y, run } => {
                assert!(!run);
                assert_eq!((x, y), (3222 + 1, 3218 + 0));
            }
            other => panic!("expected walk, got {other:?}"),
        }
        assert_eq!(s.click_marker, Some((3223, 3218)));
    }

    #[test]
    fn click_on_npc_attacks() {
        let mut s = state();
        s.npcs.insert(
            7,
            NpcView {
                index: 7,
                npc_id: 1,
                x: 3223,
                y: 3218,
                plane: 0,
                hp_pct: 100,
            },
        );
        let (nx, ny) = s.camera.world_to_screen(640.0, 480.0, 3223, 3218);
        let cmd = s.click(640.0, 480.0, nx, ny, false).unwrap();
        assert_eq!(cmd, Command::AttackNpc(7));
    }

    #[test]
    fn ground_item_events_update_list() {
        let mut s = state();
        let item = GroundItemView {
            x: 3222,
            y: 3219,
            plane: 0,
            item_id: 526,
            amount: 1,
        };
        s.handle_event(SessionEvent::GroundItemList(vec![item]));
        assert_eq!(s.ground_items.len(), 1);
        let coins = GroundItemView {
            x: 3223,
            y: 3219,
            plane: 0,
            item_id: 995,
            amount: 7,
        };
        s.handle_event(SessionEvent::GroundItemSpawn(coins));
        assert_eq!(s.ground_items.len(), 2);
        s.handle_event(SessionEvent::GroundItemRemove {
            x: 3222,
            y: 3219,
            item_id: 526,
        });
        assert_eq!(
            s.ground_items,
            vec![coins],
            "only the bones tile is removed"
        );
    }

    #[test]
    fn click_on_ground_item_picks_it_up() {
        let mut s = state();
        let item = GroundItemView {
            x: 3223,
            y: 3218,
            plane: 0,
            item_id: 526,
            amount: 1,
        };
        s.handle_event(SessionEvent::GroundItemList(vec![item]));
        let (ix, iy) = s.camera.world_to_screen(640.0, 480.0, 3223, 3218);
        let cmd = s.click(640.0, 480.0, ix, iy, false).unwrap();
        assert_eq!(
            cmd,
            Command::Pickup {
                x: 3223,
                y: 3218,
                item_id: 526
            }
        );
    }

    #[test]
    fn draw_includes_ground_item_pixels() {
        let mut s = state();
        s.ground_items.push(GroundItemView {
            x: 3222,
            y: 3219,
            plane: 0,
            item_id: 526,
            amount: 1,
        });
        let mut screen = Screen::new(640, 480);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.differs_from(screen.buf[0], 0.02));
    }

    #[test]
    fn item_events_update_panels() {
        let mut s = state();
        let pack = vec![InvItemView {
            slot: 0,
            item_id: 1351,
            amount: 1,
            name: "Bronze axe".into(),
        }];
        let worn = vec![InvItemView {
            slot: 0,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        }];
        s.handle_event(SessionEvent::Inventory(pack.clone()));
        s.handle_event(SessionEvent::Equipment(worn.clone()));
        assert_eq!(s.inventory, pack);
        assert_eq!(s.equipment, worn);
    }

    #[test]
    fn panel_click_equips_drops_and_unequips() {
        let mut s = state();
        let w = 640.0;
        let (px, py, _, _) = GameState::panel_rect(640);
        let cell = 44.0;
        s.inventory = vec![InvItemView {
            slot: 0,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        }];
        // click the first grid cell (row 0, col 0): equip
        let grid_y = py + 26 + 44 + 26;
        let sx = (px + 4) as f32 + cell / 2.0;
        let sy = grid_y as f32 + cell / 2.0;
        assert_eq!(
            s.click_panel(w, sx, sy, false),
            Some(Command::ItemAction {
                slot: 0,
                action: item_action::EQUIP
            })
        );
        // right click the same cell: drop
        assert_eq!(
            s.click_panel(w, sx, sy, true),
            Some(Command::ItemAction {
                slot: 0,
                action: item_action::DROP
            })
        );
        // equipment strip: click the first worn cell unequips
        s.equipment = vec![InvItemView {
            slot: 0,
            item_id: 1277,
            amount: 1,
            name: "Bronze sword".into(),
        }];
        let strip_y = py + 26;
        assert_eq!(
            s.click_panel(w, sx, strip_y as f32 + cell / 2.0, false),
            Some(Command::ItemAction {
                slot: 0,
                action: item_action::UNEQUIP
            })
        );
        // a click outside the panel falls through (None)
        assert_eq!(s.click_panel(w, 10.0, 10.0, false), None);
        // closed panel swallows nothing
        s.inv_open = false;
        assert_eq!(s.click_panel(w, sx, sy, false), None);
    }

    #[test]
    fn object_events_update_and_clicks() {
        let mut s = state();
        let tree = ObjectView {
            x: 3223,
            y: 3217,
            plane: 0,
            obj_id: 1276,
            depleted: 0,
        };
        s.handle_event(SessionEvent::ObjectList(vec![tree]));
        assert_eq!(s.objects.len(), 1);
        // depletion update flips the state
        let mut stump = tree;
        stump.depleted = 1;
        s.handle_event(SessionEvent::ObjectUpdate(stump));
        assert_eq!(s.objects[0].depleted, 1);
        // clicking a depleted object falls through to walking
        let (tx, ty) = s.camera.world_to_screen(640.0, 480.0, 3223, 3217);
        match s.click(640.0, 480.0, tx, ty, false).unwrap() {
            Command::Walk { .. } => {}
            other => panic!("stump click should walk, got {other:?}"),
        }
        // a healthy tree is clickable
        let mut alive = tree;
        alive.depleted = 0;
        s.handle_event(SessionEvent::ObjectUpdate(alive));
        let cmd = s.click(640.0, 480.0, tx, ty, false).unwrap();
        assert_eq!(cmd, Command::ObjectAction { x: 3223, y: 3217 });
    }

    #[test]
    fn draw_includes_object_pixels() {
        let mut s = state();
        s.objects.push(ObjectView {
            x: 3223,
            y: 3217,
            plane: 0,
            obj_id: 1276,
            depleted: 0,
        });
        let mut screen = Screen::new(640, 480);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.differs_from(screen.buf[0], 0.02));
    }

    #[test]
    fn draw_item_panel_renders_slot_labels() {
        let mut s = state();
        s.inventory = vec![InvItemView {
            slot: 0,
            item_id: 995,
            amount: 42,
            name: "Coins".into(),
        }];
        let mut screen = Screen::new(1024, 768);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        assert!(screen.differs_from(screen.buf[0], 0.02));
    }

    #[test]
    fn draw_produces_varied_pixels() {
        let mut s = state();
        s.npcs.insert(
            7,
            NpcView {
                index: 7,
                npc_id: 1,
                x: 3223,
                y: 3218,
                plane: 0,
                hp_pct: 60,
            },
        );
        s.push_chat("Welcome to 2009Scape!");
        let mut screen = Screen::new(640, 480);
        let mut font = Font::embedded();
        s.draw(&mut screen, &mut font);
        // world + HUD drawn: not one flat color
        assert!(screen.differs_from(screen.buf[0], 0.02));
        // HUD band at the top must be dark
        let hud_px = screen.buf[4 * 640 + 4];
        let (hr, _, _) = ((hud_px >> 16) & 0xFF, (hud_px >> 8) & 0xFF, hud_px & 0xFF);
        assert!(hr < 60, "hud should be dark, got r={hr}");
    }

    #[test]
    fn chat_history_caps_at_ten() {
        let mut s = state();
        for i in 0..15 {
            s.push_chat(&format!("line {i}"));
        }
        assert_eq!(s.chat.len(), 10);
        assert_eq!(s.chat.front().unwrap(), "line 5");
    }

    #[test]
    fn mode3d_center_click_walks_to_camera_target() {
        let mut s = state();
        s.mode3d = true;
        // camera hovers the player at its real ground height
        let ground = s.map.corner_height(s.player.x, s.player.y, s.player.plane);
        s.cam3.target = [s.player.x as f32 + 0.5, ground, s.player.y as f32 + 0.5];
        let cmd = s.click(800.0, 600.0, 400.0, 300.0, false).expect("walks");
        assert_eq!(
            cmd,
            Command::Walk {
                x: s.player.x,
                y: s.player.y,
                run: false
            }
        );
        assert_eq!(s.click_marker, Some((s.player.x, s.player.y)));
    }

    #[test]
    fn mode3d_click_on_npc_attacks_it() {
        let mut s = state();
        s.mode3d = true;
        let ground = s.map.corner_height(s.player.x, s.player.y, s.player.plane);
        s.cam3.target = [s.player.x as f32 + 0.5, ground, s.player.y as f32 + 0.5];
        s.handle_event(SessionEvent::NpcList(vec![NpcView {
            index: 7,
            npc_id: 1,
            x: s.player.x,
            y: s.player.y,
            plane: 0,
            hp_pct: 100,
        }]));
        let cmd = s.click(800.0, 600.0, 400.0, 300.0, false).expect("attacks");
        assert_eq!(cmd, Command::AttackNpc(7));
    }

    #[test]
    fn mode3d_sky_click_is_ignored() {
        let mut s = state();
        s.mode3d = true;
        // degenerate pitch: even the top of the screen looks above the
        // horizon, so the picking ray never meets the ground plane
        s.cam3.pitch = 0.1;
        s.cam3.target = [s.player.x as f32 + 0.5, 0.0, s.player.y as f32 + 0.5];
        assert!(s.click(800.0, 600.0, 400.0, 10.0, false).is_none());
        assert!(s.click_marker.is_none());
    }

    #[test]
    fn mode3d_camera_follows_clamps() {
        // the camera orbit limits mirror the RS client
        let cam = crate::camera3::Camera3 {
            pitch: 2.5,
            dist: 500.0,
            ..crate::camera3::Camera3::default()
        };
        let c = cam.clamped();
        assert!((c.pitch - 1.5).abs() < 1e-5);
        assert_eq!(c.dist, 40.0);
    }
}
