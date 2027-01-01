//! Original security puzzles and private shapeshifter fight; source notes in docs.
use super::*;
use crate::world::{GroundItem, LiveNpc};
use rand::Rng;
use rs2009_protocol::adventures::witch_house as q;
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
pub(in crate::world) fn ground() -> impl Iterator<Item = GroundItem> {
    q::GROUND.iter().map(|&(item_id, x, y)| GroundItem {
        item_id,
        amount: 1,
        position: tile(x, y),
        despawn_at: u64::MAX,
    })
}
impl WorldState {
    fn witch_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if let Some(&(id, n)) = take.iter().find(|&&(id, n)| p.count_item(id) < n) {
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
    fn witch_menu(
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
    pub(in crate::world) fn witch_talk(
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
        match id {
            895 => match p.stage(q::ID) {
                0 => self.witch_menu(user,index,0,"Boy","My ball is locked in that scary lady's shed. Will you get it back?",&["I'll retrieve your ball.","Get it yourself."]),
                10 => self.witch_menu(user,index,10,"Boy","Have you retrieved my ball from the shed?",&["Give back the ball.","I'm still looking."]),
                _ => self.message(user,"The boy is busy playing with his ball."),
            },
            901 => self.witch_menu(user,index,20,"Mouse","The mouse's harness can carry a magnet. Be quick: it only stays out for six ticks.",&["Attach a magnet.","Leave the mouse alone."]),
            _ => self.message(user,"Nora mutters about thieves. Stay out of her sight in the garden."),
        }
        true
    }
    pub(in crate::world) fn witch_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        if choice != 0 {
            return;
        }
        let Some(n) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return;
        };
        let p = &self.players[user];
        if p.tutorial_step.is_some()
            || p.position.plane != n.position.plane
            || chebyshev(&p.position, &n.position) > 3
        {
            return;
        }
        if n.npc_id == 901
            && node == 20
            && p.stage(q::ID) == 10
            && p.witch_mouse_until > self.tick_count
        {
            if self.witch_exchange(user, &[(2410, 1)], &[]) {
                let p = self.players.get_mut(user).unwrap();
                p.witch_mouse_until = 0;
                p.witch_house.magnet_attached = true;
                self.message(
                    user,
                    "You attach the magnet to the mouse's harness. The garden door unlocks once.",
                );
            }
        } else if n.npc_id == 895 && node == 0 && p.stage(q::ID) == 0 {
            let p = self.players.get_mut(user).unwrap();
            p.quests.insert(q::ID, 10);
            p.witch_house.source_stages = true;
            self.message(user, q::QUEST.steps[10].text);
            self.send_quest_list(user);
        } else if n.npc_id == 895 && node == 10 && p.stage(q::ID) == 10 {
            if p.witch_house.form != 4 {
                self.message(user, "Finish fighting all four experiment forms first.");
                return;
            }
            if self.witch_exchange(user, &[(2407, 1)], &[]) {
                let p = self.players.get_mut(user).unwrap();
                p.quests.insert(q::ID, 100);
                p.quest_points += 4;
                self.award_xp(user, packets::skill_id::HITPOINTS, 6325.0);
                self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                self.send_quest_list(user);
                self.message(
                    user,
                    "Quest complete: Witch's House. 4 quest points and 6,325 base Hitpoints XP.",
                );
            }
        }
    }
    pub(in crate::world) fn witch_read(&mut self, user: &str, slot: u8) -> bool {
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if p.inventory.get(slot as usize).is_none_or(|s| s.id != 2408) {
            return false;
        }
        self.players.get_mut(user).unwrap().witch_house.diary_read = true;
        self.message(user,"You read the diary to the end. Oddenstein's security uses a mouse with a magnetic harness to open the back door. The shed key is hidden in a secret compartment of the garden fountain. The experiment lives in the shed.");
        true
    }
    pub(in crate::world) fn witch_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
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
        if p.stage(q::ID) != 10 {
            self.message(user, "The witch's house is locked. Speak to the boy first.");
            return true;
        }
        let here = p.position;
        let state = p.witch_house.clone();
        match id {
            2867 => {
                if !p.owns(2409) {
                    self.witch_exchange(user, &[], &[(2409, 1)]);
                }
            }
            2861 => {
                if p.count_item(2409) > 0 || here.x >= 2901 {
                    let inside = here.x < 2901;
                    self.players.get_mut(user).unwrap().witch_house.house = inside;
                    self.teleport_player_plane(
                        user,
                        if inside { 2901 } else { 2899 },
                        3473,
                        0,
                        "You pass through the house door.",
                    );
                } else {
                    self.message(user, "The front door is locked.");
                }
            }
            24672 if state.house => {
                self.teleport_player_plane(user, 2906, 3472, 1, "You climb to the security room.")
            }
            24673 => self.teleport_player_plane(user, 2906, 3468, 0, "You return downstairs."),
            24692 if state.house => {
                if let Some(item) = [1733, 1059, 1061, 1965, 1734]
                    .into_iter()
                    .find(|id| p.count_item(*id) == 0)
                {
                    self.witch_exchange(user, &[], &[(item, 1)]);
                } else {
                    self.message(user, "Nothing else is in the boxes.");
                }
            }
            2865 | 2866 => {
                if p.equipment.iter().any(|s| s.id == 1059) {
                    self.players.get_mut(user).unwrap().witch_house.cellar = true;
                    self.teleport_player_plane(
                        user,
                        if here.x >= 2904 { 2903 } else { 2905 },
                        3472,
                        1,
                        "The leather gloves protect you from the electric gate.",
                    );
                } else {
                    let p = self.players.get_mut(user).unwrap();
                    p.current_hp -= rand::thread_rng().gen_range(2..=3);
                    let dead = p.current_hp <= 0;
                    self.message(
                        user,
                        "An electric shock strikes your bare hands. Wear leather gloves.",
                    );
                    self.send_item_panels(user);
                    if dead {
                        self.kill_player(user);
                    }
                }
            }
            2869 if state.cellar => {
                if !p.owns(2410) {
                    self.witch_exchange(user, &[], &[(2410, 1)]);
                }
            }
            15518 if state.house => {
                if p.witch_mouse_until > self.tick_count {
                    self.message(user, "The mouse is already out. Attach a magnet quickly.");
                } else if self.witch_exchange(user, &[(1985, 1)], &[]) {
                    self.players.get_mut(user).unwrap().witch_mouse_until = self.tick_count + 6;
                    self.message(
                        user,
                        "A mouse emerges at 2903,3466. Attach the magnet to its harness!",
                    );
                }
            }
            2862 => {
                if state.magnet_attached || here.y < 3466 {
                    let entering = here.y >= 3466;
                    let p = self.players.get_mut(user).unwrap();
                    p.witch_house.magnet_attached = false;
                    p.witch_house.garden = entering;
                    self.teleport_player_plane(
                        user,
                        2903,
                        if entering { 3465 } else { 3467 },
                        0,
                        "You pass through the garden door; the magnetic lock resets.",
                    );
                } else {
                    self.message(user,"There is no handle or keyhole. Lure the mouse with cheese and attach a magnet.");
                }
            }
            2864 if state.garden => {
                if !state.diary_read {
                    self.message(
                        user,
                        "You find nothing in the fountain. The diary might explain its secret.",
                    );
                } else if !p.owns(2411) {
                    self.witch_exchange(user, &[], &[(2411, 1)]);
                }
            }
            2863 => {
                if here.x >= 2934 || state.garden && p.count_item(2411) > 0 {
                    let inside = here.x < 2934;
                    self.players.get_mut(user).unwrap().witch_house.shed = inside;
                    self.teleport_player_plane(
                        user,
                        if inside { 2935 } else { 2933 },
                        3463,
                        0,
                        "You pass through the shed door.",
                    );
                } else {
                    self.message(user, "The shed door is locked.");
                }
            }
            _ => self.message(user, "Find your way through the house's security first."),
        }
        true
    }
    /// Intercepts the real ball pickup; the experiment prevents taking it first.
    pub(in crate::world) fn witch_pickup(
        &mut self,
        user: &str,
        x: u16,
        y: u16,
        item: u16,
    ) -> Option<bool> {
        if item != 2407 {
            return None;
        }
        let p = self.players.get(user)?;
        if p.position.plane != 0
            || (x, y) != (2935, 3460)
            || chebyshev(&p.position, &tile(x, y)) > 1
        {
            return Some(false);
        }
        if p.stage(q::ID) != 10 || !p.witch_house.shed {
            return Some(false);
        }
        if p.owns(2407) {
            self.message(user, "You already have the ball.");
            return Some(false);
        }
        if p.witch_house.form == 4 {
            return Some(self.witch_exchange(user, &[], &[(2407, 1)]));
        }
        if p.witch_experiment.is_some() {
            self.message(user, "Finish fighting the experiment first!");
            return Some(false);
        }
        for skill in [
            packets::skill_id::ATTACK,
            packets::skill_id::DEFENCE,
            packets::skill_id::STRENGTH,
            packets::skill_id::RANGED,
            packets::skill_id::MAGIC,
        ] {
            self.players
                .get_mut(user)
                .unwrap()
                .skills
                .drain_level(skill, 5);
            let p = &self.players[user];
            self.send_to(
                user,
                &packets::encode_skill_update(
                    skill,
                    p.skills.levels()[skill],
                    p.skills.xp[skill] as i32,
                ),
            );
        }
        self.message(
            user,
            "The experiment glares at you, weakening your combat skills!",
        );
        self.witch_spawn(user);
        Some(false)
    }
    pub(in crate::world) fn witch_can_attack(&self, user: &str, index: u16) -> bool {
        let Some(n) = self.npcs.iter().find(|n| n.index == index) else {
            return false;
        };
        !(897..=900).contains(&n.npc_id)
            || self.players.get(user).is_some_and(|p| {
                p.witch_experiment == Some(index) && p.witch_house.shed && p.current_hp > 0
            })
    }
    fn witch_spawn(&mut self, user: &str) {
        let p = &self.players[user];
        if p.witch_house.form >= 4 || p.witch_experiment.is_some() {
            return;
        }
        let Some(index) = self.free_npc_index() else {
            return;
        };
        let id = 897 + u16::from(p.witch_house.form);
        let pos = tile(2936, 3463);
        self.npcs.push(LiveNpc {
            index,
            npc_id: id,
            spawn: pos,
            position: pos,
            wander_radius: 0,
            hp: crate::world::npc_def(id).max_hp,
            respawn_at: None,
            wander_cooldown: 0,
            target: Some(user.to_string()),
            poison_severity: 0,
            poison_ticks: 0,
            poison_owner: None,
        });
        self.players.get_mut(user).unwrap().witch_experiment = Some(index);
        self.broadcast(&packets::encode_npc_update(
            &self.npcs.last().unwrap().view(),
        ));
    }
    pub(in crate::world) fn witch_cleanup(&mut self, user: &str) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        if let Some(index) = p.witch_experiment.take() {
            if p.combat_target == Some(index) {
                p.combat_target = None;
            }
            // A later private experiment may immediately reuse this index.
            // Projectiles from the removed incarnation must remain invalid.
            *self.npc_generations.entry(index).or_default() += 1;
            self.npcs.retain(|n| n.index != index);
            self.hexes.remove(&index);
            for seen in self.npc_seen.values_mut() {
                seen.remove(&index);
            }
            self.broadcast(&packets::encode_npc_remove(index));
        }
    }
    pub(in crate::world) fn witch_tick(&mut self) {
        // Nora follows her original east/west track; hedges separate sight sectors.
        let east = self.tick_count % 52 < 26;
        let x = if east {
            2904 + (self.tick_count % 26) as u16
        } else {
            2930 - (self.tick_count % 26) as u16
        };
        if let Some(n) = self.npcs.iter_mut().find(|n| n.npc_id == 896) {
            n.position = tile(x, 3463);
            let view = n.view();
            self.broadcast(&packets::encode_npc_update(&view));
        }
        let users: Vec<String> = self.players.keys().cloned().collect();
        for user in users {
            let p = &self.players[&user];
            if p.witch_mouse_until > 0
                && (p.witch_mouse_until <= self.tick_count
                    || p.position.plane != 0
                    || chebyshev(&p.position, &tile(2903, 3466)) > 8)
            {
                self.players.get_mut(&user).unwrap().witch_mouse_until = 0;
            }
            let p = &self.players[&user];
            if let Some(index) = p.witch_experiment {
                let dead = self
                    .npcs
                    .iter()
                    .find(|n| n.index == index)
                    .is_some_and(|n| !n.alive() || n.hp <= 0);
                let away = p.current_hp <= 0
                    || p.position.plane != 0
                    || !(2934..=2940).contains(&p.position.x)
                    || !(3458..=3467).contains(&p.position.y);
                if !dead
                    && !away
                    && self
                        .hexes
                        .get(&index)
                        .is_none_or(|h| h.frozen_until <= self.tick_count)
                {
                    let target = p.position;
                    let npc = self.npcs.iter().find(|n| n.index == index).unwrap();
                    let map: &dyn crate::movement::TileMap = match &self.terrain {
                        Some(map) => map,
                        None => &crate::movement::OpenWorldMap,
                    };
                    if chebyshev(&npc.position, &target) > 1 {
                        if let Some(next) = crate::movement::approach(map, npc.position, target)
                            .and_then(|path| path.first().copied())
                        {
                            let npc = self.npcs.iter_mut().find(|n| n.index == index).unwrap();
                            npc.position = next;
                            let view = npc.view();
                            self.broadcast(&packets::encode_npc_update(&view));
                        }
                    }
                }
                // A successful transformation is not a departure: retain the
                // old form through its final prepared impact/death. Actual
                // departure still cleans up immediately, including a backlog.
                if dead && !away && self.npc_death_impacts_pending(index) {
                    continue;
                }
                if dead && !away {
                    self.players.get_mut(&user).unwrap().witch_house.form += 1;
                }
                if dead || away {
                    self.witch_cleanup(&user);
                    if dead && !away && self.players[&user].witch_house.form < 4 {
                        self.witch_spawn(&user);
                        let p = self.players.get_mut(&user).unwrap();
                        p.combat_target = p.witch_experiment;
                        let form = p.witch_house.form as usize;
                        self.message(&user, q::FIGHTS[form].text);
                    } else if dead && !away {
                        self.message(
                            &user,
                            "The final wolf form collapses. You can now take the ball.",
                        );
                    }
                }
            }
            let p = &self.players[&user];
            let pos = p.position;
            let sector = [2904, 2907, 2910, 2914, 2918, 2922, 2926, 2928]
                .windows(2)
                .any(|s| (s[0]..=s[1]).contains(&x) && (s[0]..=s[1]).contains(&pos.x));
            if p.witch_house.garden
                && pos.plane == 0
                && (3461..=3465).contains(&pos.y)
                && sector
                && (pos.x == x || east && pos.x > x || !east && pos.x < x)
            {
                let p = self.players.get_mut(&user).unwrap();
                for item in [2407, 2409, 2411] {
                    remove_items(p, item, 1);
                }
                p.witch_house.house = false;
                p.witch_house.garden = false;
                p.witch_house.shed = false;
                p.witch_house.magnet_attached = false;
                p.witch_mouse_until = 0;
                self.witch_cleanup(&user);
                self.send_item_panels(&user);
                self.teleport_player_plane(&user,2900,3473,0,"Stop! Thief! Nora spots you and teleports you outside, reclaiming the ball and keys.");
            }
        }
        if self.tick_count % 5 == 0 {
            for item in ground() {
                if !self
                    .ground_items
                    .iter()
                    .any(|g| g.item_id == item.item_id && g.position == item.position)
                {
                    self.spawn_ground_item(item.item_id, 1, item.position);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests;
