//! Player-owned farming patches (#69), driven by scenery and NPC dialogues.
mod compost;
mod data;
mod growth;
use super::{
    chebyshev, pack_count as count, remove_items, ItemStack, Player, Position, WorldState,
};
use data::{crop, Crop, Kind, Site, CROPS, SITES};
use rand::Rng;
use rs2009_db::farming::{Farm, Health, Plot};
use rs2009_protocol::packets::{self, skill_id::FARMING, DialogueView};
use std::time::{SystemTime, UNIX_EPOCH};

const LEPRECHAUN: u16 = 3021;
const RAKE: u16 = 5341;
const DIBBER: u16 = 5343;
const SPADE: u16 = 952;
const TROWEL: u16 = 5325;
const EMPTY_CAN: u16 = 5331;
const WATER_BARREL: u16 = 172;
const TOOLS: &[u16] = &[
    RAKE, DIBBER, SPADE, 5329, 7409, TROWEL, EMPTY_CAN, 5333, 5334, 5335, 5336, 5337, 5338, 5339,
    5340, 1925, 6032, 6034,
];
const BARRELS: &[(u16, u16)] = &[
    (3054, 3304),
    (2816, 3466),
    (2662, 3375),
    (3604, 3529),
    (3190, 3234),
];
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn site(key: u16) -> &'static Site {
    SITES
        .iter()
        .find(|s| s.key == key)
        .expect("internal patch key")
}
fn can(p: &Player) -> Option<u16> {
    (5333..=5340).find(|&id| count(p, id) > 0)
}
fn drain(p: &mut Player, can: u16) {
    remove_items(p, can, 1);
    p.add_item(if can == 5333 { EMPTY_CAN } else { can - 1 }, 1);
}
fn close(a: Position, b: Position) -> bool {
    a.plane == b.plane && chebyshev(&a, &b) <= 3
}
pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    SITES
        .iter()
        .filter(|s| s.kind != Kind::Spirit)
        .map(|s| (s.obj, s.tile))
        .chain(compost::bins())
        .chain(
            BARRELS
                .iter()
                .map(|&(x, y)| (WATER_BARREL, Position { x, y, plane: 0 })),
        )
}
pub(super) fn worker(id: u16) -> bool {
    id == LEPRECHAUN || (id != 0 && SITES.iter().any(|s| s.gardener == id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Seal,
    Fill(u16),
    Scoop(u16),
    Rake,
    Compost(u16),
    Plant(u16),
    Water,
    Cure,
    Harvest,
    Check,
    Clear,
    Pay(u16),
    Store(u16),
    Take(u16),
    Refill,
    Pot,
    Next,
}
#[derive(Debug, Clone, Copy)]
enum Target {
    Bin(u16, Position),
    Plot(u16),
    Npc(u16),
    Barrel(Position),
}
#[derive(Debug, Clone)]
pub(crate) struct Menu {
    target: Target,
    actions: Vec<Action>,
    page: usize,
}
fn slot(id: u16) -> u16 {
    match id {
        5333..=5340 => EMPTY_CAN,
        7409 => 5329,
        _ => id,
    }
}
fn storage_limit(id: u16) -> u32 {
    match id {
        1925 => 31,
        6032 | 6034 => 255,
        _ => 1,
    }
}
fn describe(p: Plot, now: u64) -> String {
    let Some(c) = crop(p.seed) else {
        return if p.stage < 3 {
            "Clear the weeds with a rake.".into()
        } else {
            match p.compost {
                1 => "Composted soil.",
                2 => "Supercomposted soil.",
                _ => "Ready to plant. Bring seeds or a sapling.",
            }
            .into()
        };
    };
    let status = match p.health {
        Health::Dead => "dead".into(),
        Health::Diseased => "diseased".into(),
        _ if p.stage == c.stages => {
            if c.kind.stock() > 0 {
                format!("ripe, {} left", p.remaining)
            } else {
                "fully grown".into()
            }
        }
        _ => format!(
            "stage {}/{}, {} min",
            p.stage,
            c.stages,
            (p.next.saturating_sub(now)).div_ceil(60)
        ),
    };
    let care = if p.protected {
        ", protected"
    } else if p.watered {
        ", watered"
    } else {
        ""
    };
    format!("{} - {status}{care}", c.name)
}
fn patch_options(player: &Player, s: &Site, p: Plot) -> Vec<Action> {
    let mut actions = Vec::new();
    if let Some(c) = crop(p.seed) {
        match p.health {
            Health::Dead => {}
            Health::Diseased => actions.push(Action::Cure),
            _ if p.stage == c.stages => {
                if c.check > 0.0 && !p.checked {
                    actions.push(Action::Check);
                } else if c.produce != 0 && p.remaining > 0 {
                    actions.push(Action::Harvest);
                }
            }
            _ if s.kind.waterable() && !p.watered => actions.push(Action::Water),
            _ => {}
        }
        actions.push(Action::Clear);
    } else if p.stage < 3 {
        actions.push(Action::Rake);
    } else {
        for c in CROPS
            .iter()
            .filter(|c| c.kind == s.kind && count(player, c.seed) > 0)
        {
            actions.push(Action::Plant(c.seed));
        }
        if count(player, 5350) > 0 {
            actions.push(Action::Pot);
        }
    }
    if p.compost == 0
        && p.health == Health::Healthy
        && (p.seed == 0 && p.stage == 3 || crop(p.seed).is_some_and(|c| p.stage < c.stages))
    {
        for bucket in [6032, 6034] {
            if count(player, bucket) > 0 {
                actions.push(Action::Compost(bucket));
            }
        }
    }
    actions
}
fn label(world: &WorldState, p: &Player, a: Action) -> String {
    let name = |id| match world.item_defs.name(id) {
        "Item" => format!("item {id}"),
        known => known.to_string(),
    };
    match a {
        Action::Rake => "Rake weeds".into(),
        Action::Plant(id) => {
            let c = crop(id).unwrap();
            format!("Plant {} x {} (level {})", c.amount(), c.name, c.level)
        }
        Action::Water => "Water crop".into(),
        Action::Cure => "Cure disease".into(),
        Action::Compost(6032) => "Apply compost".into(),
        Action::Compost(_) => "Apply supercompost".into(),
        Action::Harvest => "Harvest".into(),
        Action::Check => "Check health".into(),
        Action::Clear => "Dig up and clear patch".into(),
        Action::Refill => "Refill watering can".into(),
        Action::Pot => "Fill plant pot with soil".into(),
        Action::Store(id) => format!("Store {}", name(id)),
        Action::Take(id) => format!("Take {} ({} stored)", name(id), p.farm.tools[&id]),
        Action::Fill(id) => format!("Add all {}", name(id)),
        Action::Scoop(id) => format!("Collect {}", name(id)),
        Action::Seal => "Close lid".into(),
        Action::Next => "More options".into(),
        Action::Pay(key) => {
            let c = crop(p.farm.plots[&key].seed).unwrap();
            let fee = c
                .fee
                .iter()
                .map(|&(id, n)| format!("{n} {}", name(id)))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "Protect {} ({}, {}): {fee}",
                c.name,
                site(key).tile.x,
                site(key).tile.y
            )
        }
    }
}
fn options(p: &Player, target: Target, npc: u16, time: u64) -> (String, String, Vec<Action>) {
    match target {
        Target::Plot(key) => {
            let plot = p.farm.plots.get(&key).copied().unwrap_or_default();
            (
                format!("{:?} patch", site(key).kind),
                describe(plot, time),
                patch_options(p, site(key), plot),
            )
        }
        Target::Bin(key, _) => compost::menu(p, key, time),
        Target::Barrel(_) => (
            "Water barrel".into(),
            "You can fill a watering can here.".into(),
            vec![Action::Refill],
        ),
        Target::Npc(_) if npc == LEPRECHAUN => {
            let mut actions = Vec::new();
            for &id in TOOLS {
                if p.farm.tools.contains_key(&id) {
                    actions.push(Action::Take(id));
                }
                if count(p, id) > 0 {
                    actions.push(Action::Store(id));
                }
            }
            (
                "Tool leprechaun".into(),
                "Store tools here and collect them at any patch.".into(),
                actions,
            )
        }
        Target::Npc(_) => {
            let mut actions = Vec::new();
            for s in SITES.iter().filter(|s| s.gardener == npc) {
                let Some(plot) = p.farm.plots.get(&s.key) else {
                    continue;
                };
                if !plot.protected
                    && plot.health == Health::Healthy
                    && crop(plot.seed).is_some_and(|c| !c.fee.is_empty() && plot.stage < c.stages)
                {
                    actions.push(Action::Pay(s.key));
                }
            }
            (
                "Gardener".into(),
                if actions.is_empty() {
                    "No crops here need my protection."
                } else {
                    "Which crop should I look after?"
                }
                .into(),
                actions,
            )
        }
    }
}

fn require(p: &Player, id: u16, msg: &'static str) -> Result<(), &'static str> {
    if count(p, id) == 0 {
        Err(msg)
    } else {
        Ok(())
    }
}
struct ResultMessage(&'static str, f64, u16);
// Actions are produced by the server. Rebuild the available actions immediately
// before calling this function so timed changes cannot turn an old option into
// a different action. All costs are validated before items or XP change.
fn work(
    p: &mut Player,
    target: Target,
    a: Action,
    time: u64,
) -> Result<ResultMessage, &'static str> {
    if let Target::Bin(key, _) = target {
        return compost::use_bin(p, key, a, time);
    }
    const FULL: &str = "You need more room in your pack.";
    match a {
        Action::Pay(key) => {
            let c = crop(p.farm.plots[&key].seed).unwrap();
            if !c.fee.iter().all(|&(id, n)| count(p, id) >= n) {
                return Err("You don't have the gardener's payment.");
            }
            for &(id, n) in c.fee {
                remove_items(p, id, n);
            }
            p.farm.plots.get_mut(&key).unwrap().protected = true;
            return Ok(ResultMessage(
                "The gardener will look after your crop.",
                0.0,
                0,
            ));
        }
        Action::Store(id) => {
            let used: u32 = p
                .farm
                .tools
                .iter()
                .filter(|(k, _)| slot(**k) == slot(id))
                .map(|(_, n)| n)
                .sum();
            if used >= storage_limit(id) {
                return Err("The leprechaun has no more room for that tool.");
            }
            remove_items(p, id, 1);
            *p.farm.tools.entry(id).or_default() += 1;
            return Ok(ResultMessage("The leprechaun stores your item.", 0.0, 0));
        }
        Action::Take(id) => {
            if !p.add_item(id, 1) {
                return Err(FULL);
            }
            let stored = p.farm.tools.get_mut(&id).unwrap();
            *stored -= 1;
            if *stored == 0 {
                p.farm.tools.remove(&id);
            }
            return Ok(ResultMessage("You collect your item.", 0.0, 0));
        }
        Action::Refill => {
            let Some(stack) = p
                .inventory
                .iter_mut()
                .find(|s| matches!(s.id, EMPTY_CAN | 5333..=5339))
            else {
                return Err("Bring an empty or partially filled watering can.");
            };
            stack.id = 5340;
            return Ok(ResultMessage("You fill the watering can.", 0.0, 0));
        }
        _ => {}
    }
    let Target::Plot(key) = target else {
        return Err("No patch selected.");
    };
    let kind = site(key).kind;
    let mut plot = p.farm.plots.get(&key).copied().unwrap_or_default();
    let level = p.skills.levels()[FARMING];
    let reply = match a {
        Action::Rake => {
            require(p, RAKE, "You need a rake.")?;
            let n = 3 - plot.stage;
            for _ in 0..n {
                p.add_item(6055, 1);
            }
            plot.stage = 3;
            plot.next = time + 300;
            ResultMessage("You clear the weeds.", f64::from(n) * 4.0, 2273)
        }
        Action::Plant(id) => {
            let c = crop(id).unwrap();
            if level < c.level {
                return Err("Your Farming level is too low for that crop.");
            }
            if count(p, id) < c.amount() {
                return Err("You need more seeds.");
            }
            if kind.sapling() {
                require(p, SPADE, "You need a spade to plant a sapling.")?;
            } else if id != 6059 {
                require(p, DIBBER, "You need a seed dibber.")?;
            }
            if kind == Kind::Spirit
                && (p.spirit_tree.is_some() || p.farm.plots.values().any(|plot| plot.seed == 5375))
            {
                return Err("You already have a spirit tree.");
            }
            remove_items(p, id, c.amount());
            if kind.sapling() {
                p.add_item(5350, 1);
            }
            plot = growth::plant(c, plot.compost, time);
            ResultMessage(
                "You plant your crop.",
                c.plant,
                if kind.sapling() { 830 } else { 2291 },
            )
        }
        Action::Compost(id) => {
            remove_items(p, id, 1);
            p.add_item(1925, 1);
            plot.compost = if id == 6034 { 2 } else { 1 };
            if plot.seed > 0 && matches!(kind, Kind::Herb | Kind::Allotment | Kind::Hops) {
                plot.remaining += plot.compost;
            }
            ResultMessage(
                "You fertilise the soil.",
                if id == 6034 { 26.0 } else { 18.5 },
                2283,
            )
        }
        Action::Water => {
            let can = can(p).ok_or("You need water in your watering can.")?;
            drain(p, can);
            plot.watered = true;
            ResultMessage("You water the patch.", 0.0, 2293)
        }
        Action::Cure => {
            if kind.sapling() || kind.stock() > 0 {
                if p.count_item(5329) + p.count_item(7409) == 0 {
                    return Err("You need secateurs to prune this plant.");
                }
            } else {
                require(p, 6036, "You need a vial of plant cure.")?;
                remove_items(p, 6036, 1);
                p.add_item(229, 1);
            }
            plot.health = Health::Healthy;
            ResultMessage("Your plant is healthy again.", 0.0, 2277)
        }
        Action::Check => {
            plot.checked = true;
            if kind == Kind::Spirit {
                p.spirit_tree = Some((site(key).obj, time));
            }
            ResultMessage(
                "Your plant is in perfect health.",
                crop(plot.seed).unwrap().check,
                0,
            )
        }
        Action::Harvest => {
            let c = crop(plot.seed).unwrap();
            if kind.stock() == 0 {
                require(p, SPADE, "You need a spade to harvest this crop.")?;
            }
            if !p.add_item(c.produce, 1) {
                return Err(FULL);
            }
            growth::pick(&mut plot, c, level, p.count_item(7409) > 0, time);
            let anim = match kind {
                Kind::Flower => 2292,
                Kind::Herb => 2282,
                _ => 830,
            };
            ResultMessage("You harvest some produce.", c.harvest, anim)
        }
        Action::Clear => {
            require(p, SPADE, "You need a spade to clear the patch.")?;
            if kind == Kind::Spirit {
                p.spirit_tree = None;
            }
            plot = growth::clear(time);
            ResultMessage("You clear the patch.", 0.0, 830)
        }
        Action::Pot => {
            require(p, TROWEL, "You need a gardening trowel.")?;
            remove_items(p, 5350, 1);
            p.add_item(5354, 1);
            ResultMessage("You fill the pot with soil.", 0.0, 830)
        }
        _ => return Err("No such option."),
    };
    p.farm.plots.insert(key, plot);
    Ok(reply)
}

fn refresh(p: &mut Player, time: u64) -> bool {
    growth::advance(&mut p.farm, time, || rand::thread_rng().gen_range(0..128));
    let mut changed = false;
    p.farm.seedlings.retain(|&(id, due)| {
        if time < due {
            return true;
        }
        let result = id + if id >= 5400 { 8 } else { 6 };
        if let Some(stack) = p.inventory.iter_mut().find(|s| s.id == id && s.amount > 0) {
            stack.id = result;
            changed = true;
        } else if let Some(i) = p.bank.iter().position(|s| s.id == id && s.amount > 0) {
            // Bank rows can hold seedlings watered at different times. Mature
            // only this one, ignoring zero-quantity bank placeholders.
            if let Some(existing) = p.bank.iter_mut().find(|s| s.id == result) {
                let Some(amount) = existing.amount.checked_add(1) else {
                    return true;
                };
                existing.amount = amount;
            } else {
                if p.bank.len() == packets::BANK_CAPACITY && p.bank[i].amount > 1 {
                    return true; // retry when the player frees a slot
                }
                p.bank.push(ItemStack {
                    id: result,
                    amount: 1,
                });
                if let Some(&tab) = p.bank_settings.assigned.get(&id) {
                    p.bank_settings.assigned.insert(result, tab);
                }
            }
            p.bank[i].amount -= 1;
            if p.bank[i].amount == 0 {
                p.bank.remove(i);
                p.bank_settings.assigned.remove(&id);
            }
            changed = true;
        }
        false
    });
    changed
}
impl WorldState {
    pub(super) fn tick_farming(&mut self) {
        if !self.tick_count.is_multiple_of(100) {
            return;
        }
        let time = now();
        let mut changed = Vec::new();
        for (name, p) in &mut self.players {
            if refresh(p, time) {
                changed.push(name.clone());
            }
        }
        for name in changed {
            self.send_item_panels(&name);
            self.send_bank_panel(&name);
        }
    }
    pub(super) fn farm_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        let p = self.players.get_mut(user).unwrap();
        for (first, second) in [(a, b), (b, a)] {
            if second == 5354 && matches!(first, 5312..=5317 | 5283..=5290) {
                if count(p, TROWEL) == 0 {
                    self.message(user, "You need a gardening trowel.");
                    return true;
                }
                remove_items(p, first, 1);
                remove_items(p, second, 1);
                let dry = if first >= 5312 {
                    5358 + first - 5312
                } else {
                    5480 + first - 5283
                };
                p.add_item(dry, 1);
                self.message(user, "Water the seedling to help it grow.");
                self.send_item_panels(user);
                return true;
            }
            if matches!(first, 5358..=5363 | 5480..=5487) && (5333..=5340).contains(&second) {
                let wet = first + if first >= 5400 { 8 } else { 6 };
                remove_items(p, first, 1);
                drain(p, second);
                p.add_item(wet, 1);
                p.farm.seedlings.push((wet, now() + 300));
                self.message(user, "You water the seedling.");
                self.send_item_panels(user);
                return true;
            }
        }
        false
    }
    pub(super) fn farm_object(&mut self, user: &str, id: u16, tile: Position) -> bool {
        let target = if id == WATER_BARREL && BARRELS.contains(&(tile.x, tile.y)) {
            Target::Barrel(tile)
        } else if compost::bins().any(|entry| entry == (id, tile)) {
            Target::Bin(id, tile)
        } else if let Some(s) = SITES.iter().find(|s| s.tile == tile && s.obj == id) {
            // Mature, health-checked spirit trees are travel points.
            if s.kind == Kind::Spirit
                && self.players[user]
                    .spirit_tree
                    .is_some_and(|(obj, due)| obj == id && due <= now())
            {
                return false;
            }
            Target::Plot(s.key)
        } else {
            return false;
        };
        self.farm_menu(user, target, 0);
        true
    }
    pub(super) fn farm_npc(&mut self, user: &str, index: u16) {
        self.farm_menu(user, Target::Npc(index), 0);
    }
    fn farm_choices(
        &mut self,
        user: &str,
        target: Target,
    ) -> Option<(String, String, Vec<Action>)> {
        let (tile, npc) = match target {
            Target::Plot(key) => (site(key).tile, 0),
            Target::Barrel(pos) | Target::Bin(_, pos) => (pos, 0),
            Target::Npc(index) => {
                let n = self
                    .npcs
                    .iter()
                    .find(|n| n.index == index && n.alive() && worker(n.npc_id))?;
                (n.position, n.npc_id)
            }
        };
        let p = self.players.get_mut(user)?;
        if !close(p.position, tile) || p.tutorial_step.is_some() {
            self.message(user, "You need to move closer to do that.");
            return None;
        }
        let time = now();
        if refresh(p, time) {
            self.send_item_panels(user);
            self.send_bank_panel(user);
        }
        Some(options(&self.players[user], target, npc, time))
    }
    fn farm_menu(&mut self, user: &str, target: Target, page: usize) {
        let Some((name, line, mut actions)) = self.farm_choices(user, target) else {
            return;
        };
        const PAGE: usize = 7;
        let multi = actions.len() > PAGE;
        let offset = if page * PAGE < actions.len() {
            page * PAGE
        } else {
            0
        };
        actions = actions.into_iter().skip(offset).take(PAGE).collect();
        if multi {
            actions.push(Action::Next);
        }
        let mut labels: Vec<_> = actions
            .iter()
            .map(|&a| label(self, &self.players[user], a))
            .collect();
        labels.push("Close".into());
        let npc_index = match target {
            Target::Npc(index) => index,
            _ => 0,
        };
        self.send_to(
            user,
            &packets::encode_dialogue(&DialogueView {
                npc_index,
                name,
                line,
                options: labels,
            }),
        );
        let p = self.players.get_mut(user).unwrap();
        p.dialogue = None;
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.shop_open = None;
        p.pending_travel = None;
        p.pending_farm = Some(Menu {
            target,
            actions,
            page: offset / PAGE,
        });
    }
    pub(super) fn farm_choice(&mut self, user: &str, option: u8) -> bool {
        let Some(menu) = self
            .players
            .get_mut(user)
            .and_then(|p| p.pending_farm.take())
        else {
            return false;
        };
        let action = menu.actions.get(usize::from(option)).copied();
        if action == Some(Action::Next) {
            self.farm_menu(user, menu.target, menu.page + 1);
            return true;
        }
        self.send_to(
            user,
            &packets::encode_dialogue(&DialogueView {
                npc_index: 0,
                name: String::new(),
                line: String::new(),
                options: vec![],
            }),
        );
        let Some(action) = action else {
            return true;
        };
        let Some((_, _, valid)) = self.farm_choices(user, menu.target) else {
            return true;
        };
        if !valid.contains(&action) {
            self.message(
                user,
                "Things have changed. Inspect the patch or tools again.",
            );
            return true;
        }
        let p = self.players.get_mut(user).unwrap();
        match work(p, menu.target, action, now()) {
            Ok(ResultMessage(msg, xp, anim)) => {
                if anim > 0 {
                    self.play_sequence(user, anim);
                }
                if xp > 0.0 {
                    self.award_xp(user, FARMING, xp);
                }
                self.send_item_panels(user);
                self.message(user, msg);
            }
            Err(msg) => self.message(user, msg),
        }
        true
    }
}

impl WorldState {
    /// Check the nearest eligible patch, then apply after magic costs are checked.
    pub(super) fn farming_spell(
        &mut self,
        user: &str,
        fertilise: bool,
        apply: bool,
    ) -> Result<(), &'static str> {
        let p = self.players.get_mut(user).ok_or("You are not logged in.")?;
        growth::advance(&mut p.farm, now(), || rand::thread_rng().gen_range(0..128));
        let s = SITES
            .iter()
            .filter(|s| s.tile.plane == p.position.plane && chebyshev(&s.tile, &p.position) <= 2)
            .filter(|s| {
                p.farm.plots.get(&s.key).is_some_and(|plot| {
                    if fertilise {
                        plot.compost == 0
                            && plot.health == Health::Healthy
                            && ((plot.seed == 0 && plot.stage == 3)
                                || crop(plot.seed).is_some_and(|c| plot.stage < c.stages))
                    } else {
                        plot.health == Health::Diseased
                    }
                })
            })
            .min_by_key(|s| chebyshev(&s.tile, &p.position))
            .ok_or("Stand beside a suitable farming patch.")?;
        if apply {
            let plot = p.farm.plots.get_mut(&s.key).unwrap();
            if fertilise {
                plot.compost = 2;
                if plot.seed > 0 && matches!(s.kind, Kind::Allotment | Kind::Herb | Kind::Hops) {
                    plot.remaining += 2;
                }
            } else {
                plot.health = Health::Healthy;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
