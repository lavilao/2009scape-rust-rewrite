//! Original Nature Spirit. See docs/quests/nature-spirit.md for wire mappings
//! and integration hooks. Only replies revalidated against live actors mutate state.
use super::*;
use rs2009_protocol::adventures::nature_spirit as q;
mod combat;
pub(in crate::world) use combat::combat_def;
mod supplies;
#[cfg(test)]
mod tests;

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
fn near(p: &Player, pos: Position, range: i32) -> bool {
    p.tutorial_step.is_none()
        && p.current_hp > 0
        && p.position.plane == pos.plane
        && chebyshev(&p.position, &pos) <= range
}
fn ghostspeak(p: &Player) -> bool {
    p.equipment.iter().any(|s| s.id == 552 && s.amount > 0)
}
impl Player {
    /// Call from from_save, before constructing runtime fields. Completed native
    /// quests keep their rewards; legacy partial stages reset exactly once.
    pub(crate) fn migrate_nature_spirit(save: &mut rs2009_db::saves::PlayerSave) {
        if save.nature_spirit.source_stages {
            save.nature_spirit.ghasts_killed = save.nature_spirit.ghasts_killed.min(3);
            return;
        }
        let complete = save
            .quests
            .iter()
            .any(|&(id, stage)| id == q::ID && stage == 100);
        if !complete {
            save.quests.retain(|&(id, _)| id != q::ID);
            for container in [&mut save.inventory, &mut save.bank, &mut save.equipment] {
                container
                    .retain(|s| !matches!(s.id, 2957 | 2958 | 2964 | 2966 | 2967 | 2968 | 2969));
            }
        }
        save.nature_spirit = rs2009_db::saves::NatureSpiritState {
            source_stages: true,
            fungus_placed: false,
            card_placed: false,
            ghasts_killed: if complete { 3 } else { 0 },
        };
    }
}
impl WorldState {
    fn nature_spirit_exchange(
        &mut self,
        user: &str,
        take: &[(u16, u32)],
        give: &[(u16, u32)],
    ) -> bool {
        let p = self.players.get_mut(user).unwrap();
        let mut needs = std::collections::HashMap::<u16, u32>::new();
        for &(id, n) in take {
            *needs.entry(id).or_default() += n;
        }
        if needs.iter().any(|(&id, &n)| p.inventory_count(id) < n) {
            self.message(user, "Bring the required items in your inventory.");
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
                    self.message(user, "Free enough inventory space and try again.");
                    return false;
                }
            }
        }
        self.send_item_panels(user);
        true
    }
    fn nature_spirit_stage(&mut self, user: &str, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.quests.insert(q::ID, stage);
        p.nature_spirit.source_stages = true;
        self.send_quest_list(user);
    }
    fn nature_spirit_menu(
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
        p.nature_spirit_dialogue_generation =
            self.npc_generations.get(&index).copied().unwrap_or(0);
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
    /// Dispatch before Priest in Peril's Drezel branch, which otherwise consumes
    /// his completed-quest dialogue. Failed Priest prerequisites fall through.
    pub(in crate::world) fn nature_spirit_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !matches!(id, 7707 | 1050 | 1051 | 1052 | 545 | 458) {
            return false;
        }
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if id == 7707 && p.stage(204) != 100 {
            return false;
        }
        if !self.npcs.iter().any(|n| {
            n.index == index
                && n.npc_id == id
                && n.position == pos
                && n.alive()
                && sites(false).any(|s| s == (id, n.spawn))
        }) {
            return false;
        }
        if !near(p, pos, 3) {
            return true;
        }
        let stage = p.stage(q::ID);
        let (node,name,line,options):(u8,&str,&str,&[&str])=match (id,stage) {
            (7707,0)=>(0,"Drezel","Please look for Filliman Tarlock, a druid in Mort Myre. Ghasts infest the swamp; run from them until you learn how to fight them. Take some food for him.",&["Yes, I will help.","Not now."]),
            (7707,5)=>(5,"Drezel","Please take the food to Filliman. Search for his home in the south of Mort Myre. Are you ready?",&["I will find him.","Not now."]),
            (7707,35)=>(35,"Drezel","You need my blessing to cast Filliman's bloom spell. Prepare for the blessings of Saradomin.",&["Please bless me.","Leave."]),
            (7707,40)=>(40,"Drezel","You are blessed. Now I look at you, there seems to be something of the faith about you. Good luck!",&["Thank you.","Leave."]),
            (1050,10)=>(10,"Filliman Tarlock","A shifting apparition appears. You will need to wear a ghostspeak amulet to understand it.",&["Hello?","Leave."]),
            (1050,15)=>(15,"Filliman Tarlock","OooOOoOOo... A ghostspeak amulet will let you speak to this apparition.",&["Speak through the amulet.","Leave."]),
            (1050,20)=>(20,"Filliman Tarlock","I am not dead! Nothing you say reflects the truth. Can you show me proof?",&["Show the mirror.","Leave."]),
            (1050,25)=>(25,"Filliman Tarlock","I cast no reflection. It must be a sign! I need my journal. I remember something about a knot.",&["Give him the journal.","Leave."]),
            (1050,30)=>(30,"Filliman Tarlock","My journal describes becoming a nature spirit: something from nature, something with faith, and something of the spirit-to-become freely given. Will you help?",&["I will help.","Leave."]),
            (1050,35|40)=>(stage,"Filliman Tarlock","Ask Drezel at the temple to bless you, then cast my bloom spell near a rotting swamp plant. Bring back something from nature.",&["I understand.","Leave.","Replace a lost bloom spell."]),
            (1050,45)=>(45,"Filliman Tarlock","Have you found something from nature? The bloom spell should coax life from the rotting logs.",&["Show a Mort Myre fungus.","Leave.","Replace a lost bloom spell."]),
            (1050,50)=>(50,"Filliman Tarlock","Arrange the components on the stones. Something with faith stands south of the spirit-to-become. Are you ready for me to cast the spell?",&["Cast the ritual.","Leave.","Replace a lost bloom spell."]),
            (1050,55)=>(55,"Filliman Tarlock","Everything is in place! Enter my grotto and search the altar for the final transformation.",&["I will enter the grotto.","Leave."]),
            (1051,60)=>(60,"Nature Spirit","The transformation is complete. In return for your help I will show you how to defeat ghasts. First bring a silver sickle for me to bless.",&["What is a silver sickle?","Leave."]),
            (1051,65)=>(65,"Nature Spirit","Have you brought a silver sickle? Cast silver at a furnace using a sickle mould. Dommik in Al Kharid sells the mould.",&["Bless the silver sickle in my pack.","Leave."]),
            (1051,70)=>(70,"Nature Spirit","Make the swamp bloom with your blessed sickle. Gather the harvest into a druid pouch, then use its power to reveal and slay three ghasts.",&["Take the empty druid pouch.","Leave."]),
            (1051,75)=>(75,"Nature Spirit","Have you defeated three ghasts? Fill the pouch with three fungi, three stems or three pears, then use a charge on a ghast. Lost sickles can be replaced and dipped in my altar.",&["Report my three ghast kills.","Leave.","Replace a lost empty pouch."]),
            (1051,100)=>(100,"Nature Spirit","Welcome to my grotto, friend. Dip a replacement silver sickle in the altar's waters. May you continue releasing the ghasts.",&["Thank you.","Leave.","Replace a lost empty pouch."]),
            (1052,_)=>(190,"Ghast","The ghast is untouchable until revealed by a charged druid pouch.",&["Use one druid pouch charge.","Leave."]),
            (458,_)=>(192,"Father Urhney","Lost your ghostspeak amulet? I can replace it if you have finished helping the restless ghost. Check your bank first!",&["Replace my lost amulet.","Leave."]),
            (545,_)=>(191,"Dommik","A sickle mould costs 10 coins. Use it with a silver bar at a furnace to cast a silver sickle (18 Crafting).",&["Buy a sickle mould (10 coins).","Leave.","Browse your crafting shop."]),
            _=>{self.message(user,"Follow your Nature Spirit journal for the next step.");return true;}
        };
        if id == 1050 && (20..=55).contains(&stage) && !ghostspeak(p) {
            self.message(
                user,
                "You hear only ghostly sounds. Wear your ghostspeak amulet.",
            );
            return true;
        }
        self.nature_spirit_menu(user, index, node, name, line, options);
        true
    }
    pub(in crate::world) fn nature_spirit_reply(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        choice: u8,
    ) {
        let Some(p) = self.players.get(user) else {
            return;
        };
        if p.dialogue != Some((index, q::ID, node)) {
            return;
        }
        let generation = p.nature_spirit_dialogue_generation;
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        if index == u16::MAX {
            self.nature_spirit_object_reply(user, node, choice);
            return;
        }
        if generation != self.npc_generations.get(&index).copied().unwrap_or(0) {
            return;
        }
        let Some(n) = self.npcs.iter().find(|n| {
            n.index == index && n.alive() && sites(false).any(|s| s == (n.npc_id, n.spawn))
        }) else {
            return;
        };
        let (id, pos) = (n.npc_id, n.position);
        let p = &self.players[user];
        if !near(p, pos, 3) || node < 100 && p.stage(q::ID) != node {
            return;
        }
        if id == 1050 && (15..=55).contains(&node) && !ghostspeak(p) {
            self.message(user, "Wear your ghostspeak amulet first.");
            return;
        }
        if choice == 2 && id == 545 && node == 191 {
            if let Some(shop) = crate::shops::shop_of_npc(545) {
                self.open_shop(user, shop, index);
            }
            return;
        }
        if choice == 2 {
            if id == 1050 && matches!(node, 35 | 40 | 45 | 50) && !p.owns(2968) {
                self.nature_spirit_exchange(user, &[], &[(2968, 1)]);
            } else if id == 1051
                && matches!(node, 75 | 100)
                && p.stage(q::ID) == node
                && !p.owns(2957)
                && !p.owns(2958)
            {
                self.nature_spirit_exchange(user, &[], &[(2957, 1)]);
            }
            return;
        }
        if choice != 0 {
            return;
        }
        match (id, node) {
            (7707, 0) => {
                if let Err(reason) = p.can_start(&q::QUEST) {
                    self.message(user, &reason);
                    return;
                }
                if self.nature_spirit_exchange(user, &[], &[(2327, 3), (2323, 3)]) {
                    self.nature_spirit_stage(user, 5);
                    self.message(user,"Drezel gives you three meat pies and three apple pies. Speak again to accept the search.");
                }
            }
            (7707, 5) => self.nature_spirit_stage(user, 10),
            (7707, 35) => {
                self.play_sequence(user, 645);
                self.nature_spirit_stage(user, 40);
            }
            (7707, 40) => self.nature_spirit_stage(user, 45),
            (1050, 10) => self.nature_spirit_stage(user, 15),
            (1050, 15) => self.nature_spirit_stage(user, 20),
            (1050, 20) => {
                if p.inventory_count(2966) > 0 {
                    self.nature_spirit_stage(user, 25);
                } else {
                    self.message(
                        user,
                        "Find the mirror beneath the washing bowl near the grotto.",
                    );
                }
            }
            (1050, 25) => {
                if self.nature_spirit_exchange(user, &[(2967, 1)], &[]) {
                    self.nature_spirit_stage(user, 30);
                }
            }
            (1050, 30) => {
                let give = if p.owns(2968) {
                    &[][..]
                } else {
                    &[(2968, 1)][..]
                };
                if self.nature_spirit_exchange(user, &[], give) {
                    self.nature_spirit_stage(user, 35);
                }
            }
            (1050, 45) => {
                if p.inventory_count(2970) > 0 || p.nature_spirit.fungus_placed {
                    self.nature_spirit_stage(user, 50);
                } else {
                    self.message(
                        user,
                        "Cast bloom, pick a Mort Myre fungus, then show it to Filliman.",
                    );
                }
            }
            (1050, 50) => {
                if p.nature_spirit.fungus_placed
                    && p.nature_spirit.card_placed
                    && p.position == tile(3440, 3335)
                {
                    self.play_sequence(user, 812);
                    self.nature_spirit_stage(user, 55);
                    self.message(
                        user,
                        "The ritual succeeds. Enter the grotto and search the altar.",
                    );
                } else {
                    self.message(user,"Place the fungus and used spell on their correct stones, then stand exactly on the faith stone at 3440,3335.");
                }
            }
            (1051, 60) => self.nature_spirit_stage(user, 65),
            (1051, 65) => {
                if self.nature_spirit_exchange(user, &[(2961, 1)], &[(2963, 1)]) {
                    self.play_sequence(user, 9021);
                    self.nature_spirit_stage(user, 70);
                }
            }
            (1051, 70) => {
                let give = if p.owns(2957) || p.owns(2958) {
                    &[][..]
                } else {
                    &[(2957, 1)][..]
                };
                if self.nature_spirit_exchange(user, &[], give) {
                    self.nature_spirit_stage(user, 75);
                }
            }
            (1051, 75) => {
                if p.nature_spirit.ghasts_killed < 3 {
                    self.message(
                        user,
                        "Release three ghasts before returning for your reward.",
                    );
                    return;
                }
                self.nature_spirit_stage(user, 100);
                let p = self.players.get_mut(user).unwrap();
                p.quest_points = p.quest_points.saturating_add(2);
                p.nature_spirit.fungus_placed = false;
                p.nature_spirit.card_placed = false;
                for &(skill, xp) in q::QUEST.xp {
                    self.award_xp(user, skill, xp as f64);
                }
                self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                self.send_quest_list(user);
                self.message(user,"Quest complete: Nature Spirit. You gain 2 quest points, 3,000 Crafting XP, 2,000 Hitpoints XP and 2,000 Defence XP.");
            }
            (1052, 190) => self.nature_spirit_reveal(user, index),
            (458, 192) if p.stage(3) == 100 && !p.owns(552) => {
                self.nature_spirit_exchange(user, &[], &[(552, 1)]);
            }
            (545, 191) => {
                self.nature_spirit_exchange(user, &[(995, 10)], &[(2976, 1)]);
            }
            _ => {}
        }
    }
    /// Physical grotto travel: do not apply spell-teleport restrictions.
    fn nature_spirit_move(&mut self, user: &str, pos: Position, line: &str) {
        self.nature_spirit_cleanup(user);
        let p = self.players.get_mut(user).unwrap();
        p.cancel_route();
        p.walk_target = None;
        p.combat_target = None;
        p.skill_action = None;
        p.dialogue = None;
        p.position = pos;
        self.send_to(user, &packets::encode_player_pos(pos.x, pos.y, pos.plane));
        self.update_darkness(user);
        self.message(user, line);
    }
}
