//! Treasure Trails and skilling encounters (#102). A step is an inventory item,
//! so bank, death, trade and logout use the same path as other items.
mod encounters;
mod puzzle;
#[cfg(test)]
mod tests;
use super::{
    chebyshev, p, pack_count, stack_decrement, LiveNpc, NpcDef, Player, Position, WorldState,
    ITEM_COINS,
};
pub(super) use encounters::{actor_def, skill_tick};
use rand::{seq::SliceRandom, Rng};
use rs2009_protocol::{
    packets::{self, DialogueView},
    trails::*,
};

pub(super) const DIALOGUE: u8 = 251;
const VISIT: u8 = 1;
const SLIDE: u8 = 2;
const SPACE: &str = "Make room in your pack first.";

pub(super) fn drop_for(id: u16, roll: u8) -> Option<u16> {
    match id {
        1..=4 | 100..=102 | 1769..=1776 | 3264..=3267 if roll < 2 => Some(EASY),
        9 | 32 | 117 | 3228..=3230 | 4689..=4693 if roll < 3 => Some(MEDIUM),
        49 | 82..=84 | 1615 | 1618 | 1619 | 4694..=4697 if roll < 4 => Some(HARD),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Task {
    Talk(u16),
    Dig(Position),
    Emote(u16, Position, u16),
    Slide,
    Guarded(Position),
}

// Original riddles for this world's curated NPC and scenery placements.
fn step(id: u16) -> Option<(&'static str, Task, u16)> {
    use Task::*;
    Some(match id {
        EASY => (
            "Speak to this anagram in Lumbridge: ORE MO.",
            Talk(639),
            2678,
        ),
        2678 => (
            "Dig at the entrance to Lumbridge castle's courtyard.",
            Dig(p(3222, 3218)),
            EASY_CASKET,
        ),
        MEDIUM => (
            "Wave at Lumbridge castle's gate with a bronze axe.",
            Emote(863, p(3222, 3218), 1351),
            2803,
        ),
        2803 => ("Find this anagram in the castle: KO OC.", Talk(278), 2805),
        2805 => (
            "Dig at 01 deg 30 min N, 24 deg 30 min E (3224, 3209).",
            Dig(p(3224, 3209)),
            MEDIUM_CASKET,
        ),
        HARD => (
            "Speak to this anagram: RED F THE FARMER.",
            Talk(758),
            PUZZLE,
        ),
        PUZZLE => (
            "Slide the tiles into order, leaving the last blank.",
            Slide,
            2723,
        ),
        2723 => (
            "Bow by the castle kitchen with a bronze pickaxe.",
            Emote(858, p(3209, 3217), 1265),
            2725,
        ),
        2725 => (
            "Dig at 02 deg 00 min N, 25 deg 30 min E (3256, 3225).",
            Guarded(p(3256, 3225)),
            HARD_CASKET,
        ),
        _ => return None,
    })
}

fn active(p: &Player) -> Option<(u16, Task)> {
    let id = p.trails.read?;
    (pack_count(p, id) > 0).then_some((id, step(id)?.1))
}

fn near(a: Position, b: Position) -> bool {
    a.plane == b.plane && chebyshev(&a, &b) <= 3
}

// Roll back the entire exchange if even one item fails, including stack overflow.
fn exchange(p: &mut Player, slot: Option<u8>, rewards: &[(u16, u32)]) -> bool {
    let old = p.inventory.clone();
    if let Some(slot) = slot {
        stack_decrement(p, slot);
    }
    for &(id, n) in rewards {
        if pack_count(p, id).checked_add(n).is_none() || !p.add_item(id, n) {
            p.inventory = old;
            return false;
        }
    }
    true
}

impl WorldState {
    fn trail_menu(&mut self, name: &str, view: DialogueView, page: u8) {
        let p = self.players.get_mut(name).unwrap();
        p.pending_fletch = None;
        p.pending_lamp = None;
        p.pending_jewellery = None;
        p.pending_book = None;
        p.pending_jossik = false;
        p.dialogue = (!view.options.is_empty()).then_some((view.npc_index, DIALOGUE, page));
        self.send_to(name, &packets::encode_dialogue(&view));
    }

    pub(super) fn trail_item(&mut self, name: &str, slot: u8) -> bool {
        let Some(p) = self.players.get_mut(name) else {
            return false;
        };
        let Some(id) = p
            .inventory
            .get(slot as usize)
            .filter(|s| s.amount > 0)
            .map(|s| s.id)
        else {
            return false;
        };
        if p.tutorial_step.is_some() {
            return false;
        }
        if let Some((hint, task, _)) = step(id) {
            p.trails.read = Some(id);
            if matches!(task, Task::Slide) {
                self.show_puzzle(name);
            } else {
                self.trail_menu(name, DialogueView::npc(0, item_label(id).unwrap(), hint), 0);
                self.message(name, hint);
            }
        } else if id == SPADE {
            let position = p.position;
            let task = active(p);
            self.play_sequence(name, 830);
            match task {
                Some((id, Task::Dig(at))) if near(position, at) => self.advance(name, id),
                Some((id, Task::Guarded(at))) if near(position, at) => {
                    if self.players[name].trails.wizard_defeated {
                        self.advance(name, id);
                    } else {
                        self.start_encounter(name, WIZARD);
                    }
                }
                _ => self.message(name, "You dig in the ground, but find nothing."),
            }
        } else if casket(id) {
            let (value, loot) = match id {
                EASY_CASKET => (250, [2631, 2633, 2645]),
                MEDIUM_CASKET => (750, [2639, 2579, 2577]),
                _ => (2000, [2581, 2661, 2653]),
            };
            let mut rng = rand::thread_rng();
            let prize = *loot.choose(&mut rng).unwrap();
            let coins = rng.gen_range(value..=value * 2);
            if !exchange(p, Some(slot), &[(ITEM_COINS, coins), (prize, 1)]) {
                self.message(name, SPACE);
            } else {
                self.message(
                    name,
                    &format!(
                        "Treasure! You find {coins} coins and {}.",
                        item_label(prize).unwrap()
                    ),
                );
                self.send_item_panels(name);
            }
        } else {
            return false;
        }
        true
    }

    fn advance(&mut self, name: &str, id: u16) {
        let p = self.players.get_mut(name).unwrap();
        let Some(slot) = p.inventory.iter().position(|s| s.id == id && s.amount > 0) else {
            return;
        };
        let Some((_, task, next)) = step(id) else {
            return;
        };
        if p.trails.read != Some(id) {
            return;
        }
        if !exchange(p, Some(slot as u8), &[(next, 1)]) {
            self.message(name, SPACE);
            return;
        }
        p.trails.read = None;
        if matches!(task, Task::Slide) {
            p.trails.puzzle = None;
        }
        if matches!(task, Task::Guarded(_)) {
            p.trails.wizard_defeated = false;
        }
        if matches!(task, Task::Emote(..)) {
            self.remove_encounter(name);
        }
        if let Some(i) = [EASY_CASKET, MEDIUM_CASKET, HARD_CASKET]
            .iter()
            .position(|&x| x == next)
        {
            let count = &mut self.players.get_mut(name).unwrap().trails.completed[i];
            *count = count.saturating_add(1);
            self.message(name, "Trail complete! Open your reward casket.");
        } else if next == PUZZLE {
            self.message(
                name,
                "Solve the puzzle box in your pack to find your next clue.",
            );
        } else {
            self.message(
                name,
                "You find another clue. Read it to continue the trail.",
            );
        }
        self.send_item_panels(name);
    }

    pub(crate) fn trail_emote(&mut self, name: &str, sequence: u16) {
        let Some(p) = self.players.get(name) else {
            return;
        };
        if p.tutorial_step.is_some() {
            return;
        }
        if let Some((_, Task::Emote(seq, at, tool))) = active(p) {
            if seq == sequence && near(p.position, at) {
                if p.equipment.iter().any(|s| s.id == tool && s.amount > 0) {
                    self.start_encounter(name, URI);
                } else {
                    self.message(name, "Equip the item named on the clue first.");
                }
                return;
            }
        }
        self.cape_perk(name, sequence);
    }

    pub(super) fn trail_talk(&mut self, name: &str, index: u16, npc: u16) -> bool {
        let p = &self.players[name];
        if let Some((id, Task::Talk(target))) = active(p) {
            if npc == target {
                self.advance(name, id);
                return true;
            }
        }
        if actor_def(npc).is_none() {
            return false;
        }
        if p.encounter_index != Some(index) {
            self.message(name, "That visitor is looking for someone else.");
        } else {
            self.visitor_menu(name, index);
        }
        true
    }

    pub(super) fn trail_choice(&mut self, name: &str, index: u16, page: u8, choice: u8) {
        self.players.get_mut(name).unwrap().dialogue = None;
        match page {
            SLIDE => self.slide(name, choice),
            VISIT => self.visitor_choice(name, index, choice),
            _ => (),
        }
        if self.players[name].dialogue.is_none() {
            self.close_dialogue(name);
        }
    }
}
