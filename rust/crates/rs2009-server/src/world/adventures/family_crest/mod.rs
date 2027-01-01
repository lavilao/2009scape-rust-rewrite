//! Family Crest source state machine. Only native transport/geometry is adapted.
use super::*;
use crate::world::LiveNpc;
use rs2009_protocol::adventures::family_crest as q;
use rs2009_protocol::magic::Spell;
pub(in crate::world) mod supplies;
#[derive(Debug, Clone, Default)]
pub(crate) struct Encounter {
    pub npc: Option<u16>,
    pub mask: u8,
    pub levers: u8,
    /// Native room access guard: 0 corridor, 1 north, 2 south, 3 gold chamber.
    pub room: u8,
    pub dialogue_generation: u64,
    pub next_mine: u64,
    next_heal: u64,
    pub smelt_due: Option<u64>,
    pub smelt_ore: u16,
    pub drop: Option<(Position, u64)>,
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
fn near(p: &Player, pos: Position, r: i32) -> bool {
    p.tutorial_step.is_none()
        && p.current_hp > 0
        && p.position.plane == pos.plane
        && chebyshev(&p.position, &pos) <= r
}
pub(in crate::world) fn in_cave(p: Position) -> bool {
    p.plane == 0 && (3079..=3095).contains(&p.x) && (9927..=9944).contains(&p.y)
}
fn witchaven(p: Position) -> bool {
    p.plane == 0 && (2725..=2755).contains(&p.x) && (9680..=9730).contains(&p.y)
}
/// Bits A,S,B respectively. All eight inputs are meaningful source states.
pub(in crate::world) fn door_allowed(id: u16, levers: u8, complete: bool) -> bool {
    let (a, s, b) = (levers & 1 != 0, levers & 2 != 0, levers & 4 != 0);
    match id {
        2431 => !a && (s || b),
        2430 => complete || (a && b && !s),
        2427 => a && !s,
        2429 => a && s,
        _ => false,
    }
}
/// Runs at impact, before HP/XP/poison/familiar assistance. Source checks lethal
/// prevention BEFORE counting this spell, so a lethal fourth element is blocked.
pub(in crate::world) fn checked_damage(
    mask: &mut u8,
    hp: i16,
    spell: Option<Spell>,
    magic: bool,
    damage: u32,
) -> u32 {
    if hp <= 0 {
        return 0;
    }
    if *mask != 15 && (!magic || damage >= hp as u32) {
        return 0;
    }
    let damage = damage.min(hp as u32);
    if damage > 0 {
        let bit = match spell.map(|s| s.name) {
            Some("Wind Blast") => 1,
            Some("Water Blast") => 2,
            Some("Earth Blast") => 4,
            Some("Fire Blast") => 8,
            _ => 0,
        };
        *mask |= bit;
    }
    damage
}
impl WorldState {
    pub(super) fn family_exchange(
        &mut self,
        user: &str,
        take: &[(u16, u32)],
        give: &[(u16, u32)],
    ) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| p.inventory_count(id) < n) {
            self.message(user, "Bring the required unnoted items in your inventory.");
            return false;
        }
        let before = p.inventory.clone();
        for &(id, n) in take {
            remove_items(p, id, n);
        }
        for &(id, n) in give {
            let ok = if Player::stackable(id) {
                p.add_item(id, n)
            } else {
                (0..n).all(|_| p.add_item(id, 1))
            };
            if !ok {
                p.inventory = before;
                self.message(user, "Free a space in your pack and try again.");
                return false;
            }
        }
        self.send_item_panels(user);
        true
    }
    fn family_stage(&mut self, user: &str, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.quests.insert(q::ID, stage);
        p.family_crest.source_stages = true;
        self.send_quest_list(user);
    }
    fn family_menu(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        name: &str,
        line: &str,
        options: &[&str],
    ) {
        let p = self.players.get_mut(user).unwrap();
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.pending_farm = None;
        p.pending_travel = None;
        p.shop_open = None;
        p.dialogue = Some((index, q::ID, node));
        p.crest_trial.dialogue_generation = self.npc_generations.get(&index).copied().unwrap_or(0);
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
    pub(in crate::world) fn family_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !q::ACTORS.iter().any(|(s, _)| s.id == id) {
            return false;
        }
        let Some(n) = self.npcs.iter().find(|n| {
            n.index == index
                && n.npc_id == id
                && n.alive()
                && n.position == pos
                && sites(false).any(|s| s == (id, n.spawn))
        }) else {
            return false;
        };
        let _ = n;
        let p = &self.players[user];
        if !near(p, pos, 3) {
            return true;
        }
        let stage = p.stage(q::ID);
        if stage == 100 {
            if id == 8171 {
                if (775..=778).any(|id| p.owns(id)) {
                    self.message(user, "Thank you for restoring the honour of our family.");
                } else {
                    self.family_menu(
                        user,
                        index,
                        100,
                        "Dimintheis",
                        "The gauntlets have returned to me. Would you like them back?",
                        &["Reclaim my gauntlets.", "Leave."],
                    );
                }
            } else if matches!(id, 666 | 663 | 668) {
                self.family_menu(user,index,101,q::ACTORS.iter().find(|(s,_)|s.id==id).unwrap().0.label,"The first enchantment is free. Changing an enchantment later costs 25,000 coins. Bring your gauntlets in your inventory.",&["Change my gauntlets.","Leave."]);
            } else {
                return false;
            }
            return true;
        }
        match (id,stage) {
   (8171,0)=>self.family_menu(user,index,0,"Dimintheis","My sons Caleb, Avan and Johnathon each have part of my family crest. Will you restore it to me?",&["I will help you.","Not now."]),
   (666,10)=>self.family_menu(user,index,10,"Caleb","I will give you my part if you bring cooked shrimp, salmon, tuna, bass and swordfish for my fish salad.",&["I will collect the five fish.","Leave."]),
   (666,11)=>self.family_menu(user,index,11,"Caleb","Have you brought all five cooked fish?",&["Give the five cooked fish.","Leave."]),
   (540,12)=>self.family_menu(user,index,12,"Gem Trader","Avan Fitzharmon? The man in the yellow cape is searching for perfect gold north of Al Kharid, by the scorpion pit.",&["Thank you. I will find him.","Leave."]),
   (663,13)=>self.family_menu(user,index,13,"Avan","I want a perfect gold ring and necklace, both set with rubies. Boot, a dwarf in the mountains, may know where perfect gold can be found.",&["I will ask Boot.","Leave."]),
   (665,14)=>self.family_menu(user,index,14,"Boot","The finest gold is in the ruins beneath Witchaven. Getting to it is not easy. You need to work the three levers.",&["I will investigate Witchaven.","Leave."]),
   (663,15)=>self.family_menu(user,index,15,"Avan","Have you made my perfect ruby ring and necklace?",&["Give the perfect ring and necklace.","Leave."]),
   (668,16)=>self.family_menu(user,index,16,"Johnathon","The poison... my head will not stop spinning...",&["I should find an antipoison for you.","Leave."]),
   (668,17)=>self.family_menu(user,index,17,"Johnathon","The poison... I can hardly think...",&["Offer one dose of regular antipoison.","Leave."]),
   (668,18)=>self.family_menu(user,index,18,"Johnathon","Thank you! Chronozon took my crest part. His lair is in Edgeville dungeon, past the skeletons. Hit him with Wind, Water, Earth and Fire Blast before he can die.",&["I will recover the crest part.","Leave."]),
   (8171,20)=>self.family_menu(user,index,20,"Dimintheis","Have you put all three crest parts together?",&["Return the assembled family crest.","Leave."]),
   (666,12..=20) if !p.owns(780)&&!p.owns(782)=>self.family_menu(user,index,102,"Caleb","Someone returned your lost crest part to me. Please be more careful.",&["Recover Caleb's crest part.","Leave."]),
   (663,16..=20) if !p.owns(779)&&!p.owns(782)=>self.family_menu(user,index,103,"Avan","I kept the original fragment. Take it now, and do not lose it.",&["Recover Avan's crest part.","Leave."]),
   (540,_)=>return false, // Preserve ordinary gem shop options.
   (8171,_)=>self.message(user,"Caleb lives in Catherby. Restore all three pieces of the family crest."),
   (666,_)=>self.message(user,"Ask the gem trader in Al Kharid where to find my brother Avan."),
   (663,_)=>self.message(user,"Boot knows about perfect gold. My brother Johnathon is upstairs at the Jolly Boar Inn."),
   (665,_)=>self.message(user,"Hello, tall person."),
   (668,_)=>self.message(user,"Chronozon is in Edgeville dungeon. Land all four elemental Blast spells, then recover my crest part."),
   _=>{}
  }
        true
    }
    pub(in crate::world) fn family_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        let p = &self.players[user];
        if p.dialogue != Some((index, q::ID, node)) {
            return;
        }
        let generation = p.crest_trial.dialogue_generation;
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        if index == u16::MAX && node == 110 {
            self.family_furnace_reply(user, choice);
            return;
        }
        if choice != 0 || generation != self.npc_generations.get(&index).copied().unwrap_or(0) {
            return;
        }
        let Some(n) = self.npcs.iter().find(|n| {
            n.index == index && n.alive() && sites(false).any(|s| s == (n.npc_id, n.spawn))
        }) else {
            return;
        };
        let (id, pos) = (n.npc_id, n.position);
        let p = &self.players[user];
        if !near(p, pos, 3) {
            return;
        }
        let stage = p.stage(q::ID);
        if node < 100 && node != stage {
            return;
        }
        match (id, node) {
            (8171, 0) => {
                if let Err(reason) = p.can_start(&q::QUEST) {
                    self.message(user, &reason);
                } else {
                    self.family_stage(user, 10);
                }
            }
            (666, 10) => self.family_stage(user, 11),
            (666, 11) => {
                if self.family_exchange(user, q::FISH, &[(780, 1)]) {
                    self.family_stage(user, 12);
                }
            }
            (540, 12) => self.family_stage(user, 13),
            (663, 13) => self.family_stage(user, 14),
            (665, 14) => self.family_stage(user, 15),
            (663, 15) => {
                if self.family_exchange(user, &[(773, 1), (774, 1)], &[(779, 1)]) {
                    self.family_stage(user, 16);
                }
            }
            (668, 16) => self.family_stage(user, 17),
            (668, 17) => {
                let potion = [2446, 175, 177, 179]
                    .iter()
                    .position(|id| p.count_item(*id) > 0);
                if let Some(i) = potion {
                    let chain = [2446, 175, 177, 179, 229];
                    if self.family_exchange(user, &[(chain[i], 1)], &[(chain[i + 1], 1)]) {
                        self.family_stage(user, 18);
                        self.family_talk(user, id, pos, index);
                    }
                } else {
                    self.message(user, "Bring a regular antipoison potion in your pack.");
                }
            }
            (668, 18) => self.family_stage(user, 19),
            (8171, 20) => {
                if self.family_exchange(user, &[(782, 1)], &[(778, 1)]) {
                    self.family_stage(user, 100);
                    let p = self.players.get_mut(user).unwrap();
                    p.family_crest.gauntlets = 778;
                    p.quest_points = p.quest_points.saturating_add(1);
                    self.diary_event(user, super::super::diary::Event::Quest(q::ID));
                    self.message(user,"Quest complete: Family Crest. You gain one quest point and the family gauntlets.");
                }
            }
            (8171, 100) if stage == 100 => {
                if !(775..=778).any(|id| p.owns(id)) {
                    let kind = if (775..=778).contains(&p.family_crest.gauntlets) {
                        p.family_crest.gauntlets
                    } else {
                        778
                    };
                    self.family_exchange(user, &[], &[(kind, 1)]);
                }
            }
            (_, 101) if stage == 100 => self.family_gauntlets(user, id),
            (666, 102) if (12..=20).contains(&stage) && !p.owns(780) && !p.owns(782) => {
                self.family_exchange(user, &[], &[(780, 1)]);
            }
            (663, 103) if (16..=20).contains(&stage) && !p.owns(779) && !p.owns(782) => {
                self.family_exchange(user, &[], &[(779, 1)]);
            }
            _ => {}
        }
    }
    fn family_gauntlets(&mut self, user: &str, id: u16) {
        let desired = match id {
            666 => 775,
            663 => 776,
            668 => 777,
            _ => return,
        };
        let p = &self.players[user];
        if p.count_item(desired) > 0 {
            self.message(user, "You already have those gauntlets.");
            return;
        }
        let Some(other) = (775..=778).find(|&id| p.inventory_count(id) > 0) else {
            self.message(
                user,
                "Bring the gauntlets in your inventory; withdraw or unequip them first.",
            );
            return;
        };
        let fee = if p.family_crest.gauntlets == 778 {
            0
        } else {
            25000
        };
        let mut take = vec![(other, 1)];
        if fee > 0 {
            take.push((995, fee));
        }
        if self.family_exchange(user, &take, &[(desired, 1)]) {
            self.players.get_mut(user).unwrap().family_crest.gauntlets = desired;
            self.message(user, "The gauntlets take on their new enchantment.");
        }
    }
    pub(in crate::world) fn family_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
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
        self.players.get_mut(user).unwrap().dialogue = None;
        match id {
            61480 => {
                self.players.get_mut(user).unwrap().crest_trial.room = 0;
                self.teleport_player_plane(user, 2733, 9724, 0, "You descend beneath Witchaven.");
            }
            61481 => self.teleport_player_plane(user, 2729, 3288, 0, "You return to Witchaven."),
            61482 => self.teleport_player_plane(
                user,
                3019,
                9850,
                0,
                "You descend into the dwarven mine. Boot is southwest, at 2986,9811.",
            ),
            61483 => self.teleport_player_plane(
                user,
                3019,
                3450,
                0,
                "You climb out of the dwarven mine.",
            ),
            61484 => self.teleport_player_plane(user, 3283, 3502, 1, "You climb the inn stairs."),
            61485 => self.teleport_player_plane(user, 3283, 3502, 0, "You descend the inn stairs."),
            61486 => self.teleport_player_plane(
                user,
                3096,
                9868,
                0,
                "You descend into Edgeville dungeon. Chronozon's lair is northwest at 3086,9936.",
            ),
            61487 => self.teleport_player_plane(user, 3096, 3468, 0, "You climb to Edgeville."),
            2421 | 2423 | 2425 => {
                let required = match id {
                    2425 => 1,
                    2423 => 2,
                    _ => 0,
                };
                let p = self.players.get_mut(user).unwrap();
                if p.crest_trial.room != required {
                    self.message(
                        user,
                        "Use the door to enter this room before reaching its lever.",
                    );
                    return true;
                }
                p.crest_trial.levers ^= 1 << ((id - 2421) / 2);
                let anim = if p.crest_trial.levers & (1 << ((id - 2421) / 2)) != 0 {
                    2139
                } else {
                    2140
                };
                self.play_sequence(user, anim);
                self.message(user, "You pull the lever. You hear a clunk.");
            }
            2427 | 2429 | 2430 | 2431 => {
                let p = &self.players[user];
                let room = p.crest_trial.room;
                let next = match (id, room) {
                    (2431, 0) => 1,
                    (2431, 1) => 0,
                    (2427 | 2429, 0) => 2,
                    (2427 | 2429, 2) => 0,
                    (2430, 0) => 3,
                    (2430, 3) => 0,
                    _ => {
                        self.message(user, "Approach this door from its connecting room.");
                        return true;
                    }
                };
                if door_allowed(id, p.crest_trial.levers, p.stage(q::ID) == 100) {
                    self.players.get_mut(user).unwrap().crest_trial.room = next;
                    let dest = match next {
                        1 => tile(2745, 9714),
                        2 => tile(2744, 9705),
                        3 => tile(2739, 9695),
                        _ => tile(2743, 9709),
                    };
                    self.teleport_player_plane(
                        user,
                        dest.x,
                        dest.y,
                        0,
                        "The door swings open. You pass through.",
                    );
                } else {
                    self.message(user, "The door is locked.");
                }
            }
            2098 | 2099 => self.family_mine(user),
            _ => {}
        }
        true
    }
    /// Private crest loot never enters the global ground-items vector.
    pub(in crate::world) fn family_pickup(
        &mut self,
        user: &str,
        x: u16,
        y: u16,
        item: u16,
    ) -> Option<bool> {
        if item != 781 {
            return None;
        }
        let p = self.players.get(user)?;
        let Some((pos, until)) = p.crest_trial.drop else {
            return Some(false);
        };
        if pos.x != x
            || pos.y != y
            || until <= self.tick_count
            || p.stage(q::ID) != 20
            || !near(p, pos, 1)
            || p.owns(781)
            || p.owns(782)
        {
            return Some(false);
        }
        if !self.family_exchange(user, &[], &[(781, 1)]) {
            return Some(false);
        }
        self.players.get_mut(user).unwrap().crest_trial.drop = None;
        self.send_to(user, &packets::encode_ground_item_remove(x, y, 781));
        Some(true)
    }
    pub(in crate::world) fn family_can_attack(&self, user: &str, index: u16) -> bool {
        self.npcs.iter().find(|n| n.index == index).is_none_or(|n| {
            n.npc_id != 667
                || self.players.get(user).is_some_and(|p| {
                    p.crest_trial.npc == Some(index)
                        && matches!(p.stage(q::ID), 19 | 20)
                        && in_cave(p.position)
                        && p.current_hp > 0
                        && p.tutorial_step.is_none()
                })
        })
    }
    pub(in crate::world) fn family_impact(
        &mut self,
        user: &str,
        index: u16,
        spell: Option<Spell>,
        damage: u32,
        is_magic: bool,
    ) -> u32 {
        let Some(n) = self.npcs.iter().find(|n| n.index == index) else {
            return 0;
        };
        if n.npc_id != 667 {
            return damage;
        }
        if !self.family_can_attack(user, index) {
            return 0;
        }
        let hp = n.hp;
        let p = self.players.get_mut(user).unwrap();
        let old = p.crest_trial.mask;
        let damage = checked_damage(&mut p.crest_trial.mask, hp, spell, is_magic, damage);
        if old != p.crest_trial.mask {
            self.message(user, "Chronozon weakens...");
        }
        damage
    }
    /// Called before the generic drop loop; returns true for667 to suppress generic bones.
    pub(in crate::world) fn family_defeat(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if id != 667 {
            return false;
        }
        let p = &self.players[user];
        if p.crest_trial.npc == Some(index)
            && p.crest_trial.mask == 15
            && in_cave(p.position)
            && matches!(p.stage(q::ID), 19 | 20)
            && self
                .npcs
                .iter()
                .any(|n| n.index == index && n.npc_id == 667 && n.hp <= 0)
        {
            if p.stage(q::ID) == 19 {
                self.family_stage(user, 20);
            }
            self.spawn_ground_item(592, 1, pos);
            if !self.players[user].owns(781) && !self.players[user].owns(782) {
                self.players.get_mut(user).unwrap().crest_trial.drop = Some((
                    pos,
                    self.tick_count + crate::world::GROUND_ITEM_DESPAWN_TICKS,
                ));
                self.send_to(
                    user,
                    &packets::encode_ground_item_spawn(&packets::GroundItemView {
                        x: pos.x,
                        y: pos.y,
                        plane: pos.plane,
                        item_id: 781,
                        amount: 1,
                    }),
                );
            }
            // A repeated death notification must not create another drop.
            self.players.get_mut(user).unwrap().crest_trial.mask = 0;
            self.send_quest_list(user);
        }
        true
    }
    pub(in crate::world) fn family_cleanup(&mut self, user: &str) {
        if let Some(p) = self.players.get_mut(user) {
            p.crest_trial.smelt_due = None;
            if let Some((pos, _)) = p.crest_trial.drop.take() {
                self.send_to(user, &packets::encode_ground_item_remove(pos.x, pos.y, 781));
            }
        }
        self.family_remove_npc(user);
    }
    fn family_remove_npc(&mut self, user: &str) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        p.crest_trial.mask = 0;
        if let Some(index) = p.crest_trial.npc.take() {
            if p.combat_target == Some(index) {
                p.combat_target = None;
            }
            *self.npc_generations.entry(index).or_default() += 1;
            self.npcs.retain(|n| n.index != index);
            self.hexes.remove(&index);
            for seen in self.npc_seen.values_mut() {
                seen.remove(&index);
            }
            self.broadcast(&packets::encode_npc_remove(index));
        }
    }
    pub(in crate::world) fn family_tick(&mut self) {
        let users: Vec<_> = self.players.keys().cloned().collect();
        for user in users {
            self.family_smelt_tick(&user);
            let expired = self.players[&user]
                .crest_trial
                .drop
                .is_some_and(|(_, until)| until <= self.tick_count);
            if expired {
                if let Some((pos, _)) = self.players.get_mut(&user).unwrap().crest_trial.drop.take()
                {
                    self.send_to(
                        &user,
                        &packets::encode_ground_item_remove(pos.x, pos.y, 781),
                    );
                }
            }
            let p = &self.players[&user];
            if !witchaven(p.position) && p.crest_trial.room != 0 {
                self.players.get_mut(&user).unwrap().crest_trial.room = 0;
            }
            let p = &self.players[&user];
            if let Some(index) = p.crest_trial.npc {
                if !in_cave(p.position)
                    || p.current_hp <= 0
                    || !matches!(p.stage(q::ID), 19 | 20)
                    || self
                        .npcs
                        .iter()
                        .find(|n| n.index == index)
                        .is_none_or(|n| !n.alive())
                {
                    if in_cave(p.position) && p.current_hp > 0 {
                        self.family_remove_npc(&user);
                    } else {
                        self.family_cleanup(&user);
                    }
                } else {
                    // Source SkillRestore increments a zero-based counter past100.
                    // Retain its one-HP/101-tick NPC healing so a low-HP demon
                    // can recover while a still-missing Blast would be lethal.
                    if self.tick_count >= self.players[&user].crest_trial.next_heal {
                        let n = self.npcs.iter_mut().find(|n| n.index == index).unwrap();
                        n.hp = (n.hp + 1).min(60);
                        self.players.get_mut(&user).unwrap().crest_trial.next_heal =
                            self.tick_count + 101;
                    }
                    let p = &self.players[&user];
                    let n = self.npcs.iter().find(|n| n.index == index).unwrap();
                    let target = p.position;
                    if chebyshev(&n.position, &target) > 1
                        && self
                            .hexes
                            .get(&index)
                            .is_none_or(|h| h.frozen_until <= self.tick_count)
                    {
                        let map: &dyn crate::movement::TileMap = match &self.terrain {
                            Some(map) => map,
                            None => &crate::movement::OpenWorldMap,
                        };
                        if let Some(next) = crate::movement::approach(map, n.position, target)
                            .and_then(|p| p.first().copied())
                        {
                            let n = self.npcs.iter_mut().find(|n| n.index == index).unwrap();
                            n.position = next;
                            let view = n.view();
                            self.broadcast(&packets::encode_npc_update(&view));
                        }
                    }
                }
            } else if in_cave(p.position)
                && p.current_hp > 0
                && matches!(p.stage(q::ID), 19 | 20)
                && !p.owns(781)
                && !p.owns(782)
                && p.crest_trial.drop.is_none()
            {
                let Some(index) = self.free_npc_index() else {
                    continue;
                };
                let pos = tile(3086, 9936);
                self.npcs.push(LiveNpc {
                    index,
                    npc_id: 667,
                    spawn: pos,
                    position: pos,
                    wander_radius: 0,
                    hp: 60,
                    respawn_at: None,
                    wander_cooldown: 0,
                    target: Some(user.clone()),
                    poison_severity: 0,
                    poison_ticks: 0,
                    poison_owner: None,
                });
                let p = self.players.get_mut(&user).unwrap();
                p.crest_trial.npc = Some(index);
                p.crest_trial.mask = 0;
                p.crest_trial.next_heal = self.tick_count + 101;
                self.broadcast(&packets::encode_npc_update(
                    &self.npcs.last().unwrap().view(),
                ));
            }
        }
    }
}
#[cfg(test)]
mod tests;

#[cfg(test)]
mod inventory_regressions {
    use super::*;
    #[test]
    fn chronozon_source_restore_allows_a_missing_nonlethal_blast_after_low_hp() {
        let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        w.login_player("crestheal", "pw").unwrap();
        let p = w.players.get_mut("crestheal").unwrap();
        p.position = tile(3080, 9936);
        p.quests.insert(q::ID, 19);
        w.family_tick();
        let index = w.players["crestheal"].crest_trial.npc.unwrap();
        w.npcs.iter_mut().find(|n| n.index == index).unwrap().hp = 1;
        w.players.get_mut("crestheal").unwrap().crest_trial.mask = 7;
        w.tick_count = 100;
        w.family_tick();
        assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, 1);
        w.tick_count = 101;
        w.family_tick();
        assert_eq!(w.npcs.iter().find(|n| n.index == index).unwrap().hp, 2);
        let fire = rs2009_protocol::magic::SPELLS
            .iter()
            .find(|s| s.name == "Fire Blast")
            .copied()
            .unwrap();
        let p = w.players.get_mut("crestheal").unwrap();
        assert_eq!(
            checked_damage(&mut p.crest_trial.mask, 2, Some(fire), true, 1),
            1
        );
        assert_eq!(p.crest_trial.mask, 15);
    }

    #[test]
    fn worn_gauntlets_cannot_be_duplicated_by_conversion() {
        let mut w = WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap());
        w.login_player("worncrest", "pw").unwrap();
        let p = w.players.get_mut("worncrest").unwrap();
        p.inventory.clear();
        p.quests.insert(q::ID, 100);
        p.family_crest.gauntlets = 778;
        p.equipment
            .push(rs2009_db::saves::ItemStack { id: 778, amount: 1 });
        w.family_gauntlets("worncrest", 666);
        assert_eq!(w.players["worncrest"].inventory_count(775), 0);
        assert_eq!(w.players["worncrest"].count_item(778), 1);
        w.players
            .get_mut("worncrest")
            .unwrap()
            .add_item(995, 25_000);
        assert!(!w.family_exchange("worncrest", &[(778, 1), (995, 25_000)], &[(776, 1)]));
        assert_eq!(w.players["worncrest"].inventory_count(995), 25_000);
        assert_eq!(w.players["worncrest"].inventory_count(776), 0);
    }
}
