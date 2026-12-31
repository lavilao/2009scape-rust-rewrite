use super::{Service::*, Town};
pub(super) const TOWNS: &[Town] = &[
    Town {
        name: "Falador",
        merchant: (527, 2957, 3388),
        services: &[
            (Furnace, 2975, 3369),
            (Range, 2954, 3379),
            (Altar, 2995, 3349),
            (Tree, 2991, 3377),
            (Iron, 2971, 3240),
            (Copper, 2978, 3239),
            (Tin, 2976, 3239),
        ],
    },
    Town {
        name: "Port Sarim",
        merchant: (558, 3013, 3225),
        services: &[
            (Range, 3047, 3257),
            (Fish, 2999, 3159),
            (Tree, 3034, 3270),
            (Altar, 2995, 3179),
        ],
    },
    Town {
        name: "Taverley",
        merchant: (587, 2897, 3428),
        services: &[
            (Altar, 2898, 3544),
            (Tree, 2906, 3454),
            (Oak, 2904, 3452),
            (Range, 2922, 3440),
            (Fish, 2926, 3418),
        ],
    },
];
