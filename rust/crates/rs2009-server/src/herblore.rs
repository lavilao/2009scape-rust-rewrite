//! Herblore (#67): grimy-herb cleaning, unfinished potions and the
//! finished-potion recipes.
//!
//! Ids, levels and XP come from upstream `content/global/skill/herblore`
//! (`Herbs.java`, `UnfinishedPotion.kt`, `FinishedPotion.kt`). Recipes with
//! quest requirements are not in these tables yet: the quests that gate them
//! do not exist in this rewrite.

/// The base vial every regular unfinished potion uses.
pub const VIAL_OF_WATER: u16 = 227;

/// One cleanable herb.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Herb {
    pub grimy: u16,
    pub clean: u16,
    /// Lower-case herb name ("guam", "ranarr", ...).
    pub name: &'static str,
    pub level: u8,
    pub xp: f64,
}

/// Every herb upstream can clean, in Herbs.java order.
pub const HERBS: [Herb; 20] = [
    Herb {
        grimy: 199,
        clean: 249,
        name: "guam",
        level: 3,
        xp: 2.5,
    },
    Herb {
        grimy: 201,
        clean: 251,
        name: "marrentill",
        level: 5,
        xp: 3.8,
    },
    Herb {
        grimy: 203,
        clean: 253,
        name: "tarromin",
        level: 11,
        xp: 5.0,
    },
    Herb {
        grimy: 205,
        clean: 255,
        name: "harralander",
        level: 20,
        xp: 6.3,
    },
    Herb {
        grimy: 207,
        clean: 257,
        name: "ranarr",
        level: 25,
        xp: 7.5,
    },
    Herb {
        grimy: 3049,
        clean: 2998,
        name: "toadflax",
        level: 30,
        xp: 8.0,
    },
    Herb {
        grimy: 12174,
        clean: 12172,
        name: "spirit weed",
        level: 35,
        xp: 7.8,
    },
    Herb {
        grimy: 209,
        clean: 259,
        name: "irit",
        level: 40,
        xp: 8.8,
    },
    Herb {
        grimy: 211,
        clean: 261,
        name: "avantoe",
        level: 48,
        xp: 10.0,
    },
    Herb {
        grimy: 213,
        clean: 263,
        name: "kwuarm",
        level: 54,
        xp: 11.3,
    },
    Herb {
        grimy: 3051,
        clean: 3000,
        name: "snapdragon",
        level: 59,
        xp: 11.8,
    },
    Herb {
        grimy: 215,
        clean: 265,
        name: "cadantine",
        level: 65,
        xp: 12.5,
    },
    Herb {
        grimy: 2485,
        clean: 2481,
        name: "lantadyme",
        level: 67,
        xp: 13.1,
    },
    Herb {
        grimy: 217,
        clean: 267,
        name: "dwarf weed",
        level: 70,
        xp: 13.8,
    },
    Herb {
        grimy: 219,
        clean: 269,
        name: "torstol",
        level: 75,
        xp: 15.0,
    },
    Herb {
        grimy: 1525,
        clean: 1526,
        name: "snake weed",
        level: 3,
        xp: 2.5,
    },
    Herb {
        grimy: 1527,
        clean: 1528,
        name: "ardrigal",
        level: 3,
        xp: 2.5,
    },
    Herb {
        grimy: 1529,
        clean: 1530,
        name: "sito foil",
        level: 3,
        xp: 2.5,
    },
    Herb {
        grimy: 1531,
        clean: 1532,
        name: "volencia moss",
        level: 3,
        xp: 2.5,
    },
    Herb {
        grimy: 1533,
        clean: 1534,
        name: "rogue's purse",
        level: 3,
        xp: 2.5,
    },
];

/// One clean herb + vial of water -> unfinished potion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unfinished {
    pub clean: u16,
    pub unf: u16,
    pub level: u8,
}

/// Unfinished potions made from a vial of water (UnfinishedPotion.kt).
pub const UNFINISHED: [Unfinished; 16] = [
    Unfinished {
        clean: 249,
        unf: 91,
        level: 3,
    },
    Unfinished {
        clean: 251,
        unf: 93,
        level: 5,
    },
    Unfinished {
        clean: 1534,
        unf: 4840,
        level: 5,
    },
    Unfinished {
        clean: 253,
        unf: 95,
        level: 12,
    },
    Unfinished {
        clean: 255,
        unf: 97,
        level: 22,
    },
    Unfinished {
        clean: 257,
        unf: 99,
        level: 30,
    },
    Unfinished {
        clean: 2998,
        unf: 3002,
        level: 34,
    },
    Unfinished {
        clean: 12172,
        unf: 12181,
        level: 40,
    },
    Unfinished {
        clean: 259,
        unf: 101,
        level: 45,
    },
    Unfinished {
        clean: 261,
        unf: 103,
        level: 50,
    },
    Unfinished {
        clean: 263,
        unf: 105,
        level: 55,
    },
    Unfinished {
        clean: 3000,
        unf: 3004,
        level: 63,
    },
    Unfinished {
        clean: 265,
        unf: 107,
        level: 66,
    },
    Unfinished {
        clean: 2481,
        unf: 2483,
        level: 69,
    },
    Unfinished {
        clean: 267,
        unf: 109,
        level: 72,
    },
    Unfinished {
        clean: 269,
        unf: 111,
        level: 75,
    },
];

/// One unfinished potion + secondary ingredient -> 3-dose potion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finished {
    pub unf: u16,
    pub ingredient: u16,
    pub potion: u16,
    pub level: u8,
    pub xp: f64,
}

/// The regular potions (FinishedPotion.kt, quest-gated rows left out).
pub const FINISHED: [Finished; 24] = [
    Finished {
        unf: 91,
        ingredient: 221,
        potion: 121,
        level: 3,
        xp: 25.0,
    },
    Finished {
        unf: 93,
        ingredient: 235,
        potion: 175,
        level: 5,
        xp: 37.5,
    },
    Finished {
        unf: 95,
        ingredient: 225,
        potion: 115,
        level: 12,
        xp: 50.0,
    },
    Finished {
        unf: 97,
        ingredient: 223,
        potion: 127,
        level: 22,
        xp: 62.5,
    },
    Finished {
        unf: 97,
        ingredient: 1975,
        potion: 3010,
        level: 26,
        xp: 67.5,
    },
    Finished {
        unf: 99,
        ingredient: 239,
        potion: 133,
        level: 30,
        xp: 45.0,
    },
    Finished {
        unf: 3002,
        ingredient: 2152,
        potion: 3034,
        level: 34,
        xp: 80.0,
    },
    Finished {
        unf: 97,
        ingredient: 9736,
        potion: 9741,
        level: 36,
        xp: 84.0,
    },
    Finished {
        unf: 99,
        ingredient: 231,
        potion: 139,
        level: 38,
        xp: 87.5,
    },
    Finished {
        unf: 12181,
        ingredient: 12109,
        potion: 12142,
        level: 40,
        xp: 92.0,
    },
    Finished {
        unf: 101,
        ingredient: 221,
        potion: 145,
        level: 45,
        xp: 100.0,
    },
    Finished {
        unf: 101,
        ingredient: 235,
        potion: 181,
        level: 48,
        xp: 106.3,
    },
    Finished {
        unf: 103,
        ingredient: 231,
        potion: 151,
        level: 50,
        xp: 112.5,
    },
    Finished {
        unf: 103,
        ingredient: 2971,
        potion: 3018,
        level: 52,
        xp: 117.5,
    },
    Finished {
        unf: 103,
        ingredient: 10111,
        potion: 10000,
        level: 53,
        xp: 120.0,
    },
    Finished {
        unf: 105,
        ingredient: 225,
        potion: 157,
        level: 55,
        xp: 125.0,
    },
    Finished {
        unf: 105,
        ingredient: 241,
        potion: 187,
        level: 60,
        xp: 137.5,
    },
    Finished {
        unf: 3004,
        ingredient: 223,
        potion: 3026,
        level: 63,
        xp: 142.5,
    },
    Finished {
        unf: 107,
        ingredient: 239,
        potion: 163,
        level: 66,
        xp: 160.0,
    },
    Finished {
        unf: 2483,
        ingredient: 241,
        potion: 2454,
        level: 69,
        xp: 157.5,
    },
    Finished {
        unf: 109,
        ingredient: 246,
        potion: 169,
        level: 72,
        xp: 162.5,
    },
    Finished {
        unf: 2483,
        ingredient: 3139,
        potion: 3042,
        level: 76,
        xp: 172.5,
    },
    Finished {
        unf: 111,
        ingredient: 248,
        potion: 189,
        level: 78,
        xp: 175.0,
    },
    Finished {
        unf: 3002,
        ingredient: 6694,
        potion: 6687,
        level: 81,
        xp: 180.0,
    },
];

/// Finds a herb by its grimy id.
pub fn herb_by_grimy(id: u16) -> Option<&'static Herb> {
    HERBS.iter().find(|herb| herb.grimy == id)
}

/// Finds a herb by its clean id.
pub fn herb_by_clean(id: u16) -> Option<&'static Herb> {
    HERBS.iter().find(|herb| herb.clean == id)
}

/// Finds the unfinished-potion recipe for a clean herb.
pub fn unfinished_for_clean(id: u16) -> Option<&'static Unfinished> {
    UNFINISHED.iter().find(|row| row.clean == id)
}

/// Matches a clean herb and a vial of water in either order.
pub fn unfinished_pair(a: u16, b: u16) -> Option<&'static Unfinished> {
    let clean = if a == VIAL_OF_WATER {
        b
    } else if b == VIAL_OF_WATER {
        a
    } else {
        return None;
    };
    herb_by_clean(clean)?;
    unfinished_for_clean(clean)
}

/// Matches an unfinished potion and its secondary ingredient in either order.
pub fn finished_pair(a: u16, b: u16) -> Option<&'static Finished> {
    FINISHED
        .iter()
        .find(|row| (row.unf == a && row.ingredient == b) || (row.unf == b && row.ingredient == a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_herb_has_a_unique_grimy_and_clean_id() {
        for (i, herb) in HERBS.iter().enumerate() {
            assert!(HERBS
                .iter()
                .skip(i + 1)
                .all(|other| other.grimy != herb.grimy && other.clean != herb.clean));
            assert_eq!(herb_by_grimy(herb.grimy), Some(herb));
            assert_eq!(herb_by_clean(herb.clean), Some(herb));
        }
    }

    #[test]
    fn unfinished_pairs_work_in_both_orders() {
        assert_eq!(unfinished_pair(249, VIAL_OF_WATER).map(|r| r.unf), Some(91));
        assert_eq!(unfinished_pair(VIAL_OF_WATER, 249).map(|r| r.unf), Some(91));
        assert_eq!(unfinished_pair(VIAL_OF_WATER, VIAL_OF_WATER), None);
        assert_eq!(unfinished_pair(249, 249), None);
    }

    #[test]
    fn finished_pairs_work_in_both_orders() {
        let attack = finished_pair(91, 221).expect("guam unf + eye of newt");
        assert_eq!((attack.potion, attack.level), (121, 3));
        assert_eq!(finished_pair(221, 91), Some(attack));
        assert_eq!(finished_pair(91, 235), None);
    }

    #[test]
    fn finished_recipes_point_at_the_unfinished_table() {
        for row in FINISHED.iter() {
            assert!(
                UNFINISHED.iter().any(|unf| unf.unf == row.unf),
                "unf {} has no recipe",
                row.unf
            );
        }
    }
}
