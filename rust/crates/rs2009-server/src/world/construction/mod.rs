//! Private player-owned houses (#72). Persist room cells, never a temporary
//! scene address. Only the owner receives the house object list.
mod building;
#[cfg(test)]
mod tests;
use super::{
    chebyshev, p, pack_count, remove_items, Interaction, Player, Position, WorldState, ITEM_COINS,
    ITEM_HAMMER, ITEM_PLANK, ITEM_STEEL_NAILS,
};
use crate::movement::{self, TileFlags, TileMap};
use rs2009_db::construction::{Cell, Furniture, House, Room};
use rs2009_protocol::{
    construction::*,
    packets::{self, skill_id, DialogueView, ObjectView},
};

pub(super) const DIALOGUE: u8 = 252;
const PORTALS: [Position; 2] = [p(2953, 3224), p(2893, 3465)];
const CENTRE: usize = 12;
const SIDE: usize = 5;
const ENTRY: u8 = 0;
const SUPPLIES: u8 = 1;
const OPTIONS: u8 = 2;
const BUILD: u8 = 3;
const INSTALL: u8 = 4;
const WORK: u8 = 5;
const OFFER: u8 = 6;
const REMOVE: u8 = 7;

pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    PORTALS.into_iter().map(|pos| (ENTRANCE, pos))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Visit {
    origin: Position,
    pub(crate) outside: Position,
    building: bool,
}
impl Visit {
    pub(crate) fn contains(self, pos: Position) -> bool {
        self.cell(pos).is_some()
    }
    fn cell(self, pos: Position) -> Option<usize> {
        let x = usize::from(pos.x.checked_sub(self.origin.x)? / WIDTH);
        let y = usize::from(pos.y.checked_sub(self.origin.y)? / WIDTH);
        (pos.plane == 0 && x < SIDE && y < SIDE).then_some(y * SIDE + x)
    }
    fn centre(self, index: usize) -> Position {
        p(
            self.origin.x + (index % SIDE) as u16 * WIDTH + WIDTH / 2,
            self.origin.y + (index / SIDE) as u16 * WIDTH + WIDTH / 2,
        )
    }
    fn hotspot(self, index: usize) -> Position {
        let c = self.centre(index);
        p(c.x + 1, c.y)
    }
    // An empty plot's sign lies just beyond a doorway in a built room.
    fn sign(self, house: &House, index: usize) -> Option<Position> {
        let c = self.centre(index);
        house
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.is_some())
            .find_map(|(idx, _)| {
                let n = self.centre(idx);
                if c.x.abs_diff(n.x) + c.y.abs_diff(n.y) != WIDTH {
                    return None;
                }
                Some(p(
                    c.x.saturating_add_signed((n.x as i16 - c.x as i16).signum() * 3),
                    c.y.saturating_add_signed((n.y as i16 - c.y as i16).signum() * 3),
                ))
            })
    }
    fn scene(self, house: &House) -> Vec<ObjectView> {
        let mut objects = vec![];
        let mut place = |pos: Position, obj_id, depleted| {
            objects.push(ObjectView {
                x: pos.x,
                y: pos.y,
                plane: 0,
                obj_id,
                depleted,
            })
        };
        for (idx, cell) in house.rooms.iter().enumerate() {
            let Some(cell) = cell else {
                if self.building {
                    if let Some(sign) = self.sign(house, idx) {
                        place(sign, PLOT, 0);
                    }
                }
                continue;
            };
            let (floor, space) = match cell.room {
                Room::Garden => (GARDEN, PORTAL_SPACE),
                Room::Parlour => (PARLOUR, CHAIR_SPACE),
                Room::Workshop => (WORKSHOP, BENCH_SPACE),
                Room::Chapel => (CHAPEL, ALTAR_SPACE),
            };
            place(self.centre(idx), floor, 1);
            let id = match cell.furniture {
                Some(Furniture::Portal) => PORTAL,
                Some(Furniture::CrudeChair) => CRUDE_CHAIR,
                Some(Furniture::WoodenChair) => WOODEN_CHAIR,
                Some(Furniture::OakChair) => OAK_CHAIR,
                Some(Furniture::Workbench) => BENCH,
                Some(Furniture::OakAltar) => ALTAR,
                None if self.building => space,
                None => continue,
            };
            place(self.hotspot(idx), id, 0);
        }
        objects
    }
}

pub(super) struct HouseMap<'a> {
    visit: Visit,
    house: &'a House,
}
pub(super) fn inside(player: &Player) -> Option<HouseMap<'_>> {
    let visit = player.house_visit.filter(|v| v.contains(player.position))?;
    Some(HouseMap {
        visit,
        house: player.house.as_ref()?,
    })
}
impl TileMap for HouseMap<'_> {
    fn flags(&self, x: u16, y: u16, plane: u8) -> TileFlags {
        let pos = Position { x, y, plane };
        let walkable = self.visit.cell(pos).is_some_and(|i| {
            let Some(cell) = self.house.rooms[i] else {
                return false;
            };
            let c = self.visit.centre(i);
            let dx = c.x.abs_diff(x);
            let dy = c.y.abs_diff(y);
            let doorway = dx == 0 || dy == 0;
            (doorway || dx.max(dy) < WIDTH / 2)
                && (cell.furniture.is_none() || self.visit.hotspot(i) != pos)
        });
        TileFlags {
            blocked: !walkable,
            walls: 0,
        }
    }
}

fn near(a: Position, b: Position) -> bool {
    a.plane == b.plane && chebyshev(&a, &b) <= 1
}
fn title(room: Room) -> &'static str {
    match room {
        Room::Garden => "Garden",
        Room::Parlour => "Parlour",
        Room::Workshop => "Workshop",
        Room::Chapel => "Chapel",
    }
}

impl WorldState {
    fn house_menu(&mut self, name: &str, index: usize, page: u8, line: &str, opts: &[&str]) {
        let Some(user) = self.players.get_mut(name) else {
            return;
        };
        user.pending_farm = None;
        user.pending_travel = None;
        user.pending_fletch = None;
        user.pending_jewellery = None;
        user.pending_lamp = None;
        user.pending_book = None;
        user.pending_jossik = false;
        user.shop_open = None;
        user.dialogue = Some((index as u16, DIALOGUE, page));
        self.send_to(
            name,
            &packets::encode_dialogue(&DialogueView {
                npc_index: 0,
                name: "Player-owned house".into(),
                line: line.into(),
                options: opts.iter().map(|s| s.to_string()).collect(),
            }),
        );
    }
    pub(super) fn house_portal(&mut self, name: &str, id: u16, pos: Position) -> bool {
        if id != ENTRANCE {
            return false;
        }
        let Some(index) = PORTALS.iter().position(|s| *s == pos) else {
            return false;
        };
        let user = &self.players[name];
        if !near(user.position, pos) || user.tutorial_step.is_some() {
            self.message(name, "Stand beside the house portal.");
            return true;
        }
        if user.house.is_none() {
            self.house_menu(
                name,
                index,
                ENTRY,
                "Buy a house with a garden and an exit portal?",
                &["Buy house (1,000 coins)", "Construction supplies"],
            );
        } else {
            self.house_menu(
                name,
                index,
                ENTRY,
                "How would you like to enter?",
                &[
                    "Enter house",
                    "Construction supplies",
                    "Enter in building mode",
                ],
            );
        }
        true
    }
    fn house_scene(&self, name: &str) {
        if let Some(map) = inside(&self.players[name]) {
            self.send_to(
                name,
                &packets::encode_object_list(&map.visit.scene(map.house)),
            );
        }
    }
    fn enter_house(&mut self, name: &str, building: bool) {
        // Allocate one free 128-tile square. Even edge rooms stay farther
        // apart than the player, monster and follower visibility radii.
        let Some(origin) = (0..1024u16)
            .map(|n| p(8192 + 128 * (n % 64) + 46, 14336 + 128 * (n / 64) + 46))
            .find(|&pos| {
                !self
                    .players
                    .values()
                    .any(|user| user.house_visit.is_some_and(|v| v.origin == pos))
                    && !self
                        .ground_items
                        .iter()
                        .any(|g| chebyshev(&g.position, &pos) < 40)
            })
        else {
            self.message(name, "All house instances are occupied.");
            return;
        };
        let user = self.players.get_mut(name).unwrap();
        if user.teleblock_ticks > 0 || user.tutorial_step.is_some() {
            self.message(name, "You cannot enter your house now.");
            return;
        }
        let visit = Visit {
            origin,
            outside: user.position,
            building,
        };
        user.house_visit = Some(visit);
        user.cancel_route();
        self.move_player_to(name, visit.centre(CENTRE));
        // HouseManager.enter grants Home Sweet Home after entering the scene.
        self.discover_music_track(name, 454);
        self.house_scene(name);
        self.message(
            name,
            if building {
                "Building mode. Select a plot beyond a doorway to add a room."
            } else {
                "Welcome home. Use the garden portal or ::house for options."
            },
        );
    }
    fn leave_house(&mut self, name: &str) {
        let Some(user) = self.players.get_mut(name) else {
            return;
        };
        let Some(visit) = user.house_visit.take() else {
            return;
        };
        user.cancel_route();
        user.dialogue = None;
        if visit.contains(user.position) {
            self.move_player_to(name, visit.outside);
        }
        self.send_to(name, &self.object_list_frame());
    }
    // A normal teleport or death also leaves the private scene.
    pub(super) fn tick_houses(&mut self) {
        let departed: Vec<_> = self
            .players
            .iter()
            .filter(|(_, p)| p.house_visit.is_some_and(|v| !v.contains(p.position)))
            .map(|(n, _)| n.clone())
            .collect();
        for name in departed {
            self.leave_house(&name);
        }
    }
    pub(super) fn house_status(&mut self, name: &str) {
        let Some(p) = self.players.get(name) else {
            return;
        };
        let Some(map) = inside(p) else {
            self.message(
                name,
                "House portals: Rimmington (2953, 3224) and Taverley (2893, 3465).",
            );
            return;
        };
        let rooms = map.house.rooms.iter().flatten().count();
        let toggle = if map.visit.building {
            "Finish building"
        } else {
            "Start building"
        };
        self.house_menu(
            name,
            CENTRE,
            OPTIONS,
            &format!("Your house has {rooms} of 25 rooms."),
            &[toggle, "Leave house"],
        );
    }
    pub(super) fn house_action(&mut self, name: &str, x: u16, y: u16) -> bool {
        let Some(user) = self.players.get(name) else {
            return false;
        };
        let Some(map) = inside(user) else {
            return false;
        };
        let target = p(x, y);
        let Some(index) = map.visit.cell(target) else {
            return true;
        };
        let Some(obj) = map
            .visit
            .scene(map.house)
            .into_iter()
            .find(|o| o.x == x && o.y == y && o.depleted == 0)
        else {
            return true;
        };
        if !near(user.position, target) {
            let Some(path) = movement::approach(&map, user.position, target) else {
                self.message(name, "You can't reach that.");
                return true;
            };
            let p = self.players.get_mut(name).unwrap();
            p.cancel_route();
            p.walk_target = path.last().copied();
            p.walk_path = path.into();
            p.on_arrival = Some(Interaction::Object(x, y));
            return true;
        }
        match obj.obj_id {
            PORTAL => self.house_status(name),
            PLOT => self.house_menu(
                name,
                index,
                BUILD,
                "Which room do you want to build?",
                &[
                    "Parlour (1,000 coins)",
                    "Garden (1,000 coins)",
                    "Workshop (10,000 coins)",
                    "Chapel (50,000 coins)",
                ],
            ),
            CHAIR_SPACE => self.house_menu(
                name,
                index,
                INSTALL,
                "Choose a chair. A matching flatpack can be fitted directly.",
                &[
                    "Crude wooden chair (2 planks)",
                    "Wooden chair (3 planks)",
                    "Oak chair (2 oak planks)",
                ],
            ),
            BENCH_SPACE => self.house_menu(
                name,
                index,
                INSTALL,
                "A wooden workbench needs five planks and five steel nails.",
                &["Build wooden workbench"],
            ),
            ALTAR_SPACE => self.house_menu(
                name,
                index,
                INSTALL,
                "An oak altar needs four oak planks.",
                &["Build oak altar"],
            ),
            PORTAL_SPACE => self.house_menu(
                name,
                index,
                INSTALL,
                "An exit portal costs 1,000 coins.",
                &["Build exit portal"],
            ),
            _ if map.visit.building => self.house_menu(
                name,
                index,
                REMOVE,
                "Remove this furniture? Materials will be lost.",
                &["Remove furniture", "Cancel"],
            ),
            BENCH => self.house_menu(
                name,
                index,
                WORK,
                "Make a chair flatpack for a parlour.",
                &[
                    "Crude wooden chair (2 planks)",
                    "Wooden chair (3 planks)",
                    "Oak chair (2 oak planks)",
                ],
            ),
            ALTAR => self.house_menu(
                name,
                index,
                OFFER,
                "Pray at your oak altar.",
                &["Recharge Prayer", "Offer bones", "Offer big bones"],
            ),
            CRUDE_CHAIR | WOODEN_CHAIR | OAK_CHAIR => {
                let p = self.players.get_mut(name).unwrap();
                p.run_energy = (p.run_energy + 10).min(100);
                let energy = p.run_energy;
                self.send_to(name, &packets::encode_run_energy(energy));
                self.message(name, "You sit for a moment and catch your breath.");
            }
            _ => {}
        }
        true
    }
}
