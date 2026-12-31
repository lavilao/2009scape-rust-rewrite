//! Native competition boards and physical rewards. The dialogue packet carries
//! the private state for the current seat, including the stake review page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Game {
    Pest = 62700,
    Castle,
    Clan,
    Duel,
    Bounty,
    Fist,
    Assault,
}
use Game::*;

pub const BOARDS: [(Game, &str, u16, u16); 7] = [
    (Pest, "Pest Control", 3027, 3215),
    (Castle, "Castle Wars", 2440, 3090),
    (Clan, "Clan Wars", 3273, 3690),
    (Duel, "Duel Arena", 3366, 3267),
    (Bounty, "Bounty Hunter", 3178, 3684),
    (Fist, "Fist of Guthix", 3241, 3573),
    (Assault, "Barbarian Assault", 2520, 3571),
];
impl Game {
    pub fn board(self) -> (&'static str, u16, u16) {
        let (_, label, x, y) = BOARDS[self as usize - Pest as usize];
        (label, x, y)
    }
    pub fn from_id(id: u16) -> Option<Self> {
        BOARDS
            .get(usize::from(id.checked_sub(Pest as u16)?))
            .map(|b| b.0)
    }
}
pub const TICKET: u16 = 4067;
pub const TOKEN: u16 = 12852;
pub const VOID: [(u16, &str, u32); 6] = [
    (8839, "Void knight top", 250),
    (8840, "Void knight robe", 250),
    (8842, "Void knight gloves", 150),
    (11663, "Void mage helm", 200),
    (11664, "Void ranger helm", 200),
    (11665, "Void melee helm", 200),
];
pub fn item(id: u16) -> Option<&'static str> {
    match id {
        TICKET => Some("Castle wars ticket"),
        TOKEN => Some("Fist of guthix token"),
        _ => VOID.iter().find(|row| row.0 == id).map(|row| row.1),
    }
}
