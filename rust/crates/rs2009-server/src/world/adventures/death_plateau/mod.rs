//! Source: Death Plateau Kotlin at 2009Scape 88f3482; see docs/quests/death-plateau.md.
use super::*;
use rand::Rng;
use rs2009_protocol::adventures::death_plateau as d;

pub(in crate::world) fn sites(objects: bool) -> impl Iterator<Item = (u16, Position)> {
    let rows = if objects { d::OBJECTS } else { d::ACTORS };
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
pub(in crate::world) fn on_site(id: u16, pos: Position) -> bool {
    sites(false).any(|(n, p)| n == id && p == pos)
}
pub(in crate::world) fn ground_items() -> impl Iterator<Item = crate::world::GroundItem> {
    d::BALLS
        .into_iter()
        .map(|(item_id, _, x, y)| crate::world::GroundItem {
            item_id,
            amount: 1,
            position: tile(x, y),
            despawn_at: u64::MAX,
        })
}
fn npc_menu(id: u16, stage: u8) -> Option<(&'static str, Vec<&'static str>)> {
    Some(match (id, stage) {
        (1060, 0) => ("Trolls hold Death Plateau. Will you find a hidden approach and recover our equipment-room combination?", vec!["I'll find another way.", "No, sorry."]),
        (1080, 5) => ("How can I help?", vec!["Who guarded the equipment room last night?", "Do you know another way up the plateau?", "Goodbye."]),
        (1078, 10) => ("I lost the combination, but I don't want to talk about it!", vec!["I'll ask Eohric for advice.", "Goodbye."]),
        (1080, 11) => ("Harold has a weakness for drinking and gambling. Buy him an Asgarnian ale and he may open up.", vec!["I'll try that.", "Goodbye."]),
        (1078, 12) => ("Now you're talking! An Asgarnian ale, please!", vec!["Give Asgarnian ale.", "I'll get one."]),
        (1078, 13 | 14) => ("What can I do for you?", vec!["Where did you lose the combination?", "Can I buy you another drink?", "Would you like to gamble?", "Goodbye."]),
        (1070, 19) => ("Those trolls are noisy. What do you want?", vec!["I'm looking for last night's guard.", "Do you know another way up Death Plateau?", "Goodbye."]),
        (1071, 20) => ("I know a secret path. Bring ten loaves of bread, ten cooked trout, and have Dunstan repair my climbing boots.", vec!["I'll get those for you.", "I'll find the path myself."]),
        (1082, 21) => ("Get my son accepted into the Imperial Guard and I'll spike the boots. Bring an iron bar too.", vec!["I'll speak to Denulth.", "Goodbye."]),
        (1060, 22) => ("Dunstan's son is promising. For this mission, I will admit him to the Imperial Guard.", vec!["Take the entrance certificate.", "Goodbye."]),
        (1082, 23) => ("Have you brought my son's entrance certificate?", vec!["Give the certificate.", "Goodbye."]),
        (1082, 24) => ("Give me the climbing boots and an iron bar for their spikes.", vec!["Make spiked boots.", "Goodbye."]),
        (1071, 24) => ("Have you brought all my winter supplies? I need everything together.", vec!["Give ten bread, ten cooked trout and spiked boots.", "Goodbye."]),
        (1060, 26) => ("Is the secret path safe, and have you unlocked the equipment room? Bring me the map and combination.", vec!["Give map and combination; report the safe path.", "Goodbye."]),
        _ => return None,
    })
}
impl WorldState {
    fn plateau_menu(
        &mut self,
        user: &str,
        index: u16,
        node: u8,
        name: &str,
        line: &str,
        options: Vec<String>,
    ) {
        let p = self.players.get_mut(user).unwrap();
        p.dialogue = Some((index, d::ID, node));
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.shop_open = None;
        self.send_to(
            user,
            &packets::encode_dialogue(&packets::DialogueView {
                npc_index: index,
                name: name.into(),
                line: line.into(),
                options,
            }),
        );
    }
    fn plateau_stage(&mut self, user: &str, stage: u8) {
        let p = self.players.get_mut(user).unwrap();
        p.quests.insert(d::ID, stage);
        p.death_plateau.source_stages = true;
        p.dialogue = None;
        self.send_quest_list(user);
        if let Some(s) = d::QUEST.steps.get(stage as usize) {
            self.message(user, &format!("Death Plateau: {}", s.text));
        }
    }
    /// All quest handovers commit together, including inventory capacity checks.
    fn plateau_exchange(&mut self, user: &str, take: &[(u16, u32)], give: &[(u16, u32)]) -> bool {
        let p = self.players.get_mut(user).unwrap();
        for &(id, n) in take {
            if p.count_item(id) < n {
                self.message(
                    user,
                    &format!("Bring {n} x {} in your pack.", self.item_defs.name(id)),
                );
                return false;
            }
        }
        let before = p.inventory.clone();
        for &(id, n) in take {
            remove_items(p, id, n);
        }
        for &(id, n) in give {
            if n == 0 {
                continue;
            }
            let added = if Player::stackable(id) {
                p.add_item(id, n)
            } else {
                (0..n).all(|_| p.add_item(id, 1))
            };
            if n > 0 && !added {
                p.inventory = before;
                self.message(user, "Free space for the quest items and try again.");
                return false;
            }
        }
        self.send_item_panels(user);
        true
    }
    pub(in crate::world) fn plateau_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if !on_site(id, pos) {
            return false;
        }
        let p = &self.players[user];
        if p.tutorial_step.is_some()
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 3
        {
            return false;
        }
        let stage = p.stage(d::ID);
        if id == 1071 && !(20..=29).contains(&stage) {
            self.plateau_menu(
                user,
                index,
                221,
                "Tenzing",
                "Would you like to buy a pair of climbing boots for 12 coins?",
                vec![
                    "Buy climbing boots (12 coins).".into(),
                    "No, thank you.".into(),
                ],
            );
            return true;
        }
        // Denulth and Dunstan retain their unrelated adventure conversations.
        if stage == STAGE_COMPLETE || stage == 0 && id != 1060 {
            return false;
        }
        let recover = match (id, stage) {
            (1078, 15) => Some(3103),
            (1078, 16..=26) => Some(3102),
            (1060, 23) => Some(3114),
            (1071, 21..=24) if !p.owns(3105) && !p.owns(3107) => Some(3105),
            (1071, 25..=26) => Some(3104),
            _ => None,
        };
        if let Some(item) = recover.filter(|item| !p.owns(*item)) {
            self.players.get_mut(user).unwrap().dialogue = None;
            if self.plateau_exchange(user, &[], &[(item, 1)]) {
                self.message(user, "You receive a replacement for the lost quest item.");
            }
            return true;
        }
        if let Some((line, options)) = npc_menu(id, stage) {
            let name = d::ACTORS.iter().find(|(s, _)| s.id == id).unwrap().0.label;
            self.plateau_menu(
                user,
                index,
                stage,
                name,
                line,
                options.into_iter().map(str::to_string).collect(),
            );
        } else {
            let hint = if stage == 25 && id == 1060 {
                "Check the secret path yourself before reporting success. Follow it to 2866, 3609."
            } else {
                d::QUEST
                    .steps
                    .get(stage as usize)
                    .map_or("Continue your mission.", |s| s.text)
            };
            self.message(user, hint);
        }
        true
    }
    pub(in crate::world) fn plateau_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        self.players.get_mut(user).unwrap().dialogue = None;
        self.close_dialogue(user);
        if (128..134).contains(&node) {
            self.plateau_plate_reply(user, (node - 128) as usize, choice);
            return;
        }
        if node == 220 {
            self.plateau_smith_reply(user, index, choice);
            return;
        }
        let Some(npc) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return;
        };
        let (id, pos) = (npc.npc_id, npc.spawn);
        let p = &self.players[user];
        let stage = p.stage(d::ID);
        if !on_site(id, pos)
            || p.tutorial_step.is_some()
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 3
        {
            return;
        }
        if node == 221 {
            if id == 1071 && !(20..=29).contains(&stage) && choice == 0 {
                self.plateau_exchange(user, &[(995, 12)], &[(3105, 1)]);
            }
            return;
        }
        if node == 61 {
            if id == 1078 && matches!(stage, 13 | 14) {
                if let Some(&wager) = [50, 100, 500, 1000].get(choice as usize) {
                    let mut rng = rand::thread_rng();
                    let mut rolls = [0u8; 4];
                    for _ in 0..6 {
                        rolls = std::array::from_fn(|_| rng.gen_range(1..=5));
                        if rolls[0] + rolls[1] != rolls[2] + rolls[3] {
                            break;
                        }
                    }
                    self.plateau_wager(user, wager, rolls);
                }
            }
            return;
        }
        if stage != node {
            return;
        }
        let Some((_, options)) = npc_menu(id, stage) else {
            return;
        };
        if choice as usize >= options.len() {
            return;
        }
        match (id, stage, choice) {
            (1060, 0, 0) => self.plateau_stage(user, 5),
            (1080, 5, 0) => {
                self.players.get_mut(user).unwrap().death_plateau.harold_money = 200;
                self.plateau_stage(user, 10);
            }
            (1080, 5, 1) => self.message(user, "I don't know another way. The land to the northeast is rocky and barren."),
            (1078, 10, 0) => self.plateau_stage(user, 11),
            (1080, 11, 0) => self.plateau_stage(user, 12),
            (1078, 12, 0) => {
                if self.plateau_exchange(user, &[(1905, 1)], &[]) {
                    self.players.get_mut(user).unwrap().death_plateau.harold_money = 200;
                    self.plateau_stage(user, 13);
                }
            }
            (1078, 13 | 14, 0) => self.message(user, "Harold has searched the castle and his room. He cannot remember where he lost the combination."),
            (1078, 13, 1) => {
                let cocktail = if self.players[user].count_item(2064) > 0 { 2064 } else { 2028 };
                if self.plateau_exchange(user, &[(cocktail, 1)], &[]) { self.plateau_stage(user, 14); }
            }
            (1078, 14, 1) => self.message(user, "Harold has had enough to drink."),
            (1078, 13 | 14, 2) => self.plateau_menu(user, index, 61, "Harold", "Choose your wager. Once the dice roll, the stake is committed. Maximum: 1000 coins.", ["50 coins", "100 coins", "500 coins", "1000 coins"].map(str::to_string).into()),
            (1070, 19, 0) => self.message(user, "Saba knows nothing about the guard. Ask him about a route up the plateau."),
            (1070, 19, 1) => self.plateau_stage(user, 20),
            (1071, 20, 0) => {
                if self.plateau_exchange(user, &[], &[(3105, 1)]) { self.plateau_stage(user, 21); }
            }
            (1082, 21, 0) => self.plateau_stage(user, 22),
            (1060, 22, 0) => {
                if self.plateau_exchange(user, &[], &[(3114, 1)]) { self.plateau_stage(user, 23); }
            }
            (1082, 23, 0) => {
                if self.plateau_exchange(user, &[(3114, 1)], &[]) { self.plateau_stage(user, 24); }
            }
            (1082, 24, 0) => {
                if self.plateau_exchange(user, &[(3105, 1), (2351, 1)], &[(3107, 1)]) {
                    self.message(user, "Dunstan fits new spikes to the climbing boots. Return them to Tenzing with his food.");
                }
            }
            (1071, 24, 0) => {
                if self.plateau_exchange(user, &[(3107, 1), (2309, 10), (333, 10)], &[(3104, 1)]) { self.plateau_stage(user, 25); }
            }
            (1060, 26, 0) => self.advance_adventure(user, &d::QUEST, 26, 0),
            _ => (),
        }
    }
    /// Source bankroll: stake is taken; wins pay twice the wager while solvent.
    /// A winning wager greater than Harold's money pays his remaining money + IOU.
    fn plateau_wager(&mut self, user: &str, wager: u32, dice: [u8; 4]) {
        let p = &self.players[user];
        let stage = p.stage(d::ID);
        if !matches!(stage, 13 | 14)
            || !(1..=1000).contains(&wager)
            || dice.iter().any(|d| !(1..=5).contains(d))
        {
            return;
        }
        let win = stage == 14 || dice[0] + dice[1] < dice[2] + dice[3];
        let money = p.death_plateau.harold_money;
        let insolvent = win && wager > money;
        let give = if insolvent {
            vec![(995, money), (3103, 1)]
        } else if win {
            vec![(995, wager * 2)]
        } else {
            vec![]
        };
        if !self.plateau_exchange(user, &[(995, wager)], &give) {
            return;
        }
        self.players
            .get_mut(user)
            .unwrap()
            .death_plateau
            .harold_money = if insolvent {
            0
        } else if win {
            money - wager
        } else {
            money.saturating_add(wager)
        };
        self.message(
            user,
            &format!(
                "Harold rolls {} + {}; you roll {} + {}. {}",
                dice[0],
                dice[1],
                dice[2],
                dice[3],
                if insolvent {
                    "Harold cannot pay and writes an IOU."
                } else if win {
                    "You win!"
                } else {
                    "You lose your stake."
                }
            ),
        );
        if insolvent {
            self.plateau_stage(user, 15);
        }
    }
    pub(in crate::world) fn plateau_read(&mut self, user: &str, slot: u8) -> bool {
        let Some(item) = self
            .players
            .get(user)
            .and_then(|p| p.inventory.get(slot as usize))
            .map(|i| i.id)
        else {
            return false;
        };
        if !matches!(item, 3102..=3104 | 3114) {
            return false;
        }
        let stage = self.players[user].stage(d::ID);
        if item == 3103 && stage == 15 && self.plateau_exchange(user, &[(3103, 1)], &[(3102, 1)]) {
            self.plateau_stage(user, 16);
        }
        self.message(user, match item {
            3102 | 3103 => d::COMBINATION,
            3104 => "The map shows a path behind Tenzing's hut. Cross his back door and stile, then follow the path to 2866, 3609.",
            _ => "This certifies that Dunstan's son has been accepted for training in the Imperial Guard.",
        });
        true
    }
    pub(in crate::world) fn plateau_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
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
            return false;
        }
        let stage = p.stage(d::ID);
        if let Some(plate) = d::PLATES
            .iter()
            .position(|&(n, x, y)| n == id && x == pos.x && y == pos.y)
        {
            if stage != 16 {
                self.message(
                    user,
                    "Recover and read the combination before using the mechanism.",
                );
                return true;
            }
            let current = p.death_plateau.balls[plate];
            let line = format!(
                "Plate ({}, {}). Current ball: {}. {}",
                pos.x,
                pos.y,
                if current == 0 {
                    "empty"
                } else {
                    self.item_defs.name(current)
                },
                d::COMBINATION
            );
            self.plateau_menu(
                user,
                0,
                128 + plate as u8,
                "Stone mechanism",
                &line,
                [
                    "Place red",
                    "Place blue",
                    "Place yellow",
                    "Place purple",
                    "Place green",
                    "Recover ball / leave empty",
                    "Cancel",
                ]
                .map(str::to_string)
                .into(),
            );
            return true;
        }
        let here = p.position;
        let destination = match id {
            1568 => Some(Position { plane: 1, ..pos }),
            1569 => Some(Position { plane: 0, ..pos }),
            3735 => Some(tile(2269, 4752)),
            32738 => Some(tile(2858, 3577)),
            3747 => Some(tile_on(2906, if here.y >= 3543 { 3542 } else { 3544 }, 1)),
            3743 if stage >= 19 => Some(tile(2895, if here.y <= 3567 { 3568 } else { 3566 })),
            3743 => {
                self.message(user, "The equipment room door is locked.");
                None
            }
            3745 if pos.x == 2823 && (stage >= 20 || here.x <= 2822) => {
                Some(tile(if here.x <= 2822 { 2824 } else { 2822 }, 3555))
            }
            3745 if pos.x == 2820 && (stage >= 25 || here.y > 3558) => {
                Some(tile(2820, if here.y > 3558 { 3557 } else { 3559 }))
            }
            3730 if stage >= 25 || here.x < 2818 => {
                Some(tile(if here.x < 2818 { 2819 } else { 2817 }, 3559))
            }
            _ => {
                self.message(
                    user,
                    "Tenzing asks you to complete his errand before using this way.",
                );
                None
            }
        };
        if let Some(to) = destination {
            self.teleport_player_plane(user, to.x, to.y, to.plane, "You pass through.");
        }
        true
    }
    fn plateau_plate_reply(&mut self, user: &str, plate: usize, choice: u8) {
        let (_, x, y) = d::PLATES[plate];
        let p = &self.players[user];
        if p.stage(d::ID) != 16
            || p.tutorial_step.is_some()
            || p.position.plane != 0
            || chebyshev(&p.position, &tile(x, y)) > 1
            || choice > 5
        {
            return;
        }
        let old = p.death_plateau.balls[plate];
        let new = d::BALLS.get(choice as usize).map_or(0, |s| s.0);
        if old == new {
            return;
        }
        let take = if new == 0 { vec![] } else { vec![(new, 1)] };
        let give = if old == 0 { vec![] } else { vec![(old, 1)] };
        if !self.plateau_exchange(user, &take, &give) {
            return;
        }
        self.players.get_mut(user).unwrap().death_plateau.balls[plate] = new;
        if self.players[user].death_plateau.balls == d::SOLUTION {
            self.message(user, "The equipment room door has unlocked.");
            self.plateau_stage(user, 19);
        }
    }
    pub(in crate::world) fn plateau_walk(&mut self, user: &str, pos: Position) {
        if pos == tile(2866, 3609) && self.players[user].stage(d::ID) == 25 {
            self.message(user, "You can see Death Plateau. The trolls have not found this path; it is safe for the Imperial Guard.");
            self.plateau_stage(user, 26);
        }
    }
    pub(in crate::world) fn plateau_ground_items(&mut self) {
        if self.tick_count % 2 != 0 {
            return;
        }
        for (item, _, x, y) in d::BALLS {
            if !self
                .ground_items
                .iter()
                .any(|g| g.item_id == item && g.position == tile(x, y))
            {
                self.spawn_ground_item(item, 1, tile(x, y));
            }
        }
    }
}
fn tile_on(x: u16, y: u16, plane: u8) -> Position {
    Position { x, y, plane }
}
mod smithing;
#[cfg(test)]
mod tests;
