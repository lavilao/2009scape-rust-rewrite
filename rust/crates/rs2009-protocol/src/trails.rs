//! Identifiers shared by the native inventory, emote tab and server (#102).
pub const OPCODE_EMOTE: u8 = 128;

pub fn emote(sequence: u16) -> Vec<u8> {
    let [hi, lo] = sequence.to_be_bytes();
    vec![OPCODE_EMOTE, hi, lo]
}

pub fn decode_emote(payload: &[u8]) -> Result<u16, &'static str> {
    Ok(u16::from_be_bytes(
        payload.try_into().map_err(|_| "emote length")?,
    ))
}

pub const EASY: u16 = 2679;
pub const MEDIUM: u16 = 3616;
pub const HARD: u16 = 2835;
pub const EASY_CASKET: u16 = 2714;
pub const MEDIUM_CASKET: u16 = 2717;
pub const HARD_CASKET: u16 = 2720;
pub const SPADE: u16 = 952;
pub const PUZZLE: u16 = 2795;
pub const URI: u16 = 5141;
pub const WIZARD: u16 = 1264;
pub const ZAMORAK_WIZARD: u16 = 1007;
pub const CHICKEN: u16 = 2465;
pub const GENIE: u16 = 409;
pub const OLD_MAN: u16 = 410;
pub const DWARF: u16 = 956;
pub const LADY: u16 = 3117;
pub const SANDWICHES: [u16; 3] = [6961, 6962, 6965];

pub fn npc_label(id: u16) -> Option<&'static str> {
    Some(match id {
        962 => "Jaraah",
        URI => "Uri",
        WIZARD => "Saradomin wizard",
        ZAMORAK_WIZARD => "Zamorak wizard",
        CHICKEN => "Evil Chicken",
        GENIE => "Genie",
        OLD_MAN => "Mysterious Old Man",
        DWARF => "Drunken Dwarf",
        LADY => "Sandwich lady",
        _ => return None,
    })
}

pub fn casket(id: u16) -> bool {
    matches!(id, EASY_CASKET | MEDIUM_CASKET | HARD_CASKET)
}

pub fn scroll(id: u16) -> bool {
    matches!(id, EASY | 2745 | MEDIUM | 2687 | 2813 | HARD | 3530)
}

pub fn action(id: u16) -> Option<&'static str> {
    Some(match id {
        SPADE => "Dig",
        PUZZLE => "Solve",
        _ if scroll(id) => "Read",
        _ if casket(id) => "Open",
        _ => return None,
    })
}

pub fn item_label(id: u16) -> Option<&'static str> {
    Some(match id {
        SPADE => "Spade",
        EASY | 2745 => "Clue scroll (easy)",
        MEDIUM | 2687 | 2813 => "Clue scroll (medium)",
        HARD | 3530 => "Clue scroll (hard)",
        PUZZLE => "Puzzle box",
        EASY_CASKET => "Casket (easy)",
        MEDIUM_CASKET => "Casket (medium)",
        HARD_CASKET => "Casket (hard)",
        6961 => "Baguette",
        6962 => "Triangle sandwich",
        6965 => "Square sandwich",
        1133 => "Studded body",
        1075 => "Bronze platelegs",
        1379 => "Staff",
        1757 => "Brown apron",
        1059 => "Leather gloves",
        1061 => "Leather boots",
        2528 => "Lamp",
        1917 => "Beer",
        1971 => "Kebab",
        2631 => "Highwayman mask",
        2633 => "Blue beret",
        2645 => "Red headband",
        2639 => "Tan cavalier",
        2579 => "Wizard boots",
        2577 => "Ranger boots",
        2581 => "Robin hood hat",
        2661 => "Saradomin platebody",
        2653 => "Zamorak platebody",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anagram_actor_is_named_in_both_native_client_and_server() {
        assert_eq!(npc_label(962), Some("Jaraah"));
    }

    #[test]
    fn emote_sequence_is_exactly_two_bytes() {
        assert_eq!(emote(863), [128, 3, 95]);
        assert_eq!(decode_emote(&[3, 95]), Ok(863));
        assert!(decode_emote(&[95]).is_err());
        assert!(decode_emote(&[0, 3, 95]).is_err());
    }
}
