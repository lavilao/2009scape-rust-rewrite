//! Fletching (#65): carving logs, stringing bows, arrows and bolts.
//!
//! Tables and XP come from upstream
//! `content/global/skill/fletching`: `LogCraftInfo.kt`,
//! `StringableCraftInfo.kt`, `ArrowCraftInfo.kt` and `BoltCraftInfo.kt`.
//! Quest-gated rows (achey/ogre bows, comp bow) are left out because those
//! quests do not exist in this rewrite.

pub const KNIFE: u16 = 946;
pub const FEATHER: u16 = 314;
pub const ARROW_SHAFT: u16 = 52;
pub const HEADLESS_ARROW: u16 = 53;
pub const BOW_STRING: u16 = 1777;
pub const CROSSBOW_STRING: u16 = 9438;

/// One thing a knife can carve from one log.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogRecipe {
    pub log: u16,
    pub product: u16,
    pub level: u8,
    pub xp: f64,
    /// Units produced per log (15 for arrow shafts, otherwise 1).
    pub amount: u8,
}

pub const LOG_RECIPES: [LogRecipe; 20] = [
    // regular logs
    LogRecipe {
        log: 1511,
        product: 52,
        level: 1,
        xp: 5.0,
        amount: 15,
    },
    LogRecipe {
        log: 1511,
        product: 50,
        level: 5,
        xp: 5.0,
        amount: 1,
    },
    LogRecipe {
        log: 1511,
        product: 48,
        level: 10,
        xp: 10.0,
        amount: 1,
    },
    LogRecipe {
        log: 1511,
        product: 9440,
        level: 9,
        xp: 6.0,
        amount: 1,
    },
    // oak
    LogRecipe {
        log: 1521,
        product: 54,
        level: 20,
        xp: 16.5,
        amount: 1,
    },
    LogRecipe {
        log: 1521,
        product: 56,
        level: 25,
        xp: 25.0,
        amount: 1,
    },
    LogRecipe {
        log: 1521,
        product: 9442,
        level: 24,
        xp: 16.0,
        amount: 1,
    },
    // willow
    LogRecipe {
        log: 1519,
        product: 60,
        level: 35,
        xp: 33.3,
        amount: 1,
    },
    LogRecipe {
        log: 1519,
        product: 58,
        level: 40,
        xp: 41.5,
        amount: 1,
    },
    LogRecipe {
        log: 1519,
        product: 9444,
        level: 39,
        xp: 22.0,
        amount: 1,
    },
    // maple
    LogRecipe {
        log: 1517,
        product: 64,
        level: 50,
        xp: 50.0,
        amount: 1,
    },
    LogRecipe {
        log: 1517,
        product: 62,
        level: 55,
        xp: 58.3,
        amount: 1,
    },
    LogRecipe {
        log: 1517,
        product: 9448,
        level: 54,
        xp: 32.0,
        amount: 1,
    },
    // yew
    LogRecipe {
        log: 1515,
        product: 68,
        level: 65,
        xp: 67.5,
        amount: 1,
    },
    LogRecipe {
        log: 1515,
        product: 66,
        level: 70,
        xp: 75.0,
        amount: 1,
    },
    LogRecipe {
        log: 1515,
        product: 9452,
        level: 69,
        xp: 50.0,
        amount: 1,
    },
    // magic
    LogRecipe {
        log: 1513,
        product: 72,
        level: 80,
        xp: 83.3,
        amount: 1,
    },
    LogRecipe {
        log: 1513,
        product: 70,
        level: 85,
        xp: 91.5,
        amount: 1,
    },
    // teak / mahogany stocks
    LogRecipe {
        log: 6333,
        product: 9446,
        level: 46,
        xp: 27.0,
        amount: 1,
    },
    LogRecipe {
        log: 6332,
        product: 9450,
        level: 61,
        xp: 41.0,
        amount: 1,
    },
];

/// One bowstring + unstrung bow -> bow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StringRecipe {
    pub unstrung: u16,
    pub string: u16,
    pub strung: u16,
    pub level: u8,
    pub xp: f64,
}

pub const STRING_RECIPES: [StringRecipe; 19] = [
    StringRecipe {
        unstrung: 50,
        string: 1777,
        strung: 841,
        level: 5,
        xp: 5.0,
    },
    StringRecipe {
        unstrung: 48,
        string: 1777,
        strung: 839,
        level: 10,
        xp: 10.0,
    },
    StringRecipe {
        unstrung: 54,
        string: 1777,
        strung: 843,
        level: 20,
        xp: 16.5,
    },
    StringRecipe {
        unstrung: 56,
        string: 1777,
        strung: 845,
        level: 25,
        xp: 25.0,
    },
    StringRecipe {
        unstrung: 60,
        string: 1777,
        strung: 849,
        level: 35,
        xp: 33.3,
    },
    StringRecipe {
        unstrung: 58,
        string: 1777,
        strung: 847,
        level: 40,
        xp: 41.5,
    },
    StringRecipe {
        unstrung: 64,
        string: 1777,
        strung: 853,
        level: 50,
        xp: 50.0,
    },
    StringRecipe {
        unstrung: 62,
        string: 1777,
        strung: 851,
        level: 55,
        xp: 58.3,
    },
    StringRecipe {
        unstrung: 68,
        string: 1777,
        strung: 857,
        level: 65,
        xp: 67.5,
    },
    StringRecipe {
        unstrung: 66,
        string: 1777,
        strung: 855,
        level: 70,
        xp: 75.0,
    },
    StringRecipe {
        unstrung: 72,
        string: 1777,
        strung: 861,
        level: 80,
        xp: 83.3,
    },
    StringRecipe {
        unstrung: 70,
        string: 1777,
        strung: 859,
        level: 85,
        xp: 91.5,
    },
    StringRecipe {
        unstrung: 9454,
        string: 9438,
        strung: 9174,
        level: 9,
        xp: 6.0,
    },
    StringRecipe {
        unstrung: 9456,
        string: 9438,
        strung: 9176,
        level: 24,
        xp: 16.0,
    },
    StringRecipe {
        unstrung: 9457,
        string: 9438,
        strung: 9177,
        level: 39,
        xp: 22.0,
    },
    StringRecipe {
        unstrung: 9459,
        string: 9438,
        strung: 9179,
        level: 46,
        xp: 27.0,
    },
    StringRecipe {
        unstrung: 9461,
        string: 9438,
        strung: 9181,
        level: 54,
        xp: 32.0,
    },
    StringRecipe {
        unstrung: 9463,
        string: 9438,
        strung: 9183,
        level: 61,
        xp: 41.0,
    },
    StringRecipe {
        unstrung: 9465,
        string: 9438,
        strung: 9185,
        level: 69,
        xp: 50.0,
    },
];

/// One arrowhead + headless arrow -> arrows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrowRecipe {
    pub tip: u16,
    pub arrow: u16,
    pub level: u8,
    pub xp: f64,
}

pub const ARROW_RECIPES: [ArrowRecipe; 8] = [
    ArrowRecipe {
        tip: 39,
        arrow: 882,
        level: 1,
        xp: 1.3,
    },
    ArrowRecipe {
        tip: 40,
        arrow: 884,
        level: 15,
        xp: 2.5,
    },
    ArrowRecipe {
        tip: 41,
        arrow: 886,
        level: 30,
        xp: 5.0,
    },
    ArrowRecipe {
        tip: 42,
        arrow: 888,
        level: 45,
        xp: 7.5,
    },
    ArrowRecipe {
        tip: 43,
        arrow: 890,
        level: 60,
        xp: 10.0,
    },
    ArrowRecipe {
        tip: 44,
        arrow: 892,
        level: 75,
        xp: 12.5,
    },
    ArrowRecipe {
        tip: 11237,
        arrow: 11212,
        level: 90,
        xp: 15.0,
    },
    ArrowRecipe {
        tip: 13278,
        arrow: 4160,
        level: 52,
        xp: 15.0,
    },
];

/// One feather + unfinished bolt -> finished bolts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoltRecipe {
    pub unfinished: u16,
    pub bolt: u16,
    pub level: u8,
    pub xp: f64,
}

pub const BOLT_RECIPES: [BoltRecipe; 9] = [
    BoltRecipe {
        unfinished: 9375,
        bolt: 877,
        level: 9,
        xp: 0.5,
    },
    BoltRecipe {
        unfinished: 9376,
        bolt: 9139,
        level: 24,
        xp: 1.0,
    },
    BoltRecipe {
        unfinished: 9377,
        bolt: 9140,
        level: 39,
        xp: 1.5,
    },
    BoltRecipe {
        unfinished: 9382,
        bolt: 9145,
        level: 43,
        xp: 2.5,
    },
    BoltRecipe {
        unfinished: 9378,
        bolt: 9141,
        level: 46,
        xp: 3.5,
    },
    BoltRecipe {
        unfinished: 9379,
        bolt: 9142,
        level: 54,
        xp: 5.0,
    },
    BoltRecipe {
        unfinished: 9380,
        bolt: 9143,
        level: 61,
        xp: 7.0,
    },
    BoltRecipe {
        unfinished: 9381,
        bolt: 9144,
        level: 69,
        xp: 10.0,
    },
    BoltRecipe {
        unfinished: 13279,
        bolt: 13280,
        level: 55,
        xp: 3.0,
    },
];

/// Every recipe a log can produce, in the client's option order.
pub fn log_recipes(log: u16) -> Vec<&'static LogRecipe> {
    LOG_RECIPES.iter().filter(|row| row.log == log).collect()
}

/// Matches a knife and a carveable log in either order.
pub fn knife_log(a: u16, b: u16) -> Option<u16> {
    let log = if a == KNIFE {
        b
    } else if b == KNIFE {
        a
    } else {
        return None;
    };
    LOG_RECIPES
        .iter()
        .find(|row| row.log == log)
        .map(|row| row.log)
}

/// Matches an unstrung bow and its string in either order.
pub fn string_pair(a: u16, b: u16) -> Option<&'static StringRecipe> {
    STRING_RECIPES.iter().find(|row| {
        (row.unstrung == a && row.string == b) || (row.unstrung == b && row.string == a)
    })
}

/// Matches an arrow shaft and a feather in either order.
pub fn shaft_feather(a: u16, b: u16) -> bool {
    (a == ARROW_SHAFT && b == FEATHER) || (a == FEATHER && b == ARROW_SHAFT)
}

/// Matches a headless arrow and an arrowhead in either order.
pub fn arrow_pair(a: u16, b: u16) -> Option<&'static ArrowRecipe> {
    ARROW_RECIPES
        .iter()
        .find(|row| (row.tip == a && b == HEADLESS_ARROW) || (row.tip == b && a == HEADLESS_ARROW))
}

/// Matches an unfinished bolt and a feather in either order.
pub fn bolt_pair(a: u16, b: u16) -> Option<&'static BoltRecipe> {
    BOLT_RECIPES
        .iter()
        .find(|row| (row.unfinished == a && b == FEATHER) || (row.unfinished == b && a == FEATHER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knife_and_log_match_both_orders() {
        assert_eq!(knife_log(KNIFE, 1515), Some(1515));
        assert_eq!(knife_log(1515, KNIFE), Some(1515));
        assert_eq!(knife_log(KNIFE, 9999), None);
        assert_eq!(knife_log(1515, 1511), None);
    }

    #[test]
    fn yew_log_offers_shortbow_longbow_and_stock() {
        let recipes: Vec<u16> = log_recipes(1515).iter().map(|r| r.product).collect();
        assert_eq!(recipes, vec![68, 66, 9452]);
    }

    #[test]
    fn string_pairs_use_the_right_string() {
        assert_eq!(string_pair(68, BOW_STRING).map(|r| r.strung), Some(857));
        assert_eq!(string_pair(BOW_STRING, 68).map(|r| r.strung), Some(857));
        assert_eq!(
            string_pair(9454, CROSSBOW_STRING).map(|r| r.strung),
            Some(9174)
        );
        assert_eq!(string_pair(68, CROSSBOW_STRING), None);
        assert_eq!(string_pair(68, 68), None);
    }

    #[test]
    fn arrow_and_bolt_pairs_match_both_orders() {
        assert_eq!(arrow_pair(39, HEADLESS_ARROW).map(|r| r.arrow), Some(882));
        assert_eq!(arrow_pair(HEADLESS_ARROW, 39).map(|r| r.arrow), Some(882));
        assert!(shaft_feather(ARROW_SHAFT, FEATHER));
        assert!(!shaft_feather(ARROW_SHAFT, ARROW_SHAFT));
        assert_eq!(bolt_pair(9375, FEATHER).map(|r| r.bolt), Some(877));
        assert_eq!(bolt_pair(FEATHER, 9375).map(|r| r.bolt), Some(877));
    }

    #[test]
    fn no_duplicate_products_in_a_log_menu() {
        for log in LOG_RECIPES.iter().map(|r| r.log) {
            let mut products: Vec<u16> = log_recipes(log).iter().map(|r| r.product).collect();
            let count = products.len();
            products.sort_unstable();
            products.dedup();
            assert_eq!(products.len(), count, "log {log} lists a product twice");
        }
    }
}
