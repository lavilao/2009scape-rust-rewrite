//! Original Lost City progression and Entrana route. See docs/quests/lost-city.md.
use super::*;
use crate::world::LiveNpc;
use rs2009_protocol::adventures::lost_city as q;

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
    (id == 655).then_some(crate::world::NpcDef {
        name: "Tree Spirit",
        max_hp: 64,
        max_hit: 5,
        xp: 96.0,
        retaliates: true,
    })
}
fn axe(p: &Player) -> bool {
    [
        (1351, 1),
        (1349, 1),
        (1353, 6),
        (1361, 6),
        (1355, 21),
        (1357, 31),
        (1359, 41),
        (6739, 61),
        (14132, 1),
        (14134, 20),
        (14136, 40),
        (14138, 60),
        (14140, 80),
    ]
    .into_iter()
    .any(|(id, level)| {
        p.skills.levels()[packets::skill_id::WOODCUTTING] >= level
            && p.inventory
                .iter()
                .chain(&p.equipment)
                .any(|s| s.id == id && s.amount > 0)
    })
}
fn in_dungeon(pos: Position) -> bool {
    pos.plane == 0 && (2816..=2880).contains(&pos.x) && (9728..=9785).contains(&pos.y)
}
/// Source ItemDefinition exceptions, slot exemptions and all fifteen bonuses.
fn entrana_item_allowed(id: u16) -> bool {
    if rs2009_protocol::summoning::FAMILIARS
        .iter()
        .any(|f| f.pouch == id)
    {
        return false;
    }
    if matches!(
        id,
        10553
            | 1580
            | 88
            | 3105
            | 10069
            | 10071
            | 2412
            | 2414
            | 2413
            | 10446
            | 10450
            | 10448
            | 3840
            | 3839
            | 3842
            | 3841
            | 3844
            | 3843
            | 2579
            | 11126
            | 11124
            | 11122
            | 11120
            | 11118
            | 11133
            | 14081
            | 14077
            | 14076
            | 542
            | 544
            | 4298
            | 4300
            | 4302
            | 4304
            | 4306
            | 1033
            | 1035
            | 426
            | 428
            | 538
            | 540
            | 2460
            | 2462
            | 2464
            | 2466
            | 2468
            | 2470
            | 2472
            | 2474
            | 2476
            | 6082
            | 6106..=6111
    ) {
        return true;
    }
    if matches!(id, 11967 | 10 | 6 | 8 | 12 | 10474 | 13560..=13562) {
        return false;
    }
    static BANNED: std::sync::LazyLock<HashSet<u16>> = std::sync::LazyLock::new(|| {
        let rows: Vec<serde_json::Value> = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../game/data/item_configs.json"
        )))
        .unwrap();
        rows.into_iter()
            .filter_map(|row| {
                let id = row["id"].as_str()?.parse().ok()?;
                let slot = row["equipment_slot"].as_str().unwrap_or("");
                if matches!(slot, "2" | "12" | "13") {
                    return None;
                }
                let bonuses = row["bonuses"]
                    .as_str()
                    .unwrap_or("")
                    .split(',')
                    .any(|n| n.parse::<i32>().unwrap_or(0) != 0);
                let summon = row.as_object().unwrap().iter().any(|(key, value)| {
                    key.contains("option")
                        && value
                            .as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case("summon"))
                });
                (bonuses || summon).then_some(id)
            })
            .collect()
    });
    !BANNED.contains(&id)
}
impl WorldState {
    fn lost_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| p.count_item(id) < n) {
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
    fn lost_menu(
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
    pub(in crate::world) fn lost_talk(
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
            return true;
        }
        match id {
            650 if p.stage(q::ID)==0 => self.lost_menu(user,index,0,"Warrior","We are looking for Zanaris... Forget I said that!",&["What makes you think it is out here?","Leave the adventurers alone."]),
            650 => self.message(user,if p.stage(q::ID)==100 {"Keep the secret of Zanaris to yourself!"} else {"A leprechaun hiding in a nearby tree knows about Zanaris."}),
            654 if p.lost_shamus_until>self.tick_count && p.stage(q::ID)==10 => self.lost_menu(user,index,10,"Shamus","What would an elephant like you be wanting with old Shamus?",&["I want to find Zanaris.","I'm not sure."]),
            654 => self.message(user,"Shamus is hidden. Chop his tree with an axe before asking him about Zanaris."),
            657 => self.lost_menu(user,index,40,"Monk of Entrana","No weapons or armour are permitted on holy Entrana. We will search your belongings before boarding.",&["Take me to Entrana.","Stay in Port Sarim."]),
            658 => self.lost_menu(user,index,41,"Monk of Entrana","Would you like to return to Port Sarim?",&["Return to Port Sarim.","Stay on Entrana."]),
            656 if matches!(p.stage(q::ID),20|21|100) => self.lost_menu(user,index,42,"Cave monk","The dungeon drains prayer and this ladder only goes down. Its magic door exits to deep Wilderness. Are you willing to risk it?",&["Enter the dungeon.","Stay on Entrana."]),
            _ => self.message(user,"The cave monk tells you to leave. Ask Shamus about Zanaris first."),
        }
        true
    }
    pub(in crate::world) fn lost_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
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
        {
            return;
        }
        let id = n.npc_id;
        match (id,node,choice) {
            (650,0,0) if p.stage(q::ID)==0 => self.lost_menu(user,index,1,"Warrior","The legends say a magical city is hidden in this swamp. We have a plan to find it.",&["How will you find a hidden city?","There is no such city!"]),
            (650,1,0) if p.stage(q::ID)==0 => self.lost_menu(user,index,2,"Warrior","We cannot share all that glory and treasure. Please forget I mentioned it.",&["Please tell me.","Looks like you don't know either."]),
            (650,1,1) if p.stage(q::ID)==0 => self.lost_menu(user,index,0,"Warrior","When we find Zanaris you will see! Forget I said anything.",&["What makes you think it is out here?","Leave the adventurers alone."]),
            (650,2,1) if p.stage(q::ID)==0 => self.lost_menu(user,index,3,"Warrior","Of course we know! We just haven't found which tree that stupid leprechaun is hiding in. Do not tell my companions I helped you!",&["Thanks for the help!","Leave."]),
            (650,2,0) => self.message(user,"No! The warrior refuses to tell you."),
            (650,3,0) if p.stage(q::ID)==0 => {let p=self.players.get_mut(user).unwrap();p.quests.insert(q::ID,10);p.lost_city.source_stages=true;self.send_quest_list(user);self.message(user,q::QUEST.steps[10].text);}
            (654,10,0) if p.stage(q::ID)==10 && p.lost_shamus_until>self.tick_count => {let p=self.players.get_mut(user).unwrap();p.quests.insert(q::ID,20);p.lost_shamus_until=0;self.send_quest_list(user);self.message(user,"Shamus explains that the swamp shed is a portal. Equip a staff carved from a dramen branch to use it. A dramen tree grows in a cave on Entrana, reached by the monks' ship from Port Sarim. The leprechaun disappears.");}
            (657,40,0) => {
                if p.inventory.iter().chain(&p.equipment).any(|s|s.amount>0&&!entrana_item_allowed(s.id)) || p.follower.as_ref().is_some_and(|f|!f.is_pet()) {self.message(user,"No weapons, armour or summoned familiars are permitted on Entrana. Bank them before boarding.");return;}
                self.teleport_player_plane(user,2834,3334,0,"The monks sail you to Entrana.");
            }
            (658,41,0) => self.teleport_player_plane(user,3048,3234,0,"The monks sail you back to Port Sarim."),
            (656,42,0) if matches!(p.stage(q::ID),20|21|100) => {
                let p=self.players.get_mut(user).unwrap();
                p.prayer_points=p.prayer_points.min(2);
                let prayer=packets::encode_skill_update(packets::skill_id::PRAYER,p.prayer_points,p.skills.xp[packets::skill_id::PRAYER] as i32);
                self.teleport_player_plane(user,2822,9774,0,"You descend the one way ladder. Your prayer is reduced to at most two points.");
                self.send_to(user,&prayer);
            }
            _ => {}
        }
    }
    pub(in crate::world) fn lost_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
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
            2409 => {
                if axe(p) {
                    self.players.get_mut(user).unwrap().lost_shamus_until = self.tick_count + 100;
                    self.message(user,"Shamus jumps from the tree at 3138,3211. Speak to him before he disappears!");
                } else {
                    self.message(
                        user,
                        "You do not have an axe which you have the level to use.",
                    );
                }
            }
            2408 => {
                if let Some(n) = self.npcs.iter().find(|n| n.npc_id == 656) {
                    let (index, spawn) = (n.index, n.spawn);
                    self.lost_talk(user, 656, spawn, index);
                }
            }
            2407 => {
                self.lost_cleanup(user);
                self.teleport_player_plane(
                    user,
                    3208,
                    3764,
                    0,
                    "The world dissolves. You emerge in the deep Wilderness.",
                );
            }
            1292 if p.stage(q::ID) == 20 => {
                if p.lost_spirit.is_none() {
                    self.lost_spawn(user);
                } else {
                    self.message(
                        user,
                        "You must defeat the Tree Spirit before touching the tree!",
                    );
                }
            }
            1292 if matches!(p.stage(q::ID), 21 | 100) => {
                if p.skills.levels()[packets::skill_id::WOODCUTTING] < 36 || !axe(p) {
                    self.message(
                        user,
                        "You need level 36 Woodcutting and a usable axe to cut a dramen branch.",
                    );
                } else if self.lost_exchange(user, &[], &[(771, 1)]) {
                    self.award_xp(user, packets::skill_id::WOODCUTTING, 25.0);
                    self.message(
                        user,
                        "You cut a dramen branch. Use a knife on it to carve a staff.",
                    );
                }
            }
            1292 => self.message(
                user,
                "Ask the adventurers and Shamus about Zanaris before disturbing this tree.",
            ),
            2406 => {
                let entering = p.position.x < pos.x;
                if entering
                    && matches!(p.stage(q::ID), 21 | 100)
                    && p.equipment.iter().any(|s| s.id == 772 && s.amount > 0)
                {
                    if p.teleblock_ticks > 0 {
                        self.message(user, "A magical force has stopped you from teleporting.");
                        return true;
                    }
                    let complete = p.stage(q::ID) != 100;
                    self.teleport_player_plane(
                        user,
                        2452,
                        4473,
                        0,
                        "The world starts to shimmer... You enter Zanaris!",
                    );
                    if complete {
                        let p = self.players.get_mut(user).unwrap();
                        p.quests.insert(q::ID, 100);
                        p.quest_points = p.quest_points.saturating_add(3);
                        self.send_quest_list(user);
                        self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                        self.message(user,"Quest complete. Lost City. You gain 3 quest points and access to Zanaris.");
                    }
                } else {
                    self.teleport_player_plane(
                        user,
                        if entering { 3203 } else { 3201 },
                        3169,
                        0,
                        "You pass through the shed door.",
                    );
                }
            }
            _ => {}
        }
        true
    }
    pub(in crate::world) fn lost_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        if !matches!((a, b), (946, 771) | (771, 946)) {
            return false;
        }
        let p = &self.players[user];
        if p.tutorial_step.is_some() {
            return true;
        }
        if p.skills.levels()[packets::skill_id::CRAFTING] < 31 {
            self.message(user, "You need a Crafting level of 31 to do this.");
        } else if self.lost_exchange(user, &[(771, 1)], &[(772, 1)]) {
            self.message(user, "You carve the branch into a dramen staff.");
        }
        true
    }
    fn lost_spawn(&mut self, user: &str) {
        let Some(index) = self.free_npc_index() else {
            self.message(user, "The spirit cannot appear yet. Try the tree again.");
            return;
        };
        let pos = tile(2862, 9734);
        self.npcs.push(LiveNpc {
            index,
            npc_id: 655,
            spawn: pos,
            position: pos,
            wander_radius: 0,
            hp: 64,
            respawn_at: None,
            wander_cooldown: 0,
            target: Some(user.to_string()),
            poison_severity: 0,
            poison_ticks: 0,
            poison_owner: None,
        });
        self.players.get_mut(user).unwrap().lost_spirit = Some(index);
        self.broadcast(&packets::encode_npc_update(
            &self.npcs.last().unwrap().view(),
        ));
        self.message(
            user,
            "You must defeat me before touching the tree! A level 101 Tree Spirit attacks.",
        );
    }
    pub(in crate::world) fn lost_can_attack(&self, user: &str, index: u16) -> bool {
        self.npcs.iter().find(|n| n.index == index).is_none_or(|n| {
            n.npc_id != 655
                || self.players.get(user).is_some_and(|p| {
                    p.stage(q::ID) == 20
                        && p.lost_spirit == Some(index)
                        && in_dungeon(p.position)
                        && p.current_hp > 0
                })
        })
    }
    pub(in crate::world) fn lost_defeat(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if id == 655 {
            let p = &self.players[user];
            if p.stage(q::ID) == 20
                && in_dungeon(p.position)
                && p.lost_spirit.is_some_and(|own| {
                    (index == 0 || index == own)
                        && self
                            .npcs
                            .iter()
                            .any(|n| n.index == own && n.npc_id == 655 && n.hp <= 0)
                })
            {
                self.players.get_mut(user).unwrap().quests.insert(q::ID, 21);
                self.send_quest_list(user);
                self.message(
                    user,
                    "With the Tree Spirit defeated you can now chop the dramen tree.",
                );
            }
            return true;
        }
        // The source zombie table gives a bronze axe weight 4 out of 128.
        if matches!(id, 73 | 74 | 75) && in_dungeon(pos) && rand::thread_rng().gen_ratio(4, 128) {
            self.spawn_ground_item(1351, 1, pos);
        }
        false
    }
    pub(in crate::world) fn lost_cleanup(&mut self, user: &str) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        if let Some(index) = p.lost_spirit.take() {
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
    pub(in crate::world) fn lost_tick(&mut self) {
        let users: Vec<_> = self
            .players
            .iter()
            .filter_map(|(user, p)| p.lost_spirit.map(|index| (user.clone(), index)))
            .collect();
        for (user, index) in users {
            let p = &self.players[&user];
            let target = p.position;
            let Some(n) = self.npcs.iter().find(|n| n.index == index) else {
                self.players.get_mut(&user).unwrap().lost_spirit = None;
                continue;
            };
            // The kill hook already advances to stage 21. Keep the defeated
            // spirit while its FIFO drains, but never hold a fled/reset actor.
            if !n.alive()
                && matches!(p.stage(q::ID), 20 | 21)
                && p.current_hp > 0
                && in_dungeon(target)
                && chebyshev(&target, &n.position) <= 15
                && self.npc_death_impacts_pending(index)
            {
                continue;
            }
            if p.stage(q::ID) != 20
                || p.current_hp <= 0
                || !in_dungeon(target)
                || chebyshev(&target, &n.position) > 15
                || !n.alive()
            {
                self.lost_cleanup(&user);
                continue;
            }
            if self
                .hexes
                .get(&index)
                .is_none_or(|h| h.frozen_until <= self.tick_count)
                && chebyshev(&target, &n.position) > 1
            {
                let map: &dyn crate::movement::TileMap = match &self.terrain {
                    Some(map) => map,
                    None => &crate::movement::OpenWorldMap,
                };
                if let Some(next) = crate::movement::approach(map, n.position, target)
                    .and_then(|path| path.first().copied())
                {
                    let n = self.npcs.iter_mut().find(|n| n.index == index).unwrap();
                    n.position = next;
                    let view = n.view();
                    self.broadcast(&packets::encode_npc_update(&view));
                }
            }
        }
    }
}
#[cfg(test)]
mod tests;
