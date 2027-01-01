//! Original Golem quest. Native menus offer item-on-NPC/scenery actions.
use super::*;
use rs2009_protocol::adventures::golem as q;
mod supplies;
#[cfg(test)]
mod tests;
#[derive(Debug, Clone, Default)]
pub(crate) struct Encounter {
    pub dialogue_generation: u64,
    pending: Option<Pending>,
    next_pick: u64,
    menu_origin: Option<Position>,
}
#[derive(Debug, Clone)]
struct Pending {
    due: u64,
    origin: Position,
    target: Position,
    feather: Option<(u16, u64)>,
    resource: u16,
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
pub(in crate::world) fn ground_items() -> impl Iterator<Item = crate::world::GroundItem> {
    q::GROUND
        .iter()
        .map(|&(id, x, y)| crate::world::GroundItem {
            item_id: id,
            amount: 1,
            position: tile(x, y),
            despawn_at: u64::MAX,
        })
}
fn near(p: &Player, pos: Position, range: i32) -> bool {
    p.current_hp > 0
        && p.tutorial_step.is_none()
        && p.position.plane == pos.plane
        && chebyshev(&p.position, &pos) <= range
}
fn lair(pos: Position) -> bool {
    pos.plane == 0 && (3537..=3567).contains(&pos.x) && (4935..=4965).contains(&pos.y)
}
fn portal_chamber(pos: Position) -> bool {
    pos.plane == 0 && (2704..=2735).contains(&pos.x) && (4911..=4927).contains(&pos.y)
}
/// The native map has no instance collision for the sealed north chamber.
pub(in crate::world) fn step_allowed(p: &Player, to: Position) -> bool {
    if lair(to) && !lair(p.position) {
        return false;
    }
    !portal_chamber(to) || portal_chamber(p.position) || p.golem.door_open
}
pub(in crate::world) fn rotations_solved(rotations: [u8; 4], placed: bool) -> bool {
    placed && rotations == [1, 1, 0, 0]
}
impl WorldState {
    fn golem_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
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
                self.message(user, "Free space in your inventory and try again.");
                return false;
            }
        }
        self.send_item_panels(user);
        true
    }
    fn golem_stage(&mut self, user: &str, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.quests.insert(q::ID, stage);
        p.golem.source_stages = true;
        self.send_quest_list(user);
    }
    fn golem_menu(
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
        p.golem_trial.menu_origin = (index == u16::MAX).then_some(p.position);
        p.golem_trial.dialogue_generation = self.npc_generations.get(&index).copied().unwrap_or(0);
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
    fn golem_move(&mut self, user: &str, dest: Position, line: &str) {
        self.golem_cleanup(user);
        self.teleport_player_plane(user, dest.x, dest.y, dest.plane, line);
    }
    pub(in crate::world) fn golem_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !q::ACTORS.iter().any(|(s, _)| s.id == id) {
            return false;
        }
        // The museum curator also supplies The Digsite's reference.
        // Offer Golem's key only while the portal investigation needs it.
        if id == 646
            && !self
                .players
                .get(user)
                .is_some_and(|p| (3..=8).contains(&p.stage(q::ID)) && p.stage(29) != 1)
        {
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
        if self.approach_interaction(user, pos, crate::player::Interaction::Talk(index), None) {
            return true;
        }
        if !near(&self.players[user], pos, 3) {
            return true;
        }
        if self.players[user].golem_trial.pending.is_some() {
            return true;
        }
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        match id {
            1907 => match stage {
                0 => self.golem_menu(user,index,0,"Clay golem","The golem is severely damaged and its task remains incomplete.",&["Offer to repair the golem.","Leave."]),
                1 => self.golem_menu(user,index,1,"Clay golem","The cracks need soft clay. Four pieces will repair the golem.",&["Apply one piece of soft clay.","Leave."]),
                2 => self.golem_menu(user,index,2,"Clay golem","The repaired golem must defeat the great demon that attacked Uzer. It asks you to open the portal.",&["Ask about the portal and demon.","Leave."]),
                3 => self.message(user,"Recover the missing statuette from Varrock museum, insert it in the empty alcove and turn all four statuettes to open the portal."),
                4..=6 => self.golem_menu(user,index,stage,"Clay golem","You explain that the demon is dead. The golem insists its task is incomplete.",&["Try to convince the golem.","Leave."]),
                7 => self.golem_menu(user,index,7,"Clay golem","The golem needs new instructions. Varmen's notes describe how to open its skull and write a programme.",&["Use the strange implement.","Leave."]),
                8 => self.golem_menu(user,index,8,"Clay golem","The golem's skull is open and ready for a new programme.",&["Insert the golem programme.","Leave."]),
                100 => self.message(user,"The golem's task is complete and its mind is at rest."),
                _ => {}
            },
            646 => self.golem_menu(user,index,100,"Curator Haig Halen","The Uzer statuette is in the display case upstairs. The curator refuses to lend it for opening a demon's portal.",&["Pickpocket the tiny key.","Leave."]),
            1911 => self.golem_menu(user,index,101,"Desert phoenix","The phoenix has brilliant tail feathers.",&["Grab a tail feather.","Leave."]),
            1912 => self.message(user,"Elissa's late husband Varmen explored Uzer. His expedition notes are in a bookcase in the Exam Centre library. The statuette is in Varrock museum."),
            _ => {}
        }
        true
    }
    pub(in crate::world) fn golem_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        let Some(p) = self.players.get(user) else {
            return;
        };
        let expected = match node {
            0..=8 => Some(1907),
            100 => Some(646),
            101 => Some(1911),
            _ => None,
        };
        let npc_valid = expected.is_some_and(|id| {
            self.npcs.iter().any(|n| {
                n.index == index
                    && n.npc_id == id
                    && n.alive()
                    && near(p, n.position, 3)
                    && sites(false).any(|s| s == (id, n.spawn))
            })
        }) && self.npc_generations.get(&index).copied().unwrap_or(0)
            == p.golem_trial.dialogue_generation;
        let local_valid = index == u16::MAX
            && p.golem_trial.menu_origin == Some(p.position)
            && match node {
                150..=152 => near(p, tile(3213, 3424), 1),
                200..=209 => {
                    p.inventory_count(4616) > 0 && p.current_hp > 0 && p.tutorial_step.is_none()
                }
                _ => false,
            };
        let valid = p.dialogue == Some((index, q::ID, node))
            && (npc_valid || local_valid)
            && (node > 8 || p.stage(q::ID) == node)
            && p.golem_trial.pending.is_none();
        self.players.get_mut(user).unwrap().dialogue = None;
        self.players.get_mut(user).unwrap().golem_trial.menu_origin = None;
        self.close_dialogue(user);
        if !valid || choice != 0 {
            return;
        }
        match node {
            0 => {
                if let Err(msg) = self.players[user].can_start(&q::QUEST) {
                    self.message(user, &msg);
                    return;
                }
                self.golem_stage(user, 1);
            }
            1 => {
                if !self.golem_exchange(user, &[(1761, 1)], &[]) {
                    return;
                }
                let p = self.players.get_mut(user).unwrap();
                p.golem.clay_used = p.golem.clay_used.saturating_add(1).min(4);
                let used = p.golem.clay_used;
                self.message(
                    user,
                    &format!("You repair the golem with soft clay ({used}/4)."),
                );
                if used == 4 {
                    self.golem_stage(user, 2);
                }
            }
            2 => self.golem_stage(user, 3),
            4..=6 => self.golem_stage(user, node + 1),
            7 => {
                let p = &self.players[user];
                if !p.golem.notes_read || p.inventory_count(4619) == 0 {
                    self.message(user, "Read Varmen's notes and bring the strange implement.");
                    return;
                }
                self.golem_stage(user, 8);
                self.message(user, "The strange implement hinges open the golem's skull.");
            }
            8 => {
                if self.players[user].inventory_count(4624) == 0 {
                    self.message(user, "Bring the golem programme.");
                    return;
                }
                // Upstream's dialogue does not remove the programme. The stage
                // transition is the once-only reward guard.
                self.golem_stage(user, 100);
                let p = self.players.get_mut(user).unwrap();
                p.quest_points = p.quest_points.saturating_add(1);
                self.award_xp(user, packets::skill_id::CRAFTING, 1000.0);
                self.award_xp(user, packets::skill_id::THIEVING, 1000.0);
                self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                self.message(user,"Quest complete. The Golem awards 1 quest point, 1,000 Crafting XP and 1,000 Thieving XP.");
            }
            100 => {
                if !self.players[user].owns(4617) {
                    self.golem_exchange(user, &[], &[(4617, 1)]);
                }
            }
            101 => {
                if !self.players[user].golem.notes_read {
                    self.message(user, "You have no reason to take a phoenix feather.");
                    return;
                }
                let target = self
                    .npcs
                    .iter()
                    .find(|n| n.index == index)
                    .unwrap()
                    .position;
                let p = self.players.get_mut(user).unwrap();
                p.golem_trial.pending = Some(Pending {
                    due: self.tick_count + 3,
                    origin: p.position,
                    target,
                    feather: Some((
                        index,
                        self.npc_generations.get(&index).copied().unwrap_or(0),
                    )),
                    resource: 0,
                });
                self.message(user, "You attempt to grab a phoenix tail feather.");
            }
            150..=152 => {
                let (empty, full) =
                    [(1925, 1929), (1923, 1921), (1935, 1937)][(node - 150) as usize];
                self.golem_exchange(user, &[(empty, 1)], &[(full, 1)]);
            }
            200..=208 => self.golem_notes_page(user, node + 1),
            209 => {
                self.players.get_mut(user).unwrap().golem.notes_read = true;
                self.send_quest_list(user);
                self.message(user,"You finish Varmen's notes. Magical instructions use papyrus, natural ink and a phoenix tail feather.");
            }
            _ => {}
        }
    }
    pub(in crate::world) fn golem_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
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
        if self.players[user].golem_trial.pending.is_some() {
            return true;
        }
        self.players.get_mut(user).unwrap().dialogue = None;
        self.players.get_mut(user).unwrap().golem_trial.menu_origin = None;
        let p = &self.players[user];
        match id {
            34978 => self.golem_move(
                user,
                tile(2722, 4886),
                "You descend into the temple of Uzer.",
            ),
            6372 => self.golem_move(user, tile(3491, 3090), "You climb back to Uzer."),
            61670 => self.golem_move(
                user,
                Position {
                    x: 3258,
                    y: 3451,
                    plane: 1,
                },
                "You climb to the museum's upper floor.",
            ),
            61671 => self.golem_move(
                user,
                tile(3258, 3451),
                "You return to the museum's ground floor.",
            ),
            35226 => {
                if p.golem.letter_read && !p.owns(4616) {
                    self.golem_exchange(user, &[], &[(4616, 1)]);
                } else {
                    self.message(user,"You find nothing else of interest. Elissa's letter from Uzer mentions these notes.");
                }
            }
            24627 => {
                if p.inventory_count(4617) == 0 {
                    self.message(user, "You need the tiny key to open the case.");
                } else if !p.owns(4618) && !p.golem.statuette_placed {
                    self.golem_exchange(user, &[], &[(4618, 1)]);
                }
            }
            6309 => {
                if !p.golem.statuette_placed && self.golem_exchange(user, &[(4618, 1)], &[]) {
                    self.players.get_mut(user).unwrap().golem.statuette_placed = true;
                    self.golem_check_door(user);
                }
            }
            6303..=6306 => {
                if p.golem.door_open {
                    self.message(user, "The portal door is already open.");
                    return true;
                }
                if id == 6306 && !p.golem.statuette_placed {
                    self.message(user, "The last statuette is missing.");
                    return true;
                }
                self.golem_initialize_rotations(user);
                let i = (id - 6303) as usize;
                let p = self.players.get_mut(user).unwrap();
                p.golem.rotations[i] ^= 1;
                let dir = if p.golem.rotations[i] == 0 {
                    "right"
                } else {
                    "left"
                };
                self.message(user, &format!("You turn the statuette to the {dir}."));
                self.golem_check_door(user);
            }
            6364 => {
                if !p.golem.door_open {
                    self.message(user, "The door is sealed. Turn the four statuettes.");
                } else {
                    if !p.golem.seen_demon {
                        self.players.get_mut(user).unwrap().golem.seen_demon = true;
                        self.message(user,"A colossal horned skeleton dominates the room. The demon is already dead.");
                    }
                    if self.players[user].stage(q::ID) == 3 {
                        self.golem_stage(user, 4);
                    }
                    self.golem_move(user, tile(3552, 4948), "You step into the portal.");
                }
            }
            6282 => self.golem_move(
                user,
                tile(2722, 4911),
                "You return through the portal to Uzer.",
            ),
            6301 => self.golem_gems(user),
            2108 | 6311 => {
                if p.golem_trial.pending.is_some() || self.tick_count < p.golem_trial.next_pick {
                    return true;
                }
                if !self
                    .objects
                    .iter()
                    .any(|o| o.obj_id == id && o.position == pos && o.ready())
                {
                    return true;
                }
                if id == 2108 && !supplies::pickaxe(p) {
                    self.message(user, "Bring a pickaxe suitable for your Mining level.");
                    return true;
                }
                let p = self.players.get_mut(user).unwrap();
                p.golem_trial.pending = Some(Pending {
                    due: self.tick_count + if id == 2108 { 3 } else { 1 },
                    origin: p.position,
                    target: pos,
                    feather: None,
                    resource: id,
                });
                p.golem_trial.next_pick = self.tick_count + 3;
            }
            879 => {
                let p = &self.players[user];
                let vessel = [(1925, 150), (1923, 151), (1935, 152)]
                    .into_iter()
                    .find(|(id, _)| p.inventory_count(*id) > 0);
                if let Some((_, node)) = vessel {
                    self.golem_menu(
                        user,
                        u16::MAX,
                        node,
                        "Fountain",
                        "Fill the carried vessel with water.",
                        &["Fill one vessel.", "Leave."],
                    );
                } else {
                    self.message(user, "Bring an empty bucket, bowl or jug.");
                }
            }
            _ => {}
        }
        true
    }
    fn golem_initialize_rotations(&mut self, user: &str) {
        let p = self.players.get_mut(user).unwrap();
        if !p.golem.rotations_initialized {
            p.golem.rotations = std::array::from_fn(|_| rand::thread_rng().gen_range(0..2));
            p.golem.rotations_initialized = true;
        }
    }
    fn golem_check_door(&mut self, user: &str) {
        self.golem_initialize_rotations(user);
        let p = self.players.get_mut(user).unwrap();
        if !p.golem.door_open && rotations_solved(p.golem.rotations, p.golem.statuette_placed) {
            p.golem.door_open = true;
            self.message(user, "The door grinds open.");
        }
        self.send_quest_list(user);
    }
    fn golem_gems(&mut self, user: &str) {
        let p = &self.players[user];
        if p.golem.gems_taken {
            self.message(user, "The throne's gems have already been removed.");
            return;
        }
        if p.inventory_count(2347) == 0 || p.inventory_count(1755) == 0 {
            self.message(user, "You need a hammer and chisel.");
            return;
        }
        if p.inventory.len() > 22 {
            self.message(user, "You need six free inventory spaces.");
            return;
        }
        if self.golem_exchange(user, &[], &[(1607, 2), (1605, 2), (1603, 2)]) {
            self.players.get_mut(user).unwrap().golem.gems_taken = true;
            self.send_quest_list(user);
            self.message(user, "You prise six gems from the demon's throne.");
        }
    }
    pub(in crate::world) fn golem_tick(&mut self) {
        // Source letter timer is zero; the implement timer is two. Missing
        // spawns are replenished on the native global tick cadence.
        for &(id, x, y) in q::GROUND {
            if id == 4619 && self.tick_count % 2 != 0 {
                continue;
            }
            let pos = tile(x, y);
            if !self
                .ground_items
                .iter()
                .any(|g| g.item_id == id && g.position == pos && g.amount > 0)
            {
                self.spawn_ground_item(id, 1, pos);
                self.ground_items.last_mut().unwrap().despawn_at = u64::MAX;
            }
        }
        let users: Vec<_> = self.players.keys().cloned().collect();
        for user in users {
            let p = &self.players[&user];
            let Some(action) = p.golem_trial.pending.clone() else {
                continue;
            };
            if p.position != action.origin || !near(p, action.target, 3) {
                self.golem_cleanup(&user);
                continue;
            }
            if self.tick_count < action.due {
                continue;
            }
            self.players.get_mut(&user).unwrap().golem_trial.pending = None;
            if let Some((index, generation)) = action.feather {
                let p = &self.players[&user];
                if !p.golem.notes_read
                    || self.npc_generations.get(&index).copied().unwrap_or(0) != generation
                    || !self.npcs.iter().any(|n| {
                        n.index == index
                            && n.npc_id == 1911
                            && n.alive()
                            && near(p, n.position, 3)
                            && sites(false).any(|s| s == (1911, n.spawn))
                    })
                {
                    continue;
                }
                self.golem_exchange(&user, &[], &[(4621, 1)]);
            } else {
                let Some(i) = self.objects.iter().position(|o| {
                    o.obj_id == action.resource && o.position == action.target && o.ready()
                }) else {
                    continue;
                };
                if !near(&self.players[&user], action.target, 1) {
                    continue;
                }
                let clay = action.resource == 2108;
                if clay && !supplies::pickaxe(&self.players[&user]) {
                    continue;
                }
                if self.golem_exchange(&user, &[], &[(if clay { 434 } else { 4620 }, 1)]) {
                    self.objects[i].respawn_at = Some(self.tick_count + if clay { 1 } else { 30 });
                    self.broadcast(&packets::encode_object_update(&self.objects[i].view()));
                    if clay {
                        self.award_xp(&user, packets::skill_id::MINING, 5.0);
                    }
                }
            }
        }
    }
    pub(in crate::world) fn golem_cleanup(&mut self, user: &str) {
        if let Some(p) = self.players.get_mut(user) {
            p.golem_trial.pending = None;
            p.golem_trial.menu_origin = None;
            if p.dialogue.is_some_and(|(_, id, _)| id == q::ID) {
                p.dialogue = None;
            }
        }
    }
}
