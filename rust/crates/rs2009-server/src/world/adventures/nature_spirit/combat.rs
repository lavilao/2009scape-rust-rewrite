use super::*;
use crate::world::LiveNpc;
pub(super) fn in_swamp(pos: Position) -> bool {
    pos.plane == 0 && (3390..=3490).contains(&pos.x) && (3320..=3456).contains(&pos.y)
}
pub(in crate::world) fn combat_def(id: u16) -> Option<crate::world::NpcDef> {
    match id {
        1052 => Some(crate::world::NpcDef {
            name: "Ghast",
            max_hp: 10,
            max_hit: 0,
            xp: 0.0,
            retaliates: false,
        }),
        1053 => Some(crate::world::NpcDef {
            name: "Ghast",
            max_hp: 45,
            max_hit: 3,
            xp: 0.0,
            retaliates: true,
        }),
        _ => None,
    }
}
impl WorldState {
    /// Attack entry AND every swing/delayed hit must call this before borrowing
    /// players mutably. Hidden ghasts are never directly attackable.
    pub(in crate::world) fn nature_spirit_can_attack(&self, user: &str, index: u16) -> bool {
        let Some(n) = self.npcs.iter().find(|n| n.index == index) else {
            return true;
        };
        match n.npc_id {
            1052 => false,
            1053 => self.players.get(user).is_some_and(|p| {
                p.nature_spirit_ghast
                    == Some((
                        index,
                        self.npc_generations.get(&index).copied().unwrap_or(0),
                    ))
                    && n.alive()
                    && n.hp > 0
                    && matches!(p.stage(q::ID), 75 | 100)
                    && in_swamp(n.position)
                    && in_swamp(p.position)
                    && near(p, n.position, 15)
                    && n.target.as_deref() == Some(user)
            }),
            _ => true,
        }
    }
    pub(super) fn nature_spirit_reveal(&mut self, user: &str, hidden: u16) {
        let Some(n) = self.npcs.iter().find(|n| {
            n.index == hidden
                && n.npc_id == 1052
                && n.alive()
                && n.hp > 0
                && sites(false).any(|s| s == (1052, n.spawn))
        }) else {
            return;
        };
        let pos = n.position;
        let p = &self.players[user];
        if !matches!(p.stage(q::ID), 75 | 100)
            || !in_swamp(pos)
            || !near(p, pos, 3)
            || p.nature_spirit_ghast.is_some()
        {
            self.message(
                user,
                "Learn to fill the pouch first, and finish or flee your current revealed ghast.",
            );
            return;
        }
        let charges = p.inventory_count(2958);
        if charges == 0 {
            self.message(
                user,
                "Fill your druid pouch before trying to reveal a ghast.",
            );
            return;
        }
        let Some(index) = self.free_npc_index() else {
            self.message(user, "Try again in a moment.");
            return;
        };
        if !self.nature_spirit_exchange(
            user,
            &[(2958, 1)],
            if charges == 1 { &[(2957, 1)] } else { &[] },
        ) {
            return;
        }
        // Keep the shared hidden spawn. Each revelation creates a separate,
        // exclusively owned visible incarnation. Never reuse a stale generation.
        let generation = self.npc_generations.entry(index).or_default();
        *generation = generation.wrapping_add(1);
        let generation = *generation;
        self.npcs.push(LiveNpc {
            index,
            npc_id: 1053,
            spawn: pos,
            position: pos,
            wander_radius: 0,
            hp: 45,
            respawn_at: None,
            wander_cooldown: 0,
            target: Some(user.to_string()),
            poison_severity: 0,
            poison_ticks: 0,
            poison_owner: None,
        });
        self.players.get_mut(user).unwrap().nature_spirit_ghast = Some((index, generation));
        self.broadcast(&packets::encode_npc_update(
            &self.npcs.last().unwrap().view(),
        ));
        self.message(
            user,
            "The druid pouch reveals a ghast. It is bound to you until you flee or defeat it.",
        );
    }
    /// Called once after lethal HP change AND core generation increment, passing
    /// the generation captured for that hit before death. Also needed for poison
    /// with its actual NPC index; the legacy poison index=0 is insufficient.
    /// Returns true for 1052/1053 to suppress generic quest kills and bone drops.
    pub(in crate::world) fn nature_spirit_defeat(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
        generation: u64,
    ) -> bool {
        if !matches!(id, 1052 | 1053) {
            return false;
        }
        if id == 1052 {
            return true;
        }
        let Some(p) = self.players.get(user) else {
            return true;
        };
        if p.nature_spirit_ghast != Some((index, generation))
            || self.npc_generations.get(&index).copied().unwrap_or(0) != generation.wrapping_add(1)
            || !matches!(p.stage(q::ID), 75 | 100)
            || !near(p, pos, 15)
            || !in_swamp(p.position)
            || !in_swamp(pos)
            || !self
                .npcs
                .iter()
                .any(|n| n.index == index && n.npc_id == 1053 && n.hp <= 0 && n.position == pos)
        {
            return true;
        }
        let p = self.players.get_mut(user).unwrap();
        p.nature_spirit_ghast = None;
        if p.stage(q::ID) == 75 {
            p.nature_spirit.ghasts_killed = p.nature_spirit.ghasts_killed.saturating_add(1).min(3);
            let killed = p.nature_spirit.ghasts_killed;
            self.message(
                user,
                match killed {
                    1 => "That's one down, two more to go.",
                    2 => "Two down, only one more to go.",
                    _ => "That's it! I've killed all 3 Ghasts!",
                },
            );
        }
        self.award_xp(user, packets::skill_id::PRAYER, 30.0);
        self.send_quest_list(user);
        // Credit is immediate, but the now orphaned corpse must keep its life
        // identity until the final impact/death frames have been prepared.
        // nature_spirit_tick retires it on the following tick.
        if !self.npc_death_impacts_pending(index) {
            self.nature_spirit_remove(index, generation.wrapping_add(1));
        }
        true
    }
    fn nature_spirit_remove(&mut self, index: u16, generation: u64) {
        if self.npc_generations.get(&index).copied().unwrap_or(0) != generation {
            return;
        }
        if !self
            .npcs
            .iter()
            .any(|n| n.index == index && n.npc_id == 1053)
        {
            return;
        }
        self.npcs.retain(|n| n.index != index);
        self.hexes.remove(&index);
        for p in self.players.values_mut() {
            if p.combat_target == Some(index) {
                p.combat_target = None;
            }
        }
        for seen in self.npc_seen.values_mut() {
            seen.remove(&index);
        }
        *self.npc_generations.entry(index).or_default() = generation.wrapping_add(1);
        self.broadcast(&packets::encode_npc_remove(index));
    }
    /// Logout, death, teleport and quest reset should call this before dropping
    /// the runtime ownership token. The generation check protects reused indices.
    pub(in crate::world) fn nature_spirit_cleanup(&mut self, user: &str) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        if p.dialogue.is_some_and(|(_, quest, _)| quest == q::ID) {
            p.dialogue = None;
        }
        if let Some((index, generation)) = p.nature_spirit_ghast.take() {
            self.nature_spirit_remove(index, generation);
        }
    }
    /// Tick before combat, and before generic respawns, to remove fled/abandoned
    /// incarnations. This bounds ownership independently of client attacks.
    pub(in crate::world) fn nature_spirit_tick(&mut self) {
        let cleanup: Vec<_> = self
            .players
            .iter()
            .filter(|(user, p)| {
                p.nature_spirit_ghast.is_some_and(|(index, _)| {
                    !self.nature_spirit_can_attack(user, index)
                        || !self.npcs.iter().any(|n| n.index == index)
                })
            })
            .map(|(u, _)| u.clone())
            .collect();
        for user in cleanup {
            self.nature_spirit_cleanup(&user);
        }
        let orphaned: Vec<_> = self
            .npcs
            .iter()
            .filter(|n| {
                n.npc_id == 1053
                    && !self.npc_death_impacts_pending(n.index)
                    && !self.players.values().any(|p| {
                        p.nature_spirit_ghast
                            == Some((
                                n.index,
                                self.npc_generations.get(&n.index).copied().unwrap_or(0),
                            ))
                    })
            })
            .map(|n| {
                (
                    n.index,
                    self.npc_generations.get(&n.index).copied().unwrap_or(0),
                )
            })
            .collect();
        for (index, generation) in orphaned {
            self.nature_spirit_remove(index, generation);
        }
    }
}
