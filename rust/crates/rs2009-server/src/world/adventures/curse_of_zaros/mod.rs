//! Source miniquest flags and branch-specific witnesses. No finale reward batch.
use super::*;
use rs2009_protocol::adventures::curse_of_zaros as q;
#[cfg(test)]
mod tests;
#[derive(Debug, Clone)]
pub(crate) struct Menu {
    npc: u16,
    generation: u64,
    origin: Position,
    target: Position,
    path: u8,
    spoken: u8,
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
fn equipped(p: &Player, id: u16) -> bool {
    p.equipment.iter().any(|s| s.id == id && s.amount > 0)
}
fn ready(p: &Player) -> bool {
    equipped(p, 4657) && (equipped(p, 552) || equipped(p, 4250))
}
fn near(p: &Player, pos: Position, range: i32) -> bool {
    p.current_hp > 0
        && p.tutorial_step.is_none()
        && p.position.plane == pos.plane
        && chebyshev(&p.position, &pos) <= range
}
fn carried_or_worn(p: &Player, id: u16) -> bool {
    p.inventory
        .iter()
        .chain(&p.equipment)
        .any(|s| s.id == id && s.amount > 0)
}
impl Player {
    pub(crate) fn migrate_curse_of_zaros(save: &mut rs2009_db::saves::PlayerSave) {
        let complete = save
            .quests
            .iter()
            .any(|&(id, stage)| id == q::ID && stage == 100);
        let c = &mut save.curse_of_zaros;
        if !c.source_stages {
            // Condensed partial stages never assigned a source path or awarded
            // individual pieces. Keep completed saves without replaying rewards.
            *c = rs2009_db::saves::CurseOfZaros {
                source_stages: true,
                path: if complete { 1 } else { 0 },
                spoken: if complete { 63 } else { 0 },
                ..Default::default()
            };
        }
        c.spoken &= 63;
        if complete {
            c.spoken = 63;
        }
        if c.path > 3 || (c.path == 0 && c.spoken != 0) {
            if complete {
                c.path = 1;
            } else {
                c.path = 0;
                c.spoken = 0;
            }
        }
        let stage = if c.spoken == 63 {
            100
        } else {
            (0..6).find(|i| c.spoken & (1 << i) == 0).unwrap_or(0)
        };
        save.quests.retain(|&(id, _)| id != q::ID);
        if c.spoken != 0 {
            save.quests.push((q::ID, stage));
        }
    }
}
impl WorldState {
    fn curse_menu(
        &mut self,
        user: &str,
        index: u16,
        npc: u16,
        target: Position,
        node: u8,
        line: &str,
        choices: &[&str],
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
        p.curse_menu = Some(Menu {
            npc,
            generation: self.npc_generations.get(&index).copied().unwrap_or(0),
            origin: p.position,
            target,
            path: p.curse_of_zaros.path,
            spoken: p.curse_of_zaros.spoken,
        });
        self.send_to(
            user,
            &packets::encode_dialogue(&packets::DialogueView {
                npc_index: index,
                name: if npc == 801 {
                    "Abbot Langley".into()
                } else {
                    q::NAMES[q::ghost(npc).unwrap().0].into()
                },
                line: line.into(),
                options: choices.iter().map(|s| s.to_string()).collect(),
            }),
        );
    }
    fn curse_hint(&self, user: &str, witness: usize) {
        let c = &self.players[user].curse_of_zaros;
        if witness == 5 {
            self.message(
                user,
                "The Empty Lord was Zaros. Viggora does not know how to lift the curse.",
            );
            return;
        }
        let (s, z) = q::actor_for(witness + 1, c.path);
        self.message(
            user,
            &format!("Seek {} at ({}, {}, plane {}).", s.label, s.x, s.y, z),
        );
    }
    pub(in crate::world) fn curse_talk(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if q::ghost(id).is_none() && id != 801 {
            return false;
        }
        // Recognized ghost IDs cannot fall through into a generic objective.
        let Some(p) = self.players.get(user) else {
            return true;
        };
        if !near(p, pos, 3)
            || self.trade_index(user).is_some()
            || !self.npcs.iter().any(|n| {
                n.index == index
                    && n.npc_id == id
                    && n.position == pos
                    && n.alive()
                    && sites(false).any(|s| s == (id, n.spawn))
            })
        {
            return true;
        }
        self.players.get_mut(user).unwrap().dialogue = None;
        self.players.get_mut(user).unwrap().curse_menu = None;
        let p = &self.players[user];
        if id == 801 {
            if p.curse_of_zaros.monastery_joined {
                self.message(
                    user,
                    "You are a member of our order. You may use the monastery ladder.",
                );
            } else {
                self.curse_menu(
                    user,
                    index,
                    id,
                    pos,
                    100,
                    "Only members of our order may go upstairs. May I judge your devotion?",
                    &["Join the order.", "Goodbye."],
                );
            }
            return true;
        }
        if !equipped(p, 4657) {
            self.message(
                user,
                "Wear the ring of visibility to see this mysterious ghost.",
            );
            return true;
        }
        if !ready(p) {
            self.message(
                user,
                "Wooo woo! Wear a ghostspeak amulet to understand the ghost.",
            );
            return true;
        }
        let (witness, path) = q::ghost(id).unwrap();
        if witness != 0 && p.curse_of_zaros.path != path {
            self.message(
                user,
                "The ghost has no tale to share with you. Follow the path Valdez described.",
            );
            return true;
        }
        if p.curse_of_zaros.spoken & (1 << witness) != 0 {
            if carried_or_worn(p, q::CLOTHING[witness]) {
                self.curse_hint(user, witness);
            } else {
                self.curse_menu(
                    user,
                    index,
                    id,
                    pos,
                    6 + witness as u8,
                    "Your lost clothing has returned to me. Would you like it back?",
                    &["Replace my lost clothing.", "Goodbye."],
                );
            }
        } else {
            self.curse_menu(
                user,
                index,
                id,
                pos,
                witness as u8,
                "The ghost remembers the events that brought about this curse.",
                &["Tell me your story.", "Goodbye then."],
            );
        }
        true
    }
    pub(in crate::world) fn curse_reply(&mut self, user: &str, index: u16, node: u8, choice: u8) {
        let Some(p) = self.players.get_mut(user) else {
            return;
        };
        let menu = p.curse_menu.take();
        let tuple = p.dialogue.take();
        self.close_dialogue(user);
        let Some(m) = menu else {
            return;
        };
        let p = &self.players[user];
        let valid = tuple == Some((index, q::ID, node))
            && p.position == m.origin
            && near(p, m.target, 3)
            && p.curse_of_zaros.path == m.path
            && p.curse_of_zaros.spoken == m.spoken
            && self.trade_index(user).is_none()
            && self.npc_generations.get(&index).copied().unwrap_or(0) == m.generation
            && self.npcs.iter().any(|n| {
                n.index == index
                    && n.npc_id == m.npc
                    && n.position == m.target
                    && n.alive()
                    && sites(false).any(|s| s == (n.npc_id, n.spawn))
            });
        if !valid || choice != 0 {
            return;
        }
        if node == 100 && m.npc == 801 {
            if crate::skills::level_for_xp(p.skills.xp[packets::skill_id::PRAYER]) < 31 {
                self.message(user, "You need a Prayer level of 31 to join the order.");
                return;
            }
            self.players
                .get_mut(user)
                .unwrap()
                .curse_of_zaros
                .monastery_joined = true;
            self.message(
                user,
                "Abbot Langley accepts you into the order. You may climb the monastery ladder.",
            );
            return;
        }
        let Some((witness, path)) = q::ghost(m.npc) else {
            return;
        };
        if !ready(p) || (witness != 0 && path != m.path) {
            return;
        }
        let heard = m.spoken & (1 << witness) != 0;
        if node != witness as u8 + if heard { 6 } else { 0 } {
            return;
        }
        if heard && carried_or_worn(p, q::CLOTHING[witness]) {
            return;
        }
        // One output; add_item failure has no mutation. Commit the flag/path only
        // after the item fits. Native full-pack retry replaces addItemOrDrop.
        let p = self.players.get_mut(user).unwrap();
        if !p.add_item(q::CLOTHING[witness], 1) {
            self.message(
                user,
                "Free an inventory space for the ghostly clothing and try again.",
            );
            return;
        }
        if !heard {
            if witness == 0 {
                p.curse_of_zaros.path = rand::thread_rng().gen_range(1..=3);
            }
            p.curse_of_zaros.spoken |= 1 << witness;
            p.curse_of_zaros.source_stages = true;
            let mask = p.curse_of_zaros.spoken;
            p.quests.insert(
                q::ID,
                if mask == 63 {
                    100
                } else {
                    (0..6).find(|i| mask & (1 << i) == 0).unwrap_or(0)
                },
            );
            self.message(user, q::STORIES[witness]);
        } else {
            self.message(user, "The ghost returns the lost clothing to you.");
        }
        self.curse_hint(user, witness);
        self.send_item_panels(user);
        self.send_quest_list(user);
    }
    pub(in crate::world) fn curse_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
        if !sites(true).any(|s| s == (id, pos)) {
            return false;
        }
        if self.trade_index(user).is_some() {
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
        let Some(p) = self.players.get(user) else {
            return true;
        };
        if !near(p, pos, 1) || self.trade_index(user).is_some() {
            return true;
        }
        if id == 62470 && !p.curse_of_zaros.monastery_joined {
            self.message(
                user,
                "Speak to Abbot Langley to join the order. You need 31 Prayer.",
            );
            return true;
        }
        let plane = if pos.plane == 0 { 1 } else { 0 };
        self.move_player_between_floors(
            user,
            Position {
                x: pos.x - 1,
                y: pos.y,
                plane,
            },
            "You climb to the other floor.",
        );
        true
    }
}
