//! Native activity sites and the matching labels for the inventory and scene.
//! Site IDs are local to the Rust world. Equipment IDs use item_configs.json.
pub const CRYPT: u16 = 62000;
pub const CHEST: u16 = 62006;
pub const ALTAR: u16 = 62007;
pub const CHALLENGE: u16 = 62008;
pub const SHOP: u16 = 62009;
pub const PORTAL: u16 = 62010;
pub const STATION: u16 = 62014;
pub const RETURN: u16 = 62018;
pub const KOLODION: u16 = 62022;
pub const BROTHERS: [u16; 6] = [2025, 2026, 2027, 2028, 2029, 2030];
pub fn npc(id: u16) -> Option<&'static str> {
    Some(match id {
        2025 => "Ahrim the Blighted",
        2026 => "Dharok the Wretched",
        2027 => "Guthan the Infested",
        2028 => "Karil the Tainted",
        2029 => "Torag the Corrupted",
        2030 => "Verac the Defiled",
        KOLODION => "Kolodion",
        _ => return None,
    })
}
// (display name, left-click verb, x, y). The order of the first six entries
// matches BROTHERS. Each set of four training sites uses the same room order.
pub const SITES: &[(&str, &str, u16, u16)] = &[
    ("Ahrim's crypt", "Open", 3566, 3289),
    ("Dharok's crypt", "Open", 3575, 3298),
    ("Guthan's crypt", "Open", 3577, 3282),
    ("Karil's crypt", "Open", 3565, 3276),
    ("Torag's crypt", "Open", 3553, 3282),
    ("Verac's crypt", "Open", 3557, 3298),
    ("Barrows chest", "Search", 3564, 3287),
    ("God statues", "Pray-at", 3104, 3930),
    ("Kolodion's circle", "Challenge", 3104, 3934),
    ("Rewards counter", "Trade", 3364, 3315),
    ("Telekinetic portal", "Enter", 3361, 3311),
    ("Alchemists' portal", "Enter", 3361, 3314),
    ("Graveyard portal", "Enter", 3367, 3311),
    ("Enchantment portal", "Enter", 3367, 3314),
    ("Maze guardian", "Pull", 3370, 9626),
    ("Alchemy cupboard", "Search", 3364, 9626),
    ("Bone pile", "Convert", 3364, 9644),
    ("Enchantment fountain", "Enchant", 3370, 9644),
    ("Exit portal", "Leave", 3370, 9628),
    ("Exit portal", "Leave", 3364, 9628),
    ("Exit portal", "Leave", 3364, 9646),
    ("Exit portal", "Leave", 3370, 9646),
];
pub fn site(id: u16) -> Option<&'static (&'static str, &'static str, u16, u16)> {
    SITES.get(usize::from(id.checked_sub(CRYPT)?))
}
// Six styles. Each row holds three armour pieces followed by its weapon.
pub const SETS: [[u16; 4]; 6] = [
    [4708, 4712, 4714, 4710],
    [4716, 4720, 4722, 4718],
    [4724, 4728, 4730, 4726],
    [4732, 4736, 4738, 4734],
    [4745, 4749, 4751, 4747],
    [4753, 4757, 4759, 4755],
];
pub const GODS: [(u16, u16); 3] = [(2412, 2415), (2413, 2416), (2414, 2417)];
pub fn item(id: u16) -> Option<&'static str> {
    Some(match id {
        4708 => "Ahrim's hood",
        4710 => "Ahrim's staff",
        4712 => "Ahrim's robetop",
        4714 => "Ahrim's robeskirt",
        4716 => "Dharok's helm",
        4718 => "Dharok's greataxe",
        4720 => "Dharok's platebody",
        4722 => "Dharok's platelegs",
        4724 => "Guthan's helm",
        4726 => "Guthan's warspear",
        4728 => "Guthan's platebody",
        4730 => "Guthan's chainskirt",
        4732 => "Karil's coif",
        4734 => "Karil's crossbow",
        4736 => "Karil's leathertop",
        4738 => "Karil's leatherskirt",
        4745 => "Torag's helm",
        4747 => "Torag's hammers",
        4749 => "Torag's platebody",
        4751 => "Torag's platelegs",
        4753 => "Verac's helm",
        4755 => "Verac's flail",
        4757 => "Verac's brassard",
        4759 => "Verac's plateskirt",
        2412 => "Saradomin cape",
        2413 => "Guthix cape",
        2414 => "Zamorak cape",
        2415 => "Saradomin staff",
        2416 => "Guthix staff",
        2417 => "Zamorak staff",
        6908 => "Beginner wand",
        6910 => "Apprentice wand",
        6912 => "Teacher wand",
        6914 => "Master wand",
        6889 => "Mage's book",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arena_sites_and_loot_identifiers_are_unique() {
        let mut tiles = std::collections::HashSet::new();
        for (i, &(_, _, x, y)) in SITES.iter().enumerate() {
            assert!(tiles.insert((x, y)));
            assert_eq!(site(CRYPT + i as u16), Some(&SITES[i]));
        }
        let mut ids = std::collections::HashSet::new();
        for id in SETS.into_iter().flatten() {
            assert!(ids.insert(id));
            assert!(item(id).is_some());
        }
        for (i, id) in BROTHERS.into_iter().enumerate() {
            assert!(npc(id)
                .unwrap()
                .starts_with(SITES[i].0.split_once("'").unwrap().0));
        }
    }
}
