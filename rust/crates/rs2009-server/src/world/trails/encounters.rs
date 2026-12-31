use super::*;
use crate::movement::{step_allowed, OpenWorldMap, TileMap};
use rs2009_db::saves::Encounter;

pub(in crate::world) fn actor_def(id: u16) -> Option<NpcDef> {
    if let Some(def) = crate::world::activities::actor(id) {
        return Some(def);
    }
    if let Some(def) = crate::world::arenas::opponent(id) {
        return Some(def);
    }
    let name = npc_label(id)?;
    let (max_hp, max_hit) = match id {
        WIZARD | ZAMORAK_WIZARD => (30, 4),
        CHICKEN => (10, 1),
        _ => (0, 0),
    };
    Some(NpcDef {
        name,
        max_hp,
        max_hit,
        xp: 0.0,
        retaliates: max_hp > 0,
    })
}

fn encounter(npc: u16, position: Position) -> Encounter {
    Encounter {
        npc,
        position,
        hp: actor_def(npc).unwrap().max_hp,
        ticks: 200,
        choice: rand::thread_rng().gen_range(0..3),
    }
}

// Called only within reach of a ready skilling object, including the ticks
// between swings. Idle time, travel, tutorial and logouts don't count.
pub(in crate::world) fn skill_tick(p: &mut Player) {
    if p.tutorial_step.is_some() || p.trails.encounter.is_some() || p.combat_target.is_some() {
        return;
    }
    let ticks = &mut p.trails.skill_ticks_left;
    if *ticks == 0 {
        *ticks = rand::thread_rng().gen_range(300..=600);
    }
    *ticks -= 1;
    if *ticks == 0 {
        let id = *[LADY, GENIE, DWARF, OLD_MAN, CHICKEN]
            .choose(&mut rand::thread_rng())
            .unwrap();
        p.trails.encounter = Some(encounter(id, p.position));
    }
}

impl WorldState {
    pub(in crate::world) fn start_encounter(&mut self, name: &str, id: u16) {
        let p = self.players.get_mut(name).unwrap();
        if p.trails.encounter.is_some() {
            self.message(name, "Deal with your current visitor first.");
            return;
        }
        p.trails.encounter_clue = if matches!(id, URI | WIZARD | ZAMORAK_WIZARD) {
            active(p).map(|(clue, _)| clue)
        } else {
            None
        };
        p.trails.second_emote = None;
        p.trails.encounter = Some(encounter(id, p.position));
        self.restore_encounter(name);
    }

    pub(in crate::world) fn restore_encounter(&mut self, name: &str) {
        let Some(mut e) = self.players[name].trails.encounter else {
            return;
        };
        if self.players[name].encounter_index.is_some() {
            return;
        }
        let Some(def) = actor_def(e.npc) else {
            self.remove_encounter(name);
            return;
        };
        let Some(index) = self.free_npc_index() else {
            return;
        };
        let p = self.players.get_mut(name).unwrap();
        let map: &dyn TileMap = match &self.terrain {
            Some(map) => map,
            None => &OpenWorldMap,
        };
        if e.position == p.position {
            e.position = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                .into_iter()
                .map(|(x, y)| Position {
                    x: p.position.x.saturating_add_signed(x),
                    y: p.position.y.saturating_add_signed(y),
                    ..p.position
                })
                .find(|&next| step_allowed(map, p.position, next))
                .unwrap_or(p.position);
        }
        p.trails.encounter = Some(e);
        p.encounter_index = Some(index);
        p.skill_action = None;
        let actor = LiveNpc {
            index,
            npc_id: e.npc,
            position: e.position,
            spawn: e.position,
            wander_radius: 0,
            hp: e.hp,
            respawn_at: None,
            wander_cooldown: 0,
            target: def.retaliates.then(|| name.to_string()),
            poison_owner: None,
            poison_severity: 0,
            poison_ticks: 0,
        };
        let frame = packets::encode_npc_update(&actor.view());
        self.npcs.push(actor);
        for (user, p) in &self.players {
            if p.position.plane == e.position.plane && chebyshev(&p.position, &e.position) <= 32 {
                self.npc_seen.entry(user.clone()).or_default().insert(index);
                self.send_to(user, &frame);
            }
        }
        let action = if def.retaliates {
            "attacks you!"
        } else {
            "wants to talk to you."
        };
        self.message(name, &format!("{} {action}", def.name));
        // Title Fight belongs to the original underground challenge area.
        // Native encounters use a shared surface arena. Discover only after
        // allocating the invited opponent, including deferred/relogin spawns.
        if (rs2009_protocol::activities::CHAMPION..rs2009_protocol::activities::QUALIFIER)
            .contains(&e.npc)
        {
            self.discover_music_track(name, 525);
        }
    }

    pub(in crate::world) fn remove_encounter(&mut self, name: &str) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        p.trails.encounter = None;
        p.trails.encounter_clue = None;
        p.trails.second_emote = None;
        let Some(index) = p.encounter_index.take() else {
            return;
        };
        if p.combat_target == Some(index) {
            p.combat_target = None;
        }
        if matches!(p.dialogue, Some((i, DIALOGUE, VISIT)) if i == index) {
            p.dialogue = None;
            self.close_dialogue(name);
        }
        *self.npc_generations.entry(index).or_default() += 1;
        self.npcs.retain(|n| n.index != index);
        self.hexes.remove(&index);
        for seen in self.npc_seen.values_mut() {
            seen.remove(&index);
        }
        self.broadcast(&packets::encode_npc_remove(index));
    }

    // Resolve ordinary hits, familiar damage and poison through one death path,
    // and remove the corpse before the monster respawn clock can run.
    pub(in crate::world) fn tick_trails(&mut self) {
        let users: Vec<_> = self
            .players
            .iter()
            .filter(|(_, p)| p.trails.encounter.is_some())
            .map(|(name, _)| name.clone())
            .collect();
        for name in users {
            let p = self.players.get_mut(&name).unwrap();
            let Some(index) = p.encounter_index else {
                self.restore_encounter(&name);
                continue;
            };
            let Some(n) = self.npcs.iter().find(|n| n.index == index) else {
                self.remove_encounter(&name);
                continue;
            };
            let e = p.trails.encounter.as_mut().unwrap();
            e.ticks = e.ticks.saturating_sub(1);
            e.hp = n.hp;
            if !n.alive() {
                if (rs2009_protocol::activities::CHAMPION..rs2009_protocol::activities::HOLIDAY)
                    .contains(&n.npc_id)
                {
                    self.activity_victory(&name, n.npc_id);
                } else if let Some(line) = crate::world::arenas::victory(p, n.npc_id) {
                    self.message(&name, &line);
                } else if matches!(n.npc_id, WIZARD | ZAMORAK_WIZARD)
                    && p.trails
                        .encounter_clue
                        .is_some_and(|id| pack_count(p, id) > 0)
                {
                    p.trails.defeated_clue = p.trails.encounter_clue;
                    self.message(&name, "The wizard falls. Dig again to claim the treasure.");
                } else if n.npc_id == CHICKEN {
                    self.spawn_ground_item(2138, 1, n.position);
                }
                self.remove_encounter(&name);
            } else if e.ticks == 0
                || p.position.plane != e.position.plane
                || chebyshev(&p.position, &e.position) > 12
            {
                self.remove_encounter(&name);
                self.message(&name, "Your visitor has left.");
            }
        }
    }

    pub(super) fn visitor_menu(&mut self, name: &str, index: u16) {
        let Some(e) = self.players[name].trails.encounter else {
            return;
        };
        let (line, options) = match e.npc {
            URI => (
                "Once, I was a poor man, but then I found a party hat.".into(),
                vec!["Yes, here is the scroll.", "Not yet."],
            ),
            LADY => {
                let foods = SANDWICHES.map(|id| item_label(id).unwrap());
                let Some(food) = foods.get(usize::from(e.choice)) else {
                    return;
                };
                (format!("From my tray, take this: {food}."), foods.to_vec())
            }
            GENIE => ("A lamp for your hard work!".into(), vec!["Take the lamp."]),
            OLD_MAN => (
                "I've been saving a purse of coins for you.".into(),
                vec!["Take the purse."],
            ),
            DWARF => (
                "Fancy a beer and a kebab, mate?".into(),
                vec!["Yes please!"],
            ),
            _ => return,
        };
        self.trail_menu(
            name,
            DialogueView {
                npc_index: index,
                name: npc_label(e.npc).unwrap().into(),
                line,
                options: options.into_iter().map(String::from).collect(),
            },
            VISIT,
        );
    }

    pub(super) fn visitor_choice(&mut self, name: &str, index: u16, choice: u8) {
        let p = self.players.get_mut(name).unwrap();
        let Some(e) = p.trails.encounter else {
            return;
        };
        if p.encounter_index != Some(index) || !near(p.position, e.position) {
            return;
        }
        let reward: &[(u16, u32)] = match (e.npc, choice) {
            (URI, 0) => {
                if let Some((id, Task::Emote(_, at, gear, reply))) = active(p) {
                    if at.contains(p.position)
                        && wears(p, gear)
                        && p.trails.encounter_clue == Some(id)
                        && (reply.is_none() || p.trails.second_emote == Some(id))
                    {
                        self.advance(name, id);
                        return;
                    }
                }
                self.message(name, "Bring the scroll, wear the correct equipment and perform any second emote before talking.");
                return;
            }
            (LADY, 0..=2) => {
                if choice != e.choice {
                    self.message(name, "That's the wrong snack. Try again!");
                    return;
                }
                &[(SANDWICHES[usize::from(choice)], 1)]
            }
            (GENIE, 0) => &[(crate::lamps::GENIE_LAMP, 1)],
            (OLD_MAN, 0) => &[(ITEM_COINS, 500)],
            (DWARF, 0) => &[(1917, 1), (1971, 1)],
            _ => return,
        };
        if !exchange(p, None, reward) {
            self.message(name, SPACE);
            return;
        }
        self.remove_encounter(name);
        self.message(name, "You take your reward and say goodbye.");
        self.send_item_panels(name);
    }
}
