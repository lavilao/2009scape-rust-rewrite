use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
const DAY: u64 = 86400;
const PERIOD: u64 = 7200;
const SITES: [Position; 3] = [p(3230, 3201), p(3285, 3368), p(2974, 3243)];
const CAP: u32 = 200;
const POINT_CAP: u8 = 50;

pub(in crate::world) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
// Day zero was Thursday. Day six starts the first Wednesday of 1970.
fn week(seconds: u64) -> u64 {
    (seconds / DAY + 1) / 7
}
// Rotate the three seasonal guests even on a world kept online all year.
// November through February share the December event's reward year.
pub(super) fn season(seconds: u64) -> (u16, u16) {
    let mut year = 1970u16;
    let mut day = seconds / DAY;
    loop {
        let leap = u64::from(year % 4 == 0 && (year % 100 != 0 || year % 400 == 0));
        if day < 365 + leap {
            return match day.saturating_sub(leap) {
                0..=58 => (year - 1, 0),
                59..=180 => (year, 1),
                181..=303 => (year, 2),
                _ => (year, 0),
            };
        }
        day -= 365 + leap;
        year += 1;
    }
}

pub(in crate::world) struct Sky {
    period: u64,
    day: u64,
    remaining: u16,
}
impl Sky {
    pub(in crate::world) fn new(seconds: u64) -> Self {
        Self {
            period: seconds / PERIOD,
            day: seconds / DAY,
            remaining: 400,
        }
    }
    fn site(&self) -> Position {
        SITES[(self.period % SITES.len() as u64) as usize]
    }
    fn id_at(&self, tile: Position) -> u16 {
        if self.remaining > 0 && tile == self.site() {
            STAR
        } else {
            CRATER
        }
    }
}
pub(in crate::world) fn scenery(sky: &Sky) -> impl Iterator<Item = (u16, Position)> + '_ {
    SITES.into_iter().map(|site| (sky.id_at(site), site))
}
impl WorldState {
    pub(in crate::world) fn tick_activities(&mut self, seconds: u64) {
        if self.sky.day != seconds / DAY {
            self.sky.day = seconds / DAY;
            let (_, guest) = season(seconds);
            if let Some(n) = self
                .npcs
                .iter_mut()
                .find(|n| (HOLIDAY..STAR).contains(&n.npc_id))
            {
                if n.npc_id != HOLIDAY + guest {
                    n.npc_id = HOLIDAY + guest;
                    let frame = packets::encode_npc_update(&n.view());
                    self.broadcast(&frame);
                }
            }
        }
        if self.sky.period != seconds / PERIOD {
            self.sky = Sky::new(seconds);
            self.update_craters();
            let at = self.sky.site();
            for user in self.players.keys() {
                self.message(
                    user,
                    &format!("A shooting star has landed at {}, {}!", at.x, at.y),
                );
            }
        }
    }
    fn update_craters(&mut self) {
        for o in self
            .objects
            .iter_mut()
            .filter(|o| matches!(o.obj_id, STAR | CRATER))
        {
            o.obj_id = self.sky.id_at(o.position);
            let frame = packets::encode_object_update(&o.view());
            for tx in self.sessions.values() {
                let _ = tx.send(frame.clone());
            }
        }
    }
    pub(in crate::world) fn shooting_star(&mut self, user: &str, id: u16, at: Position) -> bool {
        if !matches!(id, STAR | CRATER) {
            return false;
        }
        let player = self.players.get_mut(user).unwrap();
        if player.tutorial_step.is_some()
            || player.position.plane != at.plane
            || chebyshev(&player.position, &at) > 1
        {
            return true;
        }
        if self.sky.id_at(at) != STAR {
            self.message(user, &self.star_options(user).0);
            return true;
        }
        if player.skills.levels()[skill_id::MINING] < 10
            || !player
                .inventory
                .iter()
                .chain(&player.equipment)
                .any(|s| matches!(s.id, 1265 | 1267 | 1269 | 1271 | 1273 | 1275 | 15259))
        {
            self.message(
                user,
                "Bring a pickaxe and level 10 Mining to mine the star.",
            );
            return true;
        }
        if self.tick_count < player.next_star_swing {
            return true;
        }
        let held = pack_count(player, DUST)
            + player
                .bank
                .iter()
                .filter(|s| s.id == DUST)
                .map(|s| s.amount)
                .sum::<u32>();
        if held >= CAP {
            self.message(
                user,
                "You have 200 stardust. Visit the star sprite at 3229, 3201.",
            );
            return true;
        }
        if !player.add_item(DUST, 1) {
            self.message(user, SPACE);
            return true;
        }
        player.next_star_swing = self.tick_count + 4;
        self.sky.remaining -= 1;
        self.play_sequence(user, 625);
        self.award_xp(user, skill_id::MINING, 14.);
        self.send_item_panels(user);
        if self.sky.remaining == 0 {
            self.update_craters();
            self.message(
                user,
                "The last fragment falls away. Return to the star sprite.",
            );
        }
        true
    }
    pub(super) fn star_options(&self, user: &str) -> (String, Vec<String>) {
        let tile = self.sky.site();
        let location = if self.sky.remaining == 0 {
            "The star is spent.".into()
        } else {
            format!("Star at {}, {}.", tile.x, tile.y)
        };
        let count = pack_count(&self.players[user], DUST).min(CAP);
        (
            format!("{location} Trade {count} stardust? One exchange per UTC day."),
            vec!["Exchange stardust".into()],
        )
    }
    pub(super) fn redeem_dust(&mut self, user: &str, seconds: u64) {
        let player = self.players.get_mut(user).unwrap();
        if player.activities.star_claim == Some(seconds / DAY) {
            self.message(user, "Come back tomorrow.");
            return;
        }
        let n = pack_count(player, DUST).min(CAP);
        if n == 0 {
            self.message(user, "Bring stardust in your pack.");
            return;
        }
        if !exchange(
            player,
            &[(DUST, n)],
            &[
                (ITEM_COINS, 250 * n),
                (564, (152 * n).div_ceil(CAP)),
                (9075, (52 * n).div_ceil(CAP)),
                (445, (20 * n).div_ceil(CAP)),
            ],
        ) {
            self.message(user, SPACE);
            return;
        }
        player.activities.star_claim = Some(seconds / DAY);
        self.send_item_panels(user);
        self.message(user, "The sprite pays for your stardust.");
    }
    pub(super) fn spy_penguin(&mut self, user: &str, id: u16, seconds: u64) {
        let player = self.players.get_mut(user).unwrap();
        let a = &mut player.activities;
        if a.penguin_week != week(seconds) {
            a.penguin_week = week(seconds);
            a.penguins = 0;
        }
        let bit = 1 << (id - PENGUIN);
        if a.penguins & bit != 0 {
            self.message(user, "You already spotted this spy this week.");
            return;
        }
        if a.points >= POINT_CAP {
            self.message(user, "Spend points with the spotter at Ardougne Zoo first.");
            return;
        }
        a.penguins |= bit;
        let bonus =
            id >= PENGUIN + 5 && player.quests.get(&46) == Some(&crate::quests::STAGE_COMPLETE);
        a.points = (a.points + 1 + u8::from(bonus)).min(POINT_CAP);
        let points = a.points;
        self.message(
            user,
            &format!(
                "Penguin spotted! You have {points} points. Visit the spotter at Ardougne Zoo."
            ),
        );
    }
    pub(super) fn penguin_options(&self, user: &str, seconds: u64) -> (String, Vec<String>) {
        let a = self.players[user].activities;
        let seen = if a.penguin_week == week(seconds) {
            a.penguins
        } else {
            0
        };
        let hint = if let Some(&(label, x, y)) = AGENTS.get(seen.trailing_ones() as usize) {
            format!("Look for a {label} near {x}, {y}.")
        } else {
            "All ten spotted!".into()
        };
        (
            format!("{} points. {hint}", a.points),
            vec![
                "Trade points for coins".into(),
                "Trade points for skill XP".into(),
            ],
        )
    }
    pub(super) fn redeem_penguins(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        use crate::lamps::SKILL_GROUPS;
        let player = self.players.get_mut(user).unwrap();
        let points = u32::from(player.activities.points);
        if points == 0 {
            self.message(user, "Find a disguised penguin first.");
            return;
        }
        if node < SPY_GROUPS && choice == 0 {
            if !exchange(player, &[], &[(ITEM_COINS, points * 6500)]) {
                self.message(user, SPACE);
                return;
            }
            player.activities.points = 0;
            self.send_item_panels(user);
        } else if node > SPY_GROUPS {
            let skill = SKILL_GROUPS
                .get(usize::from(node - SPY_GROUPS - 1))
                .and_then(|(_, skills)| skills.get(usize::from(choice)));
            let Some(&skill) = skill else {
                return;
            };
            let level = player.skills.levels()[skill];
            player.activities.points = 0;
            self.award_xp(user, skill, f64::from(points) * f64::from(level) * 25.);
        } else {
            let (next, options) = if node == SPY_GROUPS {
                let Some((_, skills)) = SKILL_GROUPS.get(usize::from(choice)) else {
                    return;
                };
                (
                    SPY_GROUPS + 1 + choice,
                    skills
                        .iter()
                        .map(|&skill| crate::SKILL_NAMES[skill].to_owned())
                        .collect(),
                )
            } else if choice == 1 {
                (
                    SPY_GROUPS,
                    SKILL_GROUPS
                        .iter()
                        .map(|(name, _)| (*name).to_owned())
                        .collect(),
                )
            } else {
                return;
            };
            self.activity_menu(
                user,
                index,
                next,
                format!("Spend all {points} points on XP? Each pays 25 times the skill level."),
                options,
            );
            return;
        }
        self.message(user, "The spotter rewards your report.");
    }
    pub(super) fn gift(&mut self, user: &str, id: u16, seconds: u64) {
        let (year, which) = season(seconds);
        if id != HOLIDAY + which {
            return;
        }
        let player = self.players.get_mut(user).unwrap();
        let i = which as usize;
        if player.activities.holiday_year[i] >= year {
            self.message(user, "Enjoy your gift. Come back next season!");
            return;
        }
        let gift = HOLIDAYS[i].1;
        if !player.add_item(gift, 1) {
            self.message(user, SPACE);
            return;
        }
        player.activities.holiday_year[i] = year;
        self.send_item_panels(user);
        self.message(user, &format!("You receive {}.", item(gift).unwrap()));
    }
}
