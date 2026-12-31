//! The original reward unlock: two bars per pair, source Bars/BarType/SmithingPulse.
use super::*;
const CLAWS: [(u16, u16, u8, f64, &str); 6] = [
    (2349, 3095, 13, 25.0, "Bronze claws"),
    (2351, 3096, 28, 50.0, "Iron claws"),
    (2353, 3097, 43, 75.0, "Steel claws"),
    (2359, 3099, 63, 100.0, "Mithril claws"),
    (2361, 3100, 83, 125.0, "Adamant claws"),
    (2363, 3101, 98, 150.0, "Rune claws"),
];
impl WorldState {
    pub(in crate::world) fn plateau_smith_menu(&mut self, user: &str, pos: Position) -> bool {
        let p = &self.players[user];
        if p.stage(d::ID) != STAGE_COMPLETE || p.tutorial_step.is_some() {
            return false;
        }
        let Some(index) = self
            .objects
            .iter()
            .position(|o| o.obj_id == crate::world::OBJECT_ANVIL && o.position == pos && o.ready())
        else {
            return false;
        };
        let mut options: Vec<String> = CLAWS
            .iter()
            .map(|c| format!("{} (level {}, 2 bars)", c.4, c.2))
            .collect();
        options.push("Bronze dagger".into());
        options.push("Cancel".into());
        self.plateau_menu(
            user,
            index as u16,
            220,
            "Anvil",
            "Your Imperial Guard training lets you smith claws. A hammer is required.",
            options,
        );
        true
    }
    pub(super) fn plateau_smith_reply(&mut self, user: &str, index: u16, choice: u8) {
        let Some(obj) = self.objects.get(index as usize) else {
            return;
        };
        let p = &self.players[user];
        if p.stage(d::ID) != STAGE_COMPLETE
            || p.tutorial_step.is_some()
            || !obj.ready()
            || obj.obj_id != crate::world::OBJECT_ANVIL
            || p.position.plane != obj.position.plane
            || chebyshev(&p.position, &obj.position) > 1
        {
            return;
        }
        if choice == 6 {
            let p = self.players.get_mut(user).unwrap();
            let before = p.count_item(2349);
            let message = crate::world::smith_backpack(p);
            let made = p.count_item(2349) < before;
            if let Some(message) = message {
                self.message(user, &message);
            }
            if made {
                self.award_xp(user, packets::skill_id::SMITHING, 12.5);
                self.send_item_panels(user);
            }
            return;
        }
        let Some(&(bar, claws, level, xp, _)) = CLAWS.get(choice as usize) else {
            return;
        };
        if p.skills.levels()[packets::skill_id::SMITHING] < level {
            self.message(user, &format!("You need Smithing level {level}."));
            return;
        }
        if p.count_item(2347) == 0 {
            self.message(user, "You need a hammer.");
            return;
        }
        if self.plateau_exchange(user, &[(bar, 2)], &[(claws, 1)]) {
            self.award_xp(user, packets::skill_id::SMITHING, xp);
        }
    }
}
