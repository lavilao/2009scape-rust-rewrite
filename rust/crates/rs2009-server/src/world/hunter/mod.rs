//! Hunter (#74). The player owns each trap, while its scenery and the hunted
//! population are shared. A successful roll captures one live NPC. Only a
//! successful collection awards its XP, and only once.
mod data;
#[cfg(test)]
mod tests;
use super::{
    chebyshev, npc_def, pack_count, remove_items, LiveObject, Player, Position, WorldState,
};
use data::{prey, states, Method, Prey, SITES};
pub(crate) use data::{scenery, spawns};
use rand::Rng;
use rs2009_protocol::hunter::{self, ELNOCK, MATTHIAS, PURO_ENTER, PURO_EXIT};
use rs2009_protocol::packets::{self, skill_id::HUNTER};

const HUNT_TICKS: u64 = 8;
const ABANDON_TICKS: u64 = 100;
const RESPAWN_TICKS: u64 = 20;
const REACH: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Armed,
    Caught,
    Collapsed,
}

#[derive(Debug, Clone, Copy)]
struct Trap {
    pos: Position,
    base: Option<u16>,
    target: Prey,
    phase: Phase,
    due: u64,
}

impl Trap {
    fn object(self) -> LiveObject {
        LiveObject {
            obj_id: states(self.target.id)[self.phase as usize],
            position: self.pos,
            respawn_at: None,
            restore_id: None,
        }
    }
}

#[derive(Default, Debug, Clone)]
pub(crate) struct Hunt {
    traps: Vec<Trap>,
    unclaimed: Vec<u16>,
    falcon: bool,
    cooldown: u64,
}

impl Hunt {
    pub(crate) fn recover(gear: &[u16]) -> Self {
        Self {
            unclaimed: gear.to_vec(),
            ..Self::default()
        }
    }
    // Save a claim for reusable equipment. The placement, creature and
    // unclaimed XP do not follow a player into a new session.
    pub(crate) fn returns(&self) -> Vec<u16> {
        self.unclaimed
            .iter()
            .chain(self.traps.iter().flat_map(|t| t.target.method.tools()))
            .copied()
            .collect()
    }
}

impl Player {
    pub(crate) fn recover_traps(&mut self) {
        while let Some(&tool) = self.hunt.unclaimed.last() {
            if !self.add_item(tool, 1) {
                break;
            }
            self.hunt.unclaimed.pop();
        }
    }
}

pub(super) fn handler(id: u16) -> bool {
    matches!(id, MATTHIAS | ELNOCK) || prey(id).is_some()
}

fn falconry(p: Position) -> bool {
    p.plane == 0 && (2364..=2394).contains(&p.x) && (3573..=3620).contains(&p.y)
}

fn chance(level: u8, target: Prey) -> u8 {
    (50 + level.saturating_sub(target.level)).min(95)
}

fn give(player: &mut Player, items: &[(u16, u32)]) -> bool {
    let previous = player.inventory.clone();
    for &(item, n) in items {
        if !player.add_item(item, n) {
            player.inventory = previous;
            return false;
        }
    }
    true
}

// Bulk shop purchases can occupy a single slot even for non-stackable
// items. Transform exactly one jar, in place when no split is needed.
fn change_jar(player: &mut Player, slot: usize, replacement: u16) -> bool {
    let amount = player.inventory[slot].amount;
    match amount {
        0 => return false,
        1 => player.inventory[slot].id = replacement,
        _ if player.add_item(replacement, 1) => player.inventory[slot].amount -= 1,
        _ => return false,
    }
    true
}

impl WorldState {
    pub(super) fn hunter_status(&mut self, name: &str) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        p.recover_traps();
        let line = format!(
            "Hunter: {} traps set, {} tools awaiting pack space.",
            p.hunt.traps.len(),
            p.hunt.unclaimed.len()
        );
        self.send_item_panels(name);
        self.message(name, &line);
    }

    pub(super) fn lay_trap(&mut self, name: &str, slot: u8) -> bool {
        let Some(p) = self.players.get(name) else {
            return false;
        };
        let method = match p.inventory.get(slot as usize).map(|s| s.id) {
            Some(10006) => Method::Snare,
            Some(10008) => Method::Box,
            _ => return false,
        };
        let pos = p.position;
        if self.objects.iter().any(|o| o.position == pos) || self.tile_flags(pos).blocked {
            self.message(name, "Find a clear spot to set the trap.");
            return true;
        }
        let Some(target) = self
            .npcs
            .iter()
            .filter(|n| n.spawn.plane == pos.plane && chebyshev(&n.spawn, &pos) <= REACH)
            .filter_map(|n| {
                prey(n.npc_id)
                    .filter(|t| t.method == method)
                    .map(|t| (t, chebyshev(&pos, &n.spawn)))
            })
            .min_by_key(|(_, distance)| *distance)
            .map(|(t, _)| t)
        else {
            self.message(name, "There is no suitable prey for that trap nearby.");
            return true;
        };
        self.place(name, pos, None, target);
        true
    }

    fn place(&mut self, name: &str, pos: Position, base: Option<u16>, target: Prey) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        let level = p.skills.levels()[HUNTER];
        let tool = target.method.tools();
        if level < target.level {
            self.message(
                name,
                &format!("You need Hunter level {} for that creature.", target.level),
            );
            return;
        }
        if p.hunt.traps.len() >= 1 + usize::from(level / 20) {
            self.message(name, "You have reached your trap limit.");
            return;
        }
        if tool.iter().any(|&item| pack_count(p, item) == 0) {
            self.message(name, "Bring a small fishing net and a rope in your pack.");
            return;
        }
        if target.method == Method::Deadfall {
            if pack_count(p, 946) == 0 || pack_count(p, 1511) == 0 {
                self.message(name, "A deadfall needs a knife and logs.");
                return;
            }
            remove_items(p, 1511, 1);
        }
        for &item in tool {
            remove_items(p, item, 1);
        }
        p.cancel_route();
        p.skill_action = None;
        p.combat_target = None;
        let trap = Trap {
            pos,
            base,
            target,
            phase: Phase::Armed,
            due: self.tick_count + HUNT_TICKS,
        };
        p.hunt.traps.push(trap);
        self.set_trap_object(trap);
        self.play_sequence(
            name,
            if target.method == Method::Net {
                5215
            } else {
                5208
            },
        );
        self.send_item_panels(name);
        self.message(
            name,
            &format!(
                "Trap set for {}. Check it when it closes.",
                npc_def(target.id).name
            ),
        );
    }

    fn set_trap_object(&mut self, t: Trap) {
        let object = t.object();
        if let Some(old) = self.objects.iter_mut().find(|o| o.position == t.pos) {
            *old = object;
        } else {
            self.objects.push(object);
        }
        self.broadcast(&packets::encode_object_update(&object.view()));
    }

    fn restore_site(&mut self, t: Trap) {
        if let Some(id) = t.base {
            if let Some(o) = self.objects.iter_mut().find(|o| o.position == t.pos) {
                o.obj_id = id;
                let frame = packets::encode_object_update(&o.view());
                self.broadcast(&frame);
            }
        } else {
            self.objects
                .retain(|o| o.position != t.pos || o.obj_id != t.object().obj_id);
            // A full list removes dynamic scenery on older native clients too.
            self.broadcast(&self.object_list_frame());
        }
    }

    pub(super) fn hunter_logout(&mut self, name: &str) {
        if let Some(p) = self.players.get_mut(name) {
            for t in std::mem::take(&mut p.hunt.traps) {
                self.restore_site(t);
            }
        }
    }

    pub(super) fn hunter_scenery(&mut self, name: &str, obj: u16, pos: Position) -> bool {
        if hunter::trap_label(obj).is_none() {
            return false;
        }
        let Some(p) = self.players.get(name) else {
            return false;
        };
        if pos.plane != p.position.plane || chebyshev(&pos, &p.position) > 2 {
            self.message(name, "Get closer to do that.");
            return true;
        }
        match obj {
            PURO_ENTER => self.teleport_player_plane(
                name,
                2591,
                4320,
                0,
                "You step into Puro-Puro. Visit Elnock for impling jars.",
            ),
            PURO_EXIT => {
                self.teleport_player_plane(name, 3160, 3297, 0, "You step out of the wheat.")
            }
            _ => {
                if let Some(&(_, _, id)) =
                    SITES.iter().find(|&&(o, site, _)| site == pos && o == obj)
                {
                    self.place(name, pos, Some(obj), prey(id).expect("hunter site species"));
                } else if let Some(i) = p.hunt.traps.iter().position(|t| t.pos == pos) {
                    self.check_trap(name, i);
                } else {
                    self.message(name, "That trap belongs to another hunter.");
                }
            }
        }
        true
    }

    fn check_trap(&mut self, name: &str, i: usize) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        let t = p.hunt.traps[i];
        let mut rewards: Vec<_> = t.target.method.tools().iter().map(|&id| (id, 1)).collect();
        if t.phase == Phase::Caught {
            match t.target.method {
                Method::Snare => rewards.extend([(9978, 1), (526, 1), (t.target.product, 8)]),
                Method::Deadfall => rewards.extend([(t.target.product, 1), (526, 1)]),
                _ => rewards.push((t.target.product, 1)),
            }
        }
        if !give(p, &rewards) {
            self.message(name, "Make room in your pack before checking the trap.");
            return;
        }
        p.hunt.traps.swap_remove(i);
        self.restore_site(t);
        self.send_item_panels(name);
        self.play_sequence(name, 5207);
        if t.phase == Phase::Caught {
            self.award_xp(name, HUNTER, t.target.xp);
            self.message(
                name,
                &format!("You caught a {}.", npc_def(t.target.id).name),
            );
        } else {
            self.message(name, "You dismantle the empty trap.");
        }
    }

    pub(super) fn tick_hunter(&mut self) {
        self.hunt_rolls(|| rand::thread_rng().gen_range(0..100));
    }
    fn hunt_rolls(&mut self, mut roll: impl FnMut() -> u8) {
        let mut changes = Vec::new();
        let mut expired = Vec::new();
        let mut caught = Vec::new();
        let tick = self.tick_count;
        for (name, p) in &mut self.players {
            if !falconry(p.position) {
                p.hunt.falcon = false;
            }
            let level = p.skills.levels()[HUNTER];
            p.hunt.traps.retain_mut(|t| {
                if t.due > tick {
                    return true;
                }
                if t.phase != Phase::Armed {
                    expired.push(*t);
                    return false;
                }
                let victim = self.npcs.iter_mut().find(|n| {
                    n.npc_id == t.target.id
                        && n.alive()
                        && n.position.plane == t.pos.plane
                        && chebyshev(&n.position, &t.pos) <= REACH
                });
                t.phase = if let Some(n) =
                    victim.filter(|_| level >= t.target.level && roll() < chance(level, t.target))
                {
                    n.respawn_at = Some(tick + RESPAWN_TICKS);
                    caught.push(n.index);
                    Phase::Caught
                } else {
                    Phase::Collapsed
                };
                t.due = tick + ABANDON_TICKS;
                changes.push((name.clone(), *t));
                true
            });
        }
        for index in caught {
            self.broadcast(&packets::encode_npc_remove(index));
        }
        for (name, t) in changes {
            self.set_trap_object(t);
            self.message(
                &name,
                if t.phase == Phase::Caught {
                    "Your trap caught something. Check it to collect the catch."
                } else {
                    "Your trap collapsed. You can recover your equipment."
                },
            );
        }
        for t in expired {
            self.restore_site(t);
            for &item in t.target.method.tools() {
                self.spawn_ground_item(item, 1, t.pos);
            }
        }
    }
}

impl WorldState {
    pub(super) fn hunter_npc(&mut self, name: &str, index: u16, id: u16) -> bool {
        if !handler(id) {
            return false;
        }
        let Some(p) = self.players.get_mut(name) else {
            return false;
        };
        match id {
            MATTHIAS => {
                if p.hunt.falcon {
                    p.hunt.falcon = false;
                    self.message(name, "You return the falcon to Matthias.");
                } else if p.skills.levels()[HUNTER] < 43 || pack_count(p, 995) < 500 {
                    self.message(
                        name,
                        "Matthias rents a falcon for 500 coins at Hunter level 43.",
                    );
                } else {
                    remove_items(p, 995, 500);
                    p.hunt.falcon = true;
                    self.message(name,"You hire a falcon. Click a kebbit in the enclosure to send it after your prey.");
                    self.send_item_panels(name);
                }
            }
            ELNOCK => {
                if pack_count(p, 995) < 1 {
                    self.message(name, "An impling jar costs one coin.");
                } else if !p.add_item(11260, 1) {
                    self.message(name, "You need a free pack slot.");
                } else {
                    remove_items(p, 995, 1);
                    self.message(name,"Elnock sells you an impling jar for one coin. Use a butterfly net to fill it.");
                    self.send_item_panels(name);
                }
            }
            _ => {
                let target = prey(id).expect("huntable NPC");
                if hunter::catchable(id) {
                    self.direct_catch(name, index, target, rand::thread_rng().gen_range(0..100));
                } else {
                    let text = match target.method {
                        Method::Snare => "Lay a bird snare nearby.",
                        Method::Box => "Lay a box trap nearby.",
                        Method::Deadfall => "Use logs and a knife at a nearby boulder.",
                        Method::Net => {
                            "Set a trap on a young tree with a rope and small fishing net."
                        }
                        _ => "Set the nearby marasamaw plant.",
                    };
                    self.message(name, &format!("Hunter level {}. {text}", target.level));
                }
            }
        }
        true
    }

    fn direct_catch(&mut self, name: &str, index: u16, target: Prey, roll: u8) {
        let Some(p) = self.players.get_mut(name) else {
            return;
        };
        let Some(n) = self
            .npcs
            .iter_mut()
            .find(|n| n.index == index && n.npc_id == target.id && n.alive())
        else {
            return;
        };
        if n.position.plane != p.position.plane
            || chebyshev(&n.position, &p.position) > 3
            || p.hunt.cooldown > self.tick_count
        {
            return;
        }
        let level = p.skills.levels()[HUNTER];
        if level < target.level {
            self.message(
                name,
                &format!("You need Hunter level {} to catch it.", target.level),
            );
            return;
        }
        let jar = match target.method {
            Method::Falcon => {
                if !p.hunt.falcon || !falconry(p.position) {
                    self.message(
                        name,
                        "Hire a falcon from Matthias inside the enclosure first.",
                    );
                    return;
                }
                None
            }
            Method::Butterfly | Method::Impling => {
                let jar = if target.method == Method::Butterfly {
                    10012
                } else {
                    11260
                };
                if p.count_item(10010) == 0 && p.count_item(11259) == 0 {
                    self.message(name, "Bring a butterfly net to catch it.");
                    return;
                }
                let Some(slot) = p.inventory.iter().position(|s| s.id == jar && s.amount > 0)
                else {
                    self.message(
                        name,
                        if jar == 10012 {
                            "You need an empty butterfly jar."
                        } else {
                            "You need an empty impling jar."
                        },
                    );
                    return;
                };
                Some(slot)
            }
            _ => return,
        };
        p.hunt.cooldown = self.tick_count + 3;
        if roll >= chance(level, target) {
            self.message(name, "The creature escapes your grasp.");
            return;
        }
        if let Some(slot) = jar {
            if !change_jar(p, slot, target.product) {
                self.message(name, "Make room for the filled jar first.");
                return;
            }
        } else if !give(p, &[(target.product, 1), (526, 1)]) {
            self.message(name, "You need two free slots for the fur and bones.");
            return;
        }
        n.respawn_at = Some(self.tick_count + RESPAWN_TICKS);
        self.play_sequence(
            name,
            if target.method == Method::Falcon {
                1560
            } else {
                6605
            },
        );
        self.broadcast(&packets::encode_npc_remove(index));
        self.award_xp(name, HUNTER, target.xp);
        self.send_item_panels(name);
        self.message(name, &format!("You catch a {}.", npc_def(target.id).name));
    }

    pub(super) fn release_jar(&mut self, name: &str, slot: u8) -> bool {
        let Some(p) = self.players.get_mut(name) else {
            return false;
        };
        let Some(empty) = p
            .inventory
            .get(slot as usize)
            .and_then(|s| hunter::filled_jar(s.id))
        else {
            return false;
        };
        if !change_jar(p, slot as usize, empty) {
            self.message(name, "Make room for the empty jar first.");
            return true;
        }
        self.send_item_panels(name);
        self.message(name, "You release the creature and keep the jar.");
        true
    }
}
