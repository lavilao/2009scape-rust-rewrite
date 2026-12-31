use super::{Service::*, Town};
pub(super) const TOWNS: &[Town] = &[Town {
    name: "Rellekka",
    merchant: (1300, 2662, 3674),
    services: &[
        (Furnace, 2618, 3673),
        (Anvil, 2616, 3672),
        (Range, 2664, 3672),
        (Fish, 2639, 3697),
        (Tree, 2680, 3666),
        (Iron, 2683, 3697),
    ],
}];
