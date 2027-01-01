//! Ordinary supplies and source item recipes; no quest-stage supply dispenser.
use super::*;

// Each entry summarizes one source PageSet (ten spreads, nineteen paper pages).
// Reaching the final spread and choosing Finish certifies the saved read flag.
const NOTES: [&str; 10] = [
    "Septober 19: Sand has uncovered an impressive ruined city. Pottery fragments cover the ruins; Varmen's party establishes a camp to investigate.",
    "Septober 20: An excavated clay statue begins to walk. Its damaged head prevents conversation. Large kilns show the city once manufactured golems.",
    "The central temple bears symbols of Saradomin, Zamorak and Armadyl, plus an unfamiliar symbol. Varmen asks Elissa for books about golems and religious symbols.",
    "Septober 21-22: Great force destroyed the buildings. Stairs lead into a preserved lower temple with four statuettes around a large door.",
    "Varmen removes one statuette, but cannot open the door. Septober 23: Elissa sends books and news that the museum cannot finance both this expedition and the new excavation near Varrock.",
    "The unknown symbol belongs to Thammaron, Zamorak's lieutenant in the Third Age. The city is Uzer, a sophisticated human settlement protected by Saradomin.",
    "Thammaron opened a portal into Uzer, bypassing its defences. The city's army drove him back with Saradomin's help; surviving records end there. The temple door could seal such a portal.",
    "Varmen suspects the golem army was created to fight Thammaron after Uzer's warriors fell. The city was still destroyed. Knowledge of golem construction has since been lost.",
    "Golems follow instructions literally, without imagination, and suffer while a task remains unfinished. Some obey speech, but magical written instructions go inside the skull.",
    "Write magical instructions on papyrus with natural ink and a phoenix tail feather as the pen. These lasting instructions override spoken orders.",
];

pub(super) fn pickaxe(p: &Player) -> bool {
    [
        (1265, 1),
        (1267, 1),
        (1269, 6),
        (1273, 21),
        (1271, 31),
        (1275, 41),
        (15259, 61),
        (13661, 41),
    ]
    .into_iter()
    .any(|(id, level)| {
        p.inventory_count(id) > 0 && p.skills.levels()[packets::skill_id::MINING] >= level
    })
}

impl WorldState {
    pub(in crate::world) fn golem_read(&mut self, user: &str, slot: u8) -> bool {
        let Some(p) = self.players.get(user) else {
            return false;
        };
        let Some(item) = p.inventory.get(slot as usize).filter(|s| s.amount > 0) else {
            return false;
        };
        let id = item.id;
        if !matches!(id, 4615 | 4616) {
            return false;
        }
        if p.current_hp <= 0 || p.tutorial_step.is_some() || p.golem_trial.pending.is_some() {
            return true;
        }
        if id == 4616 {
            self.golem_notes_page(user, 200);
        } else {
            self.golem_cleanup(user);
            self.close_dialogue(user);
            self.players.get_mut(user).unwrap().golem.letter_read = true;
            self.send_quest_list(user);
            self.message(user,"Elissa's letter to Varmen mentions the excavation east of Varrock. The museum can no longer finance his expedition to Uzer. She sends the books he requested and wishes him a safe return.");
        }
        true
    }

    pub(super) fn golem_notes_page(&mut self, user: &str, node: u8) {
        if !(200..=209).contains(&node) {
            return;
        }
        let p = &self.players[user];
        if p.inventory_count(4616) == 0 || p.current_hp <= 0 || p.tutorial_step.is_some() {
            return;
        }
        let page = usize::from(node - 200);
        let name = format!("The Ruins of Uzer ({}/10)", page + 1);
        self.golem_menu(
            user,
            u16::MAX,
            node,
            &name,
            NOTES[page],
            &[
                if page == 9 {
                    "Finish reading."
                } else {
                    "Next page."
                },
                "Close the book.",
            ],
        );
    }

    /// Dispatch after validating two distinct backpack slots, before generic
    /// Herblore/fletching recipes. Tools and reusable ink/quill must be carried.
    pub(in crate::world) fn golem_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        let pair = if a < b { (a, b) } else { (b, a) };
        let (take, give): (&[(u16, u32)], &[(u16, u32)]) = match pair {
            (434, 1921) => (&[(434, 1), (1921, 1)], &[(1761, 1), (1923, 1)]),
            (434, 1929) => (&[(434, 1), (1929, 1)], &[(1761, 1), (1925, 1)]),
            (434, 1937) => (&[(434, 1), (1937, 1)], &[(1761, 1), (1935, 1)]),
            (233, 4620) => (&[(4620, 1), (229, 1)], &[(4622, 1)]),
            (4621, 4622) => (&[(4621, 1)], &[(4623, 1)]),
            (970, 4623) => (&[(970, 1)], &[(4624, 1)]),
            _ => return false,
        };
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if p.tutorial_step.is_some() {
            return false;
        }
        if p.current_hp <= 0 || p.golem_trial.pending.is_some() {
            return true;
        }
        if p.inventory_count(a) == 0 || p.inventory_count(b) == 0 {
            return true;
        }
        if pair == (970, 4623) && !p.golem.notes_read {
            self.message(
                user,
                "You don't know what to write. Finish reading Varmen's notes first.",
            );
            return true;
        }
        self.golem_cleanup(user);
        self.close_dialogue(user);
        if self.golem_exchange(user, take, give) {
            self.message(
                user,
                match pair {
                    (233, 4620) => "You crush the mushroom and pour its juice into a vial.",
                    (4621, 4622) => "You dip the phoenix feather into the ink to make a quill pen.",
                    (970, 4623) => "You write on the papyrus: YOUR TASK IS DONE.",
                    _ => "You mix the clay and water into soft, workable clay.",
                },
            );
        }
        true
    }
}
