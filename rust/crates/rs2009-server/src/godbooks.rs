//! God books (#108).
//!
//! Ported from upstream `content/data/GodBook.java`,
//! `GodBookPlugin.java` (check / insert page) and `GodBookListeners.kt`
//! (sermon dialogue, blessings, animations).
//!
//! Order follows the upstream `GodBook` enum: Saradomin, Guthix, Zamorak.

/// Jossik, the lighthouse keeper who sells damaged books.
pub const JOSSIK: u16 = 1334;

/// Unblessed holy symbol -> blessed holy symbol.
pub const UNBLESSED_SYMBOL: u16 = 1716;
pub const HOLY_SYMBOL: u16 = 1718;
/// Unpowered unholy symbol -> blessed unholy symbol.
pub const UNPOWERED_SYMBOL: u16 = 1722;
pub const UNHOLY_SYMBOL: u16 = 1724;
/// Coins taken by Jossik for a damaged book.
pub const BOOK_PRICE: u32 = 5000;

pub struct GodBook {
    pub name: &'static str,
    /// Damaged book item (Horror from the Deep reward).
    pub damaged: u16,
    /// Filled book item.
    pub filled: u16,
    /// The four page item ids in page order.
    pub pages: [u16; 4],
    /// Blessing pairs: (unblessed symbol, blessed product).
    pub bless: &'static [(u16, u16)],
    /// Sermon animation (upstream `HOLY_DIALOGUE.say`).
    pub animation: u16,
    /// "Amen" line sent after a preaching.
    pub amen: &'static str,
    /// "Weddings" sermon line.
    pub wedding: &'static str,
    /// "Last Rites" sermon line.
    pub last_rites: &'static str,
    /// "Blessings" sermon line.
    pub blessing: &'static str,
    /// "Preaching" lines (one is chosen at random upstream).
    pub preachings: [&'static str; 5],
}

pub const BOOKS: &[GodBook] = &[
    GodBook {
        name: "Holy Book of Saradomin",
        damaged: 3839,
        filled: 3840,
        pages: [3827, 3828, 3829, 3830],
        bless: &[(UNBLESSED_SYMBOL, HOLY_SYMBOL)],
        animation: 1335,
        amen: "This is Saradomin's Wisdom.",
        wedding: "In the name of Saradomin, protector of us all, I now join you in the eyes of Saradomin.",
        last_rites: "Thy cause was false, thy skills did lack; See you in Lumbridge when you get back.",
        blessing: "Go in peace in the name of Saradomin; may his glory shine upon you like the sun.",
        preachings: [
            "Protect your self, protect your friends. Mine is the glory that never ends.",
            "The darkness in life may be avoided, by the light of wisdom shining.",
            "Show love to your friends, and mercy to your enemies, and know that the wisdom of Saradomin will follow. ",
            "A fight begun, when the cause is just, will prevail over all others.",
            "The currency of goodness is honour; It retains its value through scarcity.",
        ],
    },
    GodBook {
        name: "Guthix's Book of Balance",
        damaged: 3843,
        filled: 3844,
        pages: [3835, 3836, 3837, 3838],
        bless: &[(UNBLESSED_SYMBOL, HOLY_SYMBOL), (UNPOWERED_SYMBOL, UNHOLY_SYMBOL)],
        animation: 1337,
        amen: "May Guthix bring you balance.",
        wedding: "Light and dark, day and night, balance arises from contrast. I unify thee in the name of Guthix.",
        last_rites: "Thy death was not in vain, for it brought some balance to the world. May Guthix bring you rest.",
        blessing: "May you walk the path, and never fall, for Guthix walks beside thee on thy journey. May Guthix bring you peace.",
        preachings: [
            "All things must end, as all begin; Only Guthix knows the role thou must play.",
            "In life, in death, in joy, in sorrow: May thine experience show thee balance.",
            "Thou must do as thou must, no matter what. Thine actions bring balance to this world.",
            "he river flows, the sun ignites, May you stand with Guthix in thy fights.",
            "A journey of a single step, May take thee over a thousand miles.",
        ],
    },
    GodBook {
        name: "Unholy Book of Zamorak",
        damaged: 3841,
        filled: 3842,
        pages: [3831, 3832, 3833, 3834],
        bless: &[(UNPOWERED_SYMBOL, UNHOLY_SYMBOL)],
        animation: 1336,
        amen: "Zamorak give me strength!",
        wedding: "Two great warriors, joined by hand, to spread destruction across the land. In Zamorak's name, now two are one.",
        last_rites: "The weak deserve to die, so the strong may flourish. This is the creed of Zamorak.",
        blessing: "May your bloodthirst never be sated, and may all your battles be glorious. Zamorak bring you strength.",
        preachings: [
            "There is no opinion that cannot be proven true...by crushing those who choose to disagree with it.",
            "Battles are not lost and won; They simply remove the weak from the equation.",
            "Those who fight, then run away, shame Zamorak with their cowardice.",
            "Battle is by those who choose to disagree with it.",
            "Strike fast, strike hard, strike true: The strength of Zamorak will be with you.",
        ],
    },
];

/// Book index of a damaged book id.
pub fn book_for_damaged(id: u16) -> Option<usize> {
    BOOKS.iter().position(|b| b.damaged == id)
}

/// Book index of a filled book id.
pub fn book_for_filled(id: u16) -> Option<usize> {
    BOOKS.iter().position(|b| b.filled == id)
}

/// Where a page belongs: (book index, page index 0..4).
pub fn page_slot(page_id: u16) -> Option<(usize, usize)> {
    for (book_idx, book) in BOOKS.iter().enumerate() {
        if let Some(page_idx) = book.pages.iter().position(|&p| p == page_id) {
            return Some((book_idx, page_idx));
        }
    }
    None
}

/// Matches a use-with pair of two item ids that is a page used with its
/// damaged book, in either order. Returns (book index, page index).
pub fn page_pair(a: u16, b: u16) -> Option<(usize, usize)> {
    if let Some((book_idx, page_idx)) = page_slot(a) {
        if BOOKS[book_idx].damaged == b {
            return Some((book_idx, page_idx));
        }
    }
    if let Some((book_idx, page_idx)) = page_slot(b) {
        if BOOKS[book_idx].damaged == a {
            return Some((book_idx, page_idx));
        }
    }
    None
}

/// Matches a filled book used on a symbol the book can bless (either
/// order). Returns (book index, symbol id, blessed product id).
pub fn bless_pair(a: u16, b: u16) -> Option<(usize, u16, u16)> {
    for (book_idx, book) in BOOKS.iter().enumerate() {
        for &(symbol, product) in book.bless {
            if (a == book.filled && b == symbol) || (b == book.filled && a == symbol) {
                return Some((book_idx, symbol, product));
            }
        }
    }
    None
}

/// The item's name in the "You bless the ..." message.
pub fn symbol_name(symbol: u16) -> &'static str {
    match symbol {
        UNBLESSED_SYMBOL => "unblessed symbol",
        UNPOWERED_SYMBOL => "unpowered symbol",
        _ => "symbol",
    }
}

/// "You can now use it to bless ..." suffix from `GodBook.insertPage`.
pub fn bless_target_name(book_idx: usize) -> &'static str {
    match book_idx {
        0 => "holy symbols",
        1 => "unblessed holy symbols",
        _ => "unholy symbols",
    }
}

/// The four "check" lines of a damaged book from `GodBookPlugin`.
pub fn check_lines(book_idx: usize, pages: u8) -> [String; 4] {
    let ordinals = ["first", "second", "third", "fourth"];
    let mut out = [String::new(), String::new(), String::new(), String::new()];
    for (i, slot) in out.iter_mut().enumerate() {
        let has = pages & (1 << i) != 0;
        let _ = book_idx;
        *slot = if has {
            format!("The {} page is in the book.", ordinals[i])
        } else {
            format!("The {} page is missing.", ordinals[i])
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_match_upstream() {
        assert_eq!(BOOKS.len(), 3);
        // names, damaged/filled ids and pages from GodBook.java
        assert_eq!(BOOKS[0].name, "Holy Book of Saradomin");
        assert_eq!((BOOKS[0].damaged, BOOKS[0].filled), (3839, 3840));
        assert_eq!(BOOKS[0].pages, [3827, 3828, 3829, 3830]);
        assert_eq!(BOOKS[0].bless, &[(1716, 1718)]);

        assert_eq!(BOOKS[1].name, "Guthix's Book of Balance");
        assert_eq!((BOOKS[1].damaged, BOOKS[1].filled), (3843, 3844));
        assert_eq!(BOOKS[1].pages, [3835, 3836, 3837, 3838]);
        assert_eq!(BOOKS[1].bless, &[(1716, 1718), (1722, 1724)]);

        assert_eq!(BOOKS[2].name, "Unholy Book of Zamorak");
        assert_eq!((BOOKS[2].damaged, BOOKS[2].filled), (3841, 3842));
        assert_eq!(BOOKS[2].pages, [3831, 3832, 3833, 3834]);
        assert_eq!(BOOKS[2].bless, &[(1722, 1724)]);

        // animations from GodBookListeners.kt
        assert_eq!(BOOKS[0].animation, 1335); // Saradomin
        assert_eq!(BOOKS[1].animation, 1337); // Guthix
        assert_eq!(BOOKS[2].animation, 1336); // Zamorak
        assert_eq!(BOOKS[0].amen, "This is Saradomin's Wisdom.");
        assert_eq!(BOOKS[1].amen, "May Guthix bring you balance.");
        assert_eq!(BOOKS[2].amen, "Zamorak give me strength!");
    }

    #[test]
    fn lookups_find_damaged_filled_and_pages() {
        for (idx, book) in BOOKS.iter().enumerate() {
            assert_eq!(book_for_damaged(book.damaged), Some(idx));
            assert_eq!(book_for_filled(book.filled), Some(idx));
            assert_eq!(book_for_damaged(book.filled), None);
            for (page_idx, &page) in book.pages.iter().enumerate() {
                assert_eq!(page_slot(page), Some((idx, page_idx)));
                assert_eq!(page_pair(book.damaged, page), Some((idx, page_idx)));
                assert_eq!(page_pair(page, book.damaged), Some((idx, page_idx)));
            }
        }
        assert_eq!(book_for_damaged(1), None);
        assert_eq!(page_slot(995), None);
        // a page of another book does not fit
        assert_eq!(page_pair(3839, 3831), None);
    }

    #[test]
    fn blessing_pairs_match_upstream() {
        assert_eq!(bless_pair(3840, 1716), Some((0, 1716, 1718)));
        assert_eq!(bless_pair(1716, 3840), Some((0, 1716, 1718)));
        assert_eq!(bless_pair(3840, 1722), None);
        assert_eq!(bless_pair(3842, 1722), Some((2, 1722, 1724)));
        assert_eq!(bless_pair(3842, 1716), None);
        assert_eq!(bless_pair(3844, 1716), Some((1, 1716, 1718)));
        assert_eq!(bless_pair(3844, 1722), Some((1, 1722, 1724)));
        assert_eq!(bless_pair(3840, 3842), None);
        assert_eq!(symbol_name(1716), "unblessed symbol");
        assert_eq!(symbol_name(1722), "unpowered symbol");
    }

    #[test]
    fn check_lines_report_missing_and_present_pages() {
        let none = check_lines(0, 0);
        assert_eq!(none[0], "The first page is missing.");
        assert_eq!(none[3], "The fourth page is missing.");
        let some = check_lines(0, 0b0101);
        assert_eq!(some[0], "The first page is in the book.");
        assert_eq!(some[1], "The second page is missing.");
        assert_eq!(some[2], "The third page is in the book.");
        assert_eq!(some[3], "The fourth page is missing.");
    }
}
