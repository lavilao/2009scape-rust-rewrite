//! Original Jungle Potion state machine, with native menus and curated plants.
use super::*;
use rs2009_protocol::adventures::jungle_potion as q;
#[cfg(test)]
mod tests;
#[derive(Debug, Clone, Copy)]
pub(crate) struct Search {
    herb: usize,
    origin: Position,
    stage: u8,
    due: u64,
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
    p.tutorial_step.is_none()
        && p.current_hp > 0
        && p.position.plane == pos.plane
        && chebyshev(&p.position, &pos) <= range
}
fn pack(p: &Player, id: u16) -> u32 {
    p.inventory
        .iter()
        .filter(|i| i.id == id)
        .fold(0u32, |sum, i| sum.saturating_add(i.amount))
}
impl WorldState {
    fn jungle_menu(&mut self, user: &str, index: u16, node: u8, line: &str, options: &[&str]) {
        let generation = self.npc_generations.get(&index).copied().unwrap_or(0);
        let p = self.players.get_mut(user).unwrap();
        p.jungle_search = None;
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.pending_farm = None;
        p.pending_travel = None;
        p.shop_open = None;
        p.dialogue = Some((index, q::ID, node));
        p.jungle_dialogue_generation = generation;
        self.send_to(
            user,
            &packets::encode_dialogue(&packets::DialogueView {
                npc_index: index,
                name: if node == 120 {
                    "Pothole caverns".into()
                } else {
                    "Trufitus".into()
                },
                line: line.into(),
                options: options.iter().map(|s| s.to_string()).collect(),
            }),
        );
    }
    pub(in crate::world) fn jungle_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !sites(false).any(|s| s == (id, pos)) {
            return false;
        }
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if !near(p, pos, 3) {
            return true;
        }
        let stage = p.stage(q::ID);
        if stage == 0 {
            self.jungle_menu(user,index,0,
                "Greetings Bwana! My people have returned to the jungle. Help me collect special herbs for a potion to commune with the gods, and I will train you in Herblore.",
                &["It sounds like just the challenge for me.","I am very sorry, but I don't have time for that."]);
        } else if (1..=10).contains(&stage) {
            let h = &q::HERBS[usize::from((stage - 1) / 2)];
            let line = if stage == h.requested && pack(p, h.clean) > 0 {
                "That's not fresh. Did you pick it yourself? Bring me a herb you have picked yourself."
            } else if stage == h.requested + 1 && pack(p, h.grimy) > 0 && pack(p, h.clean) == 0 {
                "Sorry, Bwana, that herb is too dirty. Please clean it first."
            } else {
                h.clue
            };
            self.jungle_menu(
                user,
                index,
                stage,
                line,
                &[
                    "Of course! Here is the herb.",
                    "Not yet, sorry, what's the clue again?",
                    "Leave.",
                    "Offer a spare herb already delivered.",
                ],
            );
        } else if stage == 11 {
            self.jungle_menu(user,index,11,"Most excellent Bwana! You have returned all the herbs. I can finish the preparations and divine with the gods. Let me show you some Herblore techniques.",&["Learn from Trufitus.","Not now."]);
        } else if stage == STAGE_COMPLETE {
            self.jungle_menu(user,index,100,"My greatest respect Bwana. The gods are not angry with us. Deliver the good news to Timfraku, in a raised hut nearby.",&["Offer a spare clean jungle herb.","Farewell."]);
        }
        true
    }
    pub(in crate::world) fn jungle_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        let Some(p) = self.players.get(user) else {
            return;
        };
        if p.dialogue != Some((index, q::ID, node)) {
            return;
        }
        let generation = p.jungle_dialogue_generation;
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        if node == 120 {
            let pos = tile(2823, 3120);
            if index == u16::MAX
                && choice == 0
                && near(&self.players[user], pos, 1)
                && self
                    .objects
                    .iter()
                    .any(|o| o.obj_id == 2584 && o.position == pos && o.ready())
            {
                self.jungle_move(user, tile(2830, 9523));
                self.message(
                    user,
                    "You climb down several steep rock faces into the cavern below.",
                );
            }
            return;
        }
        let Some(n) = self.npcs.iter().find(|n| {
            n.index == index && n.alive() && sites(false).any(|s| s == (n.npc_id, n.spawn))
        }) else {
            return;
        };
        if generation != self.npc_generations.get(&index).copied().unwrap_or(0)
            || !near(&self.players[user], n.position, 3)
            || self.players[user].stage(q::ID) != node
        {
            return;
        }
        if choice == 3 && (1..=10).contains(&node) {
            self.jungle_spare(user);
            return;
        }
        if choice == 1 && (1..=10).contains(&node) {
            self.message(user, q::HERBS[usize::from((node - 1) / 2)].clue);
            return;
        }
        if choice != 0 {
            return;
        }
        match node {
            0 => {
                self.players.get_mut(user).unwrap().quests.insert(q::ID, 1);
                self.message(user, q::HERBS[0].clue);
            }
            1..=10 => {
                let h = &q::HERBS[usize::from((node - 1) / 2)];
                if node == h.requested {
                    self.message(
                        user,
                        "Pick the fresh herb yourself before bringing it to Trufitus.",
                    );
                    return;
                }
                if pack(&self.players[user], h.clean) == 0 {
                    self.message(
                        user,
                        if pack(&self.players[user], h.grimy) > 0 {
                            "Please clean the herb first."
                        } else {
                            "Bring the fresh clean herb in your backpack."
                        },
                    );
                    return;
                }
                let p = self.players.get_mut(user).unwrap();
                remove_items(p, h.clean, 1);
                p.quests.insert(q::ID, node + 1);
                self.send_item_panels(user);
                if node == 10 {
                    // Source hand-in enters jpot11 in the same conversation.
                    self.jungle_menu(user,index,11,"Most excellent Bwana! All five herbs are here. I can prepare the potion and commune with the gods. Let me teach you Herblore.",&["Learn from Trufitus.","Not now."]);
                } else {
                    self.message(user, q::HERBS[usize::from(node / 2)].clue);
                }
            }
            11 => {
                let p = self.players.get_mut(user).unwrap();
                p.quests.insert(q::ID, STAGE_COMPLETE);
                p.quest_points = p.quest_points.saturating_add(1);
                self.award_xp(user, packets::skill_id::HERBLORE, 775.0);
                self.diary_event(user, super::super::diary::Event::Quest(q::ID));
                self.message(
                    user,
                    "Quest complete: Jungle Potion. +1 quest point and 775 Herblore XP.",
                );
            }
            100 => {
                self.jungle_spare(user);
                return;
            }
            _ => return,
        }
        self.send_quest_list(user);
    }
    /// Source duplicate-herb exchange, adapted from item-on-NPC to a menu.
    fn jungle_spare(&mut self, user: &str) {
        let Some(id) = q::HERBS
            .iter()
            .filter(|h| self.players[user].stage(q::ID) > h.requested + 1)
            .map(|h| h.clean)
            .find(|&id| pack(&self.players[user], id) > 0)
        else {
            self.message(user, "Bring a spare clean jungle herb in your backpack.");
            return;
        };
        let coins = rand::thread_rng().gen_range(1..5); // Source upper bound is exclusive.
        let p = self.players.get_mut(user).unwrap();
        let before = p.inventory.clone();
        remove_items(p, id, 1);
        if !p.add_item(995, coins) {
            p.inventory = before;
            self.message(user, "Free space for the coins.");
            return;
        }
        self.message(
            user,
            &format!("Many thanks for the herb, Bwana. Trufitus gives you {coins} coins."),
        );
        self.send_item_panels(user);
    }
    fn jungle_move(&mut self, user: &str, pos: Position) {
        let p = self.players.get_mut(user).unwrap();
        p.cancel_route();
        p.skill_action = None;
        p.combat_target = None;
        p.dialogue = None;
        p.position = pos;
        self.send_to(user, &packets::encode_player_pos(pos.x, pos.y, pos.plane));
        self.update_darkness(user);
    }
    pub(in crate::world) fn jungle_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
        if !sites(true).any(|s| s == (id, pos)) {
            return false;
        }
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if !near(p, pos, 1) {
            self.message(user, "Move closer to search here.");
            return true;
        }
        if !self
            .objects
            .iter()
            .any(|o| o.obj_id == id && o.position == pos && o.ready())
        {
            return true;
        }
        if id == 2584 {
            self.jungle_menu(
                user,
                u16::MAX,
                120,
                "You find an entrance into some caves. Would you like to enter?",
                &[
                    "Yes, I'll enter the cave.",
                    "No thanks, I'll give it a miss.",
                ],
            );
        } else if id == 2585 {
            self.jungle_move(user, tile(2823, 3120));
            self.message(user, "You climb the rocks and get back out.");
        } else {
            let herb = q::HERBS.iter().position(|h| h.object.id == id).unwrap();
            let h = &q::HERBS[herb];
            if p.stage(q::ID) < h.requested {
                self.message(user, "You find nothing of significance.");
                return true;
            }
            let stage = p.stage(q::ID);
            let origin = p.position;
            let p = self.players.get_mut(user).unwrap();
            p.cancel_route();
            p.dialogue = None;
            p.skill_action = None;
            p.combat_target = None;
            if h.chance {
                p.jungle_search = Some(Search {
                    herb,
                    origin,
                    stage,
                    due: self.tick_count + q::SEARCH_TICKS,
                });
                self.play_sequence(user, if herb == 0 { 2094 } else { 2097 });
                self.message(user, "You search for a herb...");
            } else {
                self.jungle_found(user, herb);
            }
        }
        true
    }
    /// One roll per queued search; never loops or automatically retries failures.
    pub(in crate::world) fn jungle_tick(&mut self) {
        self.jungle_tick_with(|| rand::thread_rng().gen_range(0..4) == 1);
    }
    fn jungle_tick_with(&mut self, mut success: impl FnMut() -> bool) {
        let due: Vec<_> = self
            .players
            .iter()
            .filter_map(|(u, p)| {
                p.jungle_search
                    .filter(|s| s.due <= self.tick_count)
                    .map(|s| (u.clone(), s))
            })
            .collect();
        for (user, s) in due {
            self.players.get_mut(&user).unwrap().jungle_search = None;
            let p = &self.players[&user];
            let h = &q::HERBS[s.herb];
            let pos = tile(h.object.x, h.object.y);
            if p.position != s.origin
                || p.stage(q::ID) != s.stage
                || !near(p, pos, 1)
                || p.combat_target.is_some()
                || p.skill_action.is_some()
                || p.walk_target.is_some()
                || !self
                    .objects
                    .iter()
                    .any(|o| o.obj_id == h.object.id && o.position == pos && o.ready())
            {
                continue;
            }
            if success() {
                self.jungle_found(&user, s.herb);
            }
        }
    }
    fn jungle_found(&mut self, user: &str, herb: usize) {
        let h = &q::HERBS[herb];
        let pos = tile(h.object.x, h.object.y);
        let Some(i) = self
            .objects
            .iter()
            .position(|o| o.obj_id == h.object.id && o.position == pos && o.ready())
        else {
            return;
        };
        let p = self.players.get_mut(user).unwrap();
        if !p.add_item(h.grimy, 1) {
            self.message(user, "Free a backpack space for the herb.");
            return;
        }
        if p.stage(q::ID) == h.requested {
            p.quests.insert(q::ID, h.requested + 1);
        }
        let o = &mut self.objects[i];
        o.restore_id = Some(h.object.id);
        o.obj_id = h.object.id + 1;
        o.respawn_at = Some(self.tick_count + q::REGROW_TICKS);
        let view = o.view();
        self.broadcast(&packets::encode_object_update(&view));
        self.message(user, "You find a grimy herb.");
        self.send_item_panels(user);
        self.send_quest_list(user);
    }
}
