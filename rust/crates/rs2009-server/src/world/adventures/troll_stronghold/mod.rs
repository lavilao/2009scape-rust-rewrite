//! Original quest flow; scoped source proof and client adaptations in docs/quests.
use super::*;
use rs2009_protocol::adventures::troll_stronghold as q;

pub(in crate::world) fn sites(objects: bool) -> impl Iterator<Item = (u16, Position)> {
    (if objects { q::OBJECTS } else { q::ACTORS })
        .iter()
        .map(|(s, plane)| {
            (
                s.id,
                Position {
                    x: s.x,
                    y: s.y,
                    plane: *plane,
                },
            )
        })
}
fn key(id: u16) -> Option<(u16, u8)> {
    Some(match id {
        1115..=1117 => (3135, 1),
        1126 | 1128 => (3136, 2),
        1127 | 1129 => (3137, 4),
        _ => return None,
    })
}
fn general_room(p: Position) -> bool {
    p.plane == 2 && (2815..=2845).contains(&p.x) && (10065..=10105).contains(&p.y)
}
fn prison(p: Position) -> bool {
    p.plane == 0 && (2820..=2840).contains(&p.x) && (10049..=10090).contains(&p.y)
}
impl WorldState {
    fn troll_stage(&mut self, user: &str, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.quests.insert(q::ID, stage);
        p.troll_stronghold.source_stages = true;
        p.dialogue = None;
        self.send_quest_list(user);
        if let Some(s) = q::QUEST.steps.get(stage as usize) {
            self.message(user, s.text);
        }
    }
    fn troll_menu(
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
    fn troll_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| p.count_item(id) < n) {
            self.message(user, "Bring the required items in your pack.");
            return false;
        }
        let before = p.inventory.clone();
        for &(id, n) in take {
            remove_items(p, id, n);
        }
        for &(id, n) in give {
            for _ in 0..n {
                if !p.add_item(id, 1) {
                    p.inventory = before;
                    self.message(user, "Free space for the quest items and try again.");
                    return false;
                }
            }
        }
        self.send_item_panels(user);
        true
    }
    fn troll_claim_key(&mut self, user: &str, id: u16, bit: u8) {
        let p = &self.players[user];
        if p.owns(id) {
            self.players
                .get_mut(user)
                .unwrap()
                .troll_stronghold
                .keys_due &= !bit;
        } else if p.troll_stronghold.keys_due & bit != 0
            && self.troll_exchange(user, &[], &[(id, 1)])
        {
            self.players
                .get_mut(user)
                .unwrap()
                .troll_stronghold
                .keys_due &= !bit;
            self.message(user, "You recover the troll's key.");
        }
    }
    pub(in crate::world) fn troll_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !sites(false).any(|s| s == (id, pos)) {
            return false;
        }
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        if p.tutorial_step.is_some()
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 3
        {
            return false;
        }
        match id {
            1060 => {
                // Death Plateau retains Denulth until its own quest is complete.
                if p.stage(20) != STAGE_COMPLETE {
                    return false;
                }
                if stage == 0 {
                    self.troll_menu(user,index,0,"Denulth","Trolls ambushed our attack and captured Dunstan's son Godric. Will you rescue him?",&["I'll get Godric back!","I'm sorry, I can't help."]);
                } else {
                    self.message(
                        user,
                        if stage == 11 {
                            "Godric is free! Tell his father Dunstan."
                        } else if stage == 100 {
                            "Godric is safe. The Imperial Guard is in your debt."
                        } else {
                            q::QUEST.steps[stage.min(11) as usize].text
                        },
                    );
                }
            }
            1082 => {
                if stage == 0 {
                    return false;
                }
                if stage == 11 {
                    self.troll_menu(user,index,11,"Dunstan","Godric is safe and sound! Please accept these two family heirlooms as thanks.",&["Accept the two lamps.","I'll return later."]);
                } else if stage < 11 {
                    self.troll_menu(user,index,20,"Dunstan","Please hurry and rescue my son. I can still put spikes on your climbing boots, but spiked boots cannot climb the Trollheim rocks.",&["Make spiked boots (climbing boots and iron bar).","Goodbye."]);
                } else {
                    self.message(user, "Dunstan thanks you for rescuing his son.");
                }
            }
            1125 => {
                if stage == 4 && p.troll_stronghold.dad_surrender {
                    self.troll_menu(
                        user,
                        index,
                        4,
                        "Dad",
                        "Stop! You win. Not hurt Dad.",
                        &["I'll be going now.", "I'm not done yet! Prepare to die!"],
                    );
                } else if stage == 3 || stage == 4 {
                    self.troll_menu(
                        user,
                        index,
                        3,
                        "Dad",
                        "Tiny human brave. Dad squish!",
                        &["Accept Dad's challenge.", "Leave Dad alone."],
                    );
                } else {
                    self.message(user, "No human passes the arena without defeating Dad.");
                }
            }
            1115..=1117 | 1128 | 1129 => {
                let (item, bit) = key(id).unwrap();
                let line = if id < 1120 {
                    "The general carries the prison key. Defeat him to earn it; unclaimed keys can be recovered here."
                } else {
                    "Fight this guard for his cell key, or try pickpocketing with level 30 Thieving."
                };
                self.troll_menu(
                    user,
                    index,
                    30 + (bit.trailing_zeros() as u8),
                    if item == 3135 {
                        "Troll general"
                    } else if item == 3136 {
                        "Twig"
                    } else {
                        "Berry"
                    },
                    line,
                    if item == 3135 {
                        &["Recover my unclaimed key.", "Leave."]
                    } else {
                        &["Recover my unclaimed key.", "Pickpocket.", "Leave."]
                    },
                );
            }
            1113 | 1114 => self.message(
                user,
                if stage >= 11 || stage == 9 && id == 1113 || stage == 10 && id == 1114 {
                    "The prisoner has escaped safely."
                } else {
                    "Unlock this prisoner's cell door with the guard's key."
                },
            ),
            _ => return false,
        }
        true
    }
    pub(in crate::world) fn troll_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        let Some(n) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return;
        };
        let (id, pos) = (n.npc_id, n.position);
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        if p.tutorial_step.is_some()
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 3
            || !sites(false).any(|s| s == (id, n.spawn))
        {
            return;
        }
        match (id, node, choice) {
            (1060, 0, 0) if stage == 0 => {
                if let Err(reason) = p.can_start(&q::QUEST) {
                    self.message(user, &reason);
                    return;
                }
                self.troll_stage(user, 1);
            }
            (1125, 3, 0) if stage == 3 || stage == 4 && !p.troll_stronghold.dad_surrender => {
                let n = self.npcs.iter_mut().find(|n| n.index == index).unwrap();
                n.hp = 120;
                n.target = Some(user.into());
                n.poison_severity = 0;
                n.poison_owner = None;
                self.players
                    .get_mut(user)
                    .unwrap()
                    .troll_stronghold
                    .dad_surrender = false;
                self.troll_stage(user, 4);
                self.attack_npc(user, index);
            }
            (1125, 4, 0 | 1) if stage == 4 && p.troll_stronghold.dad_surrender => {
                self.players
                    .get_mut(user)
                    .unwrap()
                    .troll_stronghold
                    .ruthless = choice == 1;
                self.troll_stage(user, 5);
                if choice == 1 {
                    self.attack_npc(user, index);
                }
            }
            (1082, 11, 0) if stage == 11 => {
                if !self.troll_exchange(user, &[], &[(13227, 1), (13227, 1)]) {
                    return;
                }
                let p = self.players.get_mut(user).unwrap();
                p.quest_points = p.quest_points.saturating_add(1);
                self.troll_stage(user, STAGE_COMPLETE);
                self.diary_event(user, super::super::diary::Event::Quest(q::ID));
                self.message(user,"Quest complete: Troll Stronghold. +1 quest point. Two lamps each grant 10,000 XP in a skill of level 30 or higher.");
            }
            (1082, 20, 0) if (1..=10).contains(&stage) => {
                self.troll_exchange(user, &[(3105, 1), (2351, 1)], &[(3107, 1)]);
            }
            (_, 30..=32, 0) if key(id).is_some() => {
                let (item, bit) = key(id).unwrap();
                if node == 30 + bit.trailing_zeros() as u8 {
                    self.troll_claim_key(user, item, bit);
                }
            }
            (1128 | 1129, 31 | 32, 1) => {
                self.troll_pickpocket(user, index);
            }
            _ => {}
        }
    }
    pub(in crate::world) fn troll_pickpocket(&mut self, user: &str, index: u16) -> bool {
        let Some(n) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return false;
        };
        if !matches!(n.npc_id, 1128 | 1129) || !sites(false).any(|s| s == (n.npc_id, n.spawn)) {
            return false;
        }
        let (id, pos) = (n.npc_id, n.position);
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if p.tutorial_step.is_some()
            || p.current_hp <= 0
            || !(8..=10).contains(&p.stage(q::ID))
            || !prison(p.position)
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 2
        {
            return true;
        }
        if p.stunned_until > self.tick_count || p.combat_target.is_some() {
            return true;
        }
        let level = crate::skills::level_for_xp(p.skills.xp[packets::skill_id::THIEVING]);
        if level < 30 {
            self.message(user, "You need level 30 Thieving to pickpocket this guard.");
            return true;
        }
        let (item, bit) = key(id).unwrap();
        if p.owns(item) {
            return true;
        }
        self.players.get_mut(user).unwrap().stunned_until = self.tick_count + 3;
        self.play_sequence(user, 881);
        let chance = ((f64::from(level) * 50. - 30.) / 30. / 3. * 4.).ceil() as u32;
        if rand::thread_rng().gen_range(0..99) <= chance {
            self.players
                .get_mut(user)
                .unwrap()
                .troll_stronghold
                .keys_due |= bit;
            self.troll_claim_key(user, item, bit);
        } else {
            self.npcs
                .iter_mut()
                .find(|n| n.index == index)
                .unwrap()
                .target = Some(user.into());
            self.message(user, "What you think you doing? The guard attacks!");
        }
        true
    }
    /// Attack and projectile gates share this predicate, including after surrender.
    pub(in crate::world) fn troll_combat_allowed(&self, user: &str, index: u16) -> bool {
        let Some(n) = self.npcs.iter().find(|n| n.index == index) else {
            return true;
        };
        let Some(p) = self.players.get(user) else {
            return false;
        };
        match n.npc_id {
            1125 => {
                p.stage(q::ID) == 4 && !p.troll_stronghold.dad_surrender
                    || p.stage(q::ID) >= 5 && p.troll_stronghold.ruthless
            }
            1115..=1117 if general_room(n.spawn) => p.stage(q::ID) >= 5 && p.position.plane == 2,
            1126..=1129 if prison(n.spawn) => p.stage(q::ID) >= 8 && prison(p.position),
            _ => true,
        }
    }
    pub(in crate::world) fn troll_attack(&mut self, user: &str, index: u16) -> bool {
        let Some(n) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return true;
        };
        if n.npc_id == 1125 && self.players.get(user).is_some_and(|p| p.stage(q::ID) == 3) {
            self.talk_to(user, index);
            return false;
        }
        if !self.troll_combat_allowed(user, index) {
            self.message(
                user,
                "Continue your Troll Stronghold objectives before fighting this troll.",
            );
            return false;
        }
        true
    }
    pub(in crate::world) fn troll_defeat(&mut self, user: &str, id: u16, pos: Position) -> bool {
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        if id == 1125 && stage == 4 {
            self.troll_stage(user, 5);
            return true;
        }
        let Some((item, bit)) = key(id) else {
            return false;
        };
        let eligible = if item == 3135 {
            (5..8).contains(&stage) && general_room(pos)
        } else {
            (8..=10).contains(&stage) && prison(pos)
        };
        if eligible && !p.owns(item) {
            self.players
                .get_mut(user)
                .unwrap()
                .troll_stronghold
                .keys_due |= bit;
            self.troll_claim_key(user, item, bit);
        }
        true
    }
    pub(in crate::world) fn troll_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
        if !sites(true).any(|s| s == (id, pos)) {
            return false;
        }
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        let here = p.position;
        if p.tutorial_step.is_some() || here.plane != pos.plane || chebyshev(&here, &pos) > 1 {
            return true;
        }
        let dest = match id {
            3748 => {
                if crate::skills::level_for_xp(p.skills.xp[packets::skill_id::AGILITY]) < 15
                    || !p.equipment.iter().any(|s| s.id == 3105)
                {
                    self.message(user,"You need level 15 Agility and must wear climbing boots (not spiked boots).");
                    return true;
                }
                Some(tile(
                    pos.x,
                    if here.y < pos.y { pos.y + 1 } else { pos.y - 1 },
                ))
            }
            3782 => {
                if stage == 0 {
                    self.message(user, "Start Troll Stronghold with Denulth first.");
                    return true;
                }
                if stage == 1 {
                    self.troll_stage(user, 3);
                }
                Some(tile(
                    if here.x < pos.x { pos.x + 1 } else { pos.x - 1 },
                    pos.y,
                ))
            }
            3785 => {
                if stage < 5 {
                    self.message(user, "No human passes without defeating Dad!");
                    return true;
                }
                Some(tile(
                    pos.x,
                    if here.y < pos.y { pos.y + 1 } else { pos.y - 1 },
                ))
            }
            3757 | 3759 => {
                if stage < 5 {
                    self.message(user, "Defeat Dad before entering the stronghold route.");
                    return true;
                }
                Some(match (id, pos.y) {
                    (3759, _) => tile(2893, 10074),
                    (_, 3652) => tile(2907, 10035),
                    _ => tile(2907, 10019),
                })
            }
            3758 => Some(if pos.y == 10019 {
                tile(2904, 3643)
            } else {
                tile(2908, 3654)
            }),
            32738 => Some(tile(2893, 3671)),
            18834 => {
                if stage < 5 {
                    return true;
                }
                Some(Position {
                    plane: 2,
                    ..tile(2831, 10071)
                })
            }
            18833 => Some(tile(2831, 10071)),
            3780 => {
                if stage < 8 {
                    if stage != 5 || !self.troll_exchange(user, &[(3135, 1)], &[]) {
                        self.message(
                            user,
                            "The prison door is locked. Defeat a general for its key.",
                        );
                        return true;
                    }
                    self.troll_stage(user, 8);
                }
                Some(tile(
                    2831,
                    if here.y < pos.y { pos.y + 1 } else { pos.y - 1 },
                ))
            }
            3765 | 3767 => {
                let (item, already, other, next) = if id == 3765 {
                    (3136, 9, 10, 9)
                } else {
                    (3137, 10, 9, 10)
                };
                if !(8..=11).contains(&stage) {
                    self.message(user, "Unlock the prison first.");
                    return true;
                }
                if stage == already || stage >= 11 {
                    self.message(user, "This prisoner has already escaped.");
                    return true;
                }
                if p.count_item(item) == 0 {
                    self.message(user, "The cell is locked. Bring the matching cell key.");
                    return true;
                }
                self.troll_stage(user, if stage == other { 11 } else { next });
                self.message(
                    user,
                    if id == 3765 {
                        "Eadgar thanks you and escapes through the secret exit."
                    } else {
                        "Godric thanks you and escapes through the secret exit."
                    },
                );
                None
            }
            3761 => Some(tile(2827, 3646)),
            3762 => {
                if stage < 8 {
                    self.message(user, "The secret door is locked.");
                    return true;
                }
                Some(tile(2824, 10050))
            }
            _ => None,
        };
        if let Some(to) = dest {
            self.teleport_player_plane(user, to.x, to.y, to.plane, "You pass through.");
        }
        true
    }
}
#[cfg(test)]
mod tests;
