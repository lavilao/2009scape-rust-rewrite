//! Source-backed Heroes' Quest. See docs/heroes-quest.md for native adaptations.
use super::*;
use rs2009_protocol::adventures::heroes as q;
mod objects;
mod supplies;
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
pub(in crate::world) fn combat_def(id: u16) -> Option<crate::world::NpcDef> {
    let (name, hp, hit, xp) = match id {
        795 => ("Ice Queen", 104, 10, 104.0),
        6108 => ("Entrana firebird", 5, 1, 5.0),
        792 => ("Grip", 32, 4, 32.0),
        _ => return None,
    };
    Some(crate::world::NpcDef {
        name,
        max_hp: hp,
        max_hit: hit,
        xp,
        retaliates: true,
    })
}
fn carried(p: &Player, id: u16) -> u32 {
    p.inventory
        .iter()
        .filter(|i| i.id == id)
        .map(|i| i.amount)
        .sum()
}
fn active(p: &Player) -> bool {
    (1..=6).contains(&p.stage(q::ID)) && p.tutorial_step.is_none()
}
pub(in crate::world) fn grip_attack_allowed(p: &Player) -> bool {
    active(p)
        && p.heroes.cupboard
        && p.heroes.side_door
        && p.position.x >= 2778
        && (3194..=3200).contains(&p.position.y)
        && p.spell == u8::MAX
        && crate::ranged::weapon(p).is_some()
}
impl WorldState {
    /// Check all inputs before removing any; roll back multi-output trades in full.
    fn heroes_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if let Some(&(id, n)) = take.iter().find(|&&(id, n)| carried(p, id) < n) {
            self.message(
                user,
                &format!("Bring {n} x {} in your inventory.", self.item_defs.name(id)),
            );
            return false;
        }
        let before = p.inventory.clone();
        for &(id, n) in take {
            remove_items(p, id, n);
        }
        for &(id, n) in give {
            let success = if Player::stackable(id) {
                p.add_item(id, n)
            } else {
                (0..n).all(|_| p.add_item(id, 1))
            };
            if !success {
                p.inventory = before;
                self.message(user, "Free space in your inventory and try again.");
                return false;
            }
        }
        self.send_item_panels(user);
        true
    }
    fn heroes_menu(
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
    fn heroes_stage(&mut self, user: &str, stage: u8) {
        self.players
            .get_mut(user)
            .unwrap()
            .quests
            .insert(q::ID, stage);
        self.send_quest_list(user);
    }
    pub(in crate::world) fn heroes_talk(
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
        if p.tutorial_step.is_some()
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 3
        {
            return false;
        }
        // Let unrelated old Shield of Arrav and shop dialogue work until this quest starts.
        let completed_supplies = p.stage(q::ID) == STAGE_COMPLETE && matches!(id, 558 | 800);
        if id != 796 && !active(p) && !completed_supplies {
            return false;
        }
        let stage = p.stage(q::ID);
        let (node,name,line,choices):(u8,&str,&str,&[&str])=match id {
            796 if stage==0 => (0,"Achietties",q::ACHIETTIES.text,&["Apply for guild membership.","Not now."]),
            796 if stage==100 => {self.message(user,"Welcome back, hero. The Heroes' Guild is open to you.");return true;},
            796 => (1,"Achietties",q::ACHIETTIES.text,&["Hand over all three items.","I'll keep looking."]),
            558 => (2,"Gerrant","Mix my blamish slime with harralander potion (unf), then use the oil on an ordinary fishing rod. Bring bait to the lava in Taverley dungeon.",&["Ask for blamish slime.","Trade fishing supplies.","Goodbye."]),
            644 | 189 if stage>=5 => (3,if id==644 {"Straven"} else {"Katrine"},"A stolen candlestick proves your thieving skills. I can replace a lost armband after you've earned it.",&["Exchange candlestick / replace lost armband.","Goodbye."]),
            644 => (4,"Straven","Steal Scarface Pete's candlestick. Say Gherkin to Alfonse at the Shrimp and Parrot. Solo adaptation: also follow Katrine's disguise plan; you must perform both gang roles.",&["Learn the Phoenix plan.","Goodbye."]),
            189 => (5,"Katrine","Steal Pete's candlestick. Tell Grubor Four leaved clover, then ask Trobert about Hartigen's papers and black armour. Solo adaptation: also follow Straven's hidden route.",&["Learn the Black Arm plan.","Goodbye."]),
            789 => (6,"Grubor","What is the password?",&["Rabbit's foot.","Four leaved clover.","Lucky horseshoe.","Black cat."]),
            1884 => (7,"Trobert","Wear a black full helm, black platebody and black platelegs to impersonate Hartigen. Show these papers to Garv, then report to Grip.",&["Volunteer / replace lost papers.","Goodbye."]),
            788 => (8,"Garv","Hartigen the Black Knight? Show me your ID papers and your black full helm, platebody and platelegs.",&["Show papers and disguise.","Goodbye."]),
            792 => (9,"Grip","Hand over Hartigen's papers. Your duties include guarding the treasure; the treasure keys stay in my jacket. Find out what this miscellaneous key opens.",&["Report for duty and ask for a task.","Goodbye."]),
            793 => (10,"Alfonse the waiter","Welcome to the Shrimp and Parrot.",&["Do you sell Gherkins?","Goodbye."]),
            794 => (11,"Charlie the cook","The kitchen wall hides a route through the garden to Pete's old side entrance. You will need a key and a ranged weapon to help from there.",&["Ask about Pete's candlesticks.","Goodbye."]),
            800 => (12,"Lava eel fishing spot","Bait the lava with an oily fishing rod and Fishing 53. Cook the catch with Cooking 53.",&["Bait lava eel.","Leave."]),
            _=>return false,
        };
        self.heroes_menu(user, index, node, name, line, choices);
        true
    }
    pub(in crate::world) fn heroes_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        let Some(n) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return;
        };
        let id = n.npc_id;
        let p = &self.players[user];
        if !sites(false).any(|s| s == (id, n.spawn))
            || p.tutorial_step.is_some()
            || p.position.plane != n.position.plane
            || chebyshev(&p.position, &n.position) > 3
        {
            return;
        }
        let expected = match node {
            0 | 1 => 796,
            2 => 558,
            3 if id == 189 => 189,
            3 | 4 => 644,
            5 => 189,
            6 => 789,
            7 => 1884,
            8 => 788,
            9 => 792,
            10 => 793,
            11 => 794,
            12 => 800,
            _ => return,
        };
        let completed_supplies = p.stage(q::ID) == STAGE_COMPLETE && matches!(node, 2 | 12);
        if id != expected || (node != 0 && !active(p) && !completed_supplies) {
            return;
        }
        if node == 2 && choice == 1 {
            if let Some(shop) = crate::shops::shop_of_npc(id) {
                self.open_shop(user, shop, index);
            }
            return;
        }
        if node == 6 {
            if choice == 1 && p.heroes.black_arm_brief {
                self.players.get_mut(user).unwrap().heroes.grubor = true;
                self.message(user, "Grubor unbars the gang office door.");
            } else {
                self.message(user, "Grubor refuses to open the door.");
            }
            return;
        }
        if choice != 0 {
            return;
        }
        match node {
            0 if p.stage(q::ID) == 0 => {
                if let Err(reason) = p.can_start(&q::QUEST) {
                    self.message(user, &reason);
                    return;
                }
                self.players.get_mut(user).unwrap().heroes.source_stages = true;
                self.heroes_stage(user, 1);
                self.message(user, q::ACHIETTIES.text);
            }
            1 if p.stage(q::ID) == 6 => {
                if self.heroes_exchange(user, q::QUEST.steps[6].take, &[]) {
                    let p = self.players.get_mut(user).unwrap();
                    p.quests.insert(q::ID, STAGE_COMPLETE);
                    p.quest_points += 1;
                    for &(skill, xp) in q::QUEST.xp {
                        self.award_xp(user, skill, xp as f64);
                    }
                    self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                    self.send_quest_list(user);
                    self.message(user,"Quest complete: Heroes' Quest. 1 quest point, 29,700 base XP across twelve skills and access to the Heroes' Guild.");
                }
            }
            1 => self.message(
                user,
                "Earn the master thieves' armband by stealing Pete's candlesticks first.",
            ),
            2 => {
                if !p.owns(1581) {
                    self.heroes_exchange(user, &[], &[(1581, 1)]);
                }
            }
            3 if p.stage(q::ID) == 6 => {
                if !p.owns(1579) {
                    self.heroes_exchange(user, &[], &[(1579, 1)]);
                }
            }
            3 if p.stage(q::ID) == 5 => {
                if self.heroes_exchange(user, &[(1577, 1)], &[(1579, 1)]) {
                    self.heroes_stage(user, 6);
                }
            }
            4 | 5 => {
                let p = self.players.get_mut(user).unwrap();
                if node == 4 {
                    p.heroes.phoenix_brief = true;
                } else {
                    p.heroes.black_arm_brief = true;
                }
                if p.stage(q::ID) < 2 {
                    self.heroes_stage(user, 2);
                }
            }
            7 if p.heroes.grubor && p.heroes.black_arm_brief => {
                if p.heroes.grip_papers || p.owns(1584) {
                    return;
                }
                if self.heroes_exchange(user, &[], &[(1584, 1)])
                    && self.players[user].stage(q::ID) < 3
                {
                    self.heroes_stage(user, 3);
                }
            }
            8 if p.stage(q::ID) >= 3
                && carried(p, 1584) > 0
                && [1165, 1125, 1077]
                    .iter()
                    .all(|id| p.equipment.iter().any(|s| s.id == *id && s.amount > 0)) =>
            {
                self.players.get_mut(user).unwrap().heroes.garv = true;
                if p_stage(self, user) < 4 {
                    self.heroes_stage(user, 4);
                }
                self.message(user, "Garv lets Hartigen into the mansion. Report to Grip.");
            }
            9 if p.heroes.mansion && p.heroes.garv => {
                let papers = p.heroes.grip_papers;
                if !p.owns(1586)
                    && self.heroes_exchange(
                        user,
                        if papers { &[] } else { &[(1584, 1)] },
                        &[(1586, 1)],
                    )
                {
                    self.players.get_mut(user).unwrap().heroes.grip_papers = true;
                }
            }
            10 if p.heroes.phoenix_brief => {
                self.players.get_mut(user).unwrap().heroes.alfonse = true;
                self.message(
                    user,
                    "Alfonse sends you through the kitchen door to Charlie.",
                );
            }
            11 if p.heroes.alfonse => {
                self.players.get_mut(user).unwrap().heroes.charlie = true;
                self.message(
                    user,
                    "Charlie reveals the hidden kitchen wall and locked side entrance.",
                );
            }
            12 => {
                self.heroes_fish(user);
            }
            _ => self.message(
                user,
                "Follow the gang contacts and bring the required disguise or papers first.",
            ),
        }
    }
    pub(in crate::world) fn heroes_can_attack(&mut self, user: &str, index: u16) -> bool {
        let Some(n) = self.npcs.iter().find(|n| n.index == index) else {
            return false;
        };
        let Some(p) = self.players.get(user) else {
            return false;
        };
        let allowed = match n.npc_id {
            795 => (active(p) || p.stage(q::ID) == STAGE_COMPLETE) && p.heroes.rock_mined,
            6108 => active(p) && self.heroes_entrana_allowed(user),
            792 => grip_attack_allowed(p),
            _ => true,
        };
        if !allowed {
            self.message(user,"Complete the Heroes' Quest access steps first. Grip must be lured and attacked with a ranged weapon from the hidden route.");
        }
        allowed
    }
    pub(in crate::world) fn heroes_defeat(&mut self, user: &str, id: u16, pos: Position) -> bool {
        if !matches!(id, 795 | 6108 | 792) {
            return false;
        }
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if !active(p) && !(id == 795 && p.stage(q::ID) == STAGE_COMPLETE) {
            return true;
        }
        let item = match id {
            795 if p.heroes.rock_mined => 1580,
            6108 => 1583,
            792 if p.heroes.cupboard && p.heroes.side_door => {
                self.players.get_mut(user).unwrap().heroes.grip_defeated = true;
                1588
            }
            _ => return true,
        };
        self.spawn_ground_item(item, 1, pos);
        self.message(
            user,
            "Your quest opponent drops an item. Take it from the ground.",
        );
        true
    }
}
fn p_stage(w: &WorldState, user: &str) -> u8 {
    w.players[user].stage(q::ID)
}
#[cfg(test)]
mod tests;
