//! Source-backed Recruitment Drive trials. Native UI/map adaptations: docs/quests.
use super::*;
use crate::world::LiveNpc;
use rand::seq::SliceRandom;
use rs2009_protocol::adventures::recruitment_drive as q;

#[derive(Debug, Clone, Default)]
pub(crate) struct Trial {
    pub active: bool,
    pub order: [u8; 5],
    pub room: u8,
    pub passed: bool,
    pub failed: bool,
    pub started: bool,
    pub variant: u8,
    pub until: u64,
    pub origin: Option<Position>,
    pub leye: Option<u16>,
    /// 0 east bank, 1 west bank, 2 carried; fox, chicken, grain.
    pub charges: [u8; 3],
    pub bank: u8,
    pub taken: u32,
    /// Handle, water, sulphate, opened.
    pub door: u8,
    pub notes: bool,
}
impl Trial {
    fn current(&self) -> Option<usize> {
        self.active
            .then(|| self.order.get(self.room as usize).copied())
            .flatten()
            .map(usize::from)
    }
}
pub(in crate::world) fn sites(objects: bool) -> impl Iterator<Item = (u16, Position)> {
    let mut rows: Vec<_> = if objects { q::OBJECTS } else { q::ACTORS }
        .iter()
        .map(|(s, p)| {
            (
                s.id,
                Position {
                    x: s.x,
                    y: s.y,
                    plane: *p,
                },
            )
        })
        .collect();
    if objects {
        rows.extend(q::EXTRA_OBJECTS.iter().map(|s| (s.id, tile(s.x, s.y))));
    }
    rows.into_iter()
}
fn near(p: &Player, pos: Position, radius: i32) -> bool {
    p.tutorial_step.is_none()
        && p.position.plane == pos.plane
        && chebyshev(&p.position, &pos) <= radius
}
const WORDS: [&str; 6] = ["BITE", "FISH", "LAST", "MEAT", "RAIN", "TIME"];
const CLUES: [&str;6] = [
    "Better than me, you'll not find / In rhyming and in puzzles. / This clue so clear will tax your mind / Entirely as it confuzzles!",
    "Feel the aching of your mind / In puzzlement, confused. / See the clue hidden behind / His words, as you perused.",
    "Look closely at the words I speak / And study closely every part / See for yourself the word you seek / Trapped for you if you're smart.",
    "More than words, I have not for you / Except the things I say today / Aware are you, this is a clue? / Take note of what I say!",
    "Rare it is that you will see / A puzzle such as this! / In many ways it tickles me / Now, watching you hit and miss!",
    "This riddle of mine may confuse / I am quite sure of that / Mayhap you should closely peruse / Every word I have spat?",
];
const RIDDLES: [(&str,[&str;4],u8);5] = [
    ("Multiply the number of fingers on the left hand of every creature and person in the world. To the nearest million, what is the result?",["Zero","One million","Five million","Ten million"],0),
    ("Which statement is true? The number of false statements here is...",["One","Two","Three","Four"],2),
    ("My husband is four times my daughter's age. In twenty years he will be twice her age. How old is she now?",["Five","Ten","Twenty","Forty"],1),
    ("Choose your demise: acid, fire, wolves unfed for over a month, or a fall from high castle walls. Which is wisest?",["Acid","Fire","The wolves","The fall"],2),
    ("Identical stones are dropped into water at 32, 33, 34 and 35 degrees Fahrenheit. Which reaches the bucket bottom last?",["32 degrees","33 degrees","34 degrees","35 degrees"],0),
];
impl WorldState {
    fn recruitment_menu(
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
    fn recruitment_exchange(
        &mut self,
        user: &str,
        take: &[(u16, u32)],
        give: &[(u16, u32)],
    ) -> bool {
        let p = self.players.get_mut(user).unwrap();
        if let Some(&(id, n)) = take.iter().find(|&&(id, n)| p.count_item(id) < n) {
            self.message(
                user,
                &format!(
                    "Bring {n} x {} in your inventory.",
                    crate::world::item_name(id)
                ),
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
                self.message(user, "Free inventory space and try again.");
                return false;
            }
        }
        self.send_item_panels(user);
        true
    }
    fn recruitment_stage(&mut self, user: &str, id: u8, stage: u8) {
        self.players.get_mut(user).unwrap().quests.insert(id, stage);
        self.send_quest_list(user);
    }
    pub(in crate::world) fn recruitment_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !sites(false).any(|s| s == (id, pos)) || !near(&self.players[user], pos, 3) {
            return false;
        }
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        match id {
            608 => {
                // Preserve the existing Black Knights' Fortress conversation until complete.
                if p.stage(12)!=100 {return false;}
                if stage==0 {
                    self.recruitment_menu(user,index,0,"Sir Amik Varze","I can recommend you to a secret order. You must have completed Druidic Ritual and Black Knights' Fortress.",&["I'd like to join.","Not now."]);
                } else {self.message(user,"Your contact is Sir Tiffy Cashien in Falador Park.");}
            }
            2290 => match stage {
                0=> self.message(user,"Speak to Sir Amik Varze upstairs in Falador Castle first."),
                1|2=>self.recruitment_menu(user,index,1,"Sir Tiffy Cashien","Bank all inventory and equipment, and dismiss your familiar. You must pass five trials in one sitting. Ready?",&["Begin the trials.","Not yet."]),
                3=>self.recruitment_menu(user,index,3,"Sir Tiffy Cashien","All five tests passed. Welcome to the Temple Knights!",&["Accept membership and rewards.","Later."]),
                _=>self.recruitment_menu(user,index,4,"Sir Tiffy Cashien","The Gaze of Saradomin allows you to choose Falador as your respawn point. I also sell Initiate armour.",&["Buy sallet (6,000 coins)","Buy hauberk (10,000 coins)","Buy cuisse (8,000 coins)","Switch respawn between Falador and Lumbridge.","Leave."]),
            },
            2676 => self.recruitment_menu(user,index,5,"Makeover Mage","Remove all equipment. A change costs 3,000 coins or one makeover voucher. Choose your appearance.",&["Male","Female","Leave."]),
            455|454 => {
                let d=p.stage(q::DRUIDIC_ID);
                let (node,line,choice)= match (id,d) {
                    (455,0)=>(10,"Help us purify the Varrock stone circle. Sanfew needs assistance preparing a ritual.","I'll help."),
                    (454,10)=>(11,"Dip raw beef, rat meat, bear meat and chicken in the Cauldron of Thunder south of Taverley, then bring all four enchanted meats to me.","I'll prepare the meats."),
                    (454,20)=>(12,"Have you brought all four enchanted meats?","Hand over the four enchanted meats."),
                    (455,99)=>(13,"Sanfew has the ingredients. I will teach you Herblore.","Complete Druidic Ritual."),
                    _=>{self.message(user,q::DRUIDIC.steps[d.min(99) as usize].text);return true;}
                };
                self.recruitment_menu(user,index,node,if id==455 {"Kaqemeex"} else {"Sanfew"},line,&[choice,"Not now."]);
            }
            _ => {
                let Some(room)=p.recruitment.current() else {self.message(user,"You must enter the trials with Tiffy.");return true;};
                if q::ROOMS[room].0!=id {self.message(user,"This is not your assigned trial.");return true;}
                let state=p.recruitment.clone();
                if state.failed {self.message(user,"This test is failed. Leave by the quit portal and try again with Tiffy.");return true;}
                if state.passed {self.message(user,"You passed. Open this room's exit door to continue.");return true;}
                match room {
                    0=>self.message(user,"Take fox, chicken and grain to the west bank. Carry one at a time. Never leave fox with chicken, or chicken with grain, unattended. Click a charge to pick it up or put it down; click the bridge to cross."),
                    1=> {
                        if !state.started {
                            let missing=rand::thread_rng().gen_range(0..12);
                            let r=&mut self.players.get_mut(user).unwrap().recruitment;
                            r.started=true;r.variant=missing;r.until=self.tick_count+17;
                            let visible:Vec<_>=q::STATUE_NAMES.iter().enumerate().filter(|(i,_)|*i!=missing as usize).map(|(_,n)|*n).collect();
                            self.recruitment_menu(user,index,30,"Lady Table","Study these eleven statues. In ten seconds the missing statue will be added. Remember which is absent.",&visible);
                        } else if self.tick_count<state.until {self.message(user,"Study the statues until the ten seconds are over.");}
                        else {self.recruitment_material(user,index);}
                    }
                    2=>self.recruitment_menu(user,index,22,"Sir Kuam Ferentse","Defeat Sir Leye within 400 ticks. Saradomin has blessed him: no man may defeat him. Fight with your wits as well as your fists.",&["Begin the fight.","Not yet."]),
                    3=> {
                        if state.started {self.recruitment_fail(user,"You spoke again. Patience was the test.");}
                        else {
                            let origin=self.players[user].position;
                            let r=&mut self.players.get_mut(user).unwrap().recruitment;
                            r.started=true;r.until=self.tick_count+15;r.origin=Some(origin);
                            self.message(user,"Sir Tinley gives you one clue: Patience. Wait here without moving or speaking again.");
                        }
                    }
                    4=> {
                        let r=&mut self.players.get_mut(user).unwrap().recruitment;
                        if !r.started {r.variant=rand::thread_rng().gen_range(0..6);r.started=true;}
                        let v=r.variant as usize;
                        for line in CLUES[v].split(" / ") { self.message(user,line); }
                        self.recruitment_menu(user,index,24,"Sir Ren Itchood","Find the word hidden in the first letters of my four lines. Choose the word to set on the door.",&WORDS);
                    }
                    5=>self.message(user,"Leave by the opposite door. Search the room; alchemical notes explain the materials. Supplies are limited. Use items together in your pack and click laboratory objects to apply them."),
                    6=> {
                        let r=&mut self.players.get_mut(user).unwrap().recruitment;
                        if !r.started {r.variant=rand::thread_rng().gen_range(0..5);r.started=true;}
                        let (line,opts,_)=RIDDLES[r.variant as usize];
                        self.recruitment_menu(user,index,26,"Ms Hynn Terprett",line,&opts);
                    }
                    _=>unreachable!(),
                }
            }
        }
        true
    }
    fn recruitment_material(&mut self, user: &str, index: u16) {
        self.recruitment_menu(
            user,
            index,
            31,
            "Lady Table",
            "All twelve statues are now present. Which material was the added statue made of?",
            &["Bronze", "Silver", "Gold"],
        );
    }
    pub(in crate::world) fn recruitment_reply(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        choice: u8,
    ) {
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        if node == 80 {
            let r = &self.players[user].recruitment;
            if r.current() != Some(5) || r.failed || !near(&self.players[user], tile(2476, 4939), 1)
            {
                return;
            }
            match choice {
                0 => {
                    self.recruitment_exchange(user, &[(5586, 1)], &[(5587, 1), (592, 1)]);
                }
                1 => {
                    self.recruitment_exchange(user, &[(5597, 1)], &[(5598, 1)]);
                }
                _ => {}
            }
            return;
        }
        let Some(n) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return;
        };
        let (id, pos) = (n.npc_id, n.spawn);
        if !sites(false).any(|s| s == (id, pos)) || !near(&self.players[user], n.position, 3) {
            return;
        }
        let p = &self.players[user];
        match (id, node, choice) {
            (608, 0, 0) if p.stage(q::ID) == 0 => {
                if let Err(e) = p.can_start(&q::QUEST) {
                    self.message(user, &e);
                    return;
                }
                let gender = p.appearance.gender;
                self.players
                    .get_mut(user)
                    .unwrap()
                    .recruitment_drive
                    .original_gender = Some(gender);
                self.recruitment_stage(user, q::ID, 1);
                self.message(user, q::TIFFY.text);
            }
            (2290, 1, 0) if matches!(p.stage(q::ID), 1 | 2) => {
                if !p.inventory.is_empty() || !p.equipment.is_empty() || p.follower.is_some() {
                    self.message(user,"Bank every item and remove all equipment; dismiss your familiar before entering.");
                    return;
                }
                let mut pool = [0, 1, 2, 3, 4, 5, 6];
                pool.shuffle(&mut rand::thread_rng());
                self.players.get_mut(user).unwrap().recruitment = Trial {
                    active: true,
                    order: pool[..5].try_into().unwrap(),
                    ..Default::default()
                };
                self.recruitment_stage(user, q::ID, 2);
                self.recruitment_enter(user);
            }
            (2290, 3, 0) if p.stage(q::ID) == 3 => {
                let changed = p
                    .recruitment_drive
                    .original_gender
                    .is_some_and(|g| g != p.appearance.gender);
                let give = if changed {
                    vec![(5574, 1), (5606, 1), (995, 3000)]
                } else {
                    vec![(5574, 1)]
                };
                if !self.recruitment_exchange(user, &[], &give) {
                    return;
                }
                let p = self.players.get_mut(user).unwrap();
                p.recruitment_drive.gaze_of_saradomin = true;
                p.recruitment_drive.original_gender = None;
                p.quest_points += 1;
                self.recruitment_stage(user, q::ID, 100);
                for skill in [
                    packets::skill_id::PRAYER,
                    packets::skill_id::HERBLORE,
                    packets::skill_id::AGILITY,
                ] {
                    self.award_xp(user, skill, 1000.0);
                }
                self.diary_event(user, crate::world::diary::Event::Quest(q::ID));
                self.message(user,"Recruitment Drive complete: 1 QP, 1,000 base Prayer, Herblore and Agility XP, Initiate sallet, Gaze of Saradomin and access to Initiate armour.");
            }
            (2290, 4, c) if p.stage(q::ID) == 100 && c < 3 => {
                let (item, price) = [(5574, 6000), (5575, 10000), (5576, 8000)][c as usize];
                self.recruitment_exchange(user, &[(995, price)], &[(item, 1)]);
            }
            (2290, 4, 3) if p.stage(q::ID) == 100 => {
                let flag = !p.recruitment_drive.falador_respawn;
                self.players
                    .get_mut(user)
                    .unwrap()
                    .recruitment_drive
                    .falador_respawn = flag;
                self.message(
                    user,
                    if flag {
                        "The Gaze of Saradomin will return you to Falador when you die."
                    } else {
                        "You will respawn in Lumbridge when you die."
                    },
                );
            }
            (2676, 5, c) if c < 2 => {
                if !p.equipment.is_empty() {
                    self.message(user, "Remove all equipment first.");
                    return;
                }
                if p.appearance.gender == c {
                    self.message(user, "You already have that appearance.");
                    return;
                }
                let price = if p.count_item(5606) > 0 {
                    (5606, 1)
                } else {
                    (995, 3000)
                };
                if !self.recruitment_exchange(user, &[price], &[]) {
                    return;
                }
                let p = self.players.get_mut(user).unwrap();
                let looks = &rs2009_protocol::appearance::LOOKS[c as usize];
                p.appearance.gender = c;
                p.appearance.kit_indices = Some([0; 7]);
                p.appearance.hair = i32::from(looks[0][0]);
                p.appearance.torso = i32::from(looks[2][0]);
                p.appearance.arms = i32::from(looks[3][0]);
                p.appearance.legs = i32::from(looks[5][0]);
                p.appearance.boots = i32::from(looks[6][0]);
                let frame = Self::intro_frame(p);
                self.send_to(user, &frame);
                self.message(user, "The Makeover Mage changes your appearance.");
            }
            (455, 10, 0) if p.stage(19) == 0 => self.recruitment_stage(user, 19, 10),
            (454, 11, 0) if p.stage(19) == 10 => self.recruitment_stage(user, 19, 20),
            (454, 12, 0) if p.stage(19) == 20 => {
                if self.recruitment_exchange(user, &[(522, 1), (523, 1), (524, 1), (525, 1)], &[]) {
                    self.recruitment_stage(user, 19, 99);
                }
            }
            (455, 13, 0) if p.stage(19) == 99 => {
                self.players.get_mut(user).unwrap().quest_points += 4;
                self.recruitment_stage(user, 19, 100);
                self.award_xp(user, packets::skill_id::HERBLORE, 250.0);
                self.diary_event(user, crate::world::diary::Event::Quest(19));
                self.message(user,"Druidic Ritual complete: 4 quest points, 250 base Herblore XP and knowledge of Herblore.");
            }
            _ => {
                let Some(room) = p.recruitment.current() else {
                    return;
                };
                if q::ROOMS[room].0 != id
                    || p.stage(q::ID) != 2
                    || p.recruitment.failed
                    || p.recruitment.passed
                {
                    return;
                }
                match (room, node) {
                    (1, 30) => {
                        if self.tick_count >= p.recruitment.until {
                            self.recruitment_material(user, index);
                        }
                    }
                    (1, 31) if choice < 3 && self.tick_count >= p.recruitment.until => {
                        if choice == p.recruitment.variant / 4 {
                            self.recruitment_menu(
                                user,
                                index,
                                32,
                                "Lady Table",
                                "Which weapon did the added statue hold?",
                                &["Mace", "Axe", "Sword", "Halberd"],
                            );
                        } else {
                            self.recruitment_fail(user, "That was the wrong statue material.");
                        }
                    }
                    (1, 32) if choice < 4 => {
                        if choice == p.recruitment.variant % 4 {
                            self.recruitment_pass(user);
                        } else {
                            self.recruitment_fail(user, "That was the wrong statue weapon.");
                        }
                    }
                    (2, 22) if choice == 0 => self.recruitment_spawn_leye(user),
                    (4, 24) if choice < 6 && p.recruitment.started => {
                        if choice == p.recruitment.variant {
                            self.recruitment_pass(user);
                        } else {
                            self.recruitment_fail(user, "The door word was incorrect.");
                        }
                    }
                    (6, 26) if choice < 4 && p.recruitment.started => {
                        if choice == RIDDLES[p.recruitment.variant as usize].2 {
                            self.recruitment_pass(user);
                        } else {
                            self.recruitment_fail(user, "That answer was incorrect.");
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    fn recruitment_pass(&mut self, user: &str) {
        self.players.get_mut(user).unwrap().recruitment.passed = true;
        self.message(
            user,
            "Trial passed. Open this room's exit door to continue.",
        );
    }
    fn recruitment_fail(&mut self, user: &str, line: &str) {
        self.players.get_mut(user).unwrap().recruitment.failed = true;
        self.message(user, line);
        self.message(
            user,
            "Leave by the quit portal and ask Tiffy to start a new attempt.",
        );
    }
    fn recruitment_enter(&mut self, user: &str) {
        let Some(room) = self.players[user].recruitment.current() else {
            return;
        };
        let r = q::ROOMS[room];
        self.teleport_player_plane(
            user,
            r.1,
            r.2,
            0,
            "You are led to the next Temple Knight trial. Speak to the examiner.",
        );
        let label = q::ACTORS.iter().find(|(s, _)| s.id == r.0).unwrap().0.label;
        self.message(
            user,
            &format!(
                "Trial {} of 5: {label}.",
                self.players[user].recruitment.room + 1
            ),
        );
    }
    fn recruitment_clear_leye(&mut self, user: &str) {
        if let Some(index) = self.players.get_mut(user).unwrap().recruitment.leye.take() {
            self.npcs.retain(|n| n.index != index);
            self.hexes.remove(&index);
            for seen in self.npc_seen.values_mut() {
                seen.remove(&index);
            }
            self.players.get_mut(user).unwrap().combat_target = None;
            // Also invalidate launched hits before a free NPC index can be reused.
            *self.npc_generations.entry(index).or_default() += 1;
            self.broadcast(&packets::encode_npc_remove(index));
        }
    }
    pub(in crate::world) fn recruitment_leave(&mut self, user: &str) {
        if !self.players.get(user).is_some_and(|p| p.recruitment.active) {
            return;
        }
        self.recruitment_clear_leye(user);
        let p = self.players.get_mut(user).unwrap();
        p.inventory.clear();
        p.equipment.clear();
        p.recruitment = Trial::default();
        p.dialogue = None;
        self.close_dialogue(user);
        self.send_item_panels(user);
        self.teleport_player_plane(
            user,
            2996,
            3375,
            0,
            "Your trial attempt ends. Tiffy can arrange a fresh attempt.",
        );
    }
    pub(in crate::world) fn recruitment_object(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
    ) -> bool {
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
        if !near(p, pos, 1) {
            return true;
        }
        match id {
            1568 => {
                self.teleport_player_plane(
                    user,
                    pos.x + 1,
                    pos.y,
                    pos.plane + 1,
                    "You climb the castle stairs.",
                );
                return true;
            }
            1569 => {
                self.teleport_player_plane(
                    user,
                    pos.x + 1,
                    pos.y,
                    pos.plane - 1,
                    "You return downstairs.",
                );
                return true;
            }
            1738 | 1739 => {
                self.teleport_player_plane(
                    user,
                    2899,
                    3429,
                    if id == 1738 { 1 } else { 0 },
                    "You use the herblorist's stairs.",
                );
                return true;
            }
            554 | 669 => {
                self.teleport_player_plane(
                    user,
                    2884,
                    if id == 554 { 9798 } else { 3398 },
                    0,
                    "You use the Taverley dungeon ladder.",
                );
                return true;
            }
            2143 => {
                self.teleport_player_plane(
                    user,
                    2890,
                    if p.position.y < 9808 { 9809 } else { 9807 },
                    0,
                    "You pass through the cauldron chamber gate.",
                );
                return true;
            }
            2142 => {
                let pairs = [(2132, 522), (2134, 523), (2136, 524), (2138, 525)];
                if let Some((a, b)) = pairs.into_iter().find(|(a, _)| p.count_item(*a) > 0) {
                    if self.recruitment_exchange(user, &[(a, 1)], &[(b, 1)]) {
                        self.message(user,"You dip one raw meat in the Cauldron of Thunder. It becomes enchanted.");
                    }
                } else {
                    self.message(user,"Bring raw beef, rat meat, bear meat and chicken. Each click dips one piece.");
                }
                return true;
            }
            _ => {}
        }
        let Some(room) = p.recruitment.current() else {
            self.message(user, "Enter the trials with Tiffy first.");
            return true;
        };
        let r = q::ROOMS[room];
        if id == r.4 {
            self.recruitment_leave(user);
            return true;
        }
        if id == r.3 {
            if !p.recruitment.passed
                || p.recruitment.failed
                || (room == 5 && (p.recruitment.door & 8 == 0 || p.count_item(5585) == 0))
            {
                self.message(user, "You have not completed this room's trial.");
                return true;
            }
            self.recruitment_clear_leye(user);
            let p = self.players.get_mut(user).unwrap();
            p.inventory.clear();
            p.equipment.clear();
            let next = p.recruitment.room + 1;
            let order = p.recruitment.order;
            p.recruitment = Trial {
                active: next < 5,
                room: next,
                order,
                ..Default::default()
            };
            self.send_item_panels(user);
            if next == 5 {
                self.recruitment_stage(user, q::ID, 3);
                self.teleport_player_plane(
                    user,
                    2996,
                    3375,
                    0,
                    "All five trials passed. Speak to Tiffy to become a Temple Knight.",
                );
            } else {
                self.recruitment_enter(user);
            }
            return true;
        }
        if p.recruitment.failed {
            self.message(user, "This attempt is failed. Use this room's quit portal.");
            return true;
        }
        if room == 0 && matches!(id, 7277 | 7281 | 7284 | 7286 | 7287) {
            self.recruitment_bridge(user, id, pos);
            return true;
        }
        if room == 1 && q::STATUES.contains(&id) {
            if !p.recruitment.started || self.tick_count < p.recruitment.until {
                self.message(user, "Study Lady Table's display first.");
            } else if q::STATUES[p.recruitment.variant as usize] == id {
                self.recruitment_pass(user);
            } else {
                self.recruitment_fail(user, "You touched the wrong statue.");
            }
            return true;
        }
        if room == 5 {
            self.recruitment_lab(user, id);
            return true;
        }
        self.message(user, "That object does not belong to your assigned trial.");
        true
    }
    fn recruitment_bridge(&mut self, user: &str, id: u16, pos: Position) {
        let p = &self.players[user];
        let r = &p.recruitment;
        let bank = r.bank;
        if (p.position.x < 2480) != (bank == 1) {
            self.message(user, "Use the bridge to cross between banks.");
            return;
        }
        if matches!(id, 7286 | 7287) {
            if (id == 7286 && bank != 0) || (id == 7287 && bank != 1) {
                return;
            }
            let unattended = 1 - bank;
            let c = r.charges;
            if (c[0] == bank && c[1] == bank) || (c[1] == bank && c[2] == bank) {
                self.recruitment_fail(
                    user,
                    "You left predator and prey together unattended. The cargo is lost.",
                );
                return;
            }
            self.players.get_mut(user).unwrap().recruitment.bank = unattended;
            self.teleport_player_plane(
                user,
                if bank == 0 { 2476 } else { 2484 },
                4972,
                0,
                "You carefully cross the precarious bridge.",
            );
        } else {
            if (pos.x < 2480) != (bank == 1) {
                return;
            }
            let i = match id {
                7277 => 0,
                7281 => 1,
                _ => 2,
            };
            let carried = r.charges.iter().position(|&b| b == 2);
            if r.charges[i] == 2 {
                self.players.get_mut(user).unwrap().recruitment.charges[i] = bank;
                self.message(user, "You put your charge down on this bank.");
            } else if r.charges[i] == bank && carried.is_none() {
                self.players.get_mut(user).unwrap().recruitment.charges[i] = 2;
                self.message(user,"You pick up one charge. Cross the bridge, then click its marker to put it down.");
            } else {
                self.message(
                    user,
                    "Carry only one charge at a time; that charge must be on your bank.",
                );
            }
            if self.players[user].recruitment.charges == [1; 3] {
                self.recruitment_pass(user);
            }
        }
    }
    fn recruitment_lab(&mut self, user: &str, id: u16) {
        // Every supply is available once per attempt. Four water vials total.
        const SUPPLIES: &[(u16, &[u16])] = &[
            (7328, &[5588]),
            (7327, &[5604]),
            (7329, &[5605]),
            (7333, &[5578, 5582]),
            (7334, &[5577]),
            (7335, &[5579]),
            (7336, &[5580]),
            (7337, &[5581]),
            (7338, &[5583]),
            (7339, &[5584]),
            (7340, &[5582, 5582, 5582]),
            (7347, &[5600]),
            (7348, &[5601]),
            (7349, &[5602]),
            (7350, &[5603]),
            (7331, &[5586]),
        ];
        if let Some((i, (_, items))) = SUPPLIES.iter().enumerate().find(|(_, s)| s.0 == id) {
            if self.players[user].recruitment.taken & (1 << i) != 0 {
                self.message(user,"You have already taken these supplies. Quit and restart if you need replacements.");
                return;
            }
            let give: Vec<_> = items.iter().map(|&id| (id, 1)).collect();
            if self.recruitment_exchange(user, &[], &give) {
                self.players.get_mut(user).unwrap().recruitment.taken |= 1 << i;
                self.message(user, "You search the room and take the supplies.");
            }
            return;
        }
        match id {
            7346 => {
                if self.recruitment_exchange(user, &[(5593, 1)], &[(5594, 1)]) {
                    self.message(user, "You make a key impression in the hardening gypsum.");
                }
            }
            7332 => self.recruitment_menu(
                user,
                0,
                80,
                "Bunsen burner",
                "Choose what to heat.",
                &[
                    "Burn the spade's wooden handle.",
                    "Cast the bronze key in the tin.",
                    "Leave.",
                ],
            ),
            7343 => {
                let p = &self.players[user];
                let d = p.recruitment.door;
                if d & 8 != 0 {
                    self.message(
                        user,
                        "The stone door is open. Finish making the bronze key for the exit.",
                    );
                    return;
                }
                if d & 1 == 0 {
                    if self.recruitment_exchange(user, &[(5587, 1)], &[]) {
                        self.players.get_mut(user).unwrap().recruitment.door |= 1;
                        self.message(
                            user,
                            "You fit the handleless spade into the stone door's hole.",
                        );
                    }
                } else if d & 2 == 0 && p.count_item(5582) > 0 {
                    if self.recruitment_exchange(user, &[(5582, 1)], &[(229, 1)]) {
                        self.players.get_mut(user).unwrap().recruitment.door |= 2;
                        self.message(user, "You wet the spade with the liquid.");
                    }
                } else if d & 4 == 0 && p.count_item(5577) > 0 {
                    if self.recruitment_exchange(user, &[(5577, 1)], &[(229, 1)]) {
                        self.players.get_mut(user).unwrap().recruitment.door |= 4;
                        self.message(
                            user,
                            "Cupric sulphate reacts on the wet spade, heating and expanding it.",
                        );
                    }
                } else if d & 7 == 7 {
                    self.players.get_mut(user).unwrap().recruitment.door |= 8;
                    self.message(user, "You pull the spade and swing the stone door open.");
                } else {
                    self.message(user,"The loose spade needs water and cupric sulphate before it will act as a handle.");
                }
            }
            _ => {}
        }
        if self.players[user].recruitment.door & 8 != 0 && self.players[user].count_item(5585) > 0 {
            self.recruitment_pass(user);
        }
    }
    pub(in crate::world) fn recruitment_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        let p = &self.players[user];
        if p.recruitment.current() != Some(5) || p.recruitment.failed {
            return false;
        }
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        let out = match (a, b) {
            (5579, 5600) => 5592,
            (5582, 5592) => 5593,
            (5583, 5594) => 5595,
            (5584, 5594) => 5596,
            (5584, 5595) | (5583, 5596) => 5597,
            (5598, 5601) | (5598, 5602) | (5598, 5605) => {
                if self.recruitment_exchange(user, &[(5598, 1)], &[(5594, 1), (5585, 1)]) {
                    self.message(user, "You prise the cast bronze key out of its tin mould.");
                    if self.players[user].recruitment.door & 8 != 0 {
                        self.recruitment_pass(user);
                    }
                }
                return true;
            }
            _ => return false,
        };
        if self.recruitment_exchange(user, &[(a, 1), (b, 1)], &[(out, 1), (229, 1)]) {
            self.message(user, "You combine the laboratory materials.");
        }
        true
    }
    pub(in crate::world) fn recruitment_read(&mut self, user: &str, slot: u8) -> bool {
        if self.players[user]
            .inventory
            .get(slot as usize)
            .is_none_or(|s| s.id != 5588)
        {
            return false;
        }
        self.players.get_mut(user).unwrap().recruitment.notes = true;
        for line in [
            "Notes: gypsum + liquid in a tin makes a mould.",
            "Press the wet mould on the chained key; add both ore powders.",
            "Heat the filled tin, then prise out the key with a knife or chisel.",
            "Burn the spade handle. Fit the metal spade into the stone door.",
            "Add liquid and cupric sulphate to expand the spade.",
            "Pull the spade to open the door; use the bronze key for the exit.",
        ] {
            self.message(user, line);
        }
        true
    }
    fn recruitment_spawn_leye(&mut self, user: &str) {
        if self.players[user].recruitment.leye.is_some() {
            self.message(user, "Sir Leye is already waiting for you.");
            return;
        }
        let Some(index) = self.free_npc_index() else {
            return;
        };
        let pos = tile(2460, 4963);
        self.npcs.push(LiveNpc {
            index,
            npc_id: 2285,
            spawn: pos,
            position: pos,
            wander_radius: 0,
            hp: crate::world::npc_def(2285).max_hp,
            respawn_at: None,
            wander_cooldown: 0,
            target: Some(user.into()),
            poison_severity: 0,
            poison_ticks: 0,
            poison_owner: None,
        });
        let r = &mut self.players.get_mut(user).unwrap().recruitment;
        r.leye = Some(index);
        r.until = self.tick_count + 400;
        self.broadcast(&packets::encode_npc_update(
            &self.npcs.last().unwrap().view(),
        ));
        self.message(
            user,
            "Sir Leye: No man may defeat me! Attack Sir Leye with your fists.",
        );
    }
    pub(in crate::world) fn recruitment_can_attack(&self, user: &str, index: u16) -> bool {
        self.npcs.iter().find(|n| n.index == index).is_none_or(|n| {
            n.npc_id != 2285
                || self.players.get(user).is_some_and(|p| {
                    p.recruitment.current() == Some(2)
                        && !p.recruitment.failed
                        && p.recruitment.leye == Some(index)
                })
        })
    }
    pub(in crate::world) fn recruitment_tick(&mut self) {
        let users: Vec<_> = self
            .players
            .iter()
            .filter(|(_, p)| p.recruitment.active)
            .map(|(u, _)| u.clone())
            .collect();
        for user in users {
            let p = &self.players[&user];
            let r = p.recruitment.clone();
            let here = p.position;
            if p.stage(q::ID) != 2
                || p.current_hp <= 0
                || p.position.plane != 0
                || !(2432..=2495).contains(&p.position.x)
                || !(4928..=4990).contains(&p.position.y)
            {
                self.recruitment_leave(&user);
                continue;
            }
            if r.failed || r.passed {
                continue;
            }
            if r.current() == Some(1) && r.started && r.until > 0 && self.tick_count >= r.until {
                self.players.get_mut(&user).unwrap().recruitment.until = 0;
                if let Some(index) = self
                    .npcs
                    .iter()
                    .find(|n| n.npc_id == 2283 && n.spawn == tile(2458, 4980))
                    .map(|n| n.index)
                {
                    self.recruitment_material(&user, index);
                }
            }
            if r.current() == Some(3) && r.started {
                if r.origin != Some(here) {
                    self.recruitment_fail(&user, "You moved. Patience was the test.");
                } else if self.tick_count >= r.until {
                    self.recruitment_pass(&user);
                }
            }
            if let Some(index) = r.leye {
                let dead = self
                    .npcs
                    .iter()
                    .find(|n| n.index == index)
                    .is_some_and(|n| n.hp <= 0);
                // Passing the trial retires this life; it must not replace a
                // successful kill's final impact/death with an early removal.
                if dead && self.npc_death_impacts_pending(index) {
                    continue;
                }
                if dead {
                    self.recruitment_clear_leye(&user);
                    self.recruitment_pass(&user);
                } else if self.tick_count >= r.until {
                    self.recruitment_clear_leye(&user);
                    self.recruitment_fail(&user, "You ran out of time to defeat Sir Leye.");
                } else {
                    let target = self.players[&user].position;
                    if let Some(n) = self.npcs.iter().find(|n| n.index == index) {
                        if chebyshev(&n.position, &target) > 1 {
                            let map: &dyn crate::movement::TileMap = match &self.terrain {
                                Some(m) => m,
                                None => &crate::movement::OpenWorldMap,
                            };
                            if let Some(next) = crate::movement::approach(map, n.position, target)
                                .and_then(|p| p.first().copied())
                            {
                                let n = self.npcs.iter_mut().find(|n| n.index == index).unwrap();
                                n.position = next;
                                let v = n.view();
                                self.broadcast(&packets::encode_npc_update(&v));
                            }
                        }
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests;
