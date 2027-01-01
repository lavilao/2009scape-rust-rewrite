//! Pinned independent training attributes and native public action adapters.
use super::*;
use packets::skill_id::*;
use rs2009_protocol::adventures::barbarian_training as q;
pub(in crate::world) mod tables;
#[cfg(test)]
mod tests;
use tables::*;

#[derive(Debug, Clone, Default)]
pub(crate) struct Interaction {
    menu: Option<Context>,
    spirit: Option<(u16, u64)>,
    action: Option<(u64, Context, Work)>,
}
#[derive(Debug, Clone)]
struct Context {
    origin: Position,
    stages: [u8; 7],
    actor: Option<(u16, u16, Position, u64)>,
    object: Option<(u16, Position)>,
}
#[derive(Debug, Clone, Copy)]
enum Work {
    Fish(usize),
    Smith(usize, bool),
    Bow(u16),
    Pyre(usize, u16),
}

pub(in crate::world) fn sites(objects: bool) -> impl Iterator<Item = (u16, Position)> {
    (if objects { q::OBJECTS } else { q::ACTORS })
        .iter()
        .map(|(s, z)| {
            (
                s.id,
                Position {
                    x: s.x,
                    y: s.y,
                    plane: *z,
                },
            )
        })
}
fn near(p: &Player, pos: Position, range: i32) -> bool {
    p.current_hp > 0
        && p.tutorial_step.is_none()
        && p.tears_session.is_none()
        && p.position.plane == pos.plane
        && chebyshev(&p.position, &pos) <= range
}
/// Requirement.kt QuestReq.evaluate recursively admits missing quests using
/// their prerequisites plus 5 soft QP; registered quests require completion.
fn source_quest_requirement(p: &Player, name: &str) -> (bool, u32) {
    let present = adventures::all()
        .find(|a| a.name == name)
        .map(|a| (a.id, u32::from(a.qp)))
        .or_else(|| {
            crate::quests::QUESTS
                .iter()
                .find(|a| a.name == name)
                .map(|a| (a.id, u32::from(a.points)))
        });
    if let Some((id, qp)) = present {
        return (p.stage(id) >= STAGE_COMPLETE, qp);
    }
    let base = |skill, need| crate::skills::level_for_xp(p.skills.xp[skill]) >= need;
    let (met, soft) = match name {
        "Tai Bwo Wannai Trio" => {
            let (met, qp) = source_quest_requirement(p, "Jungle Potion");
            (
                met && base(AGILITY, 15) && base(COOKING, 30) && base(FISHING, 65),
                qp,
            )
        }
        "Jungle Potion" => {
            let (met, qp) = source_quest_requirement(p, "Druidic Ritual");
            (met && base(HERBLORE, 3), qp)
        }
        "Druidic Ritual" => (true, 0),
        _ => (false, 0),
    };
    (met, soft + 5)
}
fn trio(p: &Player) -> bool {
    let (met, soft) = source_quest_requirement(p, "Tai Bwo Wannai Trio");
    // ContentAPI.hasRequirement caps max(softQP, hardQP) at the available
    // repository total. This chain has no QPReq, hence hardQP is zero.
    let available = adventures::all().map(|a| u32::from(a.qp)).sum::<u32>()
        + crate::quests::QUESTS
            .iter()
            .map(|a| u32::from(a.points))
            .sum::<u32>();
    met && u32::from(p.quest_points) >= soft.min(available)
}

impl Player {
    pub(crate) fn migrate_barbarian_training(s: &mut rs2009_db::saves::PlayerSave) {
        if !s.barbarian_training.source_stages {
            s.barbarian_training = rs2009_db::saves::BarbarianTraining {
                source_stages: true,
                ..Default::default()
            };
            // The condensed completion never performed any of the source techniques.
            // Retain earned items/XP; it cannot authorize the new independent unlocks.
            s.quests.retain(|&(id, _)| id != q::ID);
        }
        for stage in &mut s.barbarian_training.stages {
            *stage = (*stage).min(3);
        }
        let stages = s.barbarian_training.stages;
        let stage = if stages.iter().all(|&s| s == 3) {
            100
        } else {
            u8::from(stages.iter().any(|&s| s > 0))
        };
        s.quests.retain(|&(id, _)| id != q::ID);
        if stage > 0 {
            s.quests.push((q::ID, stage));
        }
    }
}
impl WorldState {
    pub(in crate::world) fn barbarian_cleanup(&mut self, user: &str) {
        if let Some(p) = self.players.get_mut(user) {
            p.barbarian_trial.menu = None;
            p.barbarian_trial.action = None;
            if p.dialogue.is_some_and(|(_, id, _)| id == q::ID) {
                p.dialogue = None;
            }
        }
    }
    fn barbarian_context(
        &self,
        user: &str,
        index: Option<u16>,
        object: Option<(u16, Position)>,
    ) -> Context {
        let p = &self.players[user];
        Context {
            origin: p.position,
            stages: p.barbarian_training.stages,
            object,
            actor: index.and_then(|index| {
                self.npcs.iter().find(|n| n.index == index).map(|n| {
                    (
                        index,
                        n.npc_id,
                        n.position,
                        self.npc_generations.get(&index).copied().unwrap_or(0),
                    )
                })
            }),
        }
    }
    fn barbarian_valid(&self, user: &str, c: &Context) -> bool {
        let Some(p) = self.players.get(user) else {
            return false;
        };
        near(p, c.origin, 0)
            && p.barbarian_training.stages == c.stages
            && c.actor.is_none_or(|(index, id, pos, generation)| {
                self.npcs.iter().any(|n| {
                    n.index == index
                        && n.npc_id == id
                        && n.position == pos
                        && n.alive()
                        && near(p, pos, 3)
                }) && self.npc_generations.get(&index).copied().unwrap_or(0) == generation
            })
            && c.object.is_none_or(|(id, pos)| {
                near(p, pos, 1)
                    && self
                        .objects
                        .iter()
                        .any(|o| o.obj_id == id && o.position == pos && o.ready())
            })
    }
    fn barbarian_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        let mut totals = std::collections::BTreeMap::<u16, u32>::new();
        for &(id, n) in take {
            let total = totals.entry(id).or_default();
            let Some(value) = total.checked_add(n) else {
                return false;
            };
            *total = value;
        }
        if totals.iter().any(|(&id, &n)| p.inventory_count(id) < n) {
            self.message(user, "Bring the required items in your backpack.");
            return false;
        }
        // add_item saturates existing stacks. Reject an unrepresentable result
        // before taking materials, including repeated output IDs.
        let mut outputs = std::collections::BTreeMap::<u16, u32>::new();
        for &(id, n) in give {
            let entry = outputs.entry(id).or_default();
            let Some(sum) = entry.checked_add(n) else {
                return false;
            };
            *entry = sum;
        }
        for (&id, &n) in &outputs {
            if Player::stackable(id) {
                let carried = p
                    .inventory
                    .iter()
                    .filter(|s| s.id == id)
                    .try_fold(0u32, |total, s| total.checked_add(s.amount));
                if carried
                    .and_then(|v| v.checked_sub(totals.get(&id).copied().unwrap_or(0)))
                    .and_then(|v| v.checked_add(n))
                    .is_none()
                {
                    self.message(user, "Your backpack cannot hold that item quantity.");
                    return false;
                }
            }
        }
        let before = p.inventory.clone();
        for &(id, n) in take {
            remove_items(p, id, n);
        }
        for &(id, n) in give {
            for _ in 0..n {
                if !p.add_item(id, 1) {
                    p.inventory = before;
                    self.message(user, "Free enough backpack space and try again.");
                    return false;
                }
            }
        }
        self.send_item_panels(user);
        true
    }
    fn barbarian_progress(&mut self, user: &str, tech: usize, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.barbarian_training.stages[tech] = stage;
        let all = p.barbarian_training.stages.iter().all(|&s| s == 3);
        p.quests.insert(q::ID, if all { 100 } else { 1 });
        self.send_quest_list(user);
        if stage == 2 {
            self.message(
                user,
                "You have learned more of barbarian ways. Return to Otto to discuss it.",
            );
        }
    }
    fn barbarian_menu(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        object: Option<(u16, Position)>,
        name: &str,
        line: &str,
        options: &[&str],
    ) {
        let context = self.barbarian_context(
            user,
            if index == u16::MAX { None } else { Some(index) },
            object,
        );
        let p = self.players.get_mut(user).unwrap();
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.pending_farm = None;
        p.pending_travel = None;
        p.shop_open = None;
        p.skill_action = None;
        p.combat_target = None;
        p.cancel_route();
        p.barbarian_trial.action = None;
        p.barbarian_trial.menu = Some(context);
        p.dialogue = Some((index, q::ID, node));
        self.send_to(
            user,
            &packets::encode_dialogue(&packets::DialogueView {
                npc_index: index,
                name: name.into(),
                line: line.into(),
                options: options.iter().map(|s| s.to_string()).collect(),
            }),
        );
    }
    fn barbarian_topics(&mut self, user: &str, index: u16, node: u8) {
        let (line, options): (&str, &[&str]) = match node {
            0 => (
                "Which barbarian skill would you like to discuss?",
                &[
                    "Fishing and mixes",
                    "Spears and hastas",
                    "Firemaking",
                    "Replace my books",
                ],
            ),
            10 => (
                "What would you like to learn or report?",
                &[
                    "Heavy rod fishing",
                    "Barehand fishing",
                    "Potion mixes",
                    "Back",
                ],
            ),
            11 => (
                "What would you like to learn or report?",
                &["Spears", "Hastas", "Back"],
            ),
            _ => (
                "What would you like to learn or report?",
                &["Bow fires", "Pyre ships", "Back"],
            ),
        };
        self.barbarian_menu(user, index, node, None, "Otto Godblessed", line, options);
    }
    pub(in crate::world) fn barbarian_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !q::ACTORS.iter().any(|(s, z)| {
            s.id == id && s.x == pos.x && s.y == pos.y && *z == pos.plane && s.kind == Kind::Talk
        }) {
            return false;
        }
        if !near(&self.players[user], pos, 3) {
            return true;
        }
        match id {
            2725 => self.barbarian_topics(user, index, 0),
            2722 => self.barbarian_menu(
                user,
                index,
                20,
                None,
                "Leaping fishing spot",
                "Cast your heavy rod into the lake.",
                &["Use rod"],
            ),
            312 => self.barbarian_menu(
                user,
                index,
                21,
                None,
                "Fishing spot",
                "Harpoon, or barehand fish if trained and carrying no harpoon.",
                &["Harpoon"],
            ),
            313 => self.barbarian_menu(
                user,
                index,
                22,
                None,
                "Fishing spot",
                "Try to catch a shark.",
                &["Shark"],
            ),
            _ => {}
        }
        true
    }
    fn barbarian_lesson(&mut self, user: &str, tech: usize) {
        let p = &self.players[user];
        let stage = p.barbarian_training.stages[tech];
        if tech == q::SPEAR && !trio(p) {
            self.players
                .get_mut(user)
                .unwrap()
                .barbarian_training
                .spear_rejected = true;
            self.message(
                user,
                "Meet the Tai Bwo Wannai Trio requirement: 15 Agility, 30 Cooking, 65 Fishing, Jungle Potion and 6 quest points while Trio is unavailable.",
            );
            self.send_quest_list(user);
            return;
        }
        let requirement = match tech {
            q::SPEAR => Some(q::FIST),
            q::HASTA => Some(q::SPEAR),
            q::HERBLORE => Some(q::ROD),
            q::PYRE => Some(q::BOW),
            _ => None,
        };
        if requirement.is_some_and(|i| p.barbarian_training.stages[i] != 3) {
            self.message(user, "Report the preceding lesson to Otto first.");
            return;
        }
        if stage == 2 {
            if tech == q::HERBLORE && !self.barbarian_exchange(user, &[(11429, 1)], &[]) {
                return;
            }
            self.barbarian_progress(user, tech, 3);
            self.message(
                user,
                "Otto accepts your demonstration. You may continue to practise this technique.",
            );
        } else if stage == 0 {
            self.barbarian_progress(user, tech, 1);
            if tech == q::SPEAR {
                self.players
                    .get_mut(user)
                    .unwrap()
                    .barbarian_training
                    .spear_rejected = false;
            }
        }
        self.message(user, q::TASKS[tech]);
        self.barbarian_books(user);
    }
    fn barbarian_books(&mut self, user: &str) {
        // Source recovery checks inventory/bank, never turns this into a paid reward.
        let p = &self.players[user];
        let give: Vec<_> = [11340, 11339]
            .into_iter()
            .filter(|&id| (id != 11339 || p.barbarian_training.stages[q::PYRE] > 0) && !p.owns(id))
            .map(|id| (id, 1))
            .collect();
        if !give.is_empty() {
            self.barbarian_exchange(user, &[], &give);
        }
    }
    pub(in crate::world) fn barbarian_reply(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        choice: u8,
    ) {
        let context = {
            let Some(p) = self.players.get_mut(user) else {
                return;
            };
            if p.dialogue.take() != Some((index, q::ID, node)) {
                p.barbarian_trial.menu = None;
                return;
            }
            p.barbarian_trial.menu.take()
        };
        self.close_dialogue(user);
        let Some(c) = context else {
            return;
        };
        if !self.barbarian_valid(user, &c) {
            return;
        }
        match (node, choice) {
            (0, 0..=2) => self.barbarian_topics(user, index, 10 + choice),
            (0, 3) => self.barbarian_books(user),
            (10, 0..=2) => {
                self.barbarian_lesson(user, [q::ROD, q::FIST, q::HERBLORE][choice as usize])
            }
            (11, 0..=1) => self.barbarian_lesson(user, [q::SPEAR, q::HASTA][choice as usize]),
            (12, 0..=1) => self.barbarian_lesson(user, [q::BOW, q::PYRE][choice as usize]),
            (10, 3) | (11, 2) | (12, 2) => self.barbarian_topics(user, index, 0),
            (20, 0) => self.barbarian_start(user, c, Work::Fish(choice as usize)),
            (21, 0) => self.barbarian_start(user, c, Work::Fish(3 + choice as usize)),
            (22, 0) => self.barbarian_start(user, c, Work::Fish(5)),
            (30, 0..=5) => self.barbarian_menu(
                user,
                u16::MAX,
                40 + choice,
                c.object,
                "Barbarian anvil",
                "Forge one weapon using a hammer, one matching bar and logs.",
                &["Spear", "Hasta"],
            ),
            (40..=45, 0..=1) => {
                self.barbarian_start(user, c, Work::Smith((node - 40) as usize, choice == 1))
            }
            (50, 0) => {
                if let Some(i) = LOGS
                    .iter()
                    .position(|l| self.players[user].inventory_count(l.id) > 0)
                {
                    let bones = if self.players[user].inventory_count(11338) > 0 {
                        11338
                    } else {
                        11337
                    };
                    self.barbarian_start(user, c, Work::Pyre(i, bones));
                } else {
                    self.message(user, "Bring logs to construct a pyre ship.");
                }
            }
            (60, 0) => {
                if self.players[user].barbarian_training.stages[q::PYRE] > 0 {
                    self.players
                        .get_mut(user)
                        .unwrap()
                        .barbarian_training
                        .whirlpool_warned = true;
                    self.barbarian_move(
                        user,
                        Position {
                            x: 1763,
                            y: 5365,
                            plane: 1,
                        },
                    );
                } else {
                    let p = self.players.get_mut(user).unwrap();
                    let damage = (f64::from(p.current_hp) * 0.12).ceil() as i32;
                    p.current_hp = p.current_hp.saturating_sub(damage);
                    if p.current_hp == 0 {
                        self.kill_player(user);
                    } else {
                        self.barbarian_move(user, tile(2531, 3446));
                    }
                }
            }
            _ => {}
        }
    }
    pub(in crate::world) fn barbarian_object(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
    ) -> bool {
        if !sites(true).any(|s| s == (id, pos)) {
            return false;
        }
        if self.approach_interaction(
            user,
            pos,
            crate::player::Interaction::Object(pos.x, pos.y),
            None,
        ) {
            return true;
        }
        if !near(&self.players[user], pos, 1) {
            return true;
        }
        match id {
            25268=>{if self.players[user].barbarian_training.stages[q::ROD]>0 && self.players[user].inventory_count(11323)==0{self.barbarian_exchange(user,&[],&[(11323,1)]);}else{self.message(user,"Ask Otto about heavy rod fishing before searching his bed.");}},
            25349=>self.barbarian_menu(user,u16::MAX,30,Some((id,pos)),"Barbarian anvil","Choose a metal; bring the matching logs.",&["Bronze / logs","Iron / oak","Steel / willow","Mithril / maple","Adamant / yew","Rune / magic"]),
            25286=>self.barbarian_menu(user,u16::MAX,50,Some((id,pos)),"Pyre site","Chewed bones lay a spirit to rest. Mangled bones release a hostile spirit. Your first carried log type is used.",&["Construct pyre ship","Leave"]),
            25274=>self.barbarian_menu(user,u16::MAX,60,Some((id,pos)),"Whirlpool","The cavern is dangerous. Without Otto's pyre lesson the currents sweep you downstream and hurt you.",&["Dive in","Leave"]),
            25216=>self.barbarian_move(user,tile(2532,3412)),
            _=>{},
        }
        true
    }
    fn barbarian_move(&mut self, user: &str, to: Position) {
        // Physical swimming/log transport is unaffected by Tele Block.
        self.barbarian_cleanup(user);
        let p = self.players.get_mut(user).unwrap();
        p.position = to;
        p.cancel_route();
        p.skill_action = None;
        p.combat_target = None;
        self.send_to(user, &packets::encode_player_pos(to.x, to.y, to.plane));
        self.update_darkness(user);
    }
    fn barbarian_start(&mut self, user: &str, c: Context, work: Work) {
        if matches!(work, Work::Pyre(..))
            && self.players.iter().any(|(u, p)| {
                u != user
                    && p.barbarian_trial
                        .action
                        .as_ref()
                        .is_some_and(|(_, other, w)| {
                            matches!(w, Work::Pyre(..)) && other.object == c.object
                        })
            })
        {
            self.message(user, "This pyre site is in use currently.");
            return;
        }
        if let Err(message) = self.barbarian_requirements(user, work) {
            self.message(user, message);
            return;
        }
        let delay = match work {
            Work::Pyre(..) => 24,
            Work::Bow(..) => 3,
            _ => 5,
        };
        let p = self.players.get_mut(user).unwrap();
        p.skill_action = None;
        p.combat_target = None;
        p.cancel_route();
        p.barbarian_trial.action = Some((self.tick_count + delay, c, work));
        self.message(user, "You begin practising the barbarian technique.");
    }
    fn barbarian_requirements(&self, user: &str, work: Work) -> Result<(), &'static str> {
        let p = &self.players[user];
        let s = p.barbarian_training.stages;
        match work {
            Work::Fish(i) => {
                let f = FISH[i];
                if i < 3 {
                    if p.inventory_count(11323) == 0 {
                        return Err("Bring a heavy barbarian fishing rod.");
                    }
                    if !BAITS.iter().any(|&id| p.inventory_count(id) > 0) {
                        return Err("Bring fishing bait, feathers, fish offcuts, roe or caviar.");
                    }
                    if p.visible_skill_level(FISHING) < f.fishing
                        || p.visible_skill_level(STRENGTH) < f.strength
                        || p.visible_skill_level(AGILITY) < f.strength
                    {
                        return Err(
                            "Your Fishing, Strength or Agility is too low for that leaping fish.",
                        );
                    }
                } else {
                    let harpoon = p
                        .inventory
                        .iter()
                        .chain(&p.equipment)
                        .any(|i| matches!(i.id, 311 | 10129) && i.amount > 0);
                    if harpoon {
                        if p.visible_skill_level(FISHING) < f.ordinary {
                            return Err("Your Fishing level is too low to harpoon this fish.");
                        }
                    } else {
                        if s[q::FIST] == 0 {
                            return Err("Bring a harpoon or ask Otto about barehand fishing.");
                        }
                        if p.visible_skill_level(FISHING) < f.fishing
                            || p.visible_skill_level(STRENGTH) < f.strength
                        {
                            return Err("Your Fishing or Strength is too low to catch that fish barehanded.");
                        }
                    }
                }
                if p.inventory.len() >= 28 {
                    return Err("Free a backpack space for a fish.");
                }
            }
            Work::Smith(i, hasta) => {
                let r = SMITH[i];
                let tech = if hasta { q::HASTA } else { q::SPEAR };
                if s[tech] == 0 {
                    return Err("Begin the relevant spear or hasta lesson with Otto first.");
                }
                if p.inventory_count(2347) == 0 {
                    return Err("Bring a hammer in your backpack.");
                }
                if p.visible_skill_level(SMITHING) < r.level {
                    return Err("Your Smithing level is too low for this metal.");
                }
                if p.inventory_count(r.bar) == 0 || p.inventory_count(r.log) == 0 {
                    return Err("Bring the matching bar and logs in your backpack.");
                }
            }
            Work::Bow(id) => {
                let Some(l) = BOW_LOGS.iter().find(|l| l.id == id) else {
                    return Err("That log cannot be lit with a bow.");
                };
                if s[q::BOW] == 0 {
                    return Err("Ask Otto to teach you bow firemaking first.");
                }
                if !BOWS.iter().any(|&id| p.inventory_count(id) > 0) {
                    return Err("Bring a strung ordinary bow in your backpack.");
                }
                if p.visible_skill_level(FIREMAKING) < l.level {
                    return Err("Your Firemaking level is too low to light this log with a bow.");
                }
                if p.inventory_count(id) == 0 {
                    return Err("Bring the log in your backpack.");
                }
                if self
                    .objects
                    .iter()
                    .any(|o| o.position == p.position && o.ready())
                {
                    return Err("You cannot light a fire on an occupied tile.");
                }
            }
            Work::Pyre(i, bones) => {
                if s[q::PYRE] == 0 {
                    return Err("Begin pyre ship training with Otto first.");
                }
                if !has_axe(p) {
                    return Err("Bring an axe you can use to carve the ship.");
                }
                if p.inventory_count(590) == 0 && !BOWS.iter().any(|&id| p.inventory_count(id) > 0)
                {
                    return Err("Bring a tinderbox or strung bow.");
                }
                if bones == 11337 && self.free_npc_index().is_none() {
                    return Err("There is no room for a spirit yet. Try again shortly.");
                }
                if p.inventory_count(LOGS[i].id) == 0 || p.inventory_count(bones) == 0 {
                    return Err("Bring logs and chewed or mangled bones in your backpack.");
                }
                if p.barbarian_trial.spirit.is_some_and(|(i, g)| {
                    self.npcs.iter().any(|n| n.index == i && n.alive())
                        && self.npc_generations.get(&i) == Some(&g)
                }) {
                    return Err("Defeat your ferocious barbarian spirit first.");
                }
            }
        }
        Ok(())
    }
    pub(in crate::world) fn barbarian_tick(&mut self) {
        self.barbarian_spirits_tick();
        let due: Vec<_> = self
            .players
            .iter_mut()
            .filter_map(|(u, p)| {
                if p.barbarian_trial
                    .action
                    .as_ref()
                    .is_some_and(|(t, _, _)| *t <= self.tick_count)
                {
                    p.barbarian_trial
                        .action
                        .take()
                        .map(|(_, c, w)| (u.clone(), c, w))
                } else {
                    None
                }
            })
            .collect();
        for (user, c, work) in due {
            if !self.barbarian_valid(&user, &c) {
                continue;
            }
            if let Err(m) = self.barbarian_requirements(&user, work) {
                self.message(&user, m);
                continue;
            }
            match work {
                Work::Fish(i) => {
                    let mode = i;
                    let p = &self.players[&user];
                    let level = p.visible_skill_level(FISHING);
                    let mut selected = None;
                    let candidates = if mode < 3 {
                        0..3
                    } else if mode < 5 {
                        3..5
                    } else {
                        5..6
                    };
                    for candidate in candidates {
                        let f = FISH[candidate];
                        if level < f.ordinary {
                            continue;
                        }
                        if mode < 3
                            && (p.visible_skill_level(STRENGTH) < f.strength
                                || p.visible_skill_level(AGILITY) < f.strength)
                        {
                            continue;
                        }
                        if success(f.low + (f64::from(level) - 1.0) * (f.high - f.low) / 98.0) {
                            selected = Some(candidate);
                            break;
                        }
                    }
                    let bare = mode >= 3 && !has_harpoon(p);
                    let selected = selected.filter(|&i| {
                        !bare
                            || (level >= FISH[i].fishing
                                && p.visible_skill_level(STRENGTH) >= FISH[i].strength)
                    });
                    let Some(i) = selected else {
                        self.players.get_mut(&user).unwrap().barbarian_trial.action =
                            Some((self.tick_count + 5, c, work));
                        continue;
                    };
                    let f = FISH[i];
                    let bare = i >= 3
                        && !self.players[&user]
                            .inventory
                            .iter()
                            .chain(&self.players[&user].equipment)
                            .any(|s| matches!(s.id, 311 | 10129) && s.amount > 0);
                    let take: Vec<_> = if i < 3 {
                        BAITS
                            .iter()
                            .find(|&&id| self.players[&user].inventory_count(id) > 0)
                            .map(|&id| vec![(id, 1)])
                            .unwrap_or_default()
                    } else {
                        vec![]
                    };
                    if !self.barbarian_exchange(&user, &take, &[(f.id, 1)]) {
                        continue;
                    }
                    self.award_xp(&user, FISHING, f.xp);
                    if i < 3 {
                        self.award_xp(&user, STRENGTH, f.extra);
                        self.award_xp(&user, AGILITY, f.extra);
                    } else if bare {
                        self.award_xp(&user, STRENGTH, f.extra);
                    }
                    let tech = if i < 3 {
                        Some(q::ROD)
                    } else if bare {
                        Some(q::FIST)
                    } else {
                        None
                    };
                    if let Some(t) =
                        tech.filter(|&t| self.players[&user].barbarian_training.stages[t] == 1)
                    {
                        self.barbarian_progress(&user, t, 2);
                    }
                    let mut c = c;
                    c.stages = self.players[&user].barbarian_training.stages;
                    self.players.get_mut(&user).unwrap().barbarian_trial.action =
                        Some((self.tick_count + 5, c, work));
                }
                Work::Smith(i, hasta) => {
                    let r = SMITH[i];
                    if !self.barbarian_exchange(
                        &user,
                        &[(r.bar, 1), (r.log, 1)],
                        &[(if hasta { r.hasta } else { r.spear }, 1)],
                    ) {
                        continue;
                    }
                    self.award_xp(&user, SMITHING, r.xp);
                    let tech = if hasta { q::HASTA } else { q::SPEAR };
                    if self.players[&user].barbarian_training.stages[tech] == 1 {
                        self.barbarian_progress(&user, tech, 2);
                    }
                }
                Work::Bow(id) => {
                    let l = BOW_LOGS.iter().find(|l| l.id == id).unwrap();
                    let level =
                        f64::from(self.players[&user].visible_skill_level(FIREMAKING)) + 1.0;
                    let req = f64::from(l.level);
                    let chance = ((level * 50.0 - req * 15.0) / req / 3.0 * 4.0).ceil() / 99.0;
                    if !success(chance) {
                        self.players.get_mut(&user).unwrap().barbarian_trial.action =
                            Some((self.tick_count + 3, c, work));
                        continue;
                    }
                    if !self.barbarian_exchange(&user, &[(id, 1)], &[]) {
                        continue;
                    }
                    let pos = self.players[&user].position;
                    self.objects.push(crate::world::LiveObject {
                        obj_id: crate::world::OBJECT_FIRE,
                        position: pos,
                        respawn_at: None,
                        restore_id: None,
                    });
                    self.fires_started.push((pos, self.tick_count + l.life));
                    self.broadcast(&packets::encode_object_update(&packets::ObjectView {
                        x: pos.x,
                        y: pos.y,
                        plane: pos.plane,
                        obj_id: crate::world::OBJECT_FIRE,
                        depleted: 0,
                    }));
                    self.award_xp(&user, FIREMAKING, l.xp);
                    self.diary_event(&user, crate::world::diary::Event::Fire);
                    if id == 1521 && self.players[&user].barbarian_training.stages[q::BOW] == 1 {
                        self.barbarian_progress(&user, q::BOW, 2);
                    }
                }
                Work::Pyre(i, bones) => {
                    let l = LOGS[i];
                    let give = if bones == 11338 {
                        vec![roll_pyre_reward()]
                    } else {
                        vec![]
                    };
                    if !self.barbarian_exchange(&user, &[(l.id, 1), (bones, 1)], &give) {
                        continue;
                    }
                    self.award_xp(&user, CRAFTING, l.craft);
                    self.award_xp(&user, FIREMAKING, l.fire);
                    if bones == 11338 {
                        let p = self.players.get_mut(&user).unwrap();
                        p.barbarian_training.prayer_bonus =
                            p.barbarian_training.prayer_bonus.saturating_add(l.charges);
                        if p.barbarian_training.stages[q::PYRE] == 1 {
                            self.barbarian_progress(&user, q::PYRE, 2);
                        } else {
                            self.send_quest_list(&user);
                        }
                    } else {
                        self.barbarian_spirit(&user);
                    }
                }
            }
        }
    }
    pub(in crate::world) fn barbarian_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        let p = &self.players[user];
        if !near(p, p.position, 0) {
            return false;
        }
        let pair = |id| a == id || b == id;
        // Standard decanting conserves doses; the lesson additionally permits
        // splitting a four-dose potion into two two-dose potions with a vial.
        if let Some(doses) = DOSES.iter().find(|d| d.contains(&a) && d.contains(&b)) {
            let na = 4 - doses.iter().position(|&id| id == a).unwrap();
            let nb = 4 - doses.iter().position(|&id| id == b).unwrap();
            if na < 4 && nb < 4 {
                let total = na + nb;
                let give = if total >= 4 {
                    vec![
                        (doses[0], 1),
                        (
                            if total == 4 {
                                229
                            } else {
                                doses[4 - (total - 4)]
                            },
                            1,
                        ),
                    ]
                } else {
                    vec![(doses[4 - total], 1), (229, 1)]
                };
                self.barbarian_exchange(user, &[(a, 1), (b, 1)], &give);
                return true;
            }
        }
        if pair(229) {
            let potion = if a == 229 { b } else { a };
            if let Some(doses) = DOSES.iter().find(|d| d[0] == potion) {
                if p.barbarian_training.stages[q::HERBLORE] == 0 {
                    return false;
                }
                self.barbarian_exchange(user, &[(potion, 1), (229, 1)], &[(doses[2], 2)]);
                return true;
            }
        }
        if BOWS.contains(&a) && BOW_LOGS.iter().any(|l| l.id == b)
            || BOWS.contains(&b) && BOW_LOGS.iter().any(|l| l.id == a)
        {
            let id = if BOWS.contains(&a) { b } else { a };
            let c = self.barbarian_context(user, None, None);
            self.barbarian_start(user, c, Work::Bow(id));
            return true;
        }
        if pair(946) && [11328, 11330, 11332].iter().any(|&id| pair(id)) {
            let fish = if a == 946 { b } else { a };
            let caviar = fish == 11332;
            // Source requires room for two products before cutting, even on failure.
            if p.inventory.len() > 26 && !(p.inventory.len() == 27 && p.inventory_count(11334) > 0)
            {
                self.message(user, "Free two backpack spaces before cutting the fish.");
                return true;
            }
            let mut rng = rand::thread_rng();
            let eggs = rng.gen_range(0..100) < 50;
            let offcuts = rng.gen_range(
                0..match fish {
                    11328 => 100,
                    11330 => 85,
                    _ => 70,
                },
            ) < 50;
            let mut give = vec![];
            if eggs {
                give.push((if caviar { 11326 } else { 11324 }, 1));
                if offcuts {
                    give.push((11334, 1));
                }
            }
            if self.barbarian_exchange(user, &[(fish, 1)], &give) && eggs {
                self.award_xp(user, COOKING, if caviar { 15.0 } else { 10.0 });
            }
            return true;
        }
        if pair(11324) || pair(11326) {
            let egg = if pair(11326) { 11326 } else { 11324 };
            let potion = if a == egg { b } else { a };
            if let Some(r) = MIXES.iter().find(|r| r.input == potion) {
                if p.barbarian_training.stages[q::HERBLORE] == 0 {
                    self.message(user, "Begin Otto's potion mix lesson first.");
                    return true;
                }
                if egg == 11324 && !r.roe {
                    self.message(user, "This mix requires caviar.");
                    return true;
                }
                if crate::skills::level_for_xp(p.skills.xp[HERBLORE]) < r.level {
                    self.message(user, "Your Herblore level is too low for that mix.");
                    return true;
                }
                if self.barbarian_exchange(user, &[(potion, 1), (egg, 1)], &[(r.output, 1)]) {
                    self.award_xp(user, HERBLORE, r.xp);
                    if r.output == 11429
                        && self.players[user].barbarian_training.stages[q::HERBLORE] == 1
                    {
                        self.barbarian_progress(user, q::HERBLORE, 2);
                    }
                }
                return true;
            }
        }
        false
    }
    pub(in crate::world) fn barbarian_read(&mut self, user: &str, slot: u8) -> bool {
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if p.inventory
            .get(slot as usize)
            .is_none_or(|s| !matches!(s.id, 11339 | 11340) || s.amount == 0)
        {
            return false;
        }
        for i in 0..7 {
            self.message(
                user,
                &format!(
                    "{}: {}. {}",
                    q::NAMES[i],
                    ["Not started", "Practising", "Return to Otto", "Completed"]
                        [p.barbarian_training.stages[i] as usize],
                    q::TASKS[i]
                ),
            );
        }
        true
    }
}

impl WorldState {
    fn barbarian_spirit(&mut self, user: &str) {
        let Some(index) = self.free_npc_index() else {
            return;
        };
        let pos = self.players[user].position;
        let generation = self.npc_generations.entry(index).or_default();
        *generation = generation.wrapping_add(1);
        let generation = *generation;
        self.npcs.push(crate::world::LiveNpc {
            index,
            npc_id: 752,
            spawn: pos,
            position: pos,
            wander_radius: 0,
            hp: crate::world::npc_def(752).max_hp,
            respawn_at: None,
            wander_cooldown: 0,
            target: Some(user.into()),
            poison_severity: 0,
            poison_ticks: 0,
            poison_owner: None,
        });
        self.players.get_mut(user).unwrap().barbarian_trial.spirit = Some((index, generation));
        self.broadcast(&packets::encode_npc_update(
            &self.npcs.last().unwrap().view(),
        ));
        self.message(user,"The mangled bones release a ferocious barbarian spirit. Your training has not advanced.");
    }
    pub(in crate::world) fn barbarian_can_attack(&self, user: &str, index: u16) -> bool {
        self.npcs.iter().find(|n| n.index == index).is_none_or(|n| {
            n.npc_id != 752
                || self.players.get(user).is_some_and(|p| {
                    p.barbarian_trial.spirit
                        == Some((
                            index,
                            self.npc_generations.get(&index).copied().unwrap_or(0),
                        ))
                })
        })
    }
    pub(in crate::world) fn barbarian_spirits_tick(&mut self) {
        let gone: Vec<_> = self
            .npcs
            .iter()
            .filter(|n| n.npc_id == 752)
            .filter(|n| {
                !n.alive()
                    || !self.players.iter().any(|(_, p)| {
                        p.barbarian_trial.spirit
                            == Some((
                                n.index,
                                self.npc_generations.get(&n.index).copied().unwrap_or(0),
                            ))
                            && near(p, n.position, 15)
                    })
            })
            .map(|n| n.index)
            .collect();
        for index in gone {
            self.npcs.retain(|n| n.index != index);
            *self.npc_generations.entry(index).or_default() += 1;
            self.broadcast(&packets::encode_npc_remove(index));
            for p in self.players.values_mut() {
                if p.barbarian_trial.spirit.is_some_and(|(i, _)| i == index) {
                    p.barbarian_trial.spirit = None;
                }
            }
        }
    }
}

fn has_harpoon(p: &Player) -> bool {
    p.inventory
        .iter()
        .chain(&p.equipment)
        .any(|s| matches!(s.id, 311 | 10129) && s.amount > 0)
}
#[cfg(test)]
thread_local! {static SUCCESS_ROLL: std::cell::Cell<Option<f64>> = const {std::cell::Cell::new(None)};}
#[cfg(test)]
thread_local! {static PYRE_REWARD: std::cell::Cell<Option<(u16,u32)>> = const {std::cell::Cell::new(None)};}
fn roll_pyre_reward() -> (u16, u32) {
    #[cfg(test)]
    if let Some(reward) = PYRE_REWARD.with(|r| r.take()) {
        return reward;
    }
    pyre_reward(&mut rand::thread_rng())
}
fn success(chance: f64) -> bool {
    #[cfg(test)]
    if let Some(roll) = SUCCESS_ROLL.with(|r| r.get()) {
        return roll < chance;
    }
    rand::thread_rng().gen::<f64>() < chance
}
