//! Source-stage Tribal Totem; native menus map item/scenery and code controls.
use super::*;
use rs2009_protocol::adventures::tribal_totem as q;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Default)]
pub(crate) struct Interaction {
    menu: Option<Menu>,
    pending: Option<Teleport>,
    letters: [u8; 4],
}
#[derive(Debug, Clone)]
struct Menu {
    origin: Position,
    stage: u8,
    actor: Option<(u16, u16, u64)>,
    object: Option<(u16, Position)>,
}
#[derive(Debug, Clone)]
struct Teleport {
    due: u64,
    origin: Position,
    stage: u8,
    actor: (u16, u16, u64),
}
pub(in crate::world) fn sites(objects: bool) -> impl Iterator<Item = (u16, Position)> {
    (if objects { q::OBJECTS } else { q::ACTORS })
        .iter()
        // 2710 is a transform of 2709, not a second chest on the same tile.
        .filter(|(s, _)| s.id != 2710)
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
    std::iter::once(crate::world::GroundItem {
        item_id: 1856,
        amount: 1,
        position: tile(2638, 3292),
        despawn_at: u64::MAX,
    })
}
fn near(p: &Player, pos: Position, range: i32) -> bool {
    p.current_hp > 0
        && p.tears_session.is_none()
        && p.tutorial_step.is_none()
        && p.position.plane == pos.plane
        && chebyshev(&p.position, &pos) <= range
}
fn mansion(p: Position) -> bool {
    p.plane == 0 && (2626..=2644).contains(&p.x) && (3316..=3328).contains(&p.y)
}
fn inner(p: Position) -> bool {
    mansion(p) && p.x <= 2630
}
fn upstairs(p: Position) -> bool {
    p.plane == 1 && (2626..=2645).contains(&p.x) && (3316..=3328).contains(&p.y)
}
/// Native scene geometry is open: enforce the mansion's source access rules.
pub(in crate::world) fn step_allowed(p: &Player, to: Position) -> bool {
    if mansion(to) && !mansion(p.position) && p.stage(q::ID) < 35 {
        return false;
    }
    if inner(to) && !inner(p.position) && !p.tribal_totem.door_unlocked {
        return false;
    }
    !upstairs(to) || upstairs(p.position)
}
impl Player {
    pub(crate) fn migrate_tribal_totem(s: &mut rs2009_db::saves::PlayerSave) {
        if s.tribal_totem.source_stages {
            return;
        }
        let complete = s.quests.iter().any(|&(q, stage)| q == 39 && stage == 100);
        if !complete {
            s.quests.retain(|&(q, _)| q != 39);
            for pack in [&mut s.inventory, &mut s.bank, &mut s.equipment] {
                pack.retain(|i| !matches!(i.id, 1857 | 1858));
            }
        }
        s.tribal_totem = rs2009_db::saves::TribalTotem {
            source_stages: true,
            ..Default::default()
        };
        // Partial condensed saves could be standing inside the now sealed mansion.
        if !complete && (mansion(s.position) || upstairs(s.position)) {
            s.position = tile(2646, 3320);
        }
    }
}
impl WorldState {
    pub(in crate::world) fn tribal_cleanup(&mut self, user: &str) {
        if let Some(p) = self.players.get_mut(user) {
            p.tribal_trial = Default::default();
            if p.dialogue.is_some_and(|(_, q, _)| q == 39) {
                p.dialogue = None;
            }
        }
    }
    fn tribal_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if take.iter().any(|&(id, n)| p.inventory_count(id) < n) {
            self.message(user, "Bring the required items in your backpack.");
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
                    self.message(user, "Free enough backpack space and try again.");
                    return false;
                }
            }
        }
        self.send_item_panels(user);
        true
    }
    fn tribal_stage(&mut self, user: &str, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.quests.insert(q::ID, stage);
        p.tribal_totem.source_stages = true;
        self.send_quest_list(user);
    }
    fn tribal_menu(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        object: Option<(u16, Position)>,
        name: &str,
        line: &str,
        options: &[&str],
    ) {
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
        p.dialogue = Some((index, q::ID, node));
        p.tribal_trial.menu = Some(Menu {
            origin: p.position,
            stage: p.stage(q::ID),
            actor,
            object,
        });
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
    fn tribal_actor_valid(&self, user: &str, a: (u16, u16, u64)) -> bool {
        let (index, id, generation) = a;
        self.npc_generations.get(&index).copied().unwrap_or(0) == generation
            && self.npcs.iter().any(|n| {
                n.index == index
                    && n.npc_id == id
                    && n.alive()
                    && sites(false).any(|s| s == (id, n.spawn))
                    && near(&self.players[user], n.position, 3)
            })
    }
    fn tribal_move(&mut self, user: &str, dest: Position, line: &str) {
        self.tribal_cleanup(user);
        // Physical stairs, trap falls and doors must work independently of spell restrictions.
        let p = self.players.get_mut(user).unwrap();
        p.cancel_route();
        p.walk_target = None;
        p.combat_target = None;
        p.skill_action = None;
        p.dialogue = None;
        p.position = dest;
        self.send_to(
            user,
            &packets::encode_player_pos(dest.x, dest.y, dest.plane),
        );
        self.update_darkness(user);
        self.message(user, line);
    }
    pub(in crate::world) fn tribal_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !q::ACTORS.iter().any(|(s, _)| s.id == id) {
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
        if !near(&self.players[user], pos, 3) {
            return true;
        }
        self.tribal_cleanup(user);
        let stage = self.players[user].stage(q::ID);
        match id {
            846 if stage==100=>self.message(user,"Kangai Mau greets the esteemed thief. His tribe has its totem back."),
            846=>self.tribal_menu(user,index,0,None,"Kangai Mau",if stage==0 {"Lord Handelmort stole our Rantuki totem. Will you recover it from his Ardougne mansion?"} else {"Have you recovered our totem? Bring it here in your backpack."},&[if stage==0 {"I will get it back."} else {"Return the totem."},"Leave."]),
            843=>self.tribal_menu(user,index,1,None,"R.P.D.T. employee","We aim to deliver your stuff at some point after you have paid us!",&["Please deliver this crate now.","Leave."]),
            844=>self.tribal_menu(user,index,2,None,"Wizard Cromperty","My experimental teleportation block is being sent by R.P.D.T. I can teleport you to its signal.",&["Teleport me to the block.","Leave."]),
            845=>self.message(user,"Horacio knows the combination to Handelmort's door: it is his lordship's middle name. A tourist guide might help."),
            _=>{}
        }
        true
    }
    pub(in crate::world) fn tribal_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
        let source_id = if id == 2710 { 2709 } else { id };
        if !sites(true).any(|s| s == (source_id, pos)) {
            return false;
        }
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
        self.tribal_cleanup(user);
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        match id {
            2708 if stage==10 && !p.owns(1858)=>{self.tribal_exchange(user,&[],&[(1858,1)]);},
            2708=>self.message(user,"The crate was addressed to Lord Handelmort, Handelmort Mansion, Ardougne."),
            2707=>self.tribal_menu(user,u16::MAX,10,Some((id,pos)),"Teleport block crate","The original address is the Wizards' Tower. Cover it with the carried address label.",&["Apply the address label.","Leave."]),
            2706=>{
                if stage>=35 {let dest=tile(if mansion(p.position) {2646} else {2644},3320);self.tribal_move(user,dest,"You pass through the mansion's front door.");}
                else {self.message(user,"The front door is locked shut.");}
            },
            2705 if matches!(stage,30|35|100) && !p.tribal_totem.door_unlocked=>self.tribal_code(user,Some((id,pos))),
            2705 if matches!(stage,30|35|100) && p.tribal_totem.door_unlocked=>{
                let dest=tile(if inner(p.position) {2632} else {2630},3321);self.tribal_move(user,dest,"You pass through the unlocked combination door.");
            },
            2711 if matches!(stage,30|35|100)=>self.tribal_menu(user,u16::MAX,16,Some((id,pos)),"Trapped stairs","Your trained senses may reveal a trap in these stairs.",&["Investigate the stairs.","Climb the stairs.","Leave."]),
            2709 if matches!(stage,30|35)=>{
                self.players.get_mut(user).unwrap().tribal_totem.chest_open=true;
                self.tribal_transform(pos,2710);self.send_quest_list(user);self.message(user,"You open the chest. Search it to retrieve the totem.");
            },
            2710 if matches!(stage,30|35)=>self.tribal_menu(user,u16::MAX,17,Some((id,pos)),"Open chest","A tribal totem lies inside the chest.",&["Search the chest.","Close the chest.","Leave."]),
            61672=>self.tribal_move(user,tile(2629,3324),"You return downstairs."),
            61673=>self.tribal_move(user,tile(2646,3320),"You climb out of the sewer outside the mansion."),
            _=>self.message(user,"Follow your Tribal Totem journal before using this."),
        }
        true
    }
    fn tribal_transform(&mut self, pos: Position, id: u16) {
        if let Some(o) = self
            .objects
            .iter_mut()
            .find(|o| o.position == pos && matches!(o.obj_id, 2709 | 2710))
        {
            o.obj_id = id;
            let view = o.view();
            self.broadcast(&packets::encode_object_update(&view));
        }
    }
    fn tribal_code(&mut self, user: &str, object: Option<(u16, Position)>) {
        let letters = self.players[user].tribal_trial.letters;
        let code: String = letters.iter().map(|v| (b'A' + *v) as char).collect();
        self.tribal_menu(
            user,
            u16::MAX,
            11,
            object,
            "Combination lock",
            &format!("Code: {code}. Choose a letter to change it, then submit."),
            &[
                "Change first letter.",
                "Change second letter.",
                "Change third letter.",
                "Change fourth letter.",
                "Submit code.",
                "Leave.",
            ],
        );
    }
    pub(in crate::world) fn tribal_read(&mut self, user: &str, slot: u8) -> bool {
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if p.inventory
            .get(slot as usize)
            .is_none_or(|i| i.id != 1856 || i.amount == 0)
        {
            return false;
        }
        if p.current_hp <= 0 || p.tutorial_step.is_some() || p.tears_session.is_some() {
            return true;
        }
        self.golem_cleanup(user);
        self.nature_spirit_cleanup(user);
        self.tribal_cleanup(user);
        self.tribal_book(user, 20);
        true
    }
    fn tribal_book(&mut self, user: &str, node: u8) {
        let pages=["Ardougne is a lively city on the southern coast of Kandarin. Its market offers spices, silk, armour and adventuring supplies.","Visit the zoo and Flying Horse Inn. Adventurers can also explore the city's extensive rat-infested sewers.","Handelmort Mansion belongs to Lord Francis Kurt Handelmort. Ardougne Castle and the wandering Holy Order of Paladins are other sights of historical interest.","Further afield stand the mysterious Pillars of Zanash. Regular boats from Ardougne harbour sail to Brimhaven on Karamja."];
        self.tribal_menu(
            user,
            u16::MAX,
            node,
            None,
            "Tourist Guide to Ardougne",
            pages[(node - 20) as usize],
            &[
                if node == 23 {
                    "Finish reading."
                } else {
                    "Next spread."
                },
                "Close the book.",
            ],
        );
    }
    pub(in crate::world) fn tribal_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        if p.dialogue != Some((index, q::ID, node)) {
            return;
        }
        p.dialogue = None;
        let Some(menu) = p.tribal_trial.menu.take() else {
            return;
        };
        self.close_dialogue(user);
        let p = &self.players[user];
        if !near(p, menu.origin, 0) || p.stage(q::ID) != menu.stage {
            return;
        }
        if let Some(a) = menu.actor {
            if a.0 != index || !self.tribal_actor_valid(user, a) {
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
            0 if choice == 0 && menu.actor.is_some_and(|a| a.1 == 846) => {
                if stage == 0 {
                    if let Err(reason) = p.can_start(&q::QUEST) {
                        self.message(user, &reason);
                        return;
                    }
                    self.tribal_stage(user, 10);
                } else if stage == 35 && self.tribal_exchange(user, &[(1857, 1)], &[(373, 5)]) {
                    {
                        let p = self.players.get_mut(user).unwrap();
                        p.quests.insert(q::ID, 100);
                        p.quest_points = p.quest_points.saturating_add(1);
                        p.tribal_totem.door_unlocked = false;
                        p.tribal_totem.stairs_checked = false;
                    }
                    self.award_xp(user, packets::skill_id::THIEVING, 1775.0);
                    self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                    self.send_quest_list(user);
                    self.message(user,"Quest complete: Tribal Totem. You gain 1 quest point, 1,775 Thieving XP and five cooked swordfish.");
                }
            }
            1 if choice == 0 && stage == 20 && menu.actor.is_some_and(|a| a.1 == 843) => {
                self.tribal_stage(user, 25);
                self.message(
                    user,
                    "The R.P.D.T. employee delivers the relabelled block to the mansion.",
                );
            }
            2 if choice == 0
                && (1..50).contains(&stage)
                && menu.actor.is_some_and(|a| a.1 == 844) =>
            {
                self.players.get_mut(user).unwrap().tribal_trial.pending = Some(Teleport {
                    due: self.tick_count + 3,
                    origin: menu.origin,
                    stage,
                    actor: menu.actor.unwrap(),
                });
                self.message(
                    user,
                    "Cromperty begins his spell. Stay nearby until it completes.",
                );
            }
            10 if choice == 0 && stage == 10 && menu.object.is_some_and(|(id, _)| id == 2707) => {
                if self.tribal_exchange(user, &[(1858, 1)], &[]) {
                    self.tribal_stage(user, 20);
                }
            }
            11 if menu.object.is_some_and(|(id, _)| id == 2705) => {
                if choice < 4 {
                    let letter = self.players[user].tribal_trial.letters[choice as usize];
                    self.tribal_menu(
                        user,
                        u16::MAX,
                        12 + choice,
                        menu.object,
                        "Combination letter",
                        &format!(
                            "Current letter: {}. Letters wrap from A to Z.",
                            (b'A' + letter) as char
                        ),
                        &["Previous letter.", "Next letter.", "Back to code."],
                    );
                } else if choice == 4 {
                    if self.players[user].tribal_trial.letters == [10, 20, 17, 19] {
                        self.players
                            .get_mut(user)
                            .unwrap()
                            .tribal_totem
                            .door_unlocked = true;
                        self.send_quest_list(user);
                        self.message(user, "A satisfying click: the door is unlocked.");
                    } else {
                        self.tribal_move(
                            user,
                            tile(2641, 9721),
                            "The incorrect code opens a trapdoor. You fall into the sewers.",
                        );
                    }
                }
            }
            12..=15 if menu.object.is_some_and(|(id, _)| id == 2705) => {
                if choice > 2 {
                    return;
                }
                if choice < 2 {
                    let value = &mut self.players.get_mut(user).unwrap().tribal_trial.letters
                        [(node - 12) as usize];
                    *value = (*value + if choice == 0 { 25 } else { 1 }) % 26;
                }
                if choice == 2 {
                    self.tribal_code(user, menu.object);
                } else {
                    let value = self.players[user].tribal_trial.letters[(node - 12) as usize];
                    self.tribal_menu(
                        user,
                        u16::MAX,
                        node,
                        menu.object,
                        "Combination letter",
                        &format!("Current letter: {}.", (b'A' + value) as char),
                        &["Previous letter.", "Next letter.", "Back to code."],
                    );
                }
            }
            16 if menu.object.is_some_and(|(id, _)| id == 2711) => {
                if choice == 0 {
                    if crate::skills::level_for_xp(p.skills.xp[packets::skill_id::THIEVING]) >= 21 {
                        self.players
                            .get_mut(user)
                            .unwrap()
                            .tribal_totem
                            .stairs_checked = true;
                        self.send_quest_list(user);
                        self.message(
                            user,
                            "You identify the stair trap and remember how to avoid it.",
                        );
                    } else {
                        self.message(user, "You see nothing out of place on the stairs.");
                    }
                } else if choice == 1 {
                    let safe = p.tribal_totem.stairs_checked && p.tribal_totem.door_unlocked;
                    self.tribal_move(
                        user,
                        if safe {
                            Position {
                                x: 2629,
                                y: 3324,
                                plane: 1,
                            }
                        } else {
                            tile(2641, 9721)
                        },
                        if safe {
                            "You avoid the trap and climb upstairs."
                        } else {
                            "The trapped stairs collapse, dropping you into the sewers."
                        },
                    );
                }
            }
            17 if menu.object.is_some_and(|(id, _)| id == 2710) => {
                if choice == 0 && matches!(stage, 30 | 35) && !p.owns(1857) {
                    if self.tribal_exchange(user, &[], &[(1857, 1)]) {
                        self.tribal_stage(user, 35);
                    }
                } else if choice == 1 {
                    self.players.get_mut(user).unwrap().tribal_totem.chest_open = false;
                    self.tribal_transform(menu.object.unwrap().1, 2709);
                    self.send_quest_list(user);
                }
            }
            20..=23
                if choice == 0
                    && menu.actor.is_none()
                    && menu.object.is_none()
                    && p.inventory_count(1856) > 0 =>
            {
                if node < 23 {
                    self.tribal_book(user, node + 1);
                } else {
                    self.players.get_mut(user).unwrap().tribal_totem.book_read = true;
                    self.send_quest_list(user);
                }
            }
            _ => {}
        }
    }
    pub(in crate::world) fn tribal_tick(&mut self) {
        // Source guide spawn is at 2638,3292,0, timer 150; native uses global ticks.
        if self.tick_count % 150 == 0
            && !self
                .ground_items
                .iter()
                .any(|g| g.item_id == 1856 && g.position == tile(2638, 3292))
        {
            for item in ground_items() {
                self.ground_items.push(item);
                self.broadcast(&packets::encode_ground_item_spawn(
                    &packets::GroundItemView {
                        x: item.position.x,
                        y: item.position.y,
                        plane: item.position.plane,
                        item_id: item.item_id,
                        amount: item.amount,
                    },
                ));
            }
        }
        let users: Vec<_> = self
            .players
            .iter()
            .filter_map(|(u, p)| p.tribal_trial.pending.as_ref().map(|_| u.clone()))
            .collect();
        for user in users {
            let pending = self.players[&user].tribal_trial.pending.clone().unwrap();
            let p = &self.players[&user];
            if p.position != pending.origin
                || p.dialogue.is_some()
                || p.shop_open.is_some()
                || p.pending_travel.is_some()
                || p.stage(q::ID) != pending.stage
                || !self.tribal_actor_valid(&user, pending.actor)
            {
                self.tribal_cleanup(&user);
                continue;
            }
            if self.tick_count < pending.due {
                continue;
            }
            self.tribal_cleanup(&user);
            let delivered = pending.stage >= 25;
            // Preserve 35 on repeat recovery visits; do not regress source progress.
            if delivered && pending.stage < 30 {
                self.tribal_stage(&user, 30);
            }
            self.tribal_move(
                &user,
                if delivered {
                    tile(2642, 3321)
                } else {
                    tile(2649, 3272)
                },
                "Cromperty's spell takes you to his teleportation block.",
            );
        }
    }
}
