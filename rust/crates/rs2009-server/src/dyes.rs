//! Item dyes (#109), ported from upstream:
//! * `Server/src/main/content/data/Dyes.java` — the dye item ids
//! * `GoblinDiplomacyPlugin.Dyes` — the three dye mixes (orange/green/purple)
//! * `GoblinDiplomacyPlugin.GoblinMail` — dye + goblin mail products
//! * `CapeDyer.kt` — dye + cape products (vial returned)

pub const RED: u16 = 1763;
pub const YELLOW: u16 = 1765;
pub const BLUE: u16 = 1767;
pub const ORANGE: u16 = 1769;
pub const GREEN: u16 = 1771;
pub const PURPLE: u16 = 1773;
pub const BLACK_INK: u16 = 4622;
pub const PINK: u16 = 6955;
/// The upstream white "dye" id (the 530 cache names item 11808 "Whitefish").
pub const WHITE: u16 = 11808;

/// Every item the upstream dye handlers accept (the `Dyes` enum plus 11808).
pub const ALL_DYES: [u16; 9] = [
    RED, YELLOW, BLUE, ORANGE, GREEN, PURPLE, BLACK_INK, WHITE, PINK,
];

/// The vial CapeDyer hands back after dyeing a cape.
pub const VIAL: u16 = 229;

pub fn is_dye(item: u16) -> bool {
    ALL_DYES.contains(&item)
}

/// One dye mix: the product and the colour word used in the message.
pub struct Mix {
    pub product: u16,
    pub name: &'static str,
}

/// The upstream mixes: red+yellow, yellow+blue, blue+red (order free).
pub fn mix_pair(a: u16, b: u16) -> Option<Mix> {
    let pair = if a < b { (a, b) } else { (b, a) };
    // `pair` is sorted by id: red 1763, yellow 1765, blue 1767
    match pair {
        (RED, YELLOW) => Some(Mix {
            product: ORANGE,
            name: "orange",
        }),
        (YELLOW, BLUE) => Some(Mix {
            product: GREEN,
            name: "green",
        }),
        (RED, BLUE) => Some(Mix {
            product: PURPLE,
            name: "purple",
        }),
        _ => None,
    }
}

/// "You mix the two dyes and make an orange one." — the upstream line
/// (`isPlusN` picks "an" before a vowel).
pub fn mix_message(name: &str) -> String {
    let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("You mix the two dyes and make {article} {name} one.")
}

/// Upstream line for two dyes that do not mix.
pub const MIX_FAIL: &str = "Those dyes dont mix together.";

/// Every dyeable cape (CapeDyer `CAPES`): white/black base 1019 plus the
/// seven coloured capes, which can be dyed again.
pub const CAPES: [u16; 8] = [1019, 1007, 1021, 1023, 1027, 1029, 1031, 6959];

pub fn is_cape(item: u16) -> bool {
    CAPES.contains(&item)
}

/// The cape a dye produces (upstream `Cape.forDye`).
pub fn cape_for_dye(dye: u16) -> Option<u16> {
    Some(match dye {
        BLACK_INK => 1019,
        RED => 1007,
        BLUE => 1021,
        YELLOW => 1023,
        GREEN => 1027,
        PURPLE => 1029,
        ORANGE => 1031,
        PINK => 6959,
        _ => return None,
    })
}

pub const CAPE_DYED_MSG: &str = "You dye the cape.";

/// The goblin mail a dye produces and its colour word
/// (upstream `GoblinMail.forItem`).
pub fn mail_for_dye(dye: u16) -> Option<(u16, &'static str)> {
    Some(match dye {
        RED => (9054, "red"),
        ORANGE => (286, "orange"),
        YELLOW => (9056, "yellow"),
        GREEN => (9057, "green"),
        BLUE => (287, "blue"),
        PURPLE => (9058, "purple"),
        BLACK_INK => (9055, "black"),
        WHITE => (11791, "white"),
        PINK => (9059, "pink"),
        _ => return None,
    })
}

/// "You dye the goblin armour red." — the upstream line.
pub fn mail_message(colour: &str) -> String {
    format!("You dye the goblin armour {colour}.")
}

// ---- Aggie's dye ingredients (AggieDialogue.java) ------------------------

/// One dye Aggie brews: what she needs and what she hands back.
pub struct Brew {
    pub colour: u8,
    pub ingredient: u16,
    pub amount: u32,
    pub coins: u32,
    pub product: u16,
    pub success: &'static str,
    pub failure: &'static str,
}

pub const AGIE_BREWS: [Brew; 3] = [
    Brew {
        colour: 0,
        ingredient: 1951, // redberries
        amount: 3,
        coins: 5,
        product: RED,
        success: "You hand the berries and payment to Aggie. Aggie produces a red bottle and hands it to you.",
        failure: "You need 3 redberrie leaves and 5 coins.",
    },
    Brew {
        colour: 1,
        ingredient: 1957, // onion
        amount: 2,
        coins: 5,
        product: YELLOW,
        success: "You hand the onions and payment to Aggie. Aggie produces a yellow bottle and hands it to you.",
        failure: "You need 2 onions and 5 coins.",
    },
    Brew {
        colour: 2,
        ingredient: 1793, // woad leaf
        amount: 2,
        coins: 5,
        product: BLUE,
        success: "You hand the woad leaves and payment to Aggie. Aggie produces a blue bottle and hands it to you.",
        failure: "You need 2 woad leaves and 5 coins.",
    },
];

/// The brew for a dialogue colour (0 red, 1 yellow, 2 blue).
pub fn brew(colour: u8) -> Option<&'static Brew> {
    AGIE_BREWS.iter().find(|b| b.colour == colour)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_match_upstream_in_both_orders() {
        for (a, b, product, name) in [
            (RED, YELLOW, ORANGE, "orange"),
            (YELLOW, RED, ORANGE, "orange"),
            (YELLOW, BLUE, GREEN, "green"),
            (BLUE, YELLOW, GREEN, "green"),
            (BLUE, RED, PURPLE, "purple"),
            (RED, BLUE, PURPLE, "purple"),
        ] {
            let mix = mix_pair(a, b).expect("mixes");
            assert_eq!(mix.product, product);
            assert_eq!(mix.name, name);
        }
        assert!(mix_pair(RED, ORANGE).is_none(), "orange + red does not mix");
        assert!(mix_pair(BLUE, BLUE).is_none());
        assert_eq!(
            mix_message("orange"),
            "You mix the two dyes and make an orange one."
        );
        assert_eq!(
            mix_message("green"),
            "You mix the two dyes and make a green one."
        );
        assert_eq!(
            mix_message("purple"),
            "You mix the two dyes and make a purple one."
        );
        assert_eq!(MIX_FAIL, "Those dyes dont mix together.");
    }

    #[test]
    fn dye_ids_and_lookup_match_upstream() {
        assert_eq!(ALL_DYES.len(), 9);
        for id in ALL_DYES {
            assert!(is_dye(id));
        }
        assert!(!is_dye(288), "goblin mail is not a dye");
        assert!(!is_dye(995));
    }

    #[test]
    fn capes_map_every_dye_and_all_capes_are_re_dyeable() {
        assert_eq!(cape_for_dye(BLACK_INK), Some(1019));
        assert_eq!(cape_for_dye(RED), Some(1007));
        assert_eq!(cape_for_dye(BLUE), Some(1021));
        assert_eq!(cape_for_dye(YELLOW), Some(1023));
        assert_eq!(cape_for_dye(GREEN), Some(1027));
        assert_eq!(cape_for_dye(PURPLE), Some(1029));
        assert_eq!(cape_for_dye(ORANGE), Some(1031));
        assert_eq!(cape_for_dye(PINK), Some(6959));
        assert_eq!(cape_for_dye(WHITE), None, "white is not a cape dye");
        for dye in [BLACK_INK, RED, BLUE, YELLOW, GREEN, PURPLE, ORANGE, PINK] {
            let cape = cape_for_dye(dye).unwrap();
            assert!(is_cape(cape), "cape {cape} can be dyed again");
        }
        assert_eq!(CAPES.len(), 8);
        assert_eq!(CAPE_DYED_MSG, "You dye the cape.");
        assert_eq!(VIAL, 229);
    }

    #[test]
    fn goblin_mail_products_match_upstream() {
        assert_eq!(mail_for_dye(RED), Some((9054, "red")));
        assert_eq!(mail_for_dye(ORANGE), Some((286, "orange")));
        assert_eq!(mail_for_dye(YELLOW), Some((9056, "yellow")));
        assert_eq!(mail_for_dye(GREEN), Some((9057, "green")));
        assert_eq!(mail_for_dye(BLUE), Some((287, "blue")));
        assert_eq!(mail_for_dye(PURPLE), Some((9058, "purple")));
        assert_eq!(mail_for_dye(BLACK_INK), Some((9055, "black")));
        assert_eq!(mail_for_dye(WHITE), Some((11791, "white")));
        assert_eq!(mail_for_dye(PINK), Some((9059, "pink")));
        assert_eq!(mail_for_dye(995), None);
        assert_eq!(mail_message("blue"), "You dye the goblin armour blue.");
    }

    #[test]
    fn aggie_brews_are_the_real_recipes() {
        let red = brew(0).unwrap();
        assert_eq!((red.ingredient, red.amount, red.coins), (1951, 3, 5));
        assert_eq!(red.product, RED);
        let yellow = brew(1).unwrap();
        assert_eq!(
            (yellow.ingredient, yellow.amount, yellow.coins),
            (1957, 2, 5)
        );
        assert_eq!(yellow.product, YELLOW);
        let blue = brew(2).unwrap();
        assert_eq!((blue.ingredient, blue.amount, blue.coins), (1793, 2, 5));
        assert_eq!(blue.product, BLUE);
        assert!(brew(3).is_none());
        assert_eq!(red.failure, "You need 3 redberrie leaves and 5 coins.");
        assert_eq!(yellow.failure, "You need 2 onions and 5 coins.");
        assert_eq!(blue.failure, "You need 2 woad leaves and 5 coins.");
    }
}
