use super::{Service::*, Town};
pub(super) const TOWNS: &[Town] = &[
    Town {
        name: "Varrock",
        merchant: (522, 3218, 3415),
        services: &[
            (Furnace, 3187, 3426),
            (Anvil, 3188, 3425),
            (Range, 3231, 3401),
            (Altar, 3255, 3481),
            (Copper, 3286, 3365),
            (Tin, 3284, 3366),
            (Iron, 3289, 3369),
            (Tree, 3228, 3458),
            (Fish, 3110, 3433),
        ],
    },
    Town {
        name: "Draynor",
        merchant: (3671, 3085, 3251),
        services: &[
            (Range, 3097, 3268),
            (Tree, 3102, 3245),
            (Oak, 3100, 3244),
            (Fish, 3087, 3230),
        ],
    },
];
