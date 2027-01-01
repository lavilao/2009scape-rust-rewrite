use super::*;
impl WorldState {
    fn tears_hands_free(&self, user: &str) -> bool {
        self.players[user].equipment.iter().all(|s| {
            s.amount == 0
                || self.item_defs.get(s.id).is_some_and(|d| {
                    !matches!(
                        d.equipment_slot,
                        crate::items::slot::WEAPON | crate::items::slot::SHIELD
                    )
                })
        })
    }
    pub(super) fn tears_start(&mut self, user: &str, now: u64) {
        let p = &self.players[user];
        if p.stage(q::ID) != 100 || p.tears_session.is_some() {
            return;
        }
        let saved = &p.tears_of_guthix;
        let gate = eligibility(
            saved.last_played,
            saved.previous_xp,
            saved.previous_qp,
            now,
            total_xp(p),
            p.quest_points,
        );
        if !gate.ready() {
            self.message(user,&format!("Juna needs new stories: wait {} more days and gain either {} quest point or {} total XP.",gate.days,gate.qp,gate.xp));
            return;
        }
        if !self.tears_hands_free(user) {
            self.message(
                user,
                "You must have both hands free to carry the bowl. Unequip your weapon and shield.",
            );
            return;
        }
        let time = p.quest_points.saturating_add(15);
        self.cancel_trade_for(
            user,
            "The other player went to collect the Tears of Guthix.",
        );
        self.dismiss_follower(user);
        self.spell_hits.retain(|h| h.caster != user);
        self.tears_move(user,Position{x:3257,y:9517,plane:2},"Juna lends you the bowl. Collect from blue streams; green streams drain your tears. The streams move every twelve ticks.");
        let p = self.players.get_mut(user).unwrap();
        p.tears_session = Some(Session {
            phase: Phase::Entering,
            ticks_remaining: time,
            tears: 0,
            collecting: None,
            last_position: p.position,
            transition_at: self.tick_count + 15,
        });
    }
    pub(super) fn tears_collect(&mut self, user: &str, index: usize) {
        let p = self.players.get_mut(user).unwrap();
        let Some(s) = p.tears_session.as_mut() else {
            return;
        };
        if s.phase != Phase::Collecting || !inside(p.position) {
            return;
        }
        let (x, y) = q::WALLS[index];
        if chebyshev(&p.position, &Position { x, y, plane: 2 }) > 1 {
            return;
        }
        s.collecting = Some(index);
        s.last_position = p.position;
    }
    pub(in crate::world) fn tears_moved(&mut self, user: &str) {
        if let Some(s) = self
            .players
            .get_mut(user)
            .and_then(|p| p.tears_session.as_mut())
        {
            s.collecting = None;
        }
    }
    /// Runtime session never enters the save: no claim survives logout/death.
    pub(in crate::world) fn tears_cancel(&mut self, user: &str) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        let was_active = p.tears_session.take().is_some();
        if was_active || inside(p.position) {
            self.tears_move(user, outside(), "");
        }
    }
    pub(in crate::world) fn tears_locked(&self, user: &str) -> bool {
        self.players
            .get(user)
            .and_then(|p| p.tears_session.as_ref())
            .is_some_and(|s| s.phase != Phase::Collecting)
    }
    pub(in crate::world) fn tears_view(&self, user: &str) -> Option<(u16, u16, [u8; 9])> {
        self.players
            .get(user)?
            .tears_session
            .as_ref()
            .map(|s| (s.ticks_remaining, s.tears, walls(self.tick_count)))
    }
    pub(in crate::world) fn tears_tick(&mut self) {
        let states = walls(self.tick_count);
        if self.tick_count.is_multiple_of(q::WALL_PERIOD) {
            let mut updates = Vec::new();
            for obj in &mut self.objects {
                if obj.position.plane != 2 {
                    continue;
                }
                if let Some(i) = q::WALLS
                    .iter()
                    .position(|&(x, y)| obj.position.x == x && obj.position.y == y)
                {
                    let id = wall_id(i, states[i]);
                    if obj.obj_id != id {
                        obj.obj_id = id;
                        updates.push(obj.view());
                    }
                }
            }
            for obj in updates {
                self.broadcast(&packets::encode_object_update(&obj));
            }
        }
        let users: Vec<_> = self
            .players
            .iter()
            .filter(|(_, p)| p.tears_session.is_some() || inside(p.position))
            .map(|(u, _)| u.clone())
            .collect();
        let mut finish = Vec::new();
        let mut cancel = Vec::new();
        for user in users {
            let p = self.players.get_mut(&user).unwrap();
            let Some(s) = p.tears_session.as_mut() else {
                cancel.push(user);
                continue;
            };
            if p.current_hp <= 0
                || p.tutorial_step.is_some()
                || (s.phase != Phase::Drinking && !inside(p.position))
                || (s.phase == Phase::Drinking && p.position != outside())
            {
                cancel.push(user);
                continue;
            }
            if s.phase == Phase::Drinking {
                if self.tick_count >= s.transition_at {
                    finish.push(user);
                }
                continue;
            }
            if s.phase == Phase::Entering && self.tick_count >= s.transition_at {
                s.phase = Phase::Collecting;
            }
            if p.position != s.last_position || p.walk_target.is_some() {
                s.collecting = None;
            }
            s.last_position = p.position;
            if s.ticks_remaining > 0 {
                s.ticks_remaining -= 1;
                if s.phase == Phase::Collecting {
                    if let Some(i) = s.collecting {
                        let (x, y) = q::WALLS[i];
                        if chebyshev(&p.position, &Position { x, y, plane: 2 }) <= 1 {
                            match states[i] {
                                1 => s.tears = s.tears.saturating_add(1),
                                2 => s.tears = s.tears.saturating_sub(1),
                                _ => {}
                            }
                        } else {
                            s.collecting = None;
                        }
                    }
                }
            } else {
                s.phase = Phase::Drinking;
                s.collecting = None;
                s.transition_at = self.tick_count + 22;
                p.position = outside();
                p.walk_target = None;
                p.cancel_route();
                self.send_to(&user, &packets::encode_player_pos(3251, 9516, 2));
                self.message(
                    &user,
                    "Your time in the cave is up. You return to Juna and drink the liquid...",
                );
            }
        }
        for user in cancel {
            self.tears_cancel(&user);
        }
        for user in finish {
            self.tears_reward(&user, unix_seconds());
        }
    }
    pub(super) fn tears_reward(&mut self, user: &str, now: u64) {
        let p = &self.players[user];
        let Some(s) = p.tears_session.as_ref() else {
            return;
        };
        if s.phase != Phase::Drinking || p.position != outside() || p.current_hp <= 0 {
            return;
        }
        let tears = s.tears;
        let skill = reward_skill(&p.skills.xp, |s| match s {
            packets::skill_id::HERBLORE => {
                p.stage(rs2009_protocol::adventures::recruitment_drive::DRUIDIC_ID) == 100
            }
            packets::skill_id::RUNECRAFTING => {
                p.stage(crate::quests::quest_id::RUNE_MYSTERIES) == 100
            }
            packets::skill_id::SUMMONING => p.stage(q::WOLF_WHISTLE_ID) == 100,
            packets::skill_id::CONSTRUCTION => p.house.is_some(),
            _ => true,
        });
        let xp = xp_per_tear(crate::skills::level_for_xp(p.skills.xp[skill])) * f64::from(tears);
        self.players.get_mut(user).unwrap().tears_session = None;
        if xp > 0.0 {
            self.award_xp(user, skill, xp);
        }
        let p = self.players.get_mut(user).unwrap();
        let total = total_xp(p);
        p.tears_of_guthix.last_played = Some(now);
        p.tears_of_guthix.previous_xp = total;
        p.tears_of_guthix.previous_qp = p.quest_points;
        self.message(
            user,
            &format!(
                "You collected {tears} tears. The power of balance strengthens your {}.",
                crate::SKILL_NAMES[skill]
            ),
        );
    }
}
