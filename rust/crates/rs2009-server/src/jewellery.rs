//! Enchanted jewellery: teleport destinations, charges and depletion (#107).
//!
//! The table is copied from upstream `content/data/EnchantedJewellery.kt` and
//! `content/data/ChargedItem.kt`. Charged jewellery uses one item id per
//! charge count (e.g. games necklace `(8)` … `(1)`), so a rub replaces the
//! equipped/held id with the next lower-charge id, and the last charge either
//! leaves the depleted base item (ring of slaying -> enchanted gem) or
//! removes the item ("crumbles to dust").

/// One enchanted jewellery family (upstream `EnchantedJewellery`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jewellery {
    /// Display name used in the rub menu title and messages.
    pub name: &'static str,
    /// The teleport option labels, in menu order. Empty = rub teleports at
    /// once to the single destination (digsite pendant, ring of life).
    pub options: &'static [&'static str],
    /// Destination tiles `(x, y, plane)` in the same order as `options`.
    pub locations: &'static [(u16, u16, u8)],
    /// Item ids from the highest charge to the lowest, in upstream order.
    pub ids: &'static [u16],
    /// True when the last charge consumes the item.
    pub crumble: bool,
    /// Item id left in place of the last charge (`0` = the item is removed).
    pub depleted: u16,
}

impl Jewellery {
    /// The charge index of an item id in this family.
    pub fn index_of(&self, item_id: u16) -> Option<usize> {
        self.ids.iter().position(|&id| id == item_id)
    }

    /// The next lower-charge id (the last id when already there).
    pub fn next_id(&self, index: usize) -> u16 {
        self.ids[(index + 1).min(self.ids.len() - 1)]
    }

    /// True for the lowest-charge id of the family.
    pub fn is_last(&self, index: usize) -> bool {
        index == self.ids.len() - 1
    }

    /// The destination for a menu option. `None` for "Nowhere" and for any
    /// option past the last real destination (upstream: a simple return).
    pub fn location(&self, option: usize) -> Option<(u16, u16, u8)> {
        self.locations.get(option).copied()
    }
}

/// The enchanted gem left when a ring of slaying runs out.
pub const ENCHANTED_GEM: u16 = 4155;

/// Lumbridge home tile (the rewrite spawn) used by the ring of life.
const HOME: (u16, u16, u8) = (3222, 3218, 0);

/// Every enchanted jewellery piece of upstream `EnchantedJewellery.kt`.
pub const JEWELLERY: [Jewellery; 10] = [
    Jewellery {
        name: "Ring of slaying",
        options: &[
            "Sumona in Pollnivneach.",
            "Morytania Slayer Tower.",
            "Rellekka Slayer Caves.",
            "Tarn's Lair.",
            "Nowhere. Give me a slayer update.",
        ],
        locations: &[
            (3361, 2994, 0),
            (3428, 3535, 0),
            (2792, 3615, 0),
            (3187, 4601, 0),
        ],
        ids: &[13281, 13282, 13283, 13284, 13285, 13286, 13287, 13288],
        crumble: true,
        depleted: ENCHANTED_GEM,
    },
    Jewellery {
        name: "Ring of dueling",
        options: &[
            "Al Kharid Duel Arena.",
            "Castle Wars Arena.",
            "Fist of Guthix",
            "Nowhere.",
        ],
        locations: &[(3314, 3235, 0), (2442, 3089, 0), (1693, 5600, 0)],
        ids: &[2552, 2554, 2556, 2558, 2560, 2562, 2564, 2566],
        crumble: true,
        depleted: 0,
    },
    Jewellery {
        name: "Amulet of glory",
        options: &[
            "Edgeville",
            "Karamja",
            "Draynor Village",
            "Al Kharid",
            "Nowhere",
        ],
        locations: &[
            (3087, 3495, 0),
            (2919, 3175, 0),
            (3104, 3249, 0),
            (3292, 3175, 0),
        ],
        ids: &[1712, 1710, 1708, 1706, 1704],
        crumble: false,
        depleted: 0,
    },
    Jewellery {
        name: "Amulet of glory (t)",
        options: &[
            "Edgeville",
            "Karamja",
            "Draynor Village",
            "Al Kharid",
            "Nowhere",
        ],
        locations: &[
            (3087, 3495, 0),
            (2919, 3175, 0),
            (3104, 3249, 0),
            (3292, 3175, 0),
        ],
        ids: &[10354, 10356, 10358, 10360, 10362],
        crumble: false,
        depleted: 0,
    },
    Jewellery {
        name: "Games necklace",
        options: &[
            "Burthorpe Games Room.",
            "Barbarian Outpost.",
            "Clan Wars.",
            "Wilderness Volcano.",
            "Corporeal Beast.",
        ],
        locations: &[
            (2899, 3563, 0),
            (2520, 3571, 0),
            (3266, 3686, 0),
            (3179, 3685, 0),
            (2885, 4372, 2),
        ],
        ids: &[3853, 3855, 3857, 3859, 3861, 3863, 3865, 3867],
        crumble: true,
        depleted: 0,
    },
    Jewellery {
        name: "Digsite pendant",
        options: &[],
        locations: &[(3342, 3445, 0)],
        ids: &[11194, 11193, 11192, 11191, 11190],
        crumble: true,
        depleted: 0,
    },
    Jewellery {
        name: "Combat bracelet",
        options: &[
            "Champions' Guild.",
            "Monastery.",
            "Ranging Guild.",
            "Warriors' Guild.",
            "Nowhere.",
        ],
        locations: &[
            (3191, 3365, 0),
            (3052, 3472, 0),
            (2657, 3439, 0),
            (2878, 3546, 0),
        ],
        ids: &[11118, 11120, 11122, 11124, 11126],
        crumble: false,
        depleted: 0,
    },
    Jewellery {
        name: "Skills necklace",
        options: &[
            "Fishing Guild.",
            "Mining Guild.",
            "Crafting Guild.",
            "Cooking Guild.",
            "Nowhere.",
        ],
        locations: &[
            (2611, 3392, 0),
            (3016, 3338, 0),
            (2933, 3290, 0),
            (3143, 3442, 0),
        ],
        ids: &[11105, 11107, 11109, 11111, 11113],
        crumble: false,
        depleted: 0,
    },
    Jewellery {
        name: "Ring of life",
        options: &[],
        locations: &[HOME],
        ids: &[2570],
        crumble: true,
        depleted: 0,
    },
    Jewellery {
        name: "Pharaoh's sceptre",
        options: &[
            "Pyramid Plunder",
            "Agility Pyramid",
            "Ancient Pyramid",
            "Nowhere",
        ],
        locations: &[(3288, 2802, 0), (3342, 2827, 0), (3233, 2898, 0)],
        ids: &[9044, 9046, 9048],
        crumble: true,
        depleted: 9050,
    },
];

/// The family for an item id, if it is enchanted jewellery.
pub fn family_for(item_id: u16) -> Option<&'static Jewellery> {
    JEWELLERY.iter().find(|j| j.ids.contains(&item_id))
}

/// The index of the family for an item id (used by the pending-menu state).
pub fn family_index(item_id: u16) -> Option<usize> {
    JEWELLERY.iter().position(|j| j.ids.contains(&item_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_upstream_ids() {
        // games necklace (8)..(1): 8 charges, step 2
        let necklace = family_for(3853).unwrap();
        assert_eq!(necklace.name, "Games necklace");
        assert_eq!(
            necklace.ids,
            &[3853, 3855, 3857, 3859, 3861, 3863, 3865, 3867]
        );
        assert!(necklace.crumble);
        assert_eq!(necklace.options.len(), 5);
        assert_eq!(necklace.locations.len(), 5);
        // amulet of glory ends on the uncharged id and never crumbles
        let glory = family_for(1704).unwrap();
        assert_eq!(glory.ids.first(), Some(&1712));
        assert!(!glory.crumble);
        // ring of slaying leaves the enchanted gem
        let ring = family_for(13288).unwrap();
        assert_eq!(ring.ids.len(), 8);
        assert_eq!(ring.depleted, ENCHANTED_GEM);
        // the empty-option pieces teleport straight to their single tile
        let pendant = family_for(11190).unwrap();
        assert!(pendant.options.is_empty());
        assert_eq!(pendant.locations, &[(3342, 3445, 0)]);
        let life = family_for(2570).unwrap();
        assert_eq!(life.locations, &[HOME]);
        // non-jewellery ids answer None
        assert!(family_for(2528).is_none());
        assert!(family_for(995).is_none());
    }

    #[test]
    fn charge_walk_is_monotonic() {
        let necklace = family_for(3853).unwrap();
        assert_eq!(necklace.index_of(3853), Some(0));
        assert_eq!(necklace.next_id(0), 3855);
        assert_eq!(necklace.next_id(6), 3867);
        assert_eq!(necklace.next_id(7), 3867, "the last id repeats");
        assert!(necklace.is_last(7));
        assert!(!necklace.is_last(0));
        // plane-2 destination (Corporeal Beast) is preserved
        assert_eq!(necklace.location(4), Some((2885, 4372, 2)));
        assert_eq!(necklace.location(5), None, "no target past the last option");
    }

    #[test]
    fn family_index_maps_each_id() {
        assert_eq!(family_index(3853), Some(4));
        assert_eq!(family_index(3867), Some(4));
        assert_eq!(family_index(2570), Some(8));
        assert_eq!(family_index(11118), Some(6));
        assert_eq!(family_index(1234), None);
    }
}
