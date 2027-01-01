//! Original Dig Site stages and inventory puzzles through validated public menus.
use super::*;
use rs2009_protocol::adventures::digsite as q;
#[cfg(test)]
mod tests;
#[derive(Debug, Clone, Default)]
pub(crate) struct Interaction {
    menu: Option<Menu>,
    blast: Option<(u64, Position)>,
    next_gather: u64,
}
#[derive(Debug, Clone)]
struct Menu {
    origin: Position,
    stage: u8,
    actor: Option<(u16, u16, u64)>,
    object: Option<(u16, Position)>,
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
        .map(|&(item_id, x, y)| crate::world::GroundItem {
            item_id,
            amount: 1,
            position: tile(x, y),
            despawn_at: u64::MAX,
        })
}
fn near(p: &Player, pos: Position, range: i32) -> bool {
    p.current_hp > 0
        && p.tutorial_step.is_none()
        && p.tears_session.is_none()
        && p.position.plane == pos.plane
        && chebyshev(&p.position, &pos) <= range
}
fn cavern(p: Position) -> bool {
    p.plane == 0 && (3340..=3385).contains(&p.x) && (9806..=9840).contains(&p.y)
}
fn altar(p: Position) -> bool {
    p.plane == 0 && (3340..=3385).contains(&p.x) && (9740..=9778).contains(&p.y)
}
/// Open native geometry must not bypass the shafts or the explosion.
pub(in crate::world) fn step_allowed(p: &Player, to: Position) -> bool {
    (!cavern(to) || cavern(p.position)) && (!altar(to) || altar(p.position) && p.stage(q::ID) >= 11)
}
impl Player {
    pub(crate) fn migrate_digsite(s: &mut rs2009_db::saves::PlayerSave) {
        if !s.digsite.source_stages {
            s.quests.retain(|&(id, stage)| id != q::ID || stage == 100);
            s.digsite = rs2009_db::saves::Digsite {
                source_stages: true,
                ..Default::default()
            };
            if cavern(s.position) || altar(s.position) {
                s.position = tile(3354, 3417);
            }
        }
        s.quests
            .retain(|&(id, stage)| id != q::ID || stage <= 11 || stage == 100);
        s.digsite.students_requested &= 7;
        for a in &mut s.digsite.answers {
            *a &= 7;
        }
    }
}
impl WorldState {
    pub(in crate::world) fn digsite_cleanup(&mut self, user: &str) {
        if let Some(p) = self.players.get_mut(user) {
            p.digsite_trial.menu = None;
            p.digsite_trial.blast = None;
            if p.dialogue.is_some_and(|(_, id, _)| id == q::ID) {
                p.dialogue = None;
            }
        }
    }
    fn digsite_stage(&mut self, user: &str, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.quests.insert(q::ID, stage);
        p.digsite.source_stages = true;
        self.send_quest_list(user);
    }
    fn digsite_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| p.inventory_count(id) < n) {
            self.message(
                user,
                "Carry the required unnoted supplies in your backpack.",
            );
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
                self.message(user, "Free space in your backpack and try again.");
                return false;
            }
        }
        self.send_item_panels(user);
        true
    }
    fn digsite_menu(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        object: Option<(u16, Position)>,
        name: &str,
        line: &str,
        options: &[&str],
    ) {
        self.golem_cleanup(user);
        self.tribal_cleanup(user);
        let actor = self.npcs.iter().find(|n| n.index == index).map(|n| {
            (
                index,
                n.npc_id,
                self.npc_generations.get(&index).copied().unwrap_or(0),
            )
        });
        let p = self.players.get_mut(user).unwrap();
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.pending_farm = None;
        p.pending_travel = None;
        p.shop_open = None;
        p.digsite_trial.blast = None;
        p.digsite_trial.menu = Some(Menu {
            origin: p.position,
            stage: p.stage(q::ID),
            actor,
            object,
        });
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
    pub(in crate::world) fn digsite_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !q::ACTORS.iter().any(|(s, _)| s.id == id) {
            return false;
        }
        if id == 646
            && !(self.players[user].stage(q::ID) == 1
                || self.players[user].stage(q::ID) == 2 && !self.players[user].owns(683))
        {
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
        if self.approach_interaction(user, pos, crate::player::Interaction::Talk(index), None) {
            return true;
        }
        if !near(&self.players[user], pos, 3) {
            return true;
        }
        let stage = self.players[user].stage(q::ID);
        let (node,line,options): (u8,&str,&[&str])=match id {
            618|4566|4567=>(0,match stage {0=>"To study here you need 10 Agility, 10 Herblore and 25 Thieving. Have the curator approve my letter.",1=>"Take the unstamped letter to the Varrock Museum curator.",2=>"Return the curator's sealed recommendation.",3..=5=>"Study with all three students before taking each Earth Sciences exam.",_=>"You have passed your Earth Sciences exams. Put your learning to use at the site."}, &["Apply / return letter / take exam.","Replace a lost trowel.","Leave."]),
            646=>(1,"I can approve the examiner's unstamped letter.",&["Present the unstamped letter.","Leave."]),
            615=>(2,"I lost an animal skull; a workman may have it. Help me and I will share my exam notes.",&["Ask for this exam's notes / return the skull.","Leave."]),
            617=>(3,"My teddy is lost by the large urns. For the final exam, I would also like a cut or uncut opal.",&["Ask for notes / return the teddy or opal.","Leave."]),
            616=>(4,"I lost my special cup near the panning site. Recover it and I will share my notes.",&["Ask for this exam's notes / return the cup.","Leave."]),
            620=>(5,"Bring me a cup of tea, then use an empty panning tray at the river and search the full tray.",&["Give a cup of tea.","Leave."]),
            613=>(6,"The expert's invitation permits the private shafts. Workmen also carry useful tools.",&["Present the expert's invitation.","Pickpocket an animal skull.","Pickpocket a specimen brush.","Pickpocket a rope.","Leave."]),
            619=>(7,"Show me your ancient talisman, stone tablet, unidentified liquid or chemical powder.",&["Show the ancient talisman.","Show the stone tablet.","Identify liquid.","Identify powder.","Replace a lost invitation."]),
            614=>(8,"A previous worker left a chemical recipe in the other shaft. I can lend you his chest key.",&["Ask how to move the rocks / request key.","Leave."]),
            _=>return false,
        };
        let name = q::ACTORS.iter().find(|(s, _)| s.id == id).unwrap().0.label;
        self.digsite_menu(user, index, node, None, name, line, options);
        true
    }
    fn digsite_question(&mut self, user: &str, index: u16, n: usize) {
        let mut answers = q::ANSWERS[n];
        if self.players[user].digsite.answers[n / 3] & (1 << q::TEACHERS[n]) == 0 {
            answers[q::CORRECT[n] as usize] = [
                "Study gardening and fruit.",
                "Only miners and their escorts.",
                "Wear heat resistant clothes.",
                "Clean and cut samples before transport.",
                "Never handle finds.",
                "Strike repeatedly until powdered.",
                "Mix all samples together.",
                "Brush quickly with a wet brush.",
                "Never take bones from the site.",
            ][n];
        }
        self.digsite_menu(
            user,
            index,
            20 + n as u8,
            None,
            "Examiner",
            q::QUESTIONS[n],
            &answers,
        );
    }
    fn digsite_gather(&mut self, user: &str, give: &[(u16, u32)]) -> bool {
        if self.tick_count < self.players[user].digsite_trial.next_gather {
            self.message(user, "Wait a moment before gathering again.");
            return false;
        }
        if !self.digsite_exchange(user, &[], give) {
            return false;
        }
        self.players
            .get_mut(user)
            .unwrap()
            .digsite_trial
            .next_gather = self.tick_count + 3;
        true
    }
    pub(in crate::world) fn digsite_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        if p.dialogue != Some((index, q::ID, node)) {
            return;
        }
        p.dialogue = None;
        let Some(menu) = p.digsite_trial.menu.take() else {
            return;
        };
        self.close_dialogue(user);
        let p = &self.players[user];
        if !near(p, menu.origin, 0) || p.stage(q::ID) != menu.stage {
            return;
        }
        if let Some((i, id, generation)) = menu.actor {
            if i != index
                || !self.npcs.iter().any(|n| {
                    n.index == i
                        && n.npc_id == id
                        && n.alive()
                        && near(p, n.position, 3)
                        && sites(false).any(|s| s == (id, n.spawn))
                })
                || self.npc_generations.get(&i).copied().unwrap_or(0) != generation
            {
                return;
            }
        } else if index != u16::MAX {
            return;
        }
        if let Some((id, pos)) = menu.object {
            if !near(p, pos, 1)
                || !self
                    .objects
                    .iter()
                    .any(|o| o.obj_id == id && o.position == pos && o.ready())
            {
                return;
            }
        }
        let stage = p.stage(q::ID);
        match node {
            0 if choice == 0 => match stage {
                0 => {
                    if let Err(reason) = p.can_start(&q::QUEST) {
                        self.message(user, &reason);
                        return;
                    }
                    if self.digsite_exchange(user, &[], &[(682, 1)]) {
                        self.digsite_stage(user, 1);
                    }
                }
                1 => {
                    if !p.owns(682) {
                        self.digsite_exchange(user, &[], &[(682, 1)]);
                    }
                }
                2 => {
                    if self.digsite_exchange(user, &[(683, 1)], &[]) {
                        self.digsite_stage(user, 3);
                    } else {
                        self.message(user, "The curator can replace a lost sealed letter.");
                    }
                }
                3..=5 => self.digsite_question(user, index, (stage as usize - 3) * 3),
                _ => {}
            },
            0 if choice == 1 && stage >= 4 && !p.owns(676) => {
                self.digsite_exchange(user, &[], &[(676, 1)]);
            }
            1 if choice == 0 && stage == 1 => {
                if self.digsite_exchange(user, &[(682, 1)], &[(683, 1)]) {
                    self.digsite_stage(user, 2);
                }
            }
            1 if choice == 0 && stage == 2 && !p.owns(683) => {
                self.digsite_exchange(user, &[], &[(683, 1)]);
            }
            2..=4 if choice == 0 && (3..=5).contains(&stage) => {
                let student = (node - 2) as usize;
                let bit = 1 << student;
                let exam = (stage - 3) as usize;
                if p.digsite.answers[exam] & bit != 0 {
                    self.digsite_hint(user, exam, student);
                    return;
                }
                if exam == 0 {
                    if p.digsite.students_requested & bit == 0 {
                        self.players
                            .get_mut(user)
                            .unwrap()
                            .digsite
                            .students_requested |= bit;
                        self.message(
                            user,
                            [
                                "Bring my animal skull from a workman's pocket.",
                                "Find my teddy in the bush by the large urns.",
                                "Recover my special cup by panning the river.",
                            ][student],
                        );
                        self.send_quest_list(user);
                        return;
                    }
                    if !self.digsite_exchange(user, &[([671, 673, 672][student], 1)], &[]) {
                        return;
                    }
                } else if exam == 2 && student == 1 {
                    if !p.digsite.opal_requested {
                        self.players.get_mut(user).unwrap().digsite.opal_requested = true;
                        self.message(user, "Bring me a cut or uncut opal for my final notes.");
                        self.send_quest_list(user);
                        return;
                    }
                    let gem = if p.inventory_count(1625) > 0 {
                        1625
                    } else {
                        1609
                    };
                    if !self.digsite_exchange(user, &[(gem, 1)], &[]) {
                        return;
                    }
                }
                self.players.get_mut(user).unwrap().digsite.answers[exam] |= bit;
                self.digsite_hint(user, exam, student);
                self.send_quest_list(user);
            }
            5 if choice == 0 && !p.digsite.tea_given => {
                if self.digsite_exchange(user, &[(712, 1)], &[]) {
                    self.players.get_mut(user).unwrap().digsite.tea_given = true;
                    self.send_quest_list(user);
                }
            }
            6 if choice == 0 && stage == 7 => {
                if self.digsite_exchange(user, &[(696, 1)], &[]) {
                    self.digsite_stage(user, 8);
                }
            }
            6 if (1..=3).contains(&choice) => {
                if crate::skills::level_for_xp(p.skills.xp[packets::skill_id::THIEVING]) < 25 {
                    self.message(user, "You need 25 Thieving.");
                    return;
                }
                if choice == 1 && stage != 3 {
                    return;
                }
                let item = [671, 670, 954][choice as usize - 1];
                self.digsite_gather(user, &[(item, 1)]);
            }
            7 => match choice {
                0 if stage == 6 => {
                    if self.digsite_exchange(user, &[(681, 1)], &[(696, 1)]) {
                        self.digsite_stage(user, 7);
                    }
                }
                1 if stage == 11 => {
                    if self.digsite_exchange(user, &[(699, 1)], &[(2357, 2)]) {
                        let p = self.players.get_mut(user).unwrap();
                        p.quests.insert(q::ID, 100);
                        p.quest_points = p.quest_points.saturating_add(2);
                        self.award_xp(user, packets::skill_id::MINING, 15300.0);
                        self.award_xp(user, packets::skill_id::HERBLORE, 2000.0);
                        self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                        self.send_quest_list(user);
                        self.message(user,"Quest complete: The Digsite. 2 quest points, 15,300 Mining XP, 2,000 Herblore XP and two gold bars.");
                    }
                }
                2 => {
                    self.digsite_exchange(user, &[(702, 1)], &[(703, 1)]);
                }
                3 => {
                    self.digsite_exchange(user, &[(700, 1)], &[(701, 1)]);
                }
                4 if stage == 7 && !p.owns(696) => {
                    self.digsite_exchange(user, &[], &[(696, 1)]);
                }
                _ => {}
            },
            8 if choice == 0 && stage >= 9 && !p.owns(709) => {
                self.digsite_exchange(user, &[], &[(709, 1)]);
            }
            20..=28 => {
                let n = (node - 20) as usize;
                if stage != 3 + (n / 3) as u8 || choice > 2 {
                    return;
                }
                let learned = p.digsite.answers[n / 3] & (1 << q::TEACHERS[n]) != 0;
                if !learned || choice != q::CORRECT[n] {
                    self.message(
                        user,
                        "That answer is incorrect. Study with the students and try the exam again.",
                    );
                    return;
                }
                if n % 3 < 2 {
                    self.digsite_question(user, index, n + 1);
                } else {
                    let mut give = vec![(691 + (n / 3) as u16, 1)];
                    if stage == 3 {
                        give.push((676, 1));
                    }
                    if self.digsite_exchange(user, &[], &give) {
                        self.digsite_stage(user, stage + 1);
                        self.message(
                            user,
                            "You passed the Earth Sciences exam and receive your certificate.",
                        );
                    }
                }
            }
            64..=82 => {
                if let Some((id, pos)) = menu.object {
                    self.digsite_scenery_reply(user, id, pos, choice);
                }
            }
            _ => {}
        }
    }
    fn digsite_hint(&mut self, user: &str, exam: usize, student: usize) {
        let n = exam * 3
            + q::TEACHERS[exam * 3..exam * 3 + 3]
                .iter()
                .position(|&s| s as usize == student)
                .unwrap();
        self.message(user, q::ANSWERS[n][q::CORRECT[n] as usize]);
    }
    pub(in crate::world) fn digsite_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
        let Some(n) = sites(true).position(|s| s == (id, pos)) else {
            return false;
        };
        if !self
            .objects
            .iter()
            .any(|o| o.obj_id == id && o.position == pos && o.ready())
        {
            return true;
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
        let options: &[&str] = match id {
            2350 | 2351 => &["Tie a rope.", "Operate winch / descend.", "Leave."],
            2362 => &[
                "Investigate bricks.",
                "Pour chemical compound.",
                "Ignite with tinderbox.",
            ],
            2361 => &[
                "Unlock using Doug's chest key.",
                "Search unlocked chest.",
                "Leave.",
            ],
            17296 => &["Lever lid using trowel.", "Fill an empty vial.", "Leave."],
            _ => &["Search / use.", "Leave."],
        };
        let s = &q::OBJECTS[n].0;
        self.digsite_menu(
            user,
            u16::MAX,
            64 + n as u8,
            Some((id, pos)),
            s.label,
            s.text,
            options,
        );
        true
    }
    fn digsite_scenery_reply(&mut self, user: &str, id: u16, pos: Position, choice: u8) {
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        match (id, choice) {
            (2358, 0) => {
                self.digsite_gather(user, &[(673, 1)]);
            }
            (2363, 0) => {
                if p.digsite.tea_given {
                    self.digsite_exchange(user, &[(677, 1)], &[(679, 1)]);
                } else {
                    self.message(user, "The guide requires a cup of tea before you may pan.");
                }
            }
            (17303, 0) => {
                self.digsite_gather(user, &[(669, 1)]);
            }
            (35223, 0) => {
                self.digsite_gather(user, &[(675, 1)]);
            }
            (2375, 0) if p.inventory_count(669) > 0 => {
                self.digsite_gather(user, &[(973, 1)]);
            }
            (2376 | 2377 | 2378, 0) => {
                let need = match id {
                    2376 => 6,
                    2377 => 4,
                    _ => 5,
                };
                if stage < need || p.inventory_count(676) == 0 || p.inventory_count(670) == 0 {
                    self.message(
                        user,
                        "Pass this site's exam and carry a trowel and specimen brush.",
                    );
                    return;
                }
                self.digsite_gather(
                    user,
                    &[(
                        if id == 2376 {
                            681
                        } else if id == 2377 {
                            1061
                        } else {
                            434
                        },
                        1,
                    )],
                );
            }
            (2350 | 2351, 0) if stage >= 8 => {
                let i = usize::from(id == 2351);
                if !p.digsite.ropes[i] && self.digsite_exchange(user, &[(954, 1)], &[]) {
                    self.players.get_mut(user).unwrap().digsite.ropes[i] = true;
                    self.send_quest_list(user);
                }
            }
            (2350 | 2351, 1) if stage >= 8 => {
                let i = usize::from(id == 2351);
                if !p.digsite.ropes[i] {
                    self.message(user, "Tie a rope to this winch first.");
                    return;
                }
                let dest = match (i, stage >= 11) {
                    (0, false) => tile(3369, 9827),
                    (1, false) => tile(3352, 9818),
                    (0, true) => tile(3369, 9763),
                    _ => tile(3352, 9753),
                };
                self.teleport_player_plane(
                    user,
                    dest.x,
                    dest.y,
                    0,
                    "You lower yourself down the shaft.",
                );
            }
            (2352 | 2353, 0) => {
                let (x, y) = if id == 2352 {
                    (3370, 3427)
                } else {
                    (3354, 3417)
                };
                self.teleport_player_plane(user, x, y, 0, "You climb the shaft rope.");
            }
            (2362, 0) if stage == 8 => {
                self.digsite_stage(user, 9);
                self.message(
                    user,
                    "There is a room behind these bricks. Ask Doug Deeping how to move them.",
                );
            }
            (2361, 0) if stage >= 9 && !p.digsite.chest_open => {
                if self.digsite_exchange(user, &[(709, 1)], &[]) {
                    self.players.get_mut(user).unwrap().digsite.chest_open = true;
                    self.send_quest_list(user);
                }
            }
            (2361, 1) if p.digsite.chest_open => {
                self.digsite_gather(user, &[(700, 1)]);
            }
            (17296, 0) if p.inventory_count(676) > 0 => {
                self.players.get_mut(user).unwrap().digsite.barrel_open = true;
                self.send_quest_list(user);
            }
            (17296, 1) if p.digsite.barrel_open => {
                if self.digsite_exchange(user, &[(229, 1)], &[(702, 1)]) {
                    self.players.get_mut(user).unwrap().digsite.barrel_open = false;
                    self.send_quest_list(user);
                }
            }
            (35224, 0) => {
                self.digsite_gather(user, &[(711, 1)]);
                self.message(user,"Mix ammonium nitrate into nitroglycerin, then add ground charcoal and arcenia root. Ignite the compound with a tinderbox.");
            }
            (2362, 1) if stage == 9 => {
                if self.digsite_exchange(user, &[(707, 1)], &[(229, 1)]) {
                    self.digsite_stage(user, 10);
                }
            }
            (2362, 2) if stage == 10 && p.inventory_count(590) > 0 => {
                self.players.get_mut(user).unwrap().digsite_trial.blast =
                    Some((self.tick_count + 3, pos));
                self.message(user, "The fuse fizzes. Stand clear of the brickwork!");
            }
            (17367, 0) if stage == 11 => {
                self.digsite_gather(user, &[(699, 1)]);
            }
            _ => self.message(
                user,
                "You need the appropriate permission, supplies or quest progress.",
            ),
        }
    }
    pub(in crate::world) fn digsite_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        let pair = |x, y| (a == x && b == y) || (a == y && b == x);
        let recipe = if pair(233, 973) {
            Some((vec![(973, 1)], 704))
        } else if pair(701, 703) {
            Some((vec![(701, 1), (703, 1)], 705))
        } else if pair(705, 704) {
            Some((vec![(705, 1), (704, 1)], 706))
        } else if pair(706, 708) {
            Some((vec![(706, 1), (708, 1)], 707))
        } else {
            None
        };
        let Some((take, out)) = recipe else {
            return false;
        };
        let p = &self.players[user];
        if !near(p, p.position, 0) || p.inventory_count(a) == 0 || p.inventory_count(b) == 0 {
            return true;
        }
        if out != 704 && crate::skills::level_for_xp(p.skills.xp[packets::skill_id::HERBLORE]) < 10
        {
            self.message(user, "You need 10 Herblore to combine chemicals.");
            return true;
        }
        self.digsite_cleanup(user);
        self.digsite_exchange(user, &take, &[(out, 1)]);
        true
    }
    pub(in crate::world) fn digsite_item(&mut self, user: &str, slot: u8, action: u8) -> bool {
        let Some(p) = self.players.get(user) else {
            return false;
        };
        let Some(s) = p.inventory.get(slot as usize) else {
            return false;
        };
        let id = s.id;
        if !near(p, p.position, 0) {
            return false;
        }
        if action == packets::item_action::DROP && matches!(id, 702 | 703 | 705 | 706 | 707) {
            let damage = match id {
                702 => 25,
                703 => 35,
                705 => 45,
                706 => 55,
                _ => 65,
            };
            self.digsite_cleanup(user);
            if self.digsite_exchange(user, &[(id, 1)], &[]) {
                let p = self.players.get_mut(user).unwrap();
                p.current_hp -= damage;
                let died = p.current_hp <= 0;
                self.message(user, "The volatile chemical explodes when dropped!");
                if died {
                    self.kill_player(user);
                }
            }
            return true;
        }
        if id == 679
            && matches!(
                action,
                packets::item_action::READ | packets::item_action::CHECK
            )
        {
            let find = if p.digsite.pans % 2 == 0 { 672 } else { 1625 };
            let ready = self.tick_count >= p.digsite_trial.next_gather;
            self.digsite_cleanup(user);
            if ready && self.digsite_exchange(user, &[(679, 1)], &[(677, 1), (find, 1)]) {
                let p = self.players.get_mut(user).unwrap();
                p.digsite.pans = p.digsite.pans.wrapping_add(1);
                p.digsite_trial.next_gather = self.tick_count + 3;
            }
            return true;
        }
        if matches!(id, 682 | 683 | 691..=693 | 696 | 699 | 711)
            && matches!(
                action,
                packets::item_action::READ | packets::item_action::CHECK
            )
        {
            self.digsite_cleanup(user);
            self.message(user,match id {711=>"Combine identified nitrate and nitroglycerin, then ground charcoal and arcenia root. Use the compound on bricks, then a tinderbox.",699=>"The inscription names Zaros. Show this stone tablet to the archaeological expert.",682=>"Have the Varrock Museum curator approve this letter.",683=>"The curator recommends you for Earth Sciences study. Return to the examiner.",696=>"The expert grants the bearer permission to use the private mine shafts.",_=>"This certifies your Earth Sciences exam pass."});
            return true;
        }
        false
    }
    pub(in crate::world) fn digsite_tick(&mut self) {
        let due: Vec<_> = self
            .players
            .iter()
            .filter_map(|(u, p)| {
                p.digsite_trial
                    .blast
                    .filter(|&(t, _)| t <= self.tick_count)
                    .map(|(_, pos)| (u.clone(), pos))
            })
            .collect();
        for (u, pos) in due {
            let p = self.players.get_mut(&u).unwrap();
            p.digsite_trial.blast = None;
            if p.stage(q::ID) != 10
                || !near(p, pos, 1)
                || p.inventory_count(590) == 0
                || !self
                    .objects
                    .iter()
                    .any(|o| o.obj_id == 2362 && o.position == pos && o.ready())
            {
                continue;
            }
            self.digsite_stage(&u, 11);
            self.teleport_player_plane(
                &u,
                3366,
                9766,
                0,
                "The explosion exposes a hidden Zaros altar.",
            );
        }
        for item in ground_items() {
            let timer = if item.item_id == 677 { 150 } else { 30 };
            if self.tick_count % timer == 0
                && !self
                    .ground_items
                    .iter()
                    .any(|g| g.item_id == item.item_id && g.position == item.position)
            {
                self.ground_items.push(item);
            }
        }
    }
}
