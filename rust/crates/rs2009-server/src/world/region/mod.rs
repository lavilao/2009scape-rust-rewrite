//! Native town facilities and Wilderness travel limits. Actual gathering,
//! smelting, cooking and transactions use the normal world handlers.
use super::{Position, WorldState, OBJECT_ANVIL, OBJECT_FURNACE, OBJECT_RANGE};
use crate::skilling;
mod guild;
const ALTAR: u16 = 409;
#[derive(Clone, Copy)]
enum Service {
    Furnace,
    Anvil,
    Range,
    Altar,
    Copper,
    Tin,
    Iron,
    Fish,
    Tree,
    Oak,
}
impl Service {
    fn details(self) -> (u16, &'static str) {
        match self {
            Self::Furnace => (OBJECT_FURNACE, "Furnace"),
            Self::Anvil => (OBJECT_ANVIL, "Anvil"),
            Self::Range => (OBJECT_RANGE, "Range"),
            Self::Altar => (ALTAR, "Altar"),
            Self::Copper => (skilling::OBJECT_COPPER_ROCK, "Copper"),
            Self::Tin => (skilling::OBJECT_TIN_ROCK, "Tin"),
            Self::Iron => (skilling::OBJECT_IRON_ROCK, "Iron"),
            Self::Fish => (skilling::OBJECT_FISHING_SPOT, "Fishing"),
            Self::Tree => (skilling::OBJECT_TREE, "Tree"),
            Self::Oak => (skilling::OBJECT_OAK, "Oak"),
        }
    }
}
struct Town {
    name: &'static str,
    merchant: (u16, u16, u16),
    services: &'static [(Service, u16, u16)],
}
#[path = "asgarnia/handlers.rs"]
mod asgarnia;
#[path = "desert/handlers.rs"]
mod desert;
#[path = "fremennik/handlers.rs"]
mod fremennik;
#[path = "kandarin/handlers.rs"]
mod kandarin;
#[path = "karamja/handlers.rs"]
mod karamja;
#[path = "misc/handlers.rs"]
mod misc;
#[path = "misthalin/handlers.rs"]
mod misthalin;
#[path = "morytania/handlers.rs"]
mod morytania;
#[path = "tirannwn/handlers.rs"]
mod tirannwn;
#[path = "wilderness/handlers.rs"]
mod wilderness;
const SITES: &[&[Town]] = &[
    misthalin::TOWNS,
    asgarnia::TOWNS,
    desert::TOWNS,
    kandarin::TOWNS,
    fremennik::TOWNS,
    karamja::TOWNS,
    morytania::TOWNS,
    tirannwn::TOWNS,
    misc::TOWNS,
    wilderness::TOWNS,
];

fn towns() -> impl Iterator<Item = &'static Town> {
    SITES.iter().flat_map(|group| group.iter())
}
pub(super) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    towns()
        .flat_map(|town| {
            town.services
                .iter()
                .map(|&(kind, x, y)| (kind.details().0, Position { x, y, plane: 0 }))
        })
        .chain(guild::scenery())
}
pub(super) fn level(p: Position) -> u16 {
    if !(2944..=3391).contains(&p.x) {
        return 0;
    }
    match p.y {
        3520..=3967 => (p.y - 3520) / 8 + 1,
        9920..=10367 => (p.y - 9920) / 8 + 1,
        _ => 0,
    }
}
pub(super) fn jewellery_limit(name: &str) -> u16 {
    match name {
        "Amulet of glory" | "Amulet of glory (t)" | "Combat bracelet" | "Skills necklace" => 30,
        _ => 20,
    }
}
impl WorldState {
    pub(super) fn town_guide(&self, user: &str) {
        let Some(player) = self.players.get(user) else {
            return;
        };
        let pos = player.position;
        let wild = level(pos);
        if wild > 0 {
            self.message(user,&format!("Wilderness level {wild}. Teleport limits are 20 for spells and 30 for glory amulets."));
        }
        let Some(town) = towns().min_by_key(|town| {
            let (_, x, y) = town.merchant;
            pos.x.abs_diff(x).max(pos.y.abs_diff(y))
        }) else {
            return;
        };
        let (id, x, y) = town.merchant;
        let store = crate::shops::shop_of_npc(id)
            .map(|i| crate::shops::shops()[i].name.as_str())
            .unwrap_or("Shop");
        self.message(user, &format!("{} - {store} ({x}, {y})", town.name));
        for row in town.services.chunks(3) {
            let labels = row
                .iter()
                .map(|(kind, x, y)| format!("{} ({x}, {y})", kind.details().1))
                .collect::<Vec<_>>();
            self.message(user, &labels.join("  "));
        }
    }
    pub(super) fn town_service(&mut self, user: &str, id: u16, pos: Position) -> bool {
        if self.warriors_guild_door(user, id, pos) {
            return true;
        }
        if !scenery().any(|site| site == (id, pos)) {
            return false;
        }
        let Some(p) = self.players.get_mut(user) else {
            return true;
        };
        if p.tutorial_step.is_some() || super::chebyshev(&p.position, &pos) > 1 {
            self.message(user, "Stand next to the facility to use it.");
            return true;
        }
        if id == ALTAR {
            p.prayer_points = p
                .prayer_points
                .max(p.skills.levels()[super::skill_id::PRAYER]);
            self.play_sequence(user, 645);
            self.message(user, "You recharge your Prayer points.");
            return true;
        }
        false
    }
}
#[cfg(test)]
mod tests;
