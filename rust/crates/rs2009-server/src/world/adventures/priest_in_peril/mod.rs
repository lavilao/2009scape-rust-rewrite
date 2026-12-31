//! Original Priest in Peril. Native object clicks offer the required inventory
//! item in place of upstream item-on-scenery packets; no objective is skipped.
use super::*;
use rs2009_protocol::adventures::priest_in_peril as q;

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
/// Call before every swing AND delayed impact, in addition to attack entry.
/// The source prevents attacking before the impostor's request or after killing
/// the guardian; its death advances only stage 11 to stage 12.
pub(in crate::world) fn guardian_attack_allowed(p: &Player, target: Position) -> bool {
    p.stage(q::ID) == 11
        && p.tutorial_step.is_none()
        && p.current_hp > 0
        && p.position.plane == 0
        && target.plane == 0
        && (3390..=3420).contains(&target.x)
        && (9890..=9920).contains(&target.y)
        && chebyshev(&p.position, &target) <= 15
}
impl WorldState {
    fn priest_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| {
            p.inventory
                .iter()
                .filter(|s| s.id == id)
                .map(|s| s.amount)
                .sum::<u32>()
                < n
        }) {
            self.message(user, "Bring the required item in your inventory.");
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
                    self.message(user, "Free an inventory space and try again.");
                    return false;
                }
            }
        }
        self.send_item_panels(user);
        true
    }
    fn priest_stage(&mut self, user: &str, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.quests.insert(q::ID, stage);
        p.priest_in_peril.source_stages = true;
        self.send_quest_list(user);
    }
    fn priest_menu(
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
        p.priest_dialogue_generation = self.npc_generations.get(&index).copied().unwrap_or(0);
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
    pub(in crate::world) fn priest_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !matches!(id, 648 | 7690 | 7707)
            || !self.npcs.iter().any(|n| {
                n.index == index
                    && n.npc_id == id
                    && n.position == pos
                    && n.alive()
                    && sites(false).any(|s| s == (id, n.spawn))
            })
        {
            return false;
        }
        let p = &self.players[user];
        if p.tutorial_step.is_some()
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 3
        {
            return true;
        }
        let stage = p.stage(q::ID);
        // Preserve Roald's active Garden of Tranquility conversation. The
        // guardian report keeps priority, as in the former generic selector.
        if id == 648 && stage != 12 && p.stage(35) == 7 {
            return false;
        }
        match (id,stage) {
            (648,0)=>self.priest_menu(user,index,0,"King Roald","My friend Drezel at the temple east of Varrock has stopped writing. Please investigate what has happened to him.",&["Sure, I will check on Drezel.","No, that sounds boring."]),
            (648,12)=>self.priest_menu(user,index,12,"King Roald","You killed the guardian? That dog protected the route to Morytania! The people at the temple deceived you. Return at once and find the real Drezel!",&["I will return to the temple.","Leave."]),
            (648,10|11)=>self.message(user,"Please go and check on my friend Drezel at the temple."),
            (648,13..=18)=>self.message(user,"Get back to the temple and safeguard my kingdom!"),
            (648,100)=>return false, // King Roald also participates in Garden of Tranquility.
            (7690,13)=>self.priest_menu(user,index,13,"Drezel","Zamorakians imprisoned me. The Salve's blessing protects Misthalin, but they mean to poison its source. Find my cell key and trap the vampire in the coffin so I can inspect the damage. Will you help?",&["Yes, I will help you.","No."]),
            (7690,14)=>self.message(user,"Find the key to my cell. The monuments below hold gifts to Saradomin; the Zamorakians never took the key far away."),
            (7690,15)=>self.priest_menu(user,index,15,"Drezel","I cannot leave while the vampire can smell my blood. Bring water from the underground well and I can bless it to trap the vampire in its coffin.",&["Please bless this well water.","Leave."]),
            (7690,16)=>self.priest_menu(user,index,16,"Drezel","The blessed water has trapped the vampire! I am free. Meet me downstairs by the monument so I can assess the damage to the Salve.",&["I will meet you downstairs.","Leave."]),
            (7690,17..=100)=>self.message(user,"Drezel has gone downstairs to the monument."),
            (7707,17)=>self.priest_menu(user,index,17,"Drezel","The monks poisoned the Salve's source. My temporary barrier cannot hold an invasion. Bring fifty pieces of rune essence: the ore that absorbs magic can filter out their evil potion.",&["I will bring the essence.","Leave."]),
            (7707,18)=>{
                let line=format!("I need {} more essence to purify the Salve. I can use unnoted rune or pure essence from your pack, in any number of deliveries.",p.priest_in_peril.essence_remaining);
                self.priest_menu(user,index,18,"Drezel",&line,&["Give the essence in my pack.","Leave."]);
            }
            (7707,100)=>self.message(user,"The Salve is protected once more. You may pass through the holy barrier. Equip Wolfbane when fighting werewolves to prevent their transformation."),
            _=>self.message(user,"There is no reply. Follow your quest journal to find Drezel."),
        }
        true
    }
    pub(in crate::world) fn priest_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        let p = &self.players[user];
        if p.dialogue != Some((index, q::ID, node)) {
            return;
        }
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        let p = &self.players[user];
        if choice != 0
            || p.tutorial_step.is_some()
            || index != u16::MAX
                && p.priest_dialogue_generation
                    != self.npc_generations.get(&index).copied().unwrap_or(0)
        {
            return;
        }
        // The knock-at conversation belongs to fixed scenery rather than an NPC.
        if index == u16::MAX && node == 10 {
            let pos = tile(3406, 3488);
            if p.stage(q::ID) == 10 && p.position.plane == 0 && chebyshev(&p.position, &pos) <= 1 {
                self.priest_stage(user, 11);
                self.message(user,"The voice asks you to kill the dog beneath the mausoleum to the north. Descend at 3405,3506.");
            }
            return;
        }
        let Some(n) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return;
        };
        if !sites(false).any(|s| s == (n.npc_id, n.spawn))
            || p.position.plane != n.position.plane
            || chebyshev(&p.position, &n.position) > 3
            || p.stage(q::ID) != node
        {
            return;
        }
        match (n.npc_id, node) {
            (648, 0) => self.priest_stage(user, 10),
            (648, 12) => self.priest_stage(user, 13),
            (7690, 13) => self.priest_stage(user, 14),
            (7690, 15) => {
                if self.priest_exchange(user, &[(2953, 1)], &[(2954, 1)]) {
                    self.message(user,"The priest blesses the well water for you. Pour it over the coffin upstairs.");
                }
            }
            (7690, 16) => self.priest_stage(user, 17),
            (7707, 17) => {
                self.players
                    .get_mut(user)
                    .unwrap()
                    .priest_in_peril
                    .essence_remaining = 50;
                self.priest_stage(user, 18);
            }
            (7707, 18) => self.priest_essence(user),
            _ => {}
        }
    }
    fn priest_essence(&mut self, user: &str) {
        let p = &self.players[user];
        if p.stage(q::ID) != 18 {
            return;
        }
        let need = p.priest_in_peril.essence_remaining;
        let id = if p.inventory.iter().any(|s| s.id == 1436 && s.amount > 0) {
            1436
        } else {
            7936
        };
        let held = p
            .inventory
            .iter()
            .filter(|s| s.id == id)
            .map(|s| s.amount)
            .sum::<u32>();
        let amount = held.min(u32::from(need));
        if amount == 0 && need > 0 {
            self.message(
                user,
                "Bring unnoted rune or pure essence in your inventory.",
            );
            return;
        }
        let complete = amount == u32::from(need);
        if !self.priest_exchange(
            user,
            &[(id, amount)],
            if complete { &[(2952, 1)] } else { &[] },
        ) {
            return;
        }
        self.players
            .get_mut(user)
            .unwrap()
            .priest_in_peril
            .essence_remaining = need - amount as u8;
        if complete {
            self.priest_stage(user, 100);
            self.players.get_mut(user).unwrap().quest_points =
                self.players[user].quest_points.saturating_add(1);
            self.award_xp(user, packets::skill_id::PRAYER, 1406.0);
            self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
            self.send_quest_list(user);
            self.message(user,"Quest complete: Priest in Peril. You gain 1 quest point, 1,406 Prayer XP, Wolfbane and passage to Canifis.");
        } else {
            self.message(
                user,
                &format!(
                    "Drezel accepts {amount} essence. He needs {} more.",
                    need - amount as u8
                ),
            );
        }
    }
    pub(in crate::world) fn priest_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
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
        let p = &self.players[user];
        if p.tutorial_step.is_some()
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 1
        {
            return true;
        }
        // A different object action invalidates an outstanding quest conversation.
        self.players.get_mut(user).unwrap().dialogue = None;
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        match id {
            30707 if stage==10=>self.priest_menu(user,u16::MAX,10,"Voice behind the door","King Roald sent you? I am Drevil... Drezel! A horrible dog beneath the mausoleum north of here keeps barking. Kill it for me, buddy!",&["I will deal with the dog.","Leave."]),
            30707 if stage>=13=>self.teleport_player_plane(user,if p.position.x<=3406 {3407} else {3405},3488,0,"You open the temple door."),
            30707 if stage==12=>self.message(user,"The voices laugh and thank you for killing the dog. They suggest you report your great success to King Roald."),
            30707=>self.message(user,"This door is securely locked from inside."),
            30571=>self.teleport_player_plane(user,3405,9906,0,"You descend beneath the mausoleum."),
            30575=>self.teleport_player_plane(user,3405,3506,0,"You climb back to the surface."),
            30573=>self.teleport_player_plane(user,3440,9887,0,"You descend through the trapdoor."),
            61605 if stage>=13=>self.teleport_player_plane(user,3412,3489,pos.plane+1,"You climb the temple stairs."),
            61605=>self.message(user,"Investigate the temple door and report back to King Roald first."),
            61606=>self.teleport_player_plane(user,3412,3489,pos.plane-1,"You climb down the temple stairs."),
            3444 if stage>=14=>self.teleport_player_plane(user,3405,if p.position.y>=9898 {9897} else {9899},0,"You pass through the forced monument gate."),
            3444=>self.message(user,"Somebody has tried to force this gate, but it is still securely locked."),
            3445 if stage>=17=>self.teleport_player_plane(user,3440,if p.position.y<=9892 {9893} else {9891},0,"You open the inner gate."),
            3445=>self.message(user,"The inner gate is locked. Free Drezel and speak to him upstairs first."),
            3443 if stage==100=>self.teleport_player_plane(user,3425,3485,0,"You pass through the holy barrier to Morytania."),
            3443=>self.message(user,"A magical force prevents you passing through the holy barrier."),
            3463 if stage==14=>{
                if self.priest_exchange(user,&[(2945,1)],&[]) {self.priest_stage(user,15);self.message(user,"You unlock the cell door. Drezel thanks you, but cannot leave while the vampire remains a threat.");}
            }
            3463 if stage>=15=>self.message(user,"The cell is already unlocked. Speak to Drezel."),
            3463=>self.message(user,"The cell door is securely locked. Speak to Drezel upstairs first."),
            3485 if stage>=14=>{
                if self.priest_exchange(user,&[(1925,1)],&[(2953,1)]) {self.message(user,"You fill the bucket from the polluted well. Ask Drezel upstairs to bless it.");}
            }
            3485=>self.message(user,"The well's water is filthy. Agree to help Drezel first."),
            30728 if stage==15=>{
                if self.priest_exchange(user,&[(2954,1)],&[(1925,1)]) {self.priest_stage(user,16);self.message(user,"You pour the blessed water over the coffin, trapping the vampire. Speak to Drezel.");}
            }
            30728=>self.message(user,"Something inside the coffin is alive. It would be unwise to open it."),
            3493..=3499 if stage>=14=>self.priest_monument(user,id),
            3493..=3499=>self.message(user,"Agree to help Drezel before disturbing the monuments."),
            _=>{}
        }
        true
    }
    fn priest_monument(&mut self, user: &str, id: u16) {
        if id == 3499 {
            self.message(user,"Saradomin is the key that unlocks the mysteries of life. The monument holds an iron key; offer a golden key in its place.");
            let p = &self.players[user];
            if p.priest_in_peril.key_taken && (p.stage(q::ID) > 15 || p.owns(2945)) {
                self.message(
                    user,
                    if p.owns(2945) {
                        "You already have the iron key. Check your inventory or bank."
                    } else {
                        "You have already exchanged the monument's key."
                    },
                );
                return;
            }
            if p.owns(2945) {
                self.message(
                    user,
                    "You already have the iron key. Check your inventory or bank.",
                );
                return;
            }
            if self.priest_exchange(user, &[(2944, 1)], &[(2945, 1)]) {
                self.players
                    .get_mut(user)
                    .unwrap()
                    .priest_in_peril
                    .key_taken = true;
                self.message(user,"You swap the golden key for the iron key. Use it at Drezel's cell door upstairs.");
            }
            return;
        }
        let bit = 1 << (id - 3493);
        if self.players[user].priest_in_peril.monuments & bit != 0 {
            self.message(
                user,
                "You have already replaced this monument's golden gift.",
            );
            return;
        }
        let ordinary = [590, 36, 1931, 2347, 314, 1733][usize::from(id - 3493)];
        self.message(
            user,
            &format!(
                "The monument holds a golden gift. Offer one {} from your pack to replace it.",
                self.item_defs.name(ordinary)
            ),
        );
        if self.priest_exchange(user, &[(ordinary, 1)], &[(2946 + id - 3493, 1)]) {
            self.players
                .get_mut(user)
                .unwrap()
                .priest_in_peril
                .monuments |= bit;
            self.message(user,"You swap the ordinary item for the golden gift. The cell key is on the key monument.");
        }
    }
    pub(in crate::world) fn priest_can_attack(&self, user: &str, index: u16) -> bool {
        self.npcs.iter().find(|n| n.index == index).is_none_or(|n| {
            n.npc_id != 7711
                || self
                    .players
                    .get(user)
                    .is_some_and(|p| guardian_attack_allowed(p, n.position))
        })
    }
    pub(in crate::world) fn priest_defeat(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !matches!(id, 7711 | 1046) {
            return false;
        }
        let Some(p) = self.players.get(user) else {
            return true;
        };
        // Defeat must be backed by a real dead NPC at the registered site.
        if p.tutorial_step.is_some()
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 15
            || !self.npcs.iter().any(|n| {
                n.npc_id == id
                    && n.position == pos
                    && n.hp <= 0
                    && sites(false).any(|s| s == (id, n.spawn))
                    && (index == 0 || n.index == index)
            })
        {
            return true;
        }
        if id == 7711 && p.stage(q::ID) == 11 {
            self.priest_stage(user, 12);
            self.message(
                user,
                "The guardian is dead. Return to King Roald to report what you have done.",
            );
        } else if id == 1046 && p.stage(q::ID) > 0 {
            self.spawn_ground_item(2944, 1, pos);
            self.message(user, "The monk drops a golden key.");
        }
        true
    }
}
#[cfg(test)]
mod tests;
