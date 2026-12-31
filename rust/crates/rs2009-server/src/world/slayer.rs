//! Slayer masters, task credit, equipment and reward purchases (#68).
//! Numeric requirements and weights follow the singleplayer Master and Tasks
//! tables for monsters present in this world's NPC data. Save stable NPC ids
//! so adding another task does not renumber existing assignments.
use super::{chebyshev, npc_def, remove_items, Player, WorldState};
use rand::seq::SliceRandom;
use rand::Rng;
use rs2009_db::saves::{Position, SlayerTask};
use rs2009_protocol::packets::{self, skill_id as skill, DialogueView};

pub(super) const DIALOGUE: u8 = u8::MAX - 1;
const HELMET: u16 = 13263;
const PARTS: [u16; 5] = [4551, 4168, 4166, 4164, 8921];

pub(super) struct Master {
    pub(super) id: u16,
    pub(super) name: &'static str,
    combat: u16,
    slayer: u8,
    amount: [u16; 2],
    points: [u32; 3],
}

#[rustfmt::skip]
const MASTERS: [Master; 6] = [
    Master { id: 8273, name: "Turael",   combat: 3,   slayer: 1,  amount: [15, 50],   points: [0, 0, 0] },
    Master { id: 8274, name: "Mazchna",  combat: 20,  slayer: 1,  amount: [40, 70],   points: [2, 5, 15] },
    Master { id: 1597, name: "Vannaka",  combat: 40,  slayer: 1,  amount: [60, 120],  points: [4, 20, 60] },
    Master { id: 1598, name: "Chaeldar", combat: 70,  slayer: 1,  amount: [110, 170], points: [10, 50, 150] },
    Master { id: 7780, name: "Sumona",   combat: 85,  slayer: 35, amount: [120, 185], points: [12, 60, 180] },
    Master { id: 8275, name: "Duradel",  combat: 100, slayer: 50, amount: [130, 200], points: [15, 75, 225] },
];

pub(super) fn master(id: u16) -> Option<&'static Master> {
    MASTERS.iter().find(|m| m.id == id)
}

struct Family {
    name: &'static str,
    combat: u16,
    level: u8,
    // Assignment weights in MASTERS order. A zero excludes a task.
    weights: [u8; 6],
    ids: &'static [u16],
}

const fn family(
    name: &'static str,
    combat: u16,
    level: u8,
    weights: [u8; 6],
    ids: &'static [u16],
) -> Family {
    Family {
        name,
        combat,
        level,
        weights,
        ids,
    }
}

#[rustfmt::skip]
const FAMILIES: &[Family] = &[
    family("birds", 1, 1, [6,0,0,0,0,0], &[41, 951, 1017, 1401, 1402, 2313, 2314, 2315, 46, 1475, 1476, 1550]),
    family("goblins", 1, 1, [7,0,0,0,0,0], &[100,101,102,444,445,1769,1770,1771,1772,1773,1774,1775,1776,2274,2275,2276,2277,2278,2279,2280,2281,2678,2679,2680,2681,3264,3265,3266,3267]),
    family("spiders", 1, 1, [6,0,0,0,0,0], &[61,63,134,977,1004,1009,1221,1473,1474,2034,4400,4401]),
    family("monkeys", 1, 1, [6,0,0,0,0,0], &[132,1463,1464,2301,4344,4363]),
    family("bats", 5, 1, [7,7,0,0,0,0], &[412,78,3711]),
    family("cows", 5, 1, [8,0,0,0,0,0], &[81,1766,1768,2310,397,955,1767,3309]),
    family("dwarves", 6, 1, [7,0,0,0,0,0], &[118,120,121,382,3219,3220,3221,3268,3269,3270,3271,3272]),
    family("scorpions", 7, 1, [7,0,0,0,0,0], &[107,1477,4402,4403,144]),
    family("zombies", 10, 1, [7,7,0,0,0,0], &[73,74,75,76,2060,2714,4392,4393,4394,5298,5300,5303,5310,5311,5312,5313,5314,5316,5318,5323,5324,5325,5326,5327]),
    family("bears", 13, 1, [7,6,0,0,0,0], &[106,105,1195,3645,3664,1326,1327]),
    family("ghosts", 13, 1, [7,7,7,0,0,0], &[103,104,491,1541,1549,2716,2931,4387,388,5342,5343,5344]),
    family("dogs", 15, 1, [7,7,0,0,0,0], &[99,3582,1994,1593,1594]),
    family("skeletons", 15, 1, [7,7,0,0,0,0], &[90,91,92,93,94,459,1471,1575,1973,2036,2037,2715,2717,5332,5333,5334,5337,5338,5339,5340,5341]),
    family("kalphites", 15, 1, [6,6,7,11,10,9], &[1153,1154,1155,1156,1157,1159,1160,1161]),
    family("wolves", 20, 1, [7,7,0,0,0,0], &[95,96,97,141,142,143,839,1198,1330,1558,1559,1951,1952,4413,4414,6047]),
    family("hobgoblins", 20, 1, [0,7,0,0,0,0], &[122,123,2685,2686,3061]),
    family("hill giants", 25, 1, [0,7,7,0,0,0], &[117,4689,4690,3058,4691,4692,4693]),
    family("ghouls", 25, 1, [0,7,7,0,0,0], &[1218,3059]),
    family("moss giants", 40, 1, [0,0,7,0,0,0], &[112,1587,1588,1681,4534,4688,4706]),
    family("ice giants", 50, 1, [0,0,7,0,0,0], &[111,3072,4685,4686,4687]),
    family("trolls", 60, 1, [0,0,7,11,10,0], &[72,1098,1096,1097,1095,1101,1105,1102,1103,1104,1106,1107,1108,1109,1110,1111,1112,1130,1138]),
    family("lesser demons", 60, 1, [0,0,7,9,0,0], &[82,6203,3064,4694,4695,6206,4696,4697,6101]),
    family("fire giants", 65, 1, [0,0,7,12,10,7], &[110,1582,1583,1584,1585,1586,7003,7004]),
    family("greater demons", 75, 1, [0,0,0,9,10,9], &[83,4698,4699,4700,4701,6204]),
    family("hellhounds", 75, 1, [0,0,7,9,10,10], &[49,3586,6210]),
    family("black demons", 80, 1, [0,0,0,0,10,8], &[84,677,4702,4703,4704,4705,6208]),
    family("crawling hands", 1, 5, [8,8,6,5,0,0], &[1648,1649,1650,1651,1652,1653,1654,1655,1656,1657]),
    family("cave bugs", 1, 7, [8,8,7,5,0,0], &[1832,5750]),
    family("cave crawlers", 10, 10, [8,8,7,5,15,0], &[1600,1601,1602,1603]),
    family("banshees", 20, 15, [8,8,6,5,15,0], &[1612]),
    family("cave slimes", 15, 17, [8,8,7,6,0,0], &[1831]),
    family("rockslugs", 20, 20, [0,8,7,5,0,0], &[1631,1632]),
    family("desert lizards", 15, 22, [8,8,7,5,0,0], &[2803,2804,2805,2806,2807,2808]),
    family("cockatrices", 25, 25, [0,8,8,6,0,0], &[1620,1621]),
    family("pyrefiends", 25, 30, [0,8,8,6,0,0], &[1633,1634,1635,1636,6216]),
    family("basilisks", 40, 40, [0,0,8,7,15,0], &[1616,1617]),
    family("infernal mages", 40, 45, [0,0,8,7,0,0], &[1643,1644,1645,1646,1647]),
    family("bloodvelds", 50, 50, [0,0,8,8,10,8], &[1618,1619,6215,7643,7642]),
    family("jellies", 57, 52, [0,0,8,10,0,0], &[1637,1638,1639,1640,1641,1642]),
    family("turoth", 60, 55, [0,0,8,10,15,0], &[1622,1611,1623,1626,1627,1628,1629,1630,7800]),
    family("cave horrors", 85, 58, [0,0,0,10,15,0], &[4353,4354,4355,4356,4357]),
    family("aberrant spectres", 65, 60, [0,0,8,8,15,7], &[1604,1605,1606,1607,7801,7802,7803,7804]),
    family("dust devils", 70, 65, [0,0,8,9,15,5], &[1624]),
    family("kurasks", 65, 70, [0,0,7,12,15,0], &[1608,1609,4229,7805,7797]),
    family("gargoyles", 80, 75, [0,0,0,11,10,8], &[1610,6389]),
    family("nechryael", 85, 80, [0,0,0,12,10,9], &[1613]),
    family("abyssal demons", 85, 85, [0,0,0,12,10,12], &[1615]),
    family("dark beasts", 90, 90, [0,0,0,0,0,11], &[2783]),
];

fn combat(player: &Player) -> u16 {
    let level = |s: usize| u16::from(player.skills.levels()[s]);
    let base = level(skill::DEFENCE)
        + level(skill::HITPOINTS)
        + level(skill::PRAYER) / 2
        + level(skill::SUMMONING) / 2;
    let attack = (level(skill::ATTACK) + level(skill::STRENGTH))
        .max(3 * level(skill::MAGIC).max(level(skill::RANGED)) / 2);
    (10 * base + 13 * attack) / 40
}

fn assigned(player: &Player) -> Option<&'static Family> {
    let task = player.slayer.task.as_ref()?;
    FAMILIES
        .iter()
        .find(|f| f.ids[0] == task.family && task.remaining > 0)
}

fn on_task(player: &Player, npc: u16) -> bool {
    assigned(player).is_some_and(|f| f.ids.contains(&npc))
}

fn wearing(player: &Player, id: u16) -> bool {
    player.equipment.iter().any(|s| s.id == id)
}

pub(super) fn melee_max_hit(player: &Player, npc_id: u16, max: u32) -> u32 {
    if on_task(player, npc_id) && (wearing(player, HELMET) || wearing(player, 8921)) {
        max + max / 6
    } else {
        max
    }
}

pub(super) fn refusal(player: &Player, npc: u16, defs: &crate::items::ItemDefs) -> Option<String> {
    let family = FAMILIES
        .iter()
        .find(|f| f.level > 1 && f.ids.contains(&npc))?;
    if player.skills.levels()[skill::SLAYER] < family.level {
        return Some(format!(
            "You need level {} Slayer to fight {}.",
            family.level, family.name
        ));
    }
    if matches!(npc, 1615 | 2783) && !on_task(player, npc) {
        return Some(format!(
            "You can only fight {} on a Slayer assignment.",
            family.name
        ));
    }
    let helm = wearing(player, HELMET);
    let need = match npc {
        1612 if !helm && !wearing(player, 4166) => "earmuffs",
        1604..=1607 | 7801..=7804 if !helm && !wearing(player, 4168) => "a nose peg",
        1624 if !helm && !wearing(player, 4164) => "a face mask",
        1616 | 1617 | 1620 | 1621 if !wearing(player, 4156) => "a mirror shield",
        1610 | 6389 if player.count_item(4162) == 0 => "a rock hammer",
        _ if matches!(family.ids[0], 1608 | 1622) => {
            let compatible = match super::combat_style(player, defs) {
                super::CombatStyle::Melee => wearing(player, 4158) || wearing(player, 13290),
                super::CombatStyle::Ranged => player
                    .equipment
                    .iter()
                    .any(|s| matches!(s.id, 4160 | 4172..=4175 | 13280)),
                super::CombatStyle::Magic(_) => false,
            };
            if compatible {
                return None;
            }
            "a leaf-bladed weapon or broad ammunition"
        }
        _ => return None,
    };
    Some(format!("You need {need} to fight {}.", family.name))
}

const fn tile(x: u16, y: u16, plane: u8) -> Position {
    Position { x, y, plane }
}

// The supplied world already populates all three floors and the Smoke Dungeon.
// Fill the empty Pollnivneach cavern independently, preserving the tower spawns.
pub(super) const CAVERN: [(u16, Position); 6] = [
    (1612, tile(3355, 9358, 0)),
    (1612, tile(3362, 9357, 0)),
    (1604, tile(3351, 9364, 0)),
    (1604, tile(3349, 9361, 0)),
    (1629, tile(3367, 9365, 0)),
    (1608, tile(3371, 9362, 0)),
];

// Each direction gets a dedicated scenery tile. The two desert destinations
// use the landing positions from SpecialLadders and SmokeDungeon.
const CLIMBS: &[(u16, Position, Position)] = &[
    (36002, tile(3358, 2971, 0), tile(3359, 9354, 0)),
    (6439, tile(3358, 9352, 0), tile(3358, 2970, 0)),
    (36002, tile(3310, 2962, 0), tile(3206, 9379, 0)),
    (6439, tile(3205, 9379, 0), tile(3310, 2963, 0)),
    (4493, tile(3434, 3537, 0), tile(3433, 3537, 1)),
    (4494, tile(3434, 3537, 1), tile(3433, 3537, 0)),
    (4495, tile(3412, 3540, 1), tile(3413, 3540, 2)),
    (4496, tile(3412, 3540, 2), tile(3413, 3540, 1)),
    // Fremennik Slayer Dungeon and the cave horror lair.
    (4499, tile(2796, 3615, 0), tile(2807, 10002, 0)),
    (4500, tile(2808, 10002, 0), tile(2795, 3615, 0)),
    (1759, tile(3749, 2973, 0), tile(3748, 9373, 0)),
    (1755, tile(3749, 9373, 0), tile(3748, 2973, 0)),
];

pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    CLIMBS.iter().map(|&(id, pos, _)| (id, pos))
}

fn status(player: &Player) -> String {
    let s = &player.slayer;
    let task = match (s.task, assigned(player)) {
        (Some(t), Some(f)) => format!("{} {} left", t.remaining, f.name),
        _ => "No assignment".into(),
    };
    format!("{task}. {} Slayer points. Streak: {}.", s.points, s.streak)
}

impl WorldState {
    pub(super) fn climb_slayer(&mut self, name: &str, obj: u16, pos: Position) -> bool {
        let Some(&(_, _, to)) = CLIMBS
            .iter()
            .find(|&&(id, from, _)| from == pos && id == obj)
        else {
            return false;
        };
        let Some(player) = self.players.get(name) else {
            return false;
        };
        if player.position.plane != pos.plane || chebyshev(&player.position, &pos) > 2 {
            self.message(name, "Move closer to climb.");
        } else {
            self.teleport_player_plane(
                name,
                to.x,
                to.y,
                to.plane,
                "You climb through to the other side.",
            );
        }
        true
    }

    pub(super) fn slayer_status(&self, name: &str) {
        if let Some(player) = self.players.get(name) {
            self.message(name, &status(player));
        }
    }

    pub(super) fn slayer_menu(&mut self, name: &str, index: u16, master: &Master, page: u8) {
        let Some(player) = self.players.get_mut(name) else {
            return;
        };
        player.pending_book = None;
        player.pending_jossik = false;
        player.shop_open = None;
        player.dialogue = Some((index, DIALOGUE, page));
        let options = match page {
            0 => [
                "Get or check assignment",
                "Buy Slayer equipment",
                "Spend Slayer points",
                "Change assignment",
            ],
            1 => [
                "Learn to make a Slayer helmet (400)",
                "10,000 Slayer XP (400)",
                "Ring of slaying (75)",
                "Supplies...",
            ],
            2 => [
                "1,000 mind and 250 death runes (35)",
                "250 broad-tipped bolts (35)",
                "250 broad arrows (35)",
                "Back",
            ],
            _ => [
                "Cancel task (30 points)",
                "Reset streak for an easier task (Turael)",
                "Back",
                "Never mind",
            ],
        };
        let view = DialogueView {
            npc_index: index,
            name: master.name.into(),
            line: status(player),
            options: options.map(String::from).into(),
        };
        self.send_to(name, &packets::encode_dialogue(&view));
    }

    pub(super) fn slayer_choice(&mut self, name: &str, index: u16, page: u8, choice: u8) {
        let Some(player) = self.players.get_mut(name) else {
            return;
        };
        player.dialogue = None;
        let Some(npc) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return;
        };
        let Some(m) = master(npc.npc_id) else { return };
        if player.position.plane != npc.position.plane
            || chebyshev(&player.position, &npc.position) > 3
        {
            self.message(name, "Get closer to your Slayer master.");
            return;
        }
        match (page, choice) {
            (0, 0) => self.assign_slayer(name, m, false),
            (0, 1) => {
                if let Some(shop) = crate::shops::shop_of_npc(m.id) {
                    self.open_shop(name, shop, index);
                }
            }
            (0, 2) | (2, 3) => self.slayer_menu(name, index, m, 1),
            (0, 3) => self.slayer_menu(name, index, m, 3),
            (1, 3) => self.slayer_menu(name, index, m, 2),
            (1 | 2, 0..=2) => self.slayer_reward(name, page, choice),
            (3, 0) => {
                if player.slayer.task.is_none() || player.slayer.points < 30 {
                    self.message(name, "You need an active task and 30 Slayer points.");
                } else {
                    player.slayer.points -= 30;
                    player.slayer.task = None;
                    self.message(name, "Task cancelled. Your streak is safe.");
                }
            }
            (3, 1) => self.assign_slayer(name, m, true),
            (3, 2) => self.slayer_menu(name, index, m, 0),
            _ => (),
        }
    }

    fn assign_slayer(&mut self, name: &str, m: &Master, replace: bool) {
        let Some(player) = self.players.get_mut(name) else {
            return;
        };
        if replace && (m.id != 8273 || !player.slayer.task.is_some_and(|t| t.master != m.id)) {
            self.message(
                name,
                "Ask Turael to replace an assignment from another master.",
            );
            return;
        }
        if !replace && assigned(player).is_some() {
            self.slayer_status(name);
            return;
        }
        let level = combat(player);
        let slayer = player.skills.levels()[skill::SLAYER];
        if level < m.combat || slayer < m.slayer {
            self.message(
                name,
                &format!(
                    "{} requires combat level {} and Slayer level {}.",
                    m.name, m.combat, m.slayer
                ),
            );
            return;
        }
        let column = MASTERS.iter().position(|row| row.id == m.id).unwrap();
        let mut rng = rand::thread_rng();
        let Ok(f) = FAMILIES.choose_weighted(&mut rng, |f| {
            if f.combat <= level && f.level <= slayer {
                u32::from(f.weights[column])
            } else {
                0
            }
        }) else {
            self.message(name, "This master has no suitable assignments yet.");
            return;
        };
        let [low, high] = match (m.id, f.ids[0]) {
            (1597, 111 | 2803) | (1598, 2803) => [30, 60],
            _ => m.amount,
        };
        let remaining = rng.gen_range(low..=high);
        if replace {
            player.slayer.streak = 0;
        }
        player.slayer.task = Some(SlayerTask {
            master: m.id,
            family: f.ids[0],
            remaining,
        });
        self.message(
            name,
            &format!(
                "Your assignment is to kill {remaining} {}. Use ::slayer to check progress.",
                f.name
            ),
        );
    }

    pub(super) fn slayer_kill(&mut self, name: &str, npc: u16) {
        let Some(player) = self.players.get_mut(name) else {
            return;
        };
        if !on_task(player, npc) {
            return;
        }
        let s = &mut player.slayer;
        let Some(t) = s.task.as_mut() else { return };
        let Some(m) = master(t.master) else { return };
        t.remaining -= 1;
        let message = if t.remaining == 0 {
            s.task = None;
            s.completed = s.completed.saturating_add(1);
            s.streak = s.streak.saturating_add(1);
            let tier = if s.streak % 50 == 0 {
                2
            } else if s.streak % 10 == 0 {
                1
            } else {
                0
            };
            if s.completed <= 4 {
                format!(
                    "Task complete ({}/4). Points start on task five with Mazchna or higher.",
                    s.completed
                )
            } else if m.id == 8273 {
                "Task complete. Turael does not award points.".into()
            } else {
                let earned = m.points[tier].min(64_000u32.saturating_sub(s.points));
                s.points += earned;
                format!(
                    "Slayer task complete! +{earned} points ({} total). Streak: {}.",
                    s.points, s.streak
                )
            }
        } else {
            status(player)
        };
        self.award_xp(name, skill::SLAYER, f64::from(npc_def(npc).max_hp));
        self.message(name, &message);
    }

    fn slayer_reward(&mut self, name: &str, page: u8, option: u8) {
        let Some(player) = self.players.get_mut(name) else {
            return;
        };
        let (cost, items): (u32, &[(u16, u32)]) = match (page, option) {
            (1, 0) if player.slayer.helmet_unlocked => {
                self.message(name, "You already know how to make a Slayer helmet.");
                return;
            }
            (1, 0 | 1) => (400, &[]),
            (1, 2) => (75, &[(13281, 1)]),
            (2, 0) => (35, &[(558, 1000), (560, 250)]),
            (2, 1) => (35, &[(13280, 250)]),
            (2, 2) => (35, &[(4172, 250)]),
            _ => return,
        };
        if player.slayer.points < cost {
            self.message(name, &format!("This costs {cost} Slayer points."));
            return;
        }
        let before = player.inventory.clone();
        for &(id, amount) in items {
            if !player.add_item(id, amount) {
                player.inventory = before;
                self.message(name, "Make room in your pack for the reward.");
                return;
            }
        }
        player.slayer.points -= cost;
        match (page, option) {
            (1, 0) => {
                player.slayer.helmet_unlocked = true;
                self.message(name,"At level 55 Crafting, use a black mask on a spiny helmet with earmuffs, face mask and nose peg in your pack.");
            }
            (1, 1) => {
                let gain = player.skills.add_xp(skill::SLAYER, 10000.0, 1.0);
                let xp = player.skills.xp[skill::SLAYER];
                if gain.level_up && gain.new_level == 99 {
                    self.mastery_gained(name, skill::SLAYER);
                }
                self.send_to(
                    name,
                    &packets::encode_skill_update(skill::SLAYER, gain.new_level, xp as i32),
                );
            }
            _ => self.send_item_panels(name),
        }
        self.slayer_status(name);
    }

    pub(super) fn slayer_craft(&mut self, name: &str, a: u16, b: u16) -> bool {
        if !((a == 4551 && PARTS[1..].contains(&b)) || (b == 4551 && PARTS[1..].contains(&a))) {
            return false;
        }
        let Some(player) = self.players.get_mut(name) else {
            return false;
        };
        if !player.slayer.helmet_unlocked {
            self.message(
                name,
                "First learn this recipe from a Slayer master for 400 points.",
            );
        } else if player.skills.levels()[skill::CRAFTING] < 55 {
            self.message(name, "You need 55 Crafting to make a Slayer helmet.");
        } else if !PARTS
            .iter()
            .all(|id| player.inventory.iter().any(|s| s.id == *id && s.amount > 0))
        {
            self.message(
                name,
                "Carry a spiny helmet, nose peg, earmuffs, face mask and uncharged black mask.",
            );
        } else {
            for id in PARTS {
                remove_items(player, id, 1);
            }
            player.add_item(HELMET, 1);
            self.send_item_panels(name);
            self.message(name, "You assemble a Slayer helmet.");
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::xp_for_level;
    use rs2009_config::WorldProps;
    use rs2009_db::saves::ItemStack;
    use rs2009_db::Db;

    const HERO: &str = "hunt";
    fn world() -> WorldState {
        let mut w = WorldState::new(
            WorldProps {
                default_xp_rate: 1.0,
                ..Default::default()
            },
            Db::open_in_memory().unwrap(),
        );
        w.login_player(HERO, "pw").unwrap();
        w
    }
    fn hero(w: &mut WorldState) -> &mut Player {
        w.players.get_mut(HERO).unwrap()
    }
    fn visit(w: &mut WorldState, id: u16) -> u16 {
        let n = w.npcs.iter().find(|n| n.npc_id == id && n.alive()).unwrap();
        let (index, pos) = (n.index, n.position);
        hero(w).position = pos;
        index
    }
    fn talk(w: &mut WorldState, id: u16, choices: &[u8]) {
        let index = visit(w, id);
        assert!(w.talk_to(HERO, index));
        for &choice in choices {
            assert!(matches!(w.players[HERO].dialogue, Some((_, DIALOGUE, _))));
            w.dialogue_choice(HERO, choice);
        }
    }
    fn level(w: &mut WorldState, id: usize, level: u8) {
        hero(w).skills.add_xp(id, xp_for_level(level).into(), 1.0);
    }
    #[test]
    fn all_masters_and_targets_spawn_including_the_tower_and_smoke_dungeon() {
        let w = world();
        for m in MASTERS {
            assert!(w.npcs.iter().any(|n| n.npc_id == m.id));
            assert!(super::super::is_talkable(m.id));
            assert_eq!(npc_def(m.id).max_hp, 0);
        }
        for f in FAMILIES {
            assert!(
                w.npcs.iter().any(|n| f.ids.contains(&n.npc_id) && n.hp > 0),
                "missing {}",
                f.name
            );
        }
        for (id, plane) in [
            (1648, 0),
            (1612, 0),
            (1618, 1),
            (1604, 1),
            (1610, 2),
            (1615, 2),
        ] {
            assert!(w.npcs.iter().any(|n| n.npc_id == id
                && n.spawn.plane == plane
                && (3400..3460).contains(&n.spawn.x)
                && (3530..3580).contains(&n.spawn.y)));
        }
        assert!(w.npcs.iter().any(|n| n.npc_id == 1624
            && (3180..3260).contains(&n.spawn.x)
            && (9350..9450).contains(&n.spawn.y)));
    }

    #[test]
    fn climbs_work_in_both_directions_and_require_proximity() {
        let mut w = world();
        for &(_, from, to) in CLIMBS {
            let start = super::super::SPAWN;
            hero(&mut w).position = Position {
                plane: from.plane,
                ..start
            };
            assert!(w.object_action(HERO, from.x, from.y));
            assert_eq!(w.players[HERO].position.x, start.x);
            hero(&mut w).position = from;
            assert!(w.object_action(HERO, from.x, from.y));
            assert_eq!(w.players[HERO].position, to);
        }
        assert!(w.npcs.iter().any(|n| n.npc_id == 1612 && n.spawn.y > 9300));
    }

    #[test]
    fn assignments_require_combat_and_slayer_and_survive_relogin() {
        let mut w = world();
        assert_eq!(combat(&w.players[HERO]), 3);
        talk(&mut w, 8274, &[0]);
        assert!(w.players[HERO].slayer.task.is_none());
        talk(&mut w, 8273, &[0]);
        let task = w.players[HERO].slayer.task.unwrap();
        assert_eq!(task.master, 8273);
        assert!((15..=50).contains(&task.remaining));
        let f = assigned(&w.players[HERO]).unwrap();
        assert!(f.combat <= 3 && f.level == 1);
        talk(&mut w, 8273, &[0]);
        assert_eq!(w.players[HERO].slayer.task, Some(task));
        w.slayer_kill(HERO, 1);
        assert_eq!(w.players[HERO].skills.xp[skill::SLAYER], 0);
        w.slayer_kill(HERO, task.family);
        assert_eq!(
            w.players[HERO].skills.xp[skill::SLAYER],
            npc_def(task.family).max_hp as u32
        );
        w.logout_player(HERO).unwrap();
        w.login_player(HERO, "pw").unwrap();
        assert_eq!(
            w.players[HERO].slayer.task.unwrap().remaining,
            task.remaining - 1
        );
        hero(&mut w).slayer.task = None;
        for id in [
            skill::ATTACK,
            skill::STRENGTH,
            skill::DEFENCE,
            skill::HITPOINTS,
        ] {
            level(&mut w, id, 99);
        }
        talk(&mut w, 8275, &[0]);
        assert!(w.players[HERO].slayer.task.is_none());
        level(&mut w, skill::SLAYER, 50);
        talk(&mut w, 8275, &[0]);
        assert_eq!(w.players[HERO].slayer.task.unwrap().master, 8275);
    }

    #[test]
    fn paid_task_through_combat_and_poison_then_streak_bonuses() {
        let mut w = world();
        level(&mut w, skill::STRENGTH, 99);
        hero(&mut w).slayer.completed = 4;
        hero(&mut w).slayer.streak = 4;
        talk(&mut w, 8274, &[0]);
        let f = assigned(&w.players[HERO]).unwrap();
        let victim = w
            .npcs
            .iter()
            .find(|n| f.ids.contains(&n.npc_id) && n.hp > 0)
            .unwrap()
            .npc_id;
        hero(&mut w).slayer.task.as_mut().unwrap().remaining = 2;
        let index = visit(&mut w, victim);
        w.npcs.iter_mut().find(|n| n.index == index).unwrap().hp = 1;
        assert!(w.attack_npc(HERO, index));
        for _ in 0..50 {
            hero(&mut w).combat_cooldown = 0;
            w.tick_combat();
            if !w.npcs.iter().find(|n| n.index == index).unwrap().alive() {
                break;
            }
        }
        assert_eq!(w.players[HERO].slayer.task.unwrap().remaining, 1);
        assert_eq!(w.players[HERO].slayer.points, 0);
        let n = w.npcs.iter_mut().find(|n| n.index == index).unwrap();
        n.respawn_at = None;
        n.hp = 1;
        n.poison_owner = Some(w.players[HERO].uid);
        n.poison_severity = 20;
        n.poison_ticks = 1;
        w.tick_npcs();
        assert!(w.players[HERO].slayer.task.is_none());
        assert_eq!(w.players[HERO].slayer.points, 2);
        assert_eq!(
            w.players[HERO].skills.xp[skill::SLAYER],
            2 * npc_def(victim).max_hp as u32
        );
        for (streak, total) in [(9, 7), (49, 22)] {
            hero(&mut w).slayer.streak = streak;
            hero(&mut w).slayer.task = Some(SlayerTask {
                family: f.ids[0],
                master: 8274,
                remaining: 1,
            });
            w.slayer_kill(HERO, victim);
            assert_eq!(w.players[HERO].slayer.points, total);
        }
    }

    #[test]
    fn task_only_monsters_recheck_eligibility_each_swing() {
        let mut w = world();
        let index = visit(&mut w, 1615);
        let task = SlayerTask {
            master: 8275,
            family: 1615,
            remaining: 1,
        };
        hero(&mut w).slayer.task = Some(task);
        w.attack_npc(HERO, index);
        assert!(w.players[HERO].combat_target.is_none());
        level(&mut w, skill::SLAYER, 85);
        hero(&mut w).slayer.task = None;
        w.attack_npc(HERO, index);
        assert!(w.players[HERO].combat_target.is_none());
        hero(&mut w).slayer.task = Some(task);
        w.attack_npc(HERO, index);
        assert_eq!(w.players[HERO].combat_target, Some(index));
        hero(&mut w).slayer.task = None;
        w.tick_combat();
        assert!(w.players[HERO].combat_target.is_none());
        assert_eq!(
            w.npcs.iter().find(|n| n.index == index).unwrap().hp,
            npc_def(1615).max_hp
        );
    }

    #[test]
    fn reward_transactions_and_helmet_crafting_are_atomic() {
        let mut w = world();
        talk(&mut w, 8273, &[1]);
        assert_eq!(w.players[HERO].shop_open, crate::shops::shop_of_npc(8273));
        hero(&mut w).inventory = vec![ItemStack { id: 995, amount: 1 }; 27];
        hero(&mut w).slayer.points = 435;
        talk(&mut w, 8273, &[2, 3, 0]);
        assert_eq!(w.players[HERO].slayer.points, 435);
        assert_eq!(w.players[HERO].count_item(558), 0);
        hero(&mut w).inventory.clear();
        talk(&mut w, 8273, &[2, 3, 0]);
        assert_eq!(w.players[HERO].count_item(560), 250);
        assert_eq!(w.players[HERO].count_item(558), 1000);
        hero(&mut w).inventory.clear();
        for item in PARTS {
            hero(&mut w).add_item(item, 1);
        }
        assert!(w.use_item_on_item(HERO, 0, 1));
        assert_eq!(w.players[HERO].inventory.len(), 5);
        talk(&mut w, 8273, &[2, 0]);
        assert_eq!(w.players[HERO].slayer.points, 0);
        assert!(w.players[HERO].slayer.helmet_unlocked);
        assert!(w.use_item_on_item(HERO, 0, 1));
        assert_eq!(w.players[HERO].inventory.len(), 5);
        level(&mut w, skill::CRAFTING, 55);
        assert!(w.use_item_on_item(HERO, 4, 0));
        assert_eq!(
            w.players[HERO].inventory,
            [ItemStack {
                id: HELMET,
                amount: 1
            }]
        );
        let player = hero(&mut w);
        player.equipment.push(player.inventory.pop().unwrap());
        player.slayer.task = Some(SlayerTask {
            master: 8273,
            family: 100,
            remaining: 1,
        });
        assert_eq!(melee_max_hit(player, 100, 12), 14);
        assert_eq!(melee_max_hit(player, 41, 12), 12);
    }
}
