use super::{Service::*, Town};
pub(super) const TOWNS: &[Town] = &[Town {
    name: "Bandit Camp",
    merchant: (597, 3025, 3701),
    services: &[
        (Range, 3040, 3704),
        (Tree, 3021, 3696),
        (Iron, 3055, 3944),
        (Altar, 2958, 3820),
        (Fish, 3146, 3815),
    ],
}];
