//! Regional objectives use the existing journal, NPC, object and dialogue packets.
pub(crate) mod barbarian_training;
pub(crate) mod curse_of_zaros;
pub(super) mod death_plateau;
pub(crate) mod digsite;
pub(crate) mod family_crest;
pub(super) mod gertrude;
pub(crate) mod golem;
pub(super) mod heroes;
pub(crate) mod jungle_potion;
pub(crate) mod kandarin_unlocks;
pub(super) mod links;
pub(super) mod lost_city;
pub(crate) mod nature_spirit;
pub(super) mod priest_in_peril;
pub(crate) mod rag_and_bone_man;
pub(crate) mod recruitment_drive;
pub(crate) mod tears_of_guthix;
pub(crate) mod tribal_totem;
pub(super) mod troll_stronghold;
pub(super) mod witch_house;
use super::{chebyshev, packets, remove_items, Player, Position, WorldState};
use crate::quests::STAGE_COMPLETE;
use rand::Rng;
use rs2009_protocol::adventures::{self, Adventure, Kind, Step};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

fn tile(x: u16, y: u16) -> Position {
    Position { x, y, plane: 0 }
}
pub(super) fn sites(objects: bool) -> impl Iterator<Item = (u16, Position)> {
    let mut seen = HashSet::new();
    let mut seen_sites = HashSet::new();
    adventures::all()
        .filter(|q| {
            !matches!(
                q.id,
                19 | 20
                    | 21
                    | 22
                    | 23
                    | 24
                    | 26
                    | 27
                    | 28
                    | 29
                    | 31
                    | 32
                    | 36
                    | 38
                    | 39
                    | 40
                    | 68
                    | 204
                    | 207
            )
        })
        .flat_map(|q| q.steps)
        .filter(move |s| (s.kind == Kind::Inspect) == objects && seen.insert((s.id, s.x, s.y)))
        .map(|s| (s.id, tile(s.x, s.y)))
        .chain(death_plateau::sites(objects))
        .chain(witch_house::sites(objects))
        .chain(gertrude::sites(objects))
        .chain(recruitment_drive::sites(objects))
        .chain(troll_stronghold::sites(objects))
        .chain(heroes::sites(objects))
        .chain(lost_city::sites(objects))
        .chain(priest_in_peril::sites(objects))
        .chain(kandarin_unlocks::sites(objects))
        .chain(jungle_potion::sites(objects))
        .chain(family_crest::sites(objects))
        .chain(golem::sites(objects))
        .chain(digsite::sites(objects))
        .chain(tribal_totem::sites(objects))
        .chain(rag_and_bone_man::sites(objects))
        .chain(barbarian_training::sites(objects))
        .chain(curse_of_zaros::sites(objects))
        .chain(nature_spirit::sites(objects))
        .chain(tears_of_guthix::sites(objects))
        .filter(move |(id, pos)| seen_sites.insert((*id, pos.x, pos.y, pos.plane)))
}
pub(super) fn on_site(id: u16, pos: Position) -> bool {
    static ACTORS: std::sync::LazyLock<HashSet<(u16, u16, u16)>> =
        std::sync::LazyLock::new(|| sites(false).map(|(id, p)| (id, p.x, p.y)).collect());
    recruitment_drive::sites(false).any(|s| s == (id, pos))
        || troll_stronghold::sites(false).any(|s| s == (id, pos))
        || heroes::sites(false).any(|s| s == (id, pos))
        || lost_city::sites(false).any(|s| s == (id, pos))
        || priest_in_peril::sites(false).any(|s| s == (id, pos))
        || family_crest::sites(false).any(|s| s == (id, pos))
        || golem::sites(false).any(|s| s == (id, pos))
        || digsite::sites(false).any(|s| s == (id, pos))
        || rag_and_bone_man::sites(false).any(|s| s == (id, pos))
        || tribal_totem::sites(false).any(|s| s == (id, pos))
        || barbarian_training::sites(false).any(|s| s == (id, pos))
        || curse_of_zaros::sites(false).any(|s| s == (id, pos))
        || nature_spirit::sites(false).any(|s| s == (id, pos))
        || tears_of_guthix::sites(false).any(|s| s == (id, pos))
        || witch_house::sites(false).any(|s| s == (id, pos))
        || gertrude::sites(false).any(|s| s == (id, pos))
        || death_plateau::on_site(id, pos)
        || pos.plane == 0 && ACTORS.contains(&(id, pos.x, pos.y))
}
impl Player {
    pub(crate) fn journal(&self) -> Vec<packets::QuestView> {
        crate::quests::QUESTS
            .iter()
            .map(|q| (q.id, q.name))
            .chain(adventures::all().map(|q| (q.id, q.name)))
            .map(|(id, name)| packets::QuestView {
                quest: id,
                stage: self.stage(id),
                name: name.into(),
            })
            .collect()
    }
    fn stage(&self, id: u8) -> u8 {
        self.quests.get(&id).copied().unwrap_or(0)
    }
    fn owns(&self, id: u16) -> bool {
        self.inventory
            .iter()
            .chain(&self.bank)
            .chain(&self.equipment)
            .any(|s| s.id == id && s.amount > 0)
    }
    fn can_start(&self, q: &Adventure) -> Result<(), String> {
        if self.quest_points < q.min_qp {
            return Err(format!("You need {} quest points.", q.min_qp));
        }
        for &id in q.requires {
            if self.stage(id) != STAGE_COMPLETE {
                let name = adventures::find(id)
                    .map(|q| q.name)
                    .or_else(|| crate::quests::quest_def(id).map(|q| q.name))
                    .unwrap_or("the required quest");
                return Err(format!("Complete {name} first."));
            }
        }
        for &(skill, need) in q.skills {
            if crate::skills::level_for_xp(self.skills.xp[skill]) < need {
                return Err(format!(
                    "You need level {need} {}.",
                    crate::SKILL_NAMES[skill]
                ));
            }
        }
        Ok(())
    }
}
fn options(w: &WorldState, q: &Adventure, i: usize) -> Vec<String> {
    let s = &q.steps[i];
    if !s.answers.is_empty() {
        return s.answers.iter().map(|v| v.to_string()).collect();
    }
    let lessons = q.lessons_at(i);
    if !lessons.is_empty() {
        return lessons
            .iter()
            .map(|&(skill, xp)| format!("{} XP in {}", xp, crate::SKILL_NAMES[skill]))
            .collect();
    }
    if i + 1 == q.steps.len() {
        if !q.item_choice.is_empty() {
            return q
                .item_choice
                .iter()
                .map(|&(id, _)| {
                    adventures::item_label(id)
                        .unwrap_or_else(|| w.item_defs.name(id))
                        .to_string()
                })
                .collect();
        }
    }
    vec![
        if i == 0 {
            format!("Start {}", q.name)
        } else {
            "Continue".into()
        },
        "Not now".into(),
    ]
}
fn at(s: &Step, kind: Kind, id: u16, pos: Position) -> bool {
    s.kind == kind && s.id == id && tile(s.x, s.y) == pos
}
impl WorldState {
    pub(super) fn read_ardougne_scroll(&mut self, user: &str, slot: u8) -> bool {
        let Some(p) = self.players.get_mut(user) else {
            return false;
        };
        if p.inventory
            .get(slot as usize)
            .is_none_or(|s| s.id != 1505 || s.amount == 0)
        {
            return false;
        }
        let known = p.ardougne_teleport;
        let before = p.inventory.clone();
        remove_items(p, 1505, 1);
        if known && !p.add_item(592, 1) {
            p.inventory = before;
            self.message(user, "Free a space in your pack.");
            return true;
        }
        // Upstream reading has no quest-stage or Magic-level requirement.
        p.ardougne_teleport = true;
        self.message(user, if known {
            "The scroll explodes into ashes."
        } else {
            "You memorise the scroll. You can now cast Ardougne Teleport with the required Magic level and runes."
        });
        self.send_item_panels(user);
        true
    }

    pub(super) fn adventure_event(
        &mut self,
        user: &str,
        kind: Kind,
        id: u16,
        pos: Position,
        index: u16,
    ) -> bool {
        if kind == Kind::Defeat && self.priest_defeat(user, id, pos, index) {
            return true;
        }
        if kind == Kind::Defeat && self.lost_defeat(user, id, pos, index) {
            return true;
        }
        if kind == Kind::Defeat && self.heroes_defeat(user, id, pos) {
            return true;
        }
        if kind == Kind::Talk
            && (self.kandarin_unlock_talk(user, id, pos, index)
                || self.jungle_talk(user, id, pos, index)
                || self.family_talk(user, id, pos, index)
                || self.tears_talk(user, id, pos, index))
        {
            return true;
        }
        if kind == Kind::Talk && self.nature_spirit_talk(user, id, pos, index) {
            return true;
        }
        if kind == Kind::Talk && self.priest_talk(user, id, pos, index) {
            return true;
        }
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if p.tutorial_step.is_some() || p.position.plane != pos.plane {
            return false;
        }
        if kind == Kind::Inspect && adventures::scenery(id).is_none()
            || kind != Kind::Inspect && !on_site(id, pos)
        {
            return false;
        }
        if kind == Kind::Defeat && self.troll_defeat(user, id, pos) {
            return true;
        }
        if kind == Kind::Talk && self.troll_talk(user, id, pos, index) {
            return true;
        }
        if kind == Kind::Talk && self.heroes_talk(user, id, pos, index) {
            return true;
        }
        if kind == Kind::Talk && self.lost_talk(user, id, pos, index) {
            return true;
        }
        if kind == Kind::Talk && self.gertrude_talk(user, id, pos, index) {
            return true;
        }
        if kind == Kind::Talk && self.witch_talk(user, id, pos, index) {
            return true;
        }
        if kind == Kind::Talk && self.plateau_talk(user, id, pos, index) {
            return true;
        }
        if kind == Kind::Talk && self.recruitment_talk(user, id, pos, index) {
            return true;
        }
        let p = &self.players[user];
        // Edmond replaces a lost unread scroll after completion, as upstream.
        if kind == Kind::Talk
            && id == 61900
            && p.stage(210) == STAGE_COMPLETE
            && !p.ardougne_teleport
            && !p.owns(1505)
            && chebyshev(&p.position, &pos) <= 3
        {
            if self.players.get_mut(user).unwrap().add_item(1505, 1) {
                self.send_item_panels(user);
                self.message(user, "Edmond gives you another magic scroll.");
            } else {
                self.message(user, "Free a space in your pack.");
            }
            return true;
        }
        let matches = adventures::all()
            .filter(|q| {
                !matches!(
                    q.id,
                    19 | 20
                        | 21
                        | 22
                        | 23
                        | 24
                        | 26
                        | 27
                        | 28
                        | 29
                        | 31
                        | 32
                        | 36
                        | 38
                        | 39
                        | 40
                        | 68
                        | 204
                        | 207
                )
            })
            .filter_map(|q| {
                let i = p.stage(q.id) as usize;
                q.steps
                    .get(i)
                    .filter(|s| at(s, kind, id, pos))
                    .map(|_| (q, i))
            })
            .min_by_key(|(q, i)| (*i == 0, *i == 0 && p.can_start(q).is_err()));
        let close = chebyshev(&p.position, &pos) <= if kind == Kind::Inspect { 1 } else { 3 };
        if kind != Kind::Defeat && !close {
            if matches.is_some() {
                self.message(user, "Move closer to your quest objective.");
                return true;
            }
            return false;
        }
        let Some((q, i)) = matches else {
            if kind != Kind::Defeat {
                for q in adventures::all().filter(|q| {
                    !matches!(
                        q.id,
                        19 | 20
                            | 21
                            | 22
                            | 23
                            | 24
                            | 26
                            | 27
                            | 28
                            | 29
                            | 31
                            | 32
                            | 36
                            | 38
                            | 39
                            | 40
                            | 68
                            | 204
                            | 207
                    )
                }) {
                    let i = p.stage(q.id) as usize;
                    if !(1..q.steps.len()).contains(&i) {
                        continue;
                    }
                    for source in q.steps[..i].iter().filter(|s| at(s, kind, id, pos)) {
                        for &(item, n) in source.give {
                            if !p.owns(item)
                                && q.steps[i..]
                                    .iter()
                                    .any(|s| s.take.iter().any(|t| t.0 == item))
                            {
                                if self.players.get_mut(user).unwrap().add_item(item, n) {
                                    self.send_item_panels(user);
                                    self.message(user, "You recover the lost quest item.");
                                } else {
                                    self.message(user, "Free a space in your pack.");
                                }
                                return true;
                            }
                        }
                    }
                }
            }
            return false;
        };
        if i == 0 {
            if let Err(reason) = p.can_start(q) {
                self.message(user, &reason);
                return true;
            }
        }
        let s = &q.steps[i];
        if kind == Kind::Talk {
            let view = packets::DialogueView {
                npc_index: index,
                name: s.label.into(),
                line: s.text.into(),
                options: options(self, q, i),
            };
            let p = self.players.get_mut(user).unwrap();
            p.pending_book = None;
            p.pending_jossik = false;
            p.shop_open = None;
            p.dialogue = Some((index, q.id, i as u8));
            self.send_to(user, &packets::encode_dialogue(&view));
        } else {
            self.message(user, s.text);
            self.advance_adventure(user, q, i, 0);
        }
        true
    }
    pub(super) fn adventure_reply(
        &mut self,
        user: &str,
        index: u16,
        q: &Adventure,
        i: usize,
        choice: usize,
    ) {
        self.adventure_reply_with_random(user, index, q, i, choice, |len| {
            rand::thread_rng().gen_range(0..len)
        });
    }
    fn adventure_reply_with_random(
        &mut self,
        user: &str,
        index: u16,
        q: &Adventure,
        i: usize,
        choice: usize,
        select: impl FnOnce(usize) -> usize,
    ) {
        if matches!(
            q.id,
            19 | 22 | 26 | 29 | 31 | 32 | 36 | 38 | 39 | 40 | 68 | 204 | 207
        ) {
            return;
        }
        let p = self.players.get_mut(user).unwrap();
        p.dialogue = None;
        self.close_dialogue(user);
        let Some(s) = q.steps.get(i) else { return };
        let Some(npc) = self.npcs.iter().find(|n| n.index == index && n.alive()) else {
            return;
        };
        let p = &self.players[user];
        if p.stage(q.id) as usize != i
            || !at(s, Kind::Talk, npc.npc_id, npc.spawn)
            || p.position.plane != npc.position.plane
            || chebyshev(&p.position, &npc.position) > 3
            || p.tutorial_step.is_some()
        {
            return;
        }
        if choice >= options(self, q, i).len() {
            return;
        }
        if !s.answers.is_empty() {
            if choice != s.correct {
                self.message(user, "That answer didn't work. Try again.");
                return;
            }
        } else if choice != 0
            && q.lessons_at(i).is_empty()
            && (i + 1 < q.steps.len() || q.item_choice.is_empty())
        {
            return;
        }
        self.advance_adventure_with_random(user, q, i, choice, select);
    }
    fn advance_adventure(&mut self, user: &str, q: &Adventure, i: usize, choice: usize) {
        self.advance_adventure_with_random(user, q, i, choice, |len| {
            rand::thread_rng().gen_range(0..len)
        });
    }
    fn advance_adventure_with_random(
        &mut self,
        user: &str,
        q: &Adventure,
        i: usize,
        choice: usize,
        select: impl FnOnce(usize) -> usize,
    ) {
        let p = self.players.get_mut(user).unwrap();
        if p.stage(q.id) as usize != i || i == 0 && p.can_start(q).is_err() {
            return;
        }
        let s = &q.steps[i];
        let complete = i + 1 == q.steps.len();
        let inventory = p.inventory.clone();
        for &(id, n) in s.take {
            if p.inventory
                .iter()
                .filter(|item| item.id == id)
                .fold(0u32, |sum, item| sum.saturating_add(item.amount))
                < n
            {
                p.inventory = inventory;
                self.message(
                    user,
                    &format!("Bring {n} x {} in your pack.", self.item_defs.name(id)),
                );
                return;
            }
            remove_items(p, id, n);
        }
        let rewards = if complete { q.items } else { &[] };
        let pick = if complete {
            if q.random_items.is_empty() {
                q.item_choice.get(choice)
            } else {
                // No choice is exposed to the client. Failed claims reveal
                // and commit no piece; only the successful inventory is saved.
                Some(&q.random_items[select(q.random_items.len())])
            }
        } else {
            None
        };
        for &(id, n) in s.give.iter().chain(rewards).chain(pick) {
            if !complete
                && p.owns(id)
                && q.steps[i + 1..]
                    .iter()
                    .any(|s| s.take.iter().any(|t| t.0 == id))
            {
                continue;
            }
            let added = if Player::stackable(id) {
                p.add_item(id, n)
            } else {
                (0..n).all(|_| p.add_item(id, 1))
            };
            if !added {
                p.inventory = inventory;
                self.message(user, "Free space for the quest items and try again.");
                return;
            }
        }
        p.dialogue = None;
        if complete {
            p.quests.insert(q.id, STAGE_COMPLETE);
            p.quest_points = p.quest_points.saturating_add(q.qp);
            if matches!(q.id, 27 | 209) {
                p.summoning.cat.get_or_insert_default();
            }
            for &(skill, xp) in q.xp {
                self.award_xp(user, skill, q.base_xp(xp));
            }
            self.diary_event(user, super::diary::Event::Quest(q.id));
            self.message(
                user,
                &format!("Quest complete: {}. +{} quest points.", q.name, q.qp),
            );
        } else {
            p.quests.insert(q.id, (i + 1) as u8);
            let next = &q.steps[i + 1];
            self.message(
                user,
                &format!("{} - {} ({}, {}).", q.name, next.label, next.x, next.y),
            );
        }
        if let Some(&(skill, xp)) = q.lessons_at(i).get(choice) {
            self.award_xp(user, skill, xp as f64);
        }
        self.send_item_panels(user);
        self.send_quest_list(user);
    }
}
#[cfg(test)]
mod tests;
