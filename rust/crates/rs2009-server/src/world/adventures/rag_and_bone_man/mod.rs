//! Eight independent source specimens, personal boiler and owner-only kill loot.
use super::*;
use rs2009_protocol::adventures::rag_and_bone_man as q;
#[cfg(test)]
mod tests;
#[derive(Debug, Clone, Default)]
pub(crate) struct Interaction {
    menu: Option<Menu>,
    drops: Vec<(u16, Position, u64, u32)>,
}
#[derive(Debug, Clone)]
struct Menu {
    origin: Position,
    stage: u8,
    actor: Option<(u16, u16, u64)>,
    boiler: Option<rs2009_db::saves::RagAndBoneMan>,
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
fn started(p: &Player) -> bool {
    active(p) || p.stage(q::ID) == 100
}
fn active(p: &Player) -> bool {
    (1..=3).contains(&p.stage(q::ID))
}
fn boiler_view(r: &rs2009_db::saves::RagAndBoneMan) -> q::View {
    q::View {
        submitted: r.submitted,
        boiler: if r.pot.is_some() {
            if r.remaining > 0 {
                3
            } else if r.ready {
                4
            } else {
                2
            }
        } else if r.logs {
            1
        } else {
            0
        },
        pot: r.pot,
        remaining: r.remaining,
    }
}
impl Player {
    pub(crate) fn migrate_rag_bones(s: &mut rs2009_db::saves::PlayerSave) {
        if !s.rag_and_bone_man.source_stages {
            let complete = s
                .quests
                .iter()
                .any(|&(id, stage)| id == q::ID && stage == 100);
            if !complete {
                s.quests.retain(|&(id, _)| id != q::ID);
            }
            s.rag_and_bone_man = rs2009_db::saves::RagAndBoneMan {
                source_stages: true,
                submitted: if complete { 255 } else { 0 },
                ..Default::default()
            };
            // Preserve all previously earned QP, XP and items, including legacy 1 QP.
        }
        let r = &mut s.rag_and_bone_man;
        if r.pot.is_some_and(|i| i >= 8) {
            r.pot = None;
            r.remaining = 0;
            r.ready = false;
        }
        if r.pot.is_none() {
            r.remaining = 0;
            r.ready = false;
        } else {
            r.logs = true;
            r.remaining = r.remaining.min(23);
            if r.remaining > 0 {
                r.ready = false;
            }
        }
    }
    pub(in crate::world) fn rag_view(&self) -> q::View {
        boiler_view(&self.rag_and_bone_man)
    }
}
impl WorldState {
    pub(in crate::world) fn rag_cleanup(&mut self, user: &str) {
        if let Some(p) = self.players.get_mut(user) {
            p.rag_trial.menu = None;
            if p.dialogue.is_some_and(|(_, id, _)| id == q::ID) {
                p.dialogue = None;
            }
        }
    }
    fn rag_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| p.inventory_count(id) < n) {
            self.message(user, "Bring the required items in your backpack.");
            return false;
        }
        let before = p.inventory.clone();
        for &(id, n) in take {
            remove_items(p, id, n);
        }
        for &(id, n) in give {
            let added = if Player::stackable(id) {
                p.inventory_count(id).checked_add(n).is_some() && p.add_item(id, n)
            } else {
                (0..n).all(|_| p.add_item(id, 1))
            };
            if !added {
                p.inventory = before;
                self.message(user, "Free enough backpack space and try again.");
                return false;
            }
        }
        self.send_item_panels(user);
        true
    }
    fn rag_menu(&mut self, user: &str, index: u16, node: u8, line: &str, options: &[&str]) {
        let actor = self.npcs.iter().find(|n| n.index == index).map(|n| {
            (
                index,
                n.npc_id,
                self.npc_generations.get(&index).copied().unwrap_or(0),
            )
        });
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
        p.rag_trial.menu = Some(Menu {
            origin: p.position,
            stage: p.stage(q::ID),
            actor,
            boiler: if actor.is_none() {
                Some(p.rag_and_bone_man.clone())
            } else {
                None
            },
        });
        self.send_to(
            user,
            &packets::encode_dialogue(&packets::DialogueView {
                npc_index: index,
                name: if actor.is_some() {
                    "Odd Old Man"
                } else {
                    "Pot boiler"
                }
                .into(),
                line: line.into(),
                options: options.iter().map(|s| s.to_string()).collect(),
            }),
        );
    }
    pub(in crate::world) fn rag_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        // Fortunato's normal source shop remains available via the shop action.
        if id != 3670 {
            return false;
        }
        if !self.npcs.iter().any(|n| {
            n.index == index
                && n.npc_id == id
                && n.alive()
                && n.position == pos
                && sites(false).any(|s| s == (id, n.spawn))
        }) {
            return false;
        }
        if !near(&self.players[user], pos, 3) {
            return true;
        }
        self.rag_cleanup(user);
        match self.players[user].stage(q::ID) {
            0=>self.rag_menu(user,index,0,"I need fresh, whole bones from a goblin, bear, big frog, ram, unicorn, monkey, giant rat and giant bat. Put each in a pot of vinegar from Fortunato in Draynor; add logs to my boiler, place the pot, light it and wait.",&["Yes, I will help.","Not now."]),
            1..=3=>self.rag_menu(user,index,1,"Have you brought polished bones? I can take any of the eight you have prepared. Your journal lists what is still needed.",&["Hand over my polished bones.","Remind me how to prepare them.","Leave."]),
            100=>self.message(user,"The Odd Old Man thanks you for the completed collection. The sack mumbles quietly."),
            _=>{}
        }
        true
    }
    pub(in crate::world) fn rag_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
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
        if !near(&self.players[user], pos, 1)
            || !self
                .objects
                .iter()
                .any(|o| o.obj_id == id && o.position == pos && o.ready())
        {
            return true;
        }
        if !started(&self.players[user]) {
            self.message(user, "Speak to the Odd Old Man about his collection first.");
            return true;
        }
        self.rag_cleanup(user);
        let r = &self.players[user].rag_and_bone_man;
        if r.remaining > 0 {
            self.message(user, "The vinegar is boiling. Wait for it to evaporate.");
        } else if r.ready {
            self.rag_menu(
                user,
                u16::MAX,
                4,
                "The vinegar has boiled away. Retrieve the polished bone and empty pot.",
                &["Remove-bone.", "Leave."],
            );
        } else if r.pot.is_some() {
            self.rag_menu(
                user,
                u16::MAX,
                3,
                "The bone in vinegar is sitting over the logs.",
                &["Light with my tinderbox.", "Remove-pot.", "Leave."],
            );
        } else if r.logs {
            self.rag_menu(
                user,
                u16::MAX,
                2,
                "Logs are in the grate. Place a carried bone in vinegar on the boiler.",
                &["Place my bone in vinegar.", "Leave."],
            );
        } else {
            self.rag_menu(
                user,
                u16::MAX,
                5,
                "The grate is empty. Put one set of logs underneath the pot boiler.",
                &["Add logs from my backpack.", "Leave."],
            );
        }
        true
    }
    pub(in crate::world) fn rag_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        if p.dialogue != Some((index, q::ID, node)) {
            return;
        }
        p.dialogue = None;
        let Some(menu) = p.rag_trial.menu.take() else {
            return;
        };
        self.close_dialogue(user);
        let p = &self.players[user];
        if !near(p, menu.origin, 0) || p.stage(q::ID) != menu.stage {
            return;
        }
        if let Some((idx, id, generation)) = menu.actor {
            if idx != index
                || id != 3670
                || self.npc_generations.get(&idx).copied().unwrap_or(0) != generation
                || !self.npcs.iter().any(|n| {
                    n.index == idx
                        && n.npc_id == id
                        && n.alive()
                        && near(p, n.position, 3)
                        && sites(false).any(|s| s == (id, n.spawn))
                })
            {
                return;
            }
        } else if index != u16::MAX
            || !started(p)
            || menu.boiler.as_ref() != Some(&p.rag_and_bone_man)
            || !sites(true).any(|(id, pos)| {
                near(p, pos, 1)
                    && self
                        .objects
                        .iter()
                        .any(|o| o.obj_id == id && o.position == pos && o.ready())
            })
        {
            return;
        }
        match node {
            0 if choice == 0 && menu.actor.is_some() && menu.stage == 0 => {
                let p = self.players.get_mut(user).unwrap();
                p.quests.insert(q::ID, 1);
                p.rag_and_bone_man.source_stages = true;
                self.message(user,"Collect the eight bones in any order. Fortunato sells vinegar in Draynor; general stores sell empty pots and tinderboxes.");
            }
            1 if menu.actor.is_some() && active(p) => {
                if choice == 1 {
                    self.message(user,"Use a jug of vinegar on an empty pot, then a whole bone on the pot of vinegar. Add logs to my boiler, place the pot and light with a tinderbox. Wait, then remove the polished bone and empty pot.");
                }
                if choice != 0 {
                    return;
                }
                for (i, b) in q::BONES.iter().enumerate() {
                    let p = &self.players[user];
                    if p.rag_and_bone_man.submitted & (1 << i) == 0
                        && p.inventory_count(b.clean()) > 0
                        && self.rag_exchange(user, &[(b.clean(), 1)], &[])
                    {
                        self.players
                            .get_mut(user)
                            .unwrap()
                            .rag_and_bone_man
                            .submitted |= 1 << i;
                    }
                }
                if self.players[user].rag_and_bone_man.submitted == 255 {
                    let p = self.players.get_mut(user).unwrap();
                    p.quests.insert(q::ID, 100);
                    p.quest_points = p.quest_points.saturating_add(2);
                    self.award_xp(user, packets::skill_id::COOKING, 500.0);
                    self.award_xp(user, packets::skill_id::PRAYER, 500.0);
                    self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                    self.message(user,"Quest complete: Rag and Bone Man. You gain 2 quest points, 500 Cooking XP and 500 Prayer XP.");
                } else {
                    self.message(user,"The Odd Old Man keeps your polished specimens. Bring him the remaining bones in any order.");
                }
            }
            5 if choice == 0 && menu.actor.is_none() => {
                if let Some(log) = [1511, 1521, 1519, 1517, 1515, 1513]
                    .into_iter()
                    .find(|&id| p.inventory_count(id) > 0)
                {
                    if self.rag_exchange(user, &[(log, 1)], &[]) {
                        self.players.get_mut(user).unwrap().rag_and_bone_man.logs = true;
                    }
                } else {
                    self.message(
                        user,
                        "You need logs, oak, willow, maple, yew or magic logs.",
                    );
                }
            }
            2 if choice == 0 && menu.actor.is_none() => {
                if let Some(i) = q::BONES.iter().position(|b| p.inventory_count(b.wet()) > 0) {
                    if self.rag_exchange(user, &[(q::BONES[i].wet(), 1)], &[]) {
                        self.players.get_mut(user).unwrap().rag_and_bone_man.pot = Some(i as u8);
                    }
                } else {
                    self.message(user, "Bring a bone in vinegar in your backpack.");
                }
            }
            3 if menu.actor.is_none() => {
                if choice == 0 {
                    if p.inventory_count(590) == 0 {
                        self.message(user, "Bring a tinderbox to light the logs.");
                        return;
                    }
                    self.players
                        .get_mut(user)
                        .unwrap()
                        .rag_and_bone_man
                        .remaining = 23;
                    self.message(user, "You light the logs. The vinegar begins boiling.");
                    self.play_sequence(user, 733);
                } else if choice == 1 {
                    let i = p.rag_and_bone_man.pot.unwrap() as usize;
                    if self.rag_exchange(user, &[], &[(q::BONES[i].wet(), 1)]) {
                        self.players.get_mut(user).unwrap().rag_and_bone_man.pot = None;
                    }
                }
            }
            4 if choice == 0 && menu.actor.is_none() => {
                let i = p.rag_and_bone_man.pot.unwrap() as usize;
                if self.rag_exchange(user, &[], &[(q::BONES[i].clean(), 1), (1931, 1)]) {
                    let r = &mut self.players.get_mut(user).unwrap().rag_and_bone_man;
                    r.pot = None;
                    r.logs = false;
                    r.ready = false;
                }
            }
            _ => {}
        }
        self.send_quest_list(user);
    }
    pub(in crate::world) fn rag_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        let pair = |x, y| (a == x && b == y) || (a == y && b == x);
        let vinegar = pair(7810, 1931);
        let recipe = q::BONES.iter().find(|bone| pair(bone.raw, 7811));
        if !vinegar && recipe.is_none() {
            return false;
        }
        if !self
            .players
            .get(user)
            .is_some_and(|p| near(p, p.position, 0))
        {
            return true;
        }
        self.rag_cleanup(user);
        if vinegar {
            self.rag_exchange(user, &[(7810, 1), (1931, 1)], &[(7811, 1), (1935, 1)]);
        } else {
            let bone = recipe.unwrap();
            self.rag_exchange(user, &[(bone.raw, 1), (7811, 1)], &[(bone.wet(), 1)]);
        }
        self.send_quest_list(user);
        true
    }
    /// Called from both direct and poison deaths. Ordinary monster loot is unchanged.
    pub(in crate::world) fn rag_defeat(&mut self, user: &str, id: u16, pos: Position) {
        if !self
            .players
            .get(user)
            .is_some_and(|p| active(p) && near(p, p.position, 0))
        {
            return;
        }
        let Some(b) = q::BONES.iter().find(|b| b.npcs.contains(&id)) else {
            return;
        };
        // Exact pinned RandomFunction.roll(4), including duplicate specimens.
        if rand::thread_rng().gen_range(0..4) != 0 {
            return;
        }
        self.rag_ground(user, b.raw, 1, pos);
    }
    pub(in crate::world) fn rag_ground(
        &mut self,
        user: &str,
        id: u16,
        amount: u32,
        pos: Position,
    ) -> bool {
        let p = self.players.get_mut(user).unwrap();
        let amount = if let Some(row) = p
            .rag_trial
            .drops
            .iter_mut()
            .find(|row| row.0 == id && row.1 == pos)
        {
            let Some(total) = row.3.checked_add(amount) else {
                return false;
            };
            row.3 = total;
            row.2 = self.tick_count + crate::world::GROUND_ITEM_DESPAWN_TICKS;
            total
        } else {
            p.rag_trial.drops.push((
                id,
                pos,
                self.tick_count + crate::world::GROUND_ITEM_DESPAWN_TICKS,
                amount,
            ));
            amount
        };
        self.send_to(
            user,
            &packets::encode_ground_item_spawn(&packets::GroundItemView {
                x: pos.x,
                y: pos.y,
                plane: pos.plane,
                item_id: id,
                amount,
            }),
        );
        true
    }
    pub(in crate::world) fn rag_pickup(
        &mut self,
        user: &str,
        x: u16,
        y: u16,
        id: u16,
    ) -> Option<bool> {
        q::bone_item(id)?;
        let p = self.players.get(user)?;
        let Some(i) = p.rag_trial.drops.iter().position(|&(item, pos, until, _)| {
            item == id && pos.x == x && pos.y == y && until > self.tick_count && near(p, pos, 1)
        }) else {
            return Some(false);
        };
        if !self.rag_exchange(user, &[], &[(id, 1)]) {
            return Some(false);
        }
        let drops = &mut self.players.get_mut(user).unwrap().rag_trial.drops;
        drops[i].3 -= 1;
        let (_, pos, _, amount) = drops[i];
        if amount == 0 {
            drops.remove(i);
            self.send_to(user, &packets::encode_ground_item_remove(x, y, id));
        } else {
            self.send_to(
                user,
                &packets::encode_ground_item_spawn(&packets::GroundItemView {
                    x,
                    y,
                    plane: pos.plane,
                    item_id: id,
                    amount,
                }),
            );
        }
        self.send_quest_list(user);
        Some(true)
    }
    pub(in crate::world) fn rag_item(&mut self, user: &str, slot: u8, action: u8) -> bool {
        let Some(p) = self.players.get(user) else {
            return false;
        };
        let Some(s) = p.inventory.get(slot as usize) else {
            return false;
        };
        if q::bone_item(s.id).is_none() || action != packets::item_action::DROP {
            return false;
        }
        let (id, pos) = (s.id, p.position);
        if !near(p, pos, 0) {
            return true;
        }
        if p.rag_trial
            .drops
            .iter()
            .any(|&(item, at, _, n)| item == id && at == pos && n == u32::MAX)
        {
            self.message(user, "There are too many of these bones on this tile.");
            return true;
        }
        self.rag_cleanup(user);
        if self.rag_exchange(user, &[(id, 1)], &[]) {
            self.rag_ground(user, id, 1, pos);
            self.send_quest_list(user);
        }
        true
    }
    pub(in crate::world) fn rag_tick(&mut self) {
        let users: Vec<_> = self.players.keys().cloned().collect();
        for user in users {
            let p = self.players.get_mut(&user).unwrap();
            let mut expired = Vec::new();
            p.rag_trial.drops.retain(|&(id, pos, until, _)| {
                if until <= self.tick_count {
                    expired.push((id, pos));
                    false
                } else {
                    true
                }
            });
            for (id, pos) in expired {
                self.send_to(&user, &packets::encode_ground_item_remove(pos.x, pos.y, id));
            }
            let r = &mut self.players.get_mut(&user).unwrap().rag_and_bone_man;
            if r.remaining > 0 {
                r.remaining -= 1;
                if r.remaining == 0 {
                    r.ready = true;
                    self.send_quest_list(&user);
                    self.message(
                        &user,
                        "Your bone has finished boiling. Remove it from the pot boiler.",
                    );
                }
            }
        }
    }
}
