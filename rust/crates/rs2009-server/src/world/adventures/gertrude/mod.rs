//! Original quest stages; item-on-NPC hand-ins use Fluffs' dialogue until that
//! packet exists. Source differences are recorded in docs/quests/gertrudes-cat.md.
use super::*;
use rs2009_db::saves::ItemStack;
use rs2009_protocol::adventures::gertrude as q;

pub(in crate::world) fn sites(objects: bool) -> impl Iterator<Item = (u16, Position)> {
    let rows = if objects { q::OBJECTS } else { q::ACTORS };
    rows.iter().map(|(s, plane)| {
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
impl WorldState {
    fn gertrude_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| {
            p.inventory
                .iter()
                .filter(|s| s.id == id)
                .map(|s| s.amount)
                .sum::<u32>()
                < n
        }) {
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
                    self.message(user, "Free an inventory space and try again.");
                    return false;
                }
            }
        }
        self.send_item_panels(user);
        true
    }
    fn gertrude_stage(&mut self, user: &str, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.quests.insert(q::ID, stage);
        p.gertrude.source_stages = true;
        self.send_quest_list(user);
    }
    fn gertrude_menu(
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
    pub(in crate::world) fn gertrude_talk(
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
        let stage = p.stage(q::ID);
        match id {
            780 => match stage {
                0 => self.gertrude_menu(user,index,0,"Gertrude","My beloved Fluffs is missing. Could you search while I look after the children? Shilop and Wilough saw her last; they are in Varrock market.",&["I'll look for Fluffs.","I'm too busy."]),
                60 => self.gertrude_menu(user,index,60,"Gertrude","Fluffs and her kitten are home! Thank you. Would you give one of my other kittens a home?",&["I'll look after a kitten.","Not yet."]),
                100 => self.gertrude_menu(user,index,100,"Gertrude","My kittens cost 100 coins. You may adopt another once your current kitten is fully grown.",&["Buy a kitten for 100 coins.","I'm fine, thanks."]),
                _ => self.message(user, q::QUEST.steps[usize::from(stage).min(60)].text),
            },
            781 | 783 => {
                if stage == 10 {
                    self.gertrude_menu(user,index,10,if id == 781 {"Shilop"} else {"Wilough"},"Fluffs followed us to our secret play area. Pay 100 coins and we'll tell you where it is.",&["Pay 100 coins.","No thanks."]);
                } else if (20..=50).contains(&stage) {
                    self.message(user,"Our play area is the lumber yard beyond the Jolly Boar Inn. Squeeze under the broken fence, then climb the ladder.");
                } else { self.message(user,"The boys are playing in the market. Ask Gertrude about Fluffs first."); }
            }
            2997 if (20..=50).contains(&stage) => {
                let action = match stage {20=>"Give Fluffs a bucket of milk.",30=>"Give Fluffs a seasoned sardine.",50=>"Reunite Fluffs with her kitten.",_=>"Try to pick up Fluffs."};
                self.gertrude_menu(user,index,stage,"Fluffs","Miaoww!",&[action,"Talk with Fluffs.","Stroke Fluffs.","Leave her alone."]);
            }
            2997 => self.message(user,if stage>=60 {"Fluffs has gone home with her kitten. Return to Gertrude."} else {"Speak to Gertrude and her sons before looking for Fluffs."}),
            767 => self.gertrude_crate(user),
            _ => {}
        }
        true
    }
    pub(in crate::world) fn gertrude_reply(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        choice: u8,
    ) {
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        let Some(n) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return;
        };
        let p = &self.players[user];
        if p.tutorial_step.is_some()
            || p.position.plane != n.position.plane
            || chebyshev(&p.position, &n.position) > 3
            || !sites(false).any(|s| s == (n.npc_id, n.spawn))
            || node != p.stage(q::ID)
        {
            return;
        }
        match (n.npc_id, node, choice) {
            (780, 0, 0) => {
                self.gertrude_stage(user, 10);
                self.message(user, q::QUEST.steps[10].text);
            }
            (781 | 783, 10, 0) => {
                if self.gertrude_exchange(user, &[(995, 100)], &[]) {
                    self.gertrude_stage(user, 20);
                    self.message(user,"The boys reveal their play area: the lumber yard beyond the Jolly Boar Inn. Fluffs is upstairs.");
                }
            }
            (2997, 20, 0) => {
                if self.gertrude_exchange(user, &[(1927, 1)], &[(1925, 1)]) {
                    self.gertrude_stage(user, 30);
                    self.message(user,"Mew! Fluffs drinks the milk, but still won't leave. Perhaps she is hungry. Gertrude knows her favourite food.");
                }
            }
            (2997, 30, 0) => {
                if self.gertrude_exchange(user, &[(1552, 1)], &[]) {
                    self.gertrude_stage(user, 40);
                    self.message(user,"Fluffs eats the seasoned sardine. She seems afraid to leave. You hear kittens mewing among the downstairs crates.");
                }
            }
            (2997, 40, 0) => self.message(
                user,
                "Hisss! Ouch! Fluffs is afraid to leave. You can hear kittens mewing downstairs.",
            ),
            (2997, 50, 0) => {
                if self.gertrude_exchange(user, &[(13236, 1)], &[]) {
                    self.gertrude_stage(user, 60);
                    self.message(
                        user,
                        "Fluffs and her kitten purr together, then run home. Return to Gertrude.",
                    );
                }
            }
            (2997, 20 | 30 | 40 | 50, 1) => self.message(user, "Miaoww!"),
            (2997, 20 | 30 | 40 | 50, 2) => {
                self.message(user, "Hisss! Ouch! Perhaps Fluffs wants something.")
            }
            (780, 60, 0) => self.gertrude_finish(user),
            (780, 100, 0) => self.gertrude_buy(user),
            _ => {}
        }
    }
    fn gertrude_crate(&mut self, user: &str) {
        let p = &self.players[user];
        if p.stage(q::ID) == 50 && !p.owns(13236) {
            self.gertrude_stage(user, 40);
        }
        let p = &self.players[user];
        if p.stage(q::ID) != 40 || p.owns(13236) {
            self.message(user,if p.stage(q::ID)==50 {"You already found the kitten. Withdraw it from your bank before returning it to Fluffs."} else {"You search the crate and find nothing."});
            return;
        }
        if p.gertrude.kitten_heard {
            if self.gertrude_exchange(user, &[], &[(13236, 1)]) {
                self.gertrude_stage(user, 50);
                self.message(user,"You find a kitten! You carefully place it in your backpack. Return it to Fluffs upstairs.");
            }
        } else {
            self.message(user, "You search the crate and find nothing.");
            if rand::thread_rng().gen_range(0..4) == 1 {
                self.players.get_mut(user).unwrap().gertrude.kitten_heard = true;
                self.message(
                    user,
                    "You can hear kittens mewing close by... Search again!",
                );
            }
        }
    }
    pub(in crate::world) fn gertrude_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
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
        match id {
            31155 => {
                if self.gertrude_exchange(user, &[], &[(1573, 1)]) {
                    self.message(user, "You pick some doogle leaves.");
                }
            }
            31149 => {
                let x = if p.position.x > 3295 { 3295 } else { 3296 };
                self.teleport_player_plane(user, x, 3498, 0, "You squeeze under the broken fence.");
            }
            1747 => {
                self.teleport_player_plane(user, 3309, 3510, 1, "You climb upstairs to Fluffs.")
            }
            1746 => {
                self.teleport_player_plane(user, 3309, 3510, 0, "You climb down to the crates.")
            }
            2620 => self.gertrude_crate(user),
            _ => {}
        }
        true
    }
    pub(in crate::world) fn gertrude_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        if !matches!((a, b), (327, 1573) | (1573, 327)) {
            return false;
        }
        if self.players[user].tutorial_step.is_some() {
            return true;
        }
        if self.gertrude_exchange(user, &[(327, 1), (1573, 1)], &[(1552, 1)]) {
            self.message(user, "You rub the doogle leaves over the raw sardine.");
        }
        true
    }
    /// Keep the quest item if follower allocation fails or another follower is out.
    fn gertrude_give_kitten(&mut self, user: &str) {
        if self.players[user].follower.is_none() && self.summon_quest_kitten(user).is_ok() {
            return;
        }
        let id = rand::thread_rng().gen_range(1555..=1560);
        let p = self.players.get_mut(user).unwrap();
        if !p.add_item(id, 1) {
            p.bank.push(ItemStack { id, amount: 1 });
            self.message(user, "Gertrude sends your kitten to your bank.");
        }
        self.send_item_panels(user);
    }
    fn gertrude_finish(&mut self, user: &str) {
        self.gertrude_stage(user, 100);
        self.players.get_mut(user).unwrap().quest_points += 1;
        self.gertrude_give_kitten(user);
        for id in [1897, 2003] {
            if !self.players.get_mut(user).unwrap().add_item(id, 1) {
                self.spawn_ground_item(id, 1, self.players[user].position);
            }
        }
        self.award_xp(user, packets::skill_id::COOKING, 1525.0);
        self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
        self.send_item_panels(user);
        self.send_quest_list(user);
        self.message(user,"Quest complete: Gertrude's Cat. 1 quest point, 1,525 base Cooking XP, a kitten, chocolate cake and stew. You can now raise cats.");
    }
    fn gertrude_buy(&mut self, user: &str) {
        let p = &self.players[user];
        if p.inventory
            .iter()
            .chain(&p.bank)
            .any(|s| (1555..=1560).contains(&s.id) && s.amount > 0)
            || p.summoning.cat.is_some_and(|pet| pet.age < 18000)
        {
            self.message(
                user,
                "You are still raising a kitten. Let it grow up before adopting another.",
            );
            return;
        }
        if self.gertrude_exchange(user, &[(995, 100)], &[]) {
            self.gertrude_give_kitten(user);
            self.message(
                user,
                "Gertrude gives you another kitten. Feed and stroke it while it follows you.",
            );
        }
    }
}
#[cfg(test)]
mod tests;
