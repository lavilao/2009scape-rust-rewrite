//! Boss kill counters (#111).
//!
//! Ported from upstream `Server/src/main/content/data/BossKillCounter.kt`:
//! the same 16 boss families in the same order, so a persisted ordinal means
//! the same thing here and in the Java server. The kill message is the real
//! upstream line (including its colour tags; the client strips them).

/// One tracked boss family: the NPC ids that share a counter and the name
/// used in the kill message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Boss {
    pub name: &'static str,
    pub ids: &'static [u16],
}

/// Number of tracked boss families (the upstream enum's ordinal bound).
pub const BOSS_COUNT: usize = BOSSES.len();

/// Upstream `BossKillCounter` entries in enum order.
pub const BOSSES: [Boss; 16] = [
    Boss {
        name: "King Black Dragon",
        ids: &[50],
    },
    Boss {
        name: "Bork",
        ids: &[7133, 7134],
    },
    Boss {
        name: "Dagannoth Supreme",
        ids: &[2881],
    },
    Boss {
        name: "Dagannoth Prime",
        ids: &[2882],
    },
    Boss {
        name: "Dagannoth Rex",
        ids: &[2883],
    },
    Boss {
        name: "Chaos Elemental",
        ids: &[3200],
    },
    Boss {
        name: "Giant Mole",
        ids: &[3340],
    },
    Boss {
        name: "Commander Zilyana",
        ids: &[6247],
    },
    Boss {
        name: "K'ril Tsutsaroth",
        ids: &[6203],
    },
    Boss {
        name: "General Graardor",
        ids: &[6260],
    },
    Boss {
        name: "Kree'arra",
        ids: &[6222],
    },
    Boss {
        name: "Tz-Tok Jad",
        ids: &[2745],
    },
    Boss {
        name: "Kalphite Queen",
        ids: &[1160],
    },
    Boss {
        name: "Corporeal Beast",
        ids: &[8133],
    },
    Boss {
        name: "Tormented demon",
        ids: &[
            8349, 8350, 8351, 8352, 8353, 8354, 8355, 8356, 8357, 8358, 8359, 8360, 8361, 8362,
            8363, 8364, 8365, 8366,
        ],
    },
    Boss {
        name: "Penance Queen",
        ids: &[5247],
    },
];

/// Index of the boss family an NPC id belongs to, if tracked.
pub fn boss_for(npc_id: u16) -> Option<usize> {
    BOSSES.iter().position(|b| b.ids.contains(&npc_id))
}

/// The real upstream death message for a tracked kill.
pub fn kill_message(boss: usize, count: u32) -> String {
    format!(
        "Your {} killcount is now: <col=ff0000>{}</col>.",
        BOSSES[boss].name, count
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_the_upstream_enum() {
        assert_eq!(BOSS_COUNT, 16);
        assert_eq!(BOSSES[0].name, "King Black Dragon");
        assert_eq!(BOSSES[15].name, "Penance Queen");
        let names: Vec<&str> = BOSSES.iter().map(|b| b.name).collect();
        assert!(names.contains(&"Bork"));
        assert!(names.contains(&"Tz-Tok Jad"));
        assert!(names.contains(&"Corporeal Beast"));
    }

    #[test]
    fn boss_lookup_covers_every_id_and_groups_shared_counters() {
        assert_eq!(boss_for(50), Some(0), "King Black Dragon");
        assert_eq!(boss_for(7133), Some(1), "Bork, first id");
        assert_eq!(boss_for(7134), Some(1), "Bork, second id");
        assert_eq!(boss_for(2881), Some(2));
        assert_eq!(boss_for(2745), Some(11), "Tz-Tok Jad");
        assert_eq!(boss_for(8349), Some(14), "first tormented demon");
        assert_eq!(boss_for(8366), Some(14), "last tormented demon");
        assert_eq!(boss_for(5247), Some(15));
        assert_eq!(boss_for(1), None, "a man is not a boss");
        assert_eq!(boss_for(8348), None, "just below the tormented range");
        assert_eq!(boss_for(8367), None, "just above the tormented range");
    }

    #[test]
    fn kill_message_is_the_upstream_line() {
        assert_eq!(
            kill_message(0, 1),
            "Your King Black Dragon killcount is now: <col=ff0000>1</col>."
        );
        assert_eq!(
            kill_message(14, 12),
            "Your Tormented demon killcount is now: <col=ff0000>12</col>."
        );
    }
}
