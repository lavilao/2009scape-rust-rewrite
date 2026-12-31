use super::{Service::*, Town};
pub(super) const TOWNS: &[Town] = &[
    Town {
        name: "Catherby",
        merchant: (563, 2803, 3430),
        services: &[
            (Range, 2816, 3443),
            (Fish, 2836, 3431),
            (Fish, 2845, 3429),
            (Tree, 2791, 3431),
        ],
    },
    Town {
        name: "Ardougne",
        merchant: (571, 2655, 3310),
        services: &[
            (Furnace, 2613, 3340),
            (Range, 2616, 3343),
            (Altar, 2617, 3307),
            (Fish, 2562, 3374),
            (Tree, 2648, 3324),
            (Iron, 2626, 3149),
        ],
    },
    Town {
        name: "Seers' Village",
        merchant: (61400, 2691, 3494),
        services: &[
            (Anvil, 2710, 3494),
            (Range, 2697, 3493),
            (Altar, 2706, 3462),
            (Oak, 2715, 3499),
            (Tree, 2722, 3499),
            (Fish, 2712, 3526),
        ],
    },
    Town {
        name: "Yanille",
        merchant: (593, 2569, 3098),
        services: &[
            (Anvil, 2609, 3096),
            (Range, 2566, 3099),
            (Iron, 2624, 3148),
            (Copper, 2625, 3147),
            (Tin, 2627, 3146),
            (Tree, 2580, 3081),
        ],
    },
];
