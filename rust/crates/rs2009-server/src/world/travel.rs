//! Native travel dialogues for #77. Route, landing and fare data adapted from
//! 2009Scape (86f4fa95), global/travel/{canoe,glider,ship,trees}, GliderInterface,
//! RugMerchantDialogue, CaptainBarnabyListener, CaptainBentleyDialogue and LokarSearunnerDialogue.
//! Only the option number comes from the client. The fare and origin are checked
//! again when the player boards, even for instant travel without a terrain cache.
use super::{chebyshev, remove_items, Player, Position, WorldState, ITEM_COINS};
use crate::quests::{quest_id as q, STAGE_COMPLETE};
use rs2009_protocol::packets::{self, skill_id, DialogueView};
use std::time::{SystemTime, UNIX_EPOCH};

const fn at(x: u16, y: u16, plane: u8) -> Position {
    Position { x, y, plane }
}
const fn ground(x: u16, y: u16) -> Position {
    at(x, y, 0)
}
const CANOE: u16 = 12144;
const PLANK: u16 = 2082;
const SAPLING: u16 = 5375;
const GROWTH_SECONDS: u64 = 12 * 295 * 60;
const CHARM: u16 = 6465;
const BARNABY: u16 = 4974;
pub(super) const ARDOUGNE: (u16, Position) = (BARNABY, ground(2679, 3275));

pub(super) fn is_operator(id: u16) -> bool {
    matches!(id,376..=378|380|BARNABY|4536|4537|4540|3809..=3813|2291..=2294|2296|2298|3020|4650..=4656)
}

// In upstream Ships and ShipCharter most arrivals are on the deck (plane 1).
// Keep a way back to the quay, including the two decks served by Captain Bentley.
const LANDINGS: &[(Position, Position)] = &[
    (at(2956, 3143, 1), ground(2954, 3147)),
    (at(2775, 3234, 1), ground(2771, 3227)),
    (at(2683, 3268, 1), ground(2679, 3275)),
    (at(2763, 3238, 1), ground(2760, 3238)),
    (at(2792, 3417, 1), ground(2797, 3414)),
    (at(2957, 3158, 1), ground(2954, 3156)),
    (at(2674, 3141, 1), ground(2674, 3144)),
    (at(3705, 3503, 1), ground(3702, 3502)),
    (at(3038, 3189, 1), ground(3039, 3193)),
    (at(2216, 3797, 2), ground(2213, 3794)),
    (at(2131, 3900, 2), ground(2130, 3899)),
];
const RIVER: &[(Position, &str, Position)] = &[
    (ground(3242, 3235), "Lumbridge", ground(3240, 3242)),
    (ground(3204, 3342), "Champions' Guild", ground(3199, 3344)),
    (ground(3111, 3409), "Barbarian Village", ground(3109, 3415)),
    (ground(3131, 3508), "Edgeville", ground(3132, 3510)),
];
const BOATS: [(&str, u8, u16); 4] = [
    ("Log", 12, 30),
    ("Dugout", 27, 60),
    ("Stable dugout", 42, 90),
    ("Waka", 57, 150),
];
// The last three are the growable patches (upstream varbits 720, 722, 724).
const TREES: &[(u16, Position, &str, Position)] = &[
    (
        1293,
        ground(2541, 3170),
        "Tree Gnome Village",
        ground(2542, 3170),
    ),
    (
        1294,
        ground(2460, 3444),
        "Tree Gnome Stronghold",
        ground(2461, 3444),
    ),
    (
        1317,
        ground(2555, 3259),
        "Battlefield of Khazard",
        ground(2556, 3259),
    ),
    (
        1317,
        ground(3183, 3508),
        "Grand Exchange",
        ground(3184, 3508),
    ),
    (8338, ground(3059, 3256), "Port Sarim", ground(3060, 3256)),
    (8382, ground(2612, 3856), "Etceteria", ground(2613, 3856)),
    (8383, ground(2799, 3203), "Brimhaven", ground(2800, 3203)),
];

pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    RIVER
        .iter()
        .map(|&(p, ..)| (CANOE, p))
        .chain(TREES.iter().map(|&(id, p, ..)| (id, p)))
        .chain(LANDINGS.iter().map(|&(deck, _)| (PLANK, deck)))
        .chain(
            LANDINGS
                .iter()
                .filter(|(deck, _)| deck.plane == 2)
                .map(|&(_, quay)| (PLANK, quay)),
        )
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Requirement {
    None,
    Quest(u8, &'static str),
    Canoe(usize),
    Tree(u16),
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Route {
    name: &'static str,
    to: Position,
    cost: u32,
    gate: Requirement,
}
impl Route {
    fn new(name: &'static str, to: Position, cost: u32) -> Self {
        Self {
            name,
            to,
            cost,
            gate: Requirement::None,
        }
    }
    fn quest(mut self, id: u8, name: &'static str) -> Self {
        self.gate = Requirement::Quest(id, name);
        self
    }
    fn label(&self) -> String {
        match self.gate {
            Requirement::Canoe(i) => format!(
                "{} ({} - {} Woodcutting)",
                self.name, BOATS[i].0, BOATS[i].1
            ),
            _ if self.cost > 0 => format!("{} ({} coins)", self.name, self.cost),
            _ => self.name.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Service {
    Ferry,
    Charter,
    Carpet,
    Glider,
    River,
    Spirit,
    Plant(u16),
    Plank,
}
#[derive(Clone, Debug)]
pub(crate) struct Menu {
    npc_index: u16,
    location: Position,
    service: Service,
    routes: Vec<Route>,
}
impl Menu {
    fn dialogue(&self) -> DialogueView {
        let name = match self.service {
            Service::Ferry => "Passenger ship",
            Service::Charter => "Charter ship",
            Service::Carpet => "Magic carpet",
            Service::Glider => "Gnome glider",
            Service::River => "Canoe station",
            Service::Spirit => "Spirit tree",
            Service::Plant(_) => "Spirit tree patch",
            Service::Plank => "Gangplank",
        };
        let mut options: Vec<_> = self.routes.iter().map(Route::label).collect();
        if self.service == Service::Charter {
            options.push("Trade with the crew".into())
        }
        options.push("Cancel".into());
        DialogueView {
            npc_index: self.npc_index,
            name: name.into(),
            line: match self.service {
                Service::Plant(_) => "You can grow one spirit tree. Plant a sapling here?",
                Service::River => "Which canoe would you like to carve and paddle?",
                _ => "Where would you like to go?",
            }
            .into(),
            options,
        }
    }
}

fn complete(p: &Player, id: u8) -> bool {
    p.quests.get(&id) == Some(&STAGE_COMPLETE)
}
fn wearing(p: &Player, id: u16) -> bool {
    p.equipment.iter().any(|i| i.id == id && i.amount > 0)
}
fn in_pack(p: &Player, id: u16) -> u32 {
    p.inventory
        .iter()
        .filter(|s| s.id == id)
        .map(|s| s.amount)
        .sum()
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn patch(id: u16) -> bool {
    matches!(id, 8338 | 8382 | 8383)
}
fn grown(p: &Player, id: u16) -> bool {
    !patch(id)
        || p.spirit_tree
            .is_some_and(|(tree, ready)| tree == id && ready <= now())
}

// Order is ShipCharter.Destination.costTable. Columns are destinations and
// rows are origins. Its UI hides Crandor, Shipyard and Oo'glog as destinations.
const PORTS: [(&str, Position, Position); 9] = [
    ("Brimhaven", ground(2760, 3238), at(2763, 3238, 1)),
    ("Catherby", ground(2797, 3414), at(2792, 3417, 1)),
    ("Karamja", ground(2954, 3156), at(2957, 3158, 1)),
    ("Mos Le'Harmless", ground(3671, 2933), ground(3671, 2931)),
    ("Port Khazard", ground(2674, 3144), at(2674, 3141, 1)),
    ("Port Phasmatys", ground(3702, 3502), at(3705, 3503, 1)),
    ("Port Sarim", ground(3039, 3193), at(3038, 3189, 1)),
    ("Shipyard", ground(3001, 3032), ground(3001, 3032)),
    ("Port Tyras", ground(2143, 3122), ground(2142, 3122)),
];
const FARES: [[u32; 9]; 9] = [
    [0, 480, 480, 1950, 400, 3650, 1600, 400, 3200],
    [480, 0, 480, 1250, 1600, 3250, 1000, 1600, 3200],
    [200, 480, 0, 450, 400, 1850, 0, 200, 3200],
    [1550, 1250, 2050, 0, 2050, 0, 650, 550, 3200],
    [1600, 1000, 0, 2050, 180, 650, 1280, 400, 3200],
    [3650, 3250, 1850, 0, 0, 0, 2050, 1850, 3200],
    [1600, 1000, 0, 650, 1280, 650, 1280, 400, 3200],
    [400, 1600, 200, 450, 720, 1850, 400, 0, 3200],
    [3200, 3200, 3200, 3200, 3200, 3200, 3200, 3200, 0],
];
fn charter(p: &Player, spawn: Position) -> Option<Vec<Route>> {
    let origin = PORTS
        .iter()
        .position(|(_, dock, _)| near(*dock, spawn, 29))?;
    let discount = u32::from(complete(p, q::CABIN_FEVER)) + u32::from(wearing(p, CHARM));
    Some(
        PORTS
            .iter()
            .enumerate()
            .filter_map(|(i, &(name, _, to))| {
                if i == origin || i == 7 || matches!((origin, i), (2, 6) | (6, 2)) {
                    return None;
                }
                let route = Route::new(name, to, FARES[origin][i] >> discount);
                Some(match i {
                    3 => route.quest(q::CABIN_FEVER, "Cabin Fever"),
                    5 => route.quest(q::PRIEST_IN_PERIL, "Priest in Peril"),
                    8 => route.quest(q::REGICIDE, "Regicide"),
                    _ => route,
                })
            })
            .collect(),
    )
}
fn near(a: Position, b: Position, d: i32) -> bool {
    a.plane == b.plane && chebyshev(&a, &b) <= d
}
fn npc_routes(p: &Player, id: u16, spawn: Position) -> Option<(Service, Vec<Route>)> {
    let charmed = wearing(p, CHARM);
    let fare = if charmed {
        0
    } else if id != BARNABY && (11136..=11138).any(|id| wearing(p, id)) {
        15
    } else {
        30
    };
    let carpet = if charmed { 100 } else { 200 };
    let ferry = |route| (Service::Ferry, vec![route]);
    Some(match id {
        376..=378 => ferry(Route::new("Karamja", at(2956, 3143, 1), fare)),
        380 if near(spawn, ground(2954, 3147), 40) => {
            ferry(Route::new("Port Sarim", ground(3029, 3217), fare))
        }
        380 if near(spawn, ground(2771, 3227), 40) => {
            ferry(Route::new("Ardougne", at(2683, 3268, 1), fare))
        }
        BARNABY => ferry(Route::new("Brimhaven", at(2775, 3234, 1), fare)),
        4537 => ferry(
            Route::new("Pirates' Cove", ground(2213, 3794), 0)
                .quest(q::LUNAR_DIPLOMACY, "Lunar Diplomacy"),
        ),
        4536 => ferry(Route::new("Rellekka", ground(2621, 3687), 0)),
        4540 if spawn.x > 2200 => ferry(Route::new("Lunar Isle", at(2131, 3900, 2), 0)),
        4540 => ferry(Route::new("Pirates' Cove", at(2216, 3797, 2), 0)),
        4650..=4656 => (Service::Charter, charter(p, spawn)?),
        3809..=3813 => {
            let flights = [
                Route::new("Grand Tree", at(2465, 3501, 3), 0),
                Route::new("White Wolf Mountain", ground(2848, 3497), 0),
                Route::new("Digsite (one way)", ground(3321, 3427), 0),
                Route::new("Al Kharid", ground(3278, 3212), 0),
                Route::new("Feldip Hills", ground(2544, 2970), 0)
                    .quest(q::ONE_SMALL_FAVOUR, "One Small Favour"),
                Route::new("Karamja", ground(2972, 2969), 0),
            ];
            (
                Service::Glider,
                flights
                    .into_iter()
                    .filter(|route| !near(route.to, spawn, 10))
                    .collect(),
            )
        }
        2291 => (
            Service::Carpet,
            vec![
                Route::new("Uzer", ground(3469, 3113), carpet).quest(q::THE_GOLEM, "The Golem"),
                Route::new("Bedabin Camp", ground(3180, 3045), carpet)
                    .quest(q::THE_TOURIST_TRAP, "The Tourist Trap"),
                Route::new("North Pollnivneach", ground(3349, 3003), carpet),
            ],
        ),
        2292..=2294 => (
            Service::Carpet,
            vec![Route::new("Shantay Pass", ground(3308, 3110), carpet)],
        ),
        3020 => (
            Service::Carpet,
            vec![
                Route::new("Nardah", ground(3401, 2916), carpet),
                Route::new("Sophanem", ground(3285, 2813), carpet)
                    .quest(q::ICTHLARINS_LITTLE_HELPER, "Icthlarin's Little Helper"),
            ],
        ),
        2296 | 2298 => (
            Service::Carpet,
            vec![Route::new("South Pollnivneach", ground(3351, 2942), carpet)],
        ),
        _ => return None,
    })
}

fn object_routes(p: &Player, position: Position) -> Option<(Service, Vec<Route>)> {
    if let Some(origin) = RIVER.iter().position(|s| s.0 == position) {
        let mut routes: Vec<_> = RIVER
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != origin)
            .map(|(i, &(_, name, to))| Route {
                name,
                to,
                cost: 0,
                gate: Requirement::Canoe(origin.abs_diff(i) - 1),
            })
            .collect();
        routes.push(Route {
            name: "Wilderness Pond (one way)",
            to: ground(3139, 3796),
            cost: 0,
            gate: Requirement::Canoe(3),
        });
        return Some((Service::River, routes));
    }
    if let Some(&(id, _, _, _)) = TREES.iter().find(|s| s.1 == position) {
        if !grown(p, id) {
            return Some((
                Service::Plant(id),
                vec![Route::new("Plant spirit sapling (83 Farming)", position, 0)],
            ));
        }
        let routes = TREES
            .iter()
            .filter(|s| s.1 != position && grown(p, s.0))
            .map(|&(id, _, name, to)| Route {
                name,
                to,
                cost: 0,
                gate: Requirement::Tree(id),
            })
            .collect();
        return Some((Service::Spirit, routes));
    }
    for &(deck, quay) in LANDINGS {
        if deck == position {
            return Some((Service::Plank, vec![Route::new("Disembark", quay, 0)]));
        }
        if deck.plane == 2 && quay == position {
            return Some((Service::Plank, vec![Route::new("Board the ship", deck, 0)]));
        }
    }
    None
}

impl WorldState {
    fn travel_menu(&self, user: &str, index: u16, location: Position) -> Option<Menu> {
        let p = self.players.get(user)?;
        let (service, routes) = if index == 0 {
            let object = self
                .objects
                .iter()
                .find(|o| o.position == location && o.ready())?;
            if !scenery().any(|entry| entry == (object.obj_id, location)) {
                return None;
            }
            object_routes(p, location)?
        } else {
            let npc = self.npcs.iter().find(|n| n.index == index && n.alive())?;
            npc_routes(p, npc.npc_id, npc.spawn)?
        };
        Some(Menu {
            npc_index: index,
            location,
            service,
            routes,
        })
    }

    pub(super) fn start_travel(&mut self, user: &str, index: u16, location: Position) -> bool {
        let Some(menu) = self.travel_menu(user, index, location) else {
            return false;
        };
        let p = &self.players[user];
        let refusal = match menu.service {
            _ if !near(p.position, location, 3) => Some("Move closer before travelling."),
            _ if p.tutorial_step.is_some() => Some("Finish Tutorial Island first."),
            Service::Plant(_) if p.spirit_tree.is_some() => {
                Some("You already have a spirit tree growing.")
            }
            Service::Spirit if !complete(p, q::TREE_GNOME_VILLAGE) => {
                Some("Complete Tree Gnome Village to use the spirit trees.")
            }
            Service::Glider if !complete(p, q::THE_GRAND_TREE) => {
                Some("Complete The Grand Tree to fly on a glider.")
            }
            _ => None,
        };
        if let Some(msg) = refusal {
            self.message(user, msg);
            return true;
        }
        self.send_to(user, &packets::encode_dialogue(&menu.dialogue()));
        let p = self.players.get_mut(user).unwrap();
        p.dialogue = None;
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.shop_open = None;
        p.pending_travel = Some(menu);
        true
    }

    pub(super) fn travel_choice(&mut self, user: &str, option: u8) -> bool {
        let Some(menu) = self
            .players
            .get_mut(user)
            .and_then(|p| p.pending_travel.take())
        else {
            return false;
        };
        self.send_to(
            user,
            &packets::encode_dialogue(&DialogueView {
                npc_index: 0,
                name: String::new(),
                line: String::new(),
                options: vec![],
            }),
        );
        if let Err(msg) = self.board(user, &menu, usize::from(option)) {
            self.message(user, &msg);
        }
        true
    }

    fn board(&mut self, user: &str, menu: &Menu, choice: usize) -> Result<(), String> {
        let p = &self.players[user];
        let Some(current) = self.travel_menu(user, menu.npc_index, menu.location) else {
            return Err("That service is unavailable.".into());
        };
        let npc = self.npcs.iter().find(|n| n.index == menu.npc_index);
        let here = npc.map_or(menu.location, |n| n.position);
        if !near(p.position, here, 3)
            || menu.service != current.service
            || menu.routes != current.routes
        {
            return Err("The departure or fare has changed. Ask again.".into());
        }
        if choice == menu.routes.len() && menu.service == Service::Charter {
            if let Some(shop) = npc.and_then(|n| crate::shops::shop_of_npc(n.npc_id)) {
                self.open_shop(user, shop, menu.npc_index);
            }
            return Ok(());
        }
        let Some(route) = menu.routes.get(choice) else {
            return Ok(());
        };
        if p.tutorial_step.is_some()
            || p.teleblock_ticks > 0
            || p.freeze_ticks > 0
            || self.trade_index(user).is_some()
        {
            return Err("You cannot travel right now.".into());
        }
        match menu.service {
            Service::Plant(id) => {
                if p.spirit_tree.is_some()
                    || p.skills.levels()[skill_id::FARMING] < 83
                    || in_pack(p, SAPLING) == 0
                {
                    return Err(
                        "You need 83 Farming, a spirit sapling and no other spirit tree.".into(),
                    );
                }
                let p = self.players.get_mut(user).unwrap();
                remove_items(p, SAPLING, 1);
                p.spirit_tree = Some((id, now() + GROWTH_SECONDS));
                self.send_item_panels(user);
                self.award_xp(user, skill_id::FARMING, 199.5);
                self.message(user, "Your spirit tree will take 59 hours to grow.");
                return Ok(());
            }
            Service::Carpet
                if p.equipment.iter().any(|s| {
                    self.item_defs
                        .get(s.id)
                        .is_some_and(|d| d.equipment_slot == crate::items::slot::WEAPON)
                }) =>
            {
                return Err("Unequip your weapon to ride a magic carpet.".into())
            }
            Service::Glider if !complete(p, q::THE_GRAND_TREE) => {
                return Err("Complete The Grand Tree first.".into())
            }
            Service::Ferry if npc.is_some_and(|n| n.npc_id == 380) && in_pack(p, 431) > 0 => {
                let amount = in_pack(p, 431);
                remove_items(self.players.get_mut(user).unwrap(), 431, amount);
                self.send_item_panels(user);
                return Err("The customs officer confiscates your rum.".into());
            }
            _ => {}
        }
        match route.gate {
            Requirement::Quest(id, quest) if !complete(p, id) => {
                return Err(format!("Complete {quest} first."))
            }
            Requirement::Tree(id) if !complete(p, q::TREE_GNOME_VILLAGE) || !grown(p, id) => {
                return Err("That tree cannot take you there.".into())
            }
            Requirement::Canoe(i) => {
                let (boat, level, xp) = BOATS[i];
                let wc = p.skills.levels()[skill_id::WOODCUTTING];
                if wc < level {
                    return Err(format!("You need {level} Woodcutting to carve a {boat}."));
                }
                if ![
                    (1351, 1),
                    (1349, 1),
                    (1353, 6),
                    (1361, 6),
                    (1355, 21),
                    (1357, 31),
                    (1359, 41),
                    (6739, 61),
                    (13661, 61),
                ]
                .iter()
                .any(|&(axe, required)| wc >= required && p.count_item(axe) > 0)
                {
                    return Err("Bring an axe you can use.".into());
                }
                self.award_xp(user, skill_id::WOODCUTTING, f64::from(xp));
            }
            _ => {}
        }
        if route.cost > 0 {
            let p = self.players.get_mut(user).unwrap();
            if in_pack(p, ITEM_COINS) < route.cost {
                return Err(format!("You need {} coins for that journey.", route.cost));
            }
            remove_items(p, ITEM_COINS, route.cost);
            self.send_item_panels(user);
        }
        let to = route.to;
        let msg = if route.cost > 0 {
            format!("You pay {} coins and arrive at {}.", route.cost, route.name)
        } else {
            format!("You arrive at {}.", route.name)
        };
        self.teleport_player_plane(user, to.x, to.y, to.plane, &msg);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::xp_for_level;
    use rs2009_db::{saves::ItemStack, Db};
    const USER: &str = "traveller";
    fn world() -> WorldState {
        let mut w = WorldState::new(
            rs2009_config::WorldProps::default(),
            Db::open_in_memory().unwrap(),
        );
        w.props.xp_rates_enabled = false;
        w.login_player(USER, "pw").unwrap();
        w
    }
    fn player(w: &mut WorldState) -> &mut Player {
        w.players.get_mut(USER).unwrap()
    }
    fn talk(w: &mut WorldState, id: u16, nearby: Position) {
        let n = w
            .npcs
            .iter()
            .find(|n| n.npc_id == id && near(n.spawn, nearby, 12))
            .unwrap_or_else(|| panic!("missing NPC {id} near {nearby:?}"));
        let (index, position) = (n.index, n.position);
        assert!(super::super::is_talkable(id));
        player(w).position = position;
        assert!(w.talk_to(USER, index));
    }
    fn pick(w: &mut WorldState, label: &str) {
        let menu = w.players[USER].pending_travel.as_ref().expect("menu");
        let view = menu.dialogue();
        let i = view
            .options
            .iter()
            .position(|s| s.starts_with(label))
            .unwrap_or_else(|| panic!("{label} missing in {view:?}"));
        w.dialogue_choice(USER, i as u8);
        assert!(player(w).pending_travel.is_none());
    }
    fn use_at(w: &mut WorldState, pos: Position) {
        player(w).position = pos;
        assert!(w.object_action(USER, pos.x, pos.y));
    }
    fn improve(w: &mut WorldState, skill: usize, level: u8) {
        player(w)
            .skills
            .add_xp(skill, xp_for_level(level).into(), 1.0);
    }
    #[test]
    fn ferry_checks_cash_and_proximity_then_disembarks_on_the_other_side() {
        let mut w = world();
        let dock = ground(3027, 3217);
        talk(&mut w, 376, dock);
        pick(&mut w, "Karamja (30 coins)");
        assert_eq!(w.players[USER].position, dock);
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 25);
        player(&mut w).add_item(ITEM_COINS, 35);
        talk(&mut w, 376, dock);
        player(&mut w).position.plane = 1;
        pick(&mut w, "Karamja");
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 60);
        talk(&mut w, 376, dock);
        player(&mut w).teleblock_ticks = 1;
        pick(&mut w, "Karamja");
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 60);
        player(&mut w).teleblock_ticks = 0;
        talk(&mut w, 376, dock);
        pick(&mut w, "Karamja");
        w.dialogue_choice(USER, 0);
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 30);
        assert_eq!(w.players[USER].position, at(2956, 3143, 1));
        assert!(w.object_action(USER, 2956, 3143));
        pick(&mut w, "Disembark");
        assert_eq!(w.players[USER].position, ground(2954, 3147));
        talk(&mut w, 380, ground(2953, 3149));
        pick(&mut w, "Port Sarim");
        assert_eq!(w.players[USER].position, ground(3029, 3217));
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 0);
        for &(deck, quay) in LANDINGS {
            use_at(&mut w, deck);
            pick(&mut w, "Disembark");
            assert_eq!(w.players[USER].position, quay);
        }
    }
    #[test]
    fn charter_respects_quest_and_ring_discounts_and_keeps_the_crew_shop() {
        let mut w = world();
        let sarim = ground(3041, 3194);
        player(&mut w).add_item(ITEM_COINS, 4975);
        talk(&mut w, 4650, sarim);
        pick(&mut w, "Trade with the crew");
        assert_eq!(w.players[USER].shop_open, crate::shops::shop_of_npc(4650));
        talk(&mut w, 4650, sarim);
        pick(&mut w, "Port Phasmatys");
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 5000);
        talk(&mut w, 4650, sarim);
        pick(&mut w, "Catherby (1000 coins)");
        assert_eq!(w.players[USER].position, at(2792, 3417, 1));
        player(&mut w).equipment.push(ItemStack {
            id: CHARM,
            amount: 1,
        });
        player(&mut w).quests.insert(q::CABIN_FEVER, STAGE_COMPLETE);
        talk(&mut w, 4653, ground(2794, 3414));
        pick(&mut w, "Port Sarim (250 coins)");
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 3750);
        assert_eq!(w.players[USER].position, at(3038, 3189, 1));
        talk(&mut w, BARNABY, ARDOUGNE.1);
        pick(&mut w, "Brimhaven");
        assert_eq!(w.players[USER].position, at(2775, 3234, 1));
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 3750);
    }
    #[test]
    fn canoe_distance_requires_the_right_tool_and_level_and_waka_is_one_way() {
        let mut w = world();
        let start = RIVER[0].0;
        use_at(&mut w, start);
        pick(&mut w, "Champions'");
        assert_eq!(w.players[USER].position, start);
        improve(&mut w, skill_id::WOODCUTTING, 42);
        remove_items(player(&mut w), 1351, 1);
        use_at(&mut w, start);
        pick(&mut w, "Edgeville");
        assert_eq!(w.players[USER].position, start);
        player(&mut w).add_item(1351, 1);
        let xp = w.players[USER].skills.xp[skill_id::WOODCUTTING];
        use_at(&mut w, start);
        pick(&mut w, "Edgeville");
        assert_eq!(w.players[USER].position, ground(3132, 3510));
        assert_eq!(w.players[USER].skills.xp[skill_id::WOODCUTTING], xp + 90);
        use_at(&mut w, RIVER[3].0);
        pick(&mut w, "Wilderness");
        assert_eq!(w.players[USER].position, RIVER[3].0);
        improve(&mut w, skill_id::WOODCUTTING, 57);
        use_at(&mut w, RIVER[3].0);
        pick(&mut w, "Wilderness");
        assert_eq!(w.players[USER].position, ground(3139, 3796));
        assert!(object_routes(&w.players[USER], ground(3139, 3796)).is_none());
    }
    #[test]
    fn glider_carpet_and_lunar_route_check_their_gates() {
        let mut w = world();
        let glider = ground(3285, 3213);
        talk(&mut w, 3809, glider);
        assert!(w.players[USER].pending_travel.is_none());
        player(&mut w)
            .quests
            .insert(q::THE_GRAND_TREE, STAGE_COMPLETE);
        talk(&mut w, 3809, glider);
        pick(&mut w, "Grand Tree");
        assert_eq!(w.players[USER].position, at(2465, 3501, 3));
        let pass = ground(3311, 3109);
        player(&mut w).add_item(ITEM_COINS, 175);
        talk(&mut w, 2291, pass);
        pick(&mut w, "Uzer");
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 200);
        player(&mut w).equipment.push(ItemStack {
            id: 1277,
            amount: 1,
        });
        talk(&mut w, 2291, pass);
        pick(&mut w, "North Pollnivneach");
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 200);
        player(&mut w).equipment.clear();
        talk(&mut w, 2291, pass);
        pick(&mut w, "North Pollnivneach");
        assert_eq!(w.players[USER].position, ground(3349, 3003));
        assert_eq!(in_pack(&w.players[USER], ITEM_COINS), 0);
        let pier = ground(2621, 3688);
        talk(&mut w, 4537, pier);
        pick(&mut w, "Pirates'");
        assert_eq!(w.players[USER].position, pier);
        player(&mut w)
            .quests
            .insert(q::LUNAR_DIPLOMACY, STAGE_COMPLETE);
        talk(&mut w, 4537, pier);
        pick(&mut w, "Pirates'");
        assert_eq!(w.players[USER].position, ground(2213, 3794));
        assert!(w.object_action(USER, 2213, 3794));
        pick(&mut w, "Board");
        assert_eq!(w.players[USER].position, at(2216, 3797, 2));
        talk(&mut w, 4540, at(2221, 3797, 2));
        pick(&mut w, "Lunar Isle");
        assert_eq!(w.players[USER].position, at(2131, 3900, 2));
    }
    #[test]
    fn only_one_planted_spirit_tree_matures_across_logout() {
        let mut w = world();
        let sarim = TREES[4].1;
        let ge = TREES[3].1;
        use_at(&mut w, ge);
        assert!(w.players[USER].pending_travel.is_none());
        player(&mut w).add_item(SAPLING, 1);
        use_at(&mut w, sarim);
        pick(&mut w, "Plant");
        assert!(w.players[USER].spirit_tree.is_none());
        improve(&mut w, skill_id::FARMING, 83);
        use_at(&mut w, sarim);
        pick(&mut w, "Plant");
        assert_eq!(in_pack(&w.players[USER], SAPLING), 0);
        let planted = w.players[USER].spirit_tree;
        assert!(planted.unwrap().1 > now());
        w.logout_player(USER).unwrap();
        w.login_player(USER, "pw").unwrap();
        assert_eq!(w.players[USER].spirit_tree, planted);
        use_at(&mut w, TREES[5].1);
        assert!(w.players[USER].pending_travel.is_none());
        player(&mut w)
            .quests
            .insert(q::TREE_GNOME_VILLAGE, STAGE_COMPLETE);
        use_at(&mut w, ge);
        assert_eq!(
            w.players[USER]
                .pending_travel
                .as_ref()
                .unwrap()
                .routes
                .len(),
            3
        );
        player(&mut w).spirit_tree = Some((TREES[4].0, now()));
        use_at(&mut w, ge);
        pick(&mut w, "Port Sarim");
        assert_eq!(w.players[USER].position, TREES[4].3);
        use_at(&mut w, sarim);
        pick(&mut w, "Grand Exchange");
        assert_eq!(w.players[USER].position, TREES[3].3);
    }
}
