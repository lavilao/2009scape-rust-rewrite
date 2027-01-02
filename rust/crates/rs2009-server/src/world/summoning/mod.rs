//! Summoning (#76). Followers are visible NPCs but never enter the monster
//! table, so attacks, pickpocketing and respawns cannot target a player's pet.
mod actions;
#[cfg(test)]
mod tests;
use super::{
    chebyshev, p, pack_count, remove_items, LiveNpc, NpcView, Player, Position, WorldState,
};
use crate::movement::{self, OpenWorldMap, TileMap};
use rs2009_db::saves::Pet;
use rs2009_protocol::{
    packets::{self, skill_id::SUMMONING, DialogueView},
    summoning::*,
};
use std::collections::HashSet;

const MINUTE: u64 = 100; // 600 ms ticks
const ADULT: u32 = 18000;
const STARVING: u16 = 3000;
const SPECIAL_MAX: u8 = 60;
pub(super) const DIALOGUE: u8 = 253;
const SITES: [Position; 2] = [p(2925, 3442), p(2525, 3056)];

pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    SITES.into_iter().map(|pos| (OBELISK, pos))
}
pub(crate) fn stackable(id: u16) -> bool {
    matches!(id, POUCH | SHARDS | GOLD | GREEN | CRIMSON | BLUE) || scroll(id)
}

/// FamiliarManager.isUsingSummoning for the supported familiar catalogue.
pub(super) fn using_summoning(player: &Player) -> bool {
    player.follower.as_ref().is_some_and(|f| !f.is_pet())
        || player.inventory.iter().any(|item| {
            item.amount > 0 && FAMILIARS.iter().any(|familiar| familiar.pouch == item.id)
        })
}

// Supplement the ordinary drop table. A single independent roll at each kill
// keeps charms from replacing money, quest items, hides, etc.
pub(super) fn drops(id: u16, roll: u8, drops: &mut Vec<(u16, u32)>) {
    let chance = match id {
        95..=97 | 141..=143 | 6047 => {
            if let Some(bones) = drops.iter_mut().find(|s| s.0 == super::ITEM_BONES) {
                bones.0 = 2859;
            } else {
                drops.push((2859, 1));
            }
            35
        }
        41 | 951 | 1017 => {
            drops.push((2138, 1));
            0
        }
        100..=102 | 1769..=1776 | 3264..=3267 => 15,
        111 | 112 | 117 | 4689..=4693 => 35,
        49 | 82..=84 | 110 | 1615 | 1618 | 1619 => 65,
        _ => 0,
    };
    if roll < chance {
        drops.push((
            match (roll as u16) * 100 / (chance as u16) {
                0..=54 => GOLD,
                55..=74 => GREEN,
                75..=94 => CRIMSON,
                _ => BLUE,
            },
            1,
        ));
    }
}

#[derive(Debug, Clone, Copy)]
struct Recipe {
    kind: Familiar,
    level: u8,
    charm: u16,
    shards: u32,
    ingredient: u16,
    // XP in tenths per pouch and per batch of ten scrolls.
    xp: u16,
    scroll_xp: u16,
    minutes: u64,
    max_hit: u8,
    cost: u8,
    capacity: usize,
}
const RECIPES: [Recipe; 6] = [
    Recipe {
        kind: WOLF,
        level: 1,
        charm: GOLD,
        shards: 7,
        ingredient: 2859,
        xp: 48,
        scroll_xp: 1,
        minutes: 6,
        max_hit: 4,
        cost: 3,
        capacity: 0,
    },
    Recipe {
        kind: FOWL,
        level: 4,
        charm: GOLD,
        shards: 8,
        ingredient: 2138,
        xp: 93,
        scroll_xp: 1,
        minutes: 4,
        max_hit: 3,
        cost: 3,
        capacity: 0,
    },
    Recipe {
        kind: SCORPION,
        level: 19,
        charm: CRIMSON,
        shards: 57,
        ingredient: 3095,
        xp: 832,
        scroll_xp: 9,
        minutes: 17,
        max_hit: 6,
        cost: 6,
        capacity: 0,
    },
    Recipe {
        kind: MOUND,
        level: 28,
        charm: GREEN,
        shards: 47,
        ingredient: 6032,
        xp: 498,
        scroll_xp: 6,
        minutes: 24,
        max_hit: 4,
        cost: 12,
        capacity: 0,
    },
    Recipe {
        kind: MINOTAUR,
        level: 36,
        charm: BLUE,
        shards: 102,
        ingredient: 2349,
        xp: 3168,
        scroll_xp: 36,
        minutes: 30,
        max_hit: 7,
        cost: 6,
        capacity: 0,
    },
    Recipe {
        kind: BIRD,
        level: 52,
        charm: GOLD,
        shards: 12,
        ingredient: 2132,
        xp: 684,
        scroll_xp: 8,
        minutes: 36,
        max_hit: 8,
        cost: 8,
        capacity: 12,
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Species {
    Cat,
    Dog,
}
impl Species {
    fn pet(self, p: &mut Player) -> &mut Option<Pet> {
        match self {
            Self::Cat => &mut p.summoning.cat,
            Self::Dog => &mut p.summoning.dog,
        }
    }
    fn model(self, age: u32) -> u16 {
        match (self, age >= ADULT) {
            (Self::Cat, false) => KITTEN,
            (Self::Cat, true) => CAT,
            (Self::Dog, false) => PUPPY,
            (Self::Dog, true) => DOG,
        }
    }
    fn eats(self, id: u16) -> bool {
        match self {
            Self::Dog => matches!(id, 2132 | 2138 | 2140 | 2142 | 9978),
            Self::Cat => matches!(
                id,
                315 | 317
                    | 319
                    | 321
                    | 325
                    | 327
                    | 329
                    | 331
                    | 333
                    | 335
                    | 339
                    | 341
                    | 345
                    | 347
                    | 349
                    | 355
                    | 359
                    | 361
                    | 371
                    | 373
                    | 377
                    | 379
                    | 383
                    | 385
            ),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Pet(Species),
    Spirit(&'static Recipe),
}

#[derive(Debug, Clone)]
pub(crate) struct Follower {
    index: u16,
    npc: u16,
    pos: Position,
    kind: Kind,
    until: u64,
    energy: u8,
    next_cast: u64,
    next_hit: u64,
    strike: Option<u16>,
    viewers: HashSet<String>,
}
impl Follower {
    pub(in crate::world) fn is_pet(&self) -> bool {
        matches!(self.kind, Kind::Pet(_))
    }
    fn view(&self) -> NpcView {
        NpcView {
            index: self.index,
            npc_id: self.npc,
            x: self.pos.x,
            y: self.pos.y,
            plane: self.pos.plane,
            hp_pct: 100,
            talkable: 1,
        }
    }
    fn visible(&self, center: Position) -> bool {
        center.plane == self.pos.plane && chebyshev(&center, &self.pos) <= 32
    }
}

// Stay on the owner's last tile when possible. After a teleport, choose a
// traversable neighbour on the new plane rather than walking through walls.
fn follow(map: &dyn TileMap, from: Position, to: Position) -> Position {
    if from.plane == to.plane && from != to && chebyshev(&from, &to) <= 8 {
        if chebyshev(&from, &to) == 1 && movement::crossing_clear(map, from, to) {
            return from;
        }
        if let Some(path) = movement::approach(map, from, to) {
            if let Some(&next) = path.iter().take(2).last() {
                return next;
            }
        }
    }
    [
        (0, -1),
        (-1, 0),
        (0, 1),
        (1, 0),
        (-1, -1),
        (-1, 1),
        (1, -1),
        (1, 1),
    ]
    .into_iter()
    .map(|(x, y)| Position {
        x: to.x.saturating_add_signed(x),
        y: to.y.saturating_add_signed(y),
        ..to
    })
    .find(|&pos| movement::step_allowed(map, to, pos))
    .unwrap_or(to)
}

impl WorldState {
    pub(super) fn follower_views(&self, center: Position) -> impl Iterator<Item = NpcView> + '_ {
        self.players
            .values()
            .filter_map(|p| p.follower.as_ref())
            .filter(move |f| f.visible(center))
            .map(Follower::view)
    }

    pub(super) fn free_npc_index(&self) -> Option<u16> {
        // The static spawn table occupies low indices. Never alias another
        // player's follower or an existing NPC, even after a logout.
        (1..u16::MAX).rev().find(|&id| {
            !self
                .players
                .values()
                .any(|p| p.follower.as_ref().is_some_and(|f| f.index == id))
                && !self.npcs.iter().any(|n| n.index == id)
        })
    }

    /// Quest adoption uses the normal follower allocation, feeding and growth loop.
    pub(in crate::world) fn summon_quest_kitten(&mut self, name: &str) -> Result<(), &'static str> {
        let owner = self.players.get_mut(name).ok_or("Please log in.")?;
        if owner.follower.is_some() {
            return Err("Dismiss your current follower first.");
        }
        let previous = owner.summoning.cat.replace(Pet::default());
        match self.start_follower(name, Kind::Pet(Species::Cat)) {
            Ok(()) => Ok(()),
            Err(reason) => {
                self.players.get_mut(name).unwrap().summoning.cat = previous;
                Err(reason)
            }
        }
    }

    fn start_follower(&mut self, name: &str, kind: Kind) -> Result<(), &'static str> {
        let Some(owner) = self.players.get(name) else {
            return Err("Please log in.");
        };
        if owner.follower.is_some() {
            return Err("Dismiss your current follower first.");
        }
        let index = self
            .free_npc_index()
            .ok_or("There is no room for another follower.")?;
        let now = self.tick_count;
        let pos = follow(
            self.terrain
                .as_ref()
                .map_or(&OpenWorldMap as &dyn TileMap, |m| m),
            owner.position,
            owner.position,
        );
        let (npc, until) = match kind {
            Kind::Spirit(r) => {
                if owner.skills.levels()[SUMMONING] < r.level {
                    return Err("You need a higher Summoning level.");
                }
                if pack_count(owner, r.kind.pouch) == 0 {
                    return Err("You need an infused pouch.");
                }
                if !owner.summoning.cargo.is_empty() {
                    return Err("Claim your previous cargo with ::summon take first.");
                }
                remove_items(self.players.get_mut(name).unwrap(), r.kind.pouch, 1);
                (r.kind.npc, now + r.minutes * MINUTE)
            }
            Kind::Pet(species) => {
                let p = self.players.get_mut(name).unwrap();
                if species.pet(p).is_none() {
                    if !near_site(p.position) {
                        return Err("Adopt a pet at a Summoning obelisk first.");
                    }
                    if pack_count(p, 995) < 100 {
                        return Err("Adoption costs 100 coins.");
                    }
                    remove_items(p, 995, 100);
                }
                let pet = species.pet(p).get_or_insert_default();
                if pet.hunger >= STARVING {
                    feed(p, species)?;
                }
                (species.model(species.pet(p).unwrap().age), u64::MAX)
            }
        };
        let mut f = Follower {
            index,
            npc,
            pos,
            kind,
            until,
            energy: SPECIAL_MAX,
            next_cast: 0,
            next_hit: 0,
            strike: None,
            viewers: HashSet::new(),
        };
        for (user, viewer) in &self.players {
            if f.visible(viewer.position) {
                f.viewers.insert(user.clone());
                self.send_to(user, &packets::encode_npc_update(&f.view()));
            }
        }
        self.players.get_mut(name).unwrap().follower = Some(f);
        self.send_item_panels(name);
        self.message(
            name,
            &format!(
                "Your {} follows you. Click it for options.",
                npc_label(npc).unwrap()
            ),
        );
        Ok(())
    }

    pub(super) fn dismiss_follower(&mut self, name: &str) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        let Some(f) = p.follower.take() else { return };
        // The same high index may be reused for a new follower immediately.
        if matches!(p.dialogue,Some((index,DIALOGUE,_)) if index==f.index) {
            p.dialogue = None;
        }
        take(p);
        let remaining = p.summoning.cargo.len();
        for user in f.viewers {
            self.send_to(&user, &packets::encode_npc_remove(f.index));
        }
        self.send_item_panels(name);
        self.message(name, "Your follower leaves.");
        if remaining > 0 {
            self.message(
                name,
                "Free some space and use ::summon take to recover the remaining cargo.",
            );
        }
    }

    pub(super) fn tick_followers(&mut self) {
        let now = self.tick_count;
        let followers: Vec<_> = self
            .players
            .iter()
            .filter(|(_, p)| p.follower.is_some())
            .map(|(name, _)| name.clone())
            .collect();
        for name in followers {
            let owner = self.players.get_mut(&name).unwrap();
            if owner.follower.as_ref().unwrap().until <= now {
                self.dismiss_follower(&name);
                continue;
            }
            let mut f = owner.follower.take().unwrap();
            let old = f.view();
            let mut message = None;
            match f.kind {
                Kind::Pet(species) => {
                    let pet = species.pet(owner).as_mut().unwrap();
                    pet.hunger = pet.hunger.saturating_add(1);
                    if pet.hunger >= STARVING {
                        owner.follower = Some(f);
                        self.message(
                            &name,
                            "Your hungry pet has gone home. Bring food to call it again.",
                        );
                        self.dismiss_follower(&name);
                        continue;
                    }
                    if pet.hunger == STARVING * 3 / 4 {
                        message = Some("Your pet is hungry. Use ::summon feed.");
                    }
                    if pet.hunger < STARVING * 3 / 4 {
                        pet.age = pet.age.saturating_add(1);
                    }
                    f.npc = species.model(pet.age);
                    if f.npc != old.npc_id {
                        message = Some("Your pet has grown up!");
                    }
                }
                Kind::Spirit(_) => {
                    if now % 5 == 0 {
                        f.energy = (f.energy + 1).min(SPECIAL_MAX);
                    }
                    if now + MINUTE == f.until {
                        message = Some("Your familiar will leave in one minute.");
                    }
                    if f.strike != owner.combat_target {
                        f.strike = None;
                    }
                }
            }
            f.pos = follow(
                self.terrain
                    .as_ref()
                    .map_or(&OpenWorldMap as &dyn TileMap, |m| m),
                f.pos,
                owner.position,
            );
            let view = f.view();
            f.viewers.retain(|v| self.players.contains_key(v));
            for (user, viewer) in &self.players {
                if f.visible(viewer.position) {
                    if !f.viewers.contains(user) || old != view {
                        f.viewers.insert(user.clone());
                        self.send_to(user, &packets::encode_npc_update(&view));
                    }
                } else if f.viewers.remove(user) {
                    self.send_to(user, &packets::encode_npc_remove(f.index));
                }
            }
            self.players.get_mut(&name).unwrap().follower = Some(f);
            if let Some(line) = message {
                self.message(&name, line);
            }
        }
    }
}

fn near_site(pos: Position) -> bool {
    SITES
        .iter()
        .any(|s| s.plane == pos.plane && chebyshev(s, &pos) <= 1)
}
fn feed(p: &mut Player, species: Species) -> Result<(), &'static str> {
    let food = p
        .inventory
        .iter()
        .find(|s| species.eats(s.id))
        .ok_or("Bring fish for your cat or meat for your dog.")?
        .id;
    let pet = species.pet(p).as_mut().ok_or("Adopt your pet first.")?;
    if pet.hunger == 0 {
        return Err("Your pet is full.");
    }
    pet.hunger = 0;
    remove_items(p, food, 1);
    Ok(())
}
fn take(p: &mut Player) {
    while let Some(&s) = p.summoning.cargo.last() {
        if !p.add_item(s.id, s.amount) {
            break;
        }
        p.summoning.cargo.pop();
    }
}

// Called only after the owner's swing passes the world's equipment, range,
// single-combat and Slayer gates. Share one death, loot and quest-credit path.
pub(super) struct AssistResult {
    pub damage: u32,
    pub npc_id: u16,
    pub position: Position,
    pub message: Option<String>,
}

pub(super) fn assist(
    p: &mut Player,
    npc: &mut LiveNpc,
    now: u64,
    roll: u8,
) -> Option<AssistResult> {
    if npc.hp <= 0 || !crate::conditions::in_multi_combat(p.position) {
        return None;
    }
    let f = p.follower.as_mut()?;
    let Kind::Spirit(r) = f.kind else { return None };
    if f.pos.plane != npc.position.plane || chebyshev(&f.pos, &npc.position) > 3 {
        return None;
    }
    let special = f.strike == Some(npc.index);
    if !special && now < f.next_hit {
        return None;
    }
    f.next_hit = now + 4;
    let mut hit = roll % (r.max_hit + 1);
    if special {
        f.strike = None;
        if r.kind.npc == SCORPION.npc {
            if npc.poison_severity < 6 {
                npc.poison_severity = 6;
                npc.poison_ticks = crate::conditions::POISON_INTERVAL;
                npc.poison_owner = Some(p.uid);
            }
        } else if r.kind.npc == MINOTAUR.npc {
            hit += 8;
        } else {
            hit += 4;
        }
    }
    let damage = i16::from(hit).min(npc.hp);
    npc.hp -= damage;
    Some(AssistResult {
        damage: damage as u32,
        npc_id: r.kind.npc,
        position: f.pos,
        message: (damage > 0).then(|| format!("Your {} hits for {damage} damage.", r.kind.name)),
    })
}
