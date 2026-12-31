//! Curated routes using original clue IDs, text, equipment and destinations.
//! See docs/treasure-trails.md for references and the native map/puzzle UI.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Area(u16, u16, u16, u16);
impl Area {
    pub(super) fn contains(self, at: Position) -> bool {
        at.plane == 0 && (self.0..=self.2).contains(&at.x) && (self.1..=self.3).contains(&at.y)
    }
}

#[derive(Clone, Copy)]
pub(super) enum Task {
    Talk(u16),
    Dig(Position),
    Emote(u16, Area, &'static [u16], Option<u16>),
    Slide,
    Guarded(Position),
}

pub(super) fn step(id: u16) -> Option<(&'static str, Task, u16)> {
    use Task::*;
    Some(match id {
        EASY => (
            "Blow a raspberry at the monkey cage in Ardougne Zoo. Equip a studded leather body, bronze platelegs and a normal staff with no orb.",
            Emote(2110, Area(2597, 3274, 2609, 3284), &[1133, 1075, 1379], None),
            2745,
        ),
        // The original clue is a picture. This is its accessible text description.
        2745 => (
            "Map clue. The cross marks the ground on the Wizards' Tower island, south of the tower.",
            Dig(p(3110, 3152)),
            EASY_CASKET,
        ),
        MEDIUM => (
            "This anagram reveals who to speak to next: AHA JAR",
            Talk(962),
            2687,
        ),
        2687 => (
            "Cheer in the Edgeville general store. Dance before you talk to me. Equip a brown apron, leather boots and leather gloves.",
            Emote(862, Area(3076, 3507, 3084, 3513), &[1757, 1061, 1059], Some(866)),
            2813,
        ),
        2813 => (
            "00 degrees 20 minutes south, 23 degrees 15 minutes east",
            Dig(p(3184, 3150)),
            MEDIUM_CASKET,
        ),
        HARD => (
            "03 degrees 45 minutes south, 22 degrees 45 minutes east",
            Guarded(p(3168, 3041)),
            PUZZLE,
        ),
        PUZZLE => (
            "Slide the tiles into order, leaving the last blank.",
            Slide,
            3530,
        ),
        3530 => (
            "12 degrees 48 minutes north, 20 degrees 20 minutes east",
            Guarded(p(3091, 3571)),
            HARD_CASKET,
        ),
        _ => return None,
    })
}
