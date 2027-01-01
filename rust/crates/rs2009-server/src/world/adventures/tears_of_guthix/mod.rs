//! Source quest and timed activity. Object clicks offer the inventory item
//! instead of item-on-scenery. Juna keeps the quest bowl.
use super::*;
use rs2009_protocol::adventures::tears_of_guthix as q;
mod minigame;
mod state;
mod supplies;
#[cfg(test)]
mod tests;
pub(crate) use state::Session;
use state::*;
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
        .chain(
            q::WALLS
                .iter()
                .enumerate()
                .filter(move |_| objects)
                .map(|(i, &(x, y))| (wall_id(i, walls(0)[i]), Position { x, y, plane: 2 })),
        )
}
fn pack(p: &Player, id: u16) -> u32 {
    p.inventory
        .iter()
        .filter(|s| s.id == id)
        .map(|s| s.amount)
        .sum()
}
impl WorldState {
    fn tears_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| pack(p, id) < n) {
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
    /// Physical access and forced activity movement, not a spell teleport.
    fn tears_move(&mut self, user: &str, pos: Position, line: &str) {
        let p = self.players.get_mut(user).unwrap();
        p.cancel_route();
        p.walk_target = None;
        p.combat_target = None;
        p.skill_action = None;
        p.dialogue = None;
        p.position = pos;
        self.send_to(user, &packets::encode_player_pos(pos.x, pos.y, pos.plane));
        self.update_darkness(user);
        if !line.is_empty() {
            self.message(user, line);
        }
    }
    fn tears_menu(&mut self, user: &str, node: u8, line: &str, choices: &[&str]) {
        let p = self.players.get_mut(user).unwrap();
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.pending_farm = None;
        p.pending_travel = None;
        p.shop_open = None;
        p.dialogue = Some((u16::MAX, q::ID, node));
        self.send_to(
            user,
            &packets::encode_dialogue(&packets::DialogueView {
                npc_index: u16::MAX,
                name: "Juna".into(),
                line: line.into(),
                options: choices.iter().map(|s| s.to_string()).collect(),
            }),
        );
    }
    fn tears_juna(&mut self, user: &str) {
        match self.players[user].stage(q::ID) {
            0=>self.tears_menu(user,0,"Tell me a story. I have guarded the Tears of Guthix for three thousand years. Entertain me and I will let you drink their power of balance.",&["Tell Juna a story of my adventures.","Not now.","What are the Tears of Guthix?"]),
            1=>self.tears_menu(user,1,"Make a bowl from the magical stone in the cave south of the chasm. I will keep it so that you may collect the tears many times.",&["Give Juna the stone bowl.","Not now.","How do I reach the cave?"]),
            100=>self.tears_menu(user,100,"Tell me a story. Blue streams add tears; green streams take tears away. The tears strengthen the skill in which you have the least experience.",&["Tell Juna a story and collect tears.","Not now."]),
            _=>self.message(user,"Speak to Juna again after your quest record has been recovered."),
        }
    }
    pub(in crate::world) fn tears_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        let Some(p) = self.players.get(user) else {
            return;
        };
        let valid = index == u16::MAX
            && p.dialogue == Some((index, q::ID, node))
            && p.stage(q::ID) == node
            && p.tutorial_step.is_none()
            && p.current_hp > 0
            && p.tears_session.is_none()
            && p.position.plane == 2
            && chebyshev(
                &p.position,
                &Position {
                    x: q::JUNA.x,
                    y: q::JUNA.y,
                    plane: 2,
                },
            ) <= 1;
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        if !valid {
            return;
        }
        if choice == 2 && node == 1 {
            self.message(user,"Light-creatures follow gem-coloured beams. Fit a sapphire into a bullseye lantern, fill it with distilled swamp-tar oil, light it, and offer its beam to a light-creature.");
            return;
        }
        if choice == 2 && node == 0 {
            self.message(user,"Guthix wept for the damage of the Godwars, and the rocks wept with him. Their tears carry a little of his power. Juna guards them and judges those who seek them.");
            return;
        }
        if choice != 0 {
            return;
        }
        match node {
            0 => {
                if let Err(msg) = self.players[user].can_start(&q::QUEST) {
                    self.message(user, &msg);
                    return;
                }
                let p = self.players.get_mut(user).unwrap();
                p.quests.insert(q::ID, 1);
                p.tears_of_guthix.source_stages = true;
                self.send_quest_list(user);
                self.message(user,"You tell Juna stories of your adventures. She is entertained, but first asks for a bowl mined and carved from the magical stone south of the chasm.");
            }
            1 => {
                if !self.tears_exchange(user, &[(4704, 1)], &[]) {
                    return;
                }
                let p = self.players.get_mut(user).unwrap();
                p.quests.insert(q::ID, 100);
                p.quest_points = p.quest_points.saturating_add(1);
                self.award_xp(user, packets::skill_id::CRAFTING, 1000.0);
                self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                self.send_quest_list(user);
                self.message(user,"Quest complete: Tears of Guthix. You gain 1 quest point and 1,000 Crafting XP. Juna keeps the bowl. Tell her another story to collect tears for the first time.");
            }
            100 => self.tears_start(user, unix_seconds()),
            _ => {}
        }
    }
    pub(in crate::world) fn tears_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if id != 2021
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
        if self.approach_interaction(user, pos, crate::player::Interaction::Talk(index), None) {
            return true;
        }
        let p = &self.players[user];
        if p.tutorial_step.is_some()
            || p.current_hp <= 0
            || p.position.plane != 2
            || chebyshev(&p.position, &pos) > 3
            || p.tears_session.is_some()
        {
            return true;
        }
        if pack(p, 4702) == 0 {
            self.message(user,"Offer the light-creature the beam of a lit sapphire lantern. An ordinary bullseye lantern will not attract it.");
            return true;
        }
        let dest = if p.position.y > 9516 {
            Position {
                x: 3229,
                y: 9504,
                plane: 2,
            }
        } else {
            Position {
                x: 3228,
                y: 9527,
                plane: 2,
            }
        };
        self.tears_move(
            user,
            dest,
            "The light-creature is drawn to the sapphire beam and carries you across the chasm.",
        );
        true
    }
    pub(in crate::world) fn tears_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
        let wall = q::WALLS
            .iter()
            .position(|&(x, y)| pos == Position { x, y, plane: 2 });
        let is_wall = wall.is_some() && matches!(id,6660..=6663|6665..=6667);
        if !is_wall && !sites(true).any(|s| s == (id, pos)) {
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
            || p.current_hp <= 0
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 1
        {
            return true;
        }
        if p.tears_session.is_some() {
            if is_wall {
                self.tears_collect(user, wall.unwrap());
            }
            return true;
        }
        self.players.get_mut(user).unwrap().dialogue = None;
        match id {
            31302 | 31303 => self.tears_juna(user),
            5947 => {
                if !self.players[user].tears_of_guthix.rope_attached {
                    if !self.tears_exchange(user, &[(954, 1)], &[]) {
                        return true;
                    }
                    self.players
                        .get_mut(user)
                        .unwrap()
                        .tears_of_guthix
                        .rope_attached = true;
                }
                self.tears_move(
                    user,
                    Position {
                        x: 3168,
                        y: 9572,
                        plane: 0,
                    },
                    "You descend the rope into the swamp caves.",
                );
            }
            5946 => self.tears_move(
                user,
                Position {
                    x: 3169,
                    y: 3172,
                    plane: 0,
                },
                "You climb the rope to Lumbridge swamp.",
            ),
            5949 => {
                let y = if self.players[user].position.y > 9555 {
                    9554
                } else {
                    9557
                };
                self.tears_move(
                    user,
                    Position {
                        x: 3221,
                        y,
                        plane: 0,
                    },
                    "You jump across the stream.",
                );
            }
            32944 => self.tears_move(
                user,
                Position {
                    x: 3219,
                    y: 9532,
                    plane: 2,
                },
                "You enter the Tears of Guthix cavern.",
            ),
            6658 => self.tears_move(
                user,
                Position {
                    x: 3226,
                    y: 9542,
                    plane: 0,
                },
                "You return to the swamp caves.",
            ),
            6673 => {
                let x = if self.players[user].position.x > 3240 {
                    3239
                } else {
                    3241
                };
                self.tears_move(
                    user,
                    Position {
                        x,
                        y: 9527,
                        plane: 2,
                    },
                    "You climb across the rocks.",
                );
            }
            6672 if self.players[user].position.x > 3239 => self.message(
                user,
                "These rocks are too uneven to climb up from this side.",
            ),
            6672 => self.tears_move(
                user,
                Position {
                    x: 3241,
                    y: 9525,
                    plane: 2,
                },
                "You climb down the rocks.",
            ),
            6669..=6671 => {
                let p = &self.players[user];
                if p.owns(4703) || p.owns(4704) {
                    self.message(
                        user,
                        "You have already mined some stone. Check your pack or bank.",
                    );
                } else if p.skills.levels()[packets::skill_id::MINING] < 20 || !supplies::pickaxe(p)
                {
                    self.message(user, "You need level 20 Mining and a pickaxe you can use.");
                } else {
                    self.tears_exchange(user, &[], &[(4703, 1)]);
                }
            }
            5909 => self.tears_oil(user),
            _ => {}
        }
        true
    }
}
fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub(in crate::world) fn ground_items() -> impl Iterator<Item = crate::world::GroundItem> {
    q::TAR.iter().map(|&(x, y)| crate::world::GroundItem {
        item_id: 1939,
        amount: 1,
        position: Position { x, y, plane: 0 },
        despawn_at: u64::MAX,
    })
}
/// Curated native collision boundary for the south island. Physical creature
/// transport uses tears_move, so ordinary walking cannot skip either flight.
/// Apply to every proposed route step, including queued interactions.
pub(in crate::world) fn step_allowed(p: &Player, to: Position) -> bool {
    let south = |pos: Position| {
        pos.plane == 2 && (3216..=3234).contains(&pos.x) && (9488..=9516).contains(&pos.y)
    };
    if south(p.position) != south(to) {
        return false;
    }
    if inside(to) && p.tears_session.is_none() {
        return false;
    }
    !p.tears_session
        .as_ref()
        .is_some_and(|s| s.phase != Phase::Collecting)
}
