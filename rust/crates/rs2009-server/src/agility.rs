//! Agility (#66): Gnome Stronghold course obstacles and the upstream
//! shortcut table (from `content/global/skill/agility`).
//!
//! Ported: Gnome Stronghold course (7 obstacles, 39 XP lap bonus),
//! `LogBalanceShortcut`, `CrumblingWallShortcut`, `FenceJumpShortcut` and
//! `StileShortcut`. Run energy drain/restore uses the upstream
//! `WalkingQueue` rates (0.55 a tile while running; 60 / (175 - Agility)
//! restored each tick).
//!
//! Gaps knowingly left: Brimhaven (traps), Werewolf, Barbarian Outpost,
//! Wilderness and Agility Pyramid courses, grapples and item-gated
//! shortcuts are not ported.

use rs2009_db::saves::Position;

/// One obstacle of the Gnome Stronghold course, in lap order.
pub struct CourseObstacle {
    pub ids: &'static [u16],
    /// Bit index in the per-player lap flags (0..6).
    pub index: u8,
    pub xp: f64,
    pub anim: u16,
    pub start_msg: &'static str,
    pub end_msg: &'static str,
}

/// The 7 Gnome Stronghold course obstacles (upstream
/// `GnomeStrongholdCourse.kt`).
pub const COURSE_OBSTACLES: &[CourseObstacle] = &[
    CourseObstacle {
        ids: &[2295],
        index: 0,
        xp: 7.5,
        anim: 155,
        start_msg: "You walk carefully across the slippery log...",
        end_msg: "...You make it safely to the other side.",
    },
    CourseObstacle {
        ids: &[2285],
        index: 1,
        xp: 7.5,
        anim: 828,
        start_msg: "You climb the netting...",
        end_msg: "",
    },
    CourseObstacle {
        ids: &[35970],
        index: 2,
        xp: 5.0,
        anim: 828,
        start_msg: "You climb the tree..",
        end_msg: "...To the platform above.",
    },
    CourseObstacle {
        ids: &[2312],
        index: 3,
        xp: 7.5,
        anim: 155,
        start_msg: "You carefully cross the tightrope.",
        end_msg: "",
    },
    CourseObstacle {
        ids: &[2314, 2315],
        index: 4,
        xp: 5.0,
        anim: 828,
        start_msg: "You climb down the tree..",
        end_msg: "You land on the ground.",
    },
    CourseObstacle {
        ids: &[2286],
        index: 5,
        xp: 7.5,
        anim: 828,
        start_msg: "You climb the netting...",
        end_msg: "",
    },
    CourseObstacle {
        ids: &[154, 4058],
        index: 6,
        xp: 7.5,
        anim: 10580,
        start_msg: "",
        end_msg: "",
    },
];

/// The completion XP for one full 7-obstacle lap (upstream `39.0`).
pub const GNOME_LAP_XP: f64 = 39.0;
/// All 7 obstacle bits set.
pub const GNOME_LAP_MASK: u8 = 0b0111_1111;

/// Finds a Gnome course obstacle by object id.
pub fn course_obstacle(obj_id: u16) -> Option<&'static CourseObstacle> {
    COURSE_OBSTACLES.iter().find(|o| o.ids.contains(&obj_id))
}

/// Destination after crossing a Gnome course obstacle, based on where the
/// player stands now (the upstream handler flips direction per obstacle).
pub fn course_destination(obj_id: u16, from: Position) -> Option<Position> {
    let at = |x, y, plane| Position { x, y, plane };
    Some(match obj_id {
        2295 => {
            if from.y > 3432 {
                at(2474, 3429, 0)
            } else {
                at(2474, 3436, 0)
            }
        }
        2285 => at(2474, 3424, 1),
        35970 => at(2473, 3420, 2),
        2312 => {
            if from.x < 2480 {
                at(2483, 3420, 2)
            } else {
                at(2477, 3420, 2)
            }
        }
        2314 | 2315 => at(2487, 3420, 0),
        2286 => {
            let x = from.x.clamp(2483, 2488);
            if from.y <= 3426 {
                at(x, 3427, 0)
            } else {
                at(x, 3425, 0)
            }
        }
        154 => {
            if from.y <= 3432 {
                at(2484, 3437, 0)
            } else {
                at(2484, 3430, 0)
            }
        }
        4058 => {
            if from.y <= 3432 {
                at(2487, 3437, 0)
            } else {
                at(2487, 3430, 0)
            }
        }
        _ => return None,
    })
}

/// One shortcut row from the upstream shortcut classes.
pub struct Shortcut {
    pub ids: &'static [u16],
    pub level: u8,
    pub xp: f64,
    pub anim: u16,
    pub kind: ShortcutKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutKind {
    /// Walk across a log between two fixed ends.
    Log { a: (u16, u16), b: (u16, u16) },
    /// Crumbling wall at Draynor between (2936,3355) and (2934,3355).
    CrumblingWall,
    /// Falador/Varrock fence between (3240,3331) and (3240,3338).
    FenceJump,
    /// A stile: cross from the player's side to the far side.
    Stile,
}

/// Upstream shortcuts: 7 log balances, the Draynor crumbling wall, the
/// Varrock fence and the 12 stile ids.
pub const SHORTCUTS: &[Shortcut] = &[
    // LogBalanceShortcut.java
    Shortcut {
        ids: &[2296],
        level: 20,
        xp: 5.0,
        anim: 155,
        kind: ShortcutKind::Log {
            a: (2598, 3477),
            b: (2603, 3477),
        },
    },
    Shortcut {
        ids: &[9322, 9324],
        level: 48,
        xp: 1.0,
        anim: 155,
        kind: ShortcutKind::Log {
            a: (2722, 3592),
            b: (2722, 3596),
        },
    },
    Shortcut {
        ids: &[35997, 35999],
        level: 33,
        xp: 1.0,
        anim: 155,
        kind: ShortcutKind::Log {
            a: (2602, 3336),
            b: (2598, 3336),
        },
    },
    Shortcut {
        ids: &[2332],
        level: 1,
        xp: 1.0,
        anim: 155,
        kind: ShortcutKind::Log {
            a: (2910, 3049),
            b: (2906, 3049),
        },
    },
    Shortcut {
        ids: &[3933],
        level: 45,
        xp: 1.0,
        anim: 155,
        kind: ShortcutKind::Log {
            a: (2290, 3232),
            b: (2290, 3239),
        },
    },
    Shortcut {
        ids: &[3932],
        level: 45,
        xp: 1.0,
        anim: 155,
        kind: ShortcutKind::Log {
            a: (2258, 3250),
            b: (2264, 3250),
        },
    },
    Shortcut {
        ids: &[3931],
        level: 45,
        xp: 1.0,
        anim: 155,
        kind: ShortcutKind::Log {
            a: (2202, 3237),
            b: (2196, 3237),
        },
    },
    // CrumblingWallShortcut.java
    Shortcut {
        ids: &[11844],
        level: 5,
        xp: 0.0,
        anim: 839,
        kind: ShortcutKind::CrumblingWall,
    },
    // FenceJumpShortcut.java
    Shortcut {
        ids: &[9300],
        level: 13,
        xp: 0.0,
        anim: 1603,
        kind: ShortcutKind::FenceJump,
    },
    // StileShortcut.kt (no level requirement, no XP)
    Shortcut {
        ids: &[
            993, 3730, 7527, 12982, 19222, 22302, 29460, 33842, 34776, 39508, 39509, 39510,
        ],
        level: 1,
        xp: 0.0,
        anim: 839,
        kind: ShortcutKind::Stile,
    },
];

/// Finds a shortcut by object id.
pub fn shortcut_for(obj_id: u16) -> Option<&'static Shortcut> {
    SHORTCUTS.iter().find(|s| s.ids.contains(&obj_id))
}

/// The destination a shortcut carries the player to.
pub fn shortcut_destination(shortcut: &Shortcut, from: Position, object: Position) -> Position {
    let at = |x, y| Position {
        x,
        y,
        plane: from.plane,
    };
    match shortcut.kind {
        ShortcutKind::Log { a, b } => {
            let da = (from.x as i32 - a.0 as i32).pow(2) + (from.y as i32 - a.1 as i32).pow(2);
            let db = (from.x as i32 - b.0 as i32).pow(2) + (from.y as i32 - b.1 as i32).pow(2);
            if da < db {
                at(b.0, b.1)
            } else {
                at(a.0, a.1)
            }
        }
        ShortcutKind::CrumblingWall => {
            if from.x >= 2936 {
                at(2934, 3355)
            } else {
                at(2936, 3355)
            }
        }
        ShortcutKind::FenceJump => {
            if from.y >= 3335 {
                at(3240, 3331)
            } else {
                at(3240, 3338)
            }
        }
        ShortcutKind::Stile => {
            // step two tiles past the stile tile in the direction of travel
            let dx = (object.x as i32 - from.x as i32).signum();
            let dy = (object.y as i32 - from.y as i32).signum();
            let fx = from.x as i32 + dx * 2;
            let fy = from.y as i32 + dy * 2;
            at(
                fx.clamp(0, u16::MAX as i32) as u16,
                fy.clamp(0, u16::MAX as i32) as u16,
            )
        }
    }
}

/// Upstream shortcut level-gate message.
pub fn level_message(level: u8) -> String {
    format!("You need an Agility level of at least {level} to negotiate this obstacle.")
}

/// Upstream energy restore per tick: `100 / ((175 - Agility) / 0.6)`.
pub fn energy_restore_per_tick(agility_level: u8) -> f32 {
    let agility = agility_level.min(174) as f32;
    100.0 / ((175.0 - agility) / 0.6)
}

/// Upstream run energy drain per tile while running.
pub const ENERGY_DRAIN_PER_TILE: f32 = 0.55;

/// Seeded course obstacles and shortcuts (real upstream coords; the full
/// cache-driven object map is #104).
pub fn seeded_objects() -> Vec<(u16, Position)> {
    let at = |x, y, plane| Position { x, y, plane };
    vec![
        // Gnome Stronghold course
        (2295, at(2474, 3432, 0)),
        (2285, at(2474, 3425, 0)),
        (35970, at(2473, 3421, 1)),
        (2312, at(2480, 3420, 2)),
        (2314, at(2485, 3420, 2)),
        (2315, at(2486, 3420, 2)),
        (2286, at(2485, 3426, 0)),
        (154, at(2484, 3432, 0)),
        (4058, at(2487, 3432, 0)),
        // log balance shortcuts
        (2296, at(2601, 3477, 0)),
        (9322, at(2722, 3594, 0)),
        (35997, at(2600, 3336, 0)),
        (2332, at(2908, 3049, 0)),
        (3933, at(2290, 3236, 0)),
        (3932, at(2261, 3250, 0)),
        (3931, at(2199, 3237, 0)),
        // Draynor crumbling wall and Varrock fence
        (11844, at(2935, 3355, 0)),
        (9300, at(3240, 3334, 0)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnome_course_has_seven_ordered_obstacles() {
        assert_eq!(COURSE_OBSTACLES.len(), 7);
        for (i, ob) in COURSE_OBSTACLES.iter().enumerate() {
            assert_eq!(ob.index as usize, i);
            assert!(!ob.ids.is_empty());
            assert!(ob.xp > 0.0);
            assert!(course_obstacle(ob.ids[0]).is_some());
        }
        assert_eq!(GNOME_LAP_MASK.count_ones(), 7);
        assert_eq!(GNOME_LAP_XP, 39.0);
        assert!(course_obstacle(9999).is_none());
        // exact upstream per-obstacle XP
        assert_eq!(course_obstacle(2295).unwrap().xp, 7.5);
        assert_eq!(course_obstacle(35970).unwrap().xp, 5.0);
        assert_eq!(course_obstacle(4058).unwrap().xp, 7.5);
    }

    #[test]
    fn gnome_obstacle_destinations_follow_the_course() {
        // log across y 3436 -> 3429 and back
        assert_eq!(
            course_destination(2295, p(2474, 3436, 0)),
            Some(p(2474, 3429, 0))
        );
        assert_eq!(
            course_destination(2295, p(2474, 3429, 0)),
            Some(p(2474, 3436, 0))
        );
        assert_eq!(
            course_destination(2285, p(2474, 3427, 0)),
            Some(p(2474, 3424, 1))
        );
        assert_eq!(
            course_destination(35970, p(2473, 3423, 1)),
            Some(p(2473, 3420, 2))
        );
        assert_eq!(
            course_destination(2312, p(2477, 3420, 2)),
            Some(p(2483, 3420, 2))
        );
        assert_eq!(
            course_destination(2312, p(2483, 3420, 2)),
            Some(p(2477, 3420, 2))
        );
        assert_eq!(
            course_destination(2314, p(2485, 3420, 2)),
            Some(p(2487, 3420, 0))
        );
        assert_eq!(
            course_destination(2286, p(2485, 3425, 0)),
            Some(p(2485, 3427, 0))
        );
        assert_eq!(
            course_destination(154, p(2484, 3430, 0)),
            Some(p(2484, 3437, 0))
        );
        assert_eq!(
            course_destination(4058, p(2487, 3437, 0)),
            Some(p(2487, 3430, 0))
        );
        assert!(course_destination(9999, p(0, 0, 0)).is_none());
    }

    #[test]
    fn shortcut_table_matches_upstream_levels_and_xp() {
        // log balance gateways
        let log = shortcut_for(2296).unwrap();
        assert_eq!((log.level, log.xp, log.anim), (20, 5.0, 155));
        assert_eq!(shortcut_for(9322).unwrap().level, 48);
        assert_eq!(shortcut_for(9324).unwrap().level, 48);
        assert_eq!(shortcut_for(35997).unwrap().level, 33);
        let swamp = shortcut_for(2332).unwrap();
        assert_eq!((swamp.level, swamp.xp), (1, 1.0));
        assert_eq!(shortcut_for(3933).unwrap().level, 45);
        assert_eq!(shortcut_for(3932).unwrap().xp, 1.0);
        assert_eq!(shortcut_for(3931).unwrap().level, 45);
        // Draynor wall and Varrock fence
        let wall = shortcut_for(11844).unwrap();
        assert_eq!((wall.level, wall.xp, wall.anim), (5, 0.0, 839));
        let fence = shortcut_for(9300).unwrap();
        assert_eq!((fence.level, fence.xp, fence.anim), (13, 0.0, 1603));
        // all 12 stiles
        for id in [
            993, 3730, 7527, 12982, 19222, 22302, 29460, 33842, 34776, 39508, 39509, 39510,
        ] {
            let stile = shortcut_for(id).expect("stile id");
            assert_eq!(stile.kind, ShortcutKind::Stile);
            assert_eq!(stile.level, 1);
        }
        assert!(shortcut_for(9999).is_none());
        assert_eq!(
            level_message(20),
            "You need an Agility level of at least 20 to negotiate this obstacle."
        );
    }

    #[test]
    fn shortcut_destinations_cross_to_the_other_side() {
        let log = shortcut_for(2296).unwrap();
        // from the west end (2598,3477) -> east end (2603,3477)
        assert_eq!(
            shortcut_destination(log, p(2598, 3477, 0), p(2601, 3477, 0)),
            p(2603, 3477, 0)
        );
        assert_eq!(
            shortcut_destination(log, p(2603, 3477, 0), p(2601, 3477, 0)),
            p(2598, 3477, 0)
        );
        // Draynor wall
        let wall = shortcut_for(11844).unwrap();
        assert_eq!(
            shortcut_destination(wall, p(2936, 3355, 0), p(2935, 3355, 0)),
            p(2934, 3355, 0)
        );
        assert_eq!(
            shortcut_destination(wall, p(2934, 3355, 0), p(2935, 3355, 0)),
            p(2936, 3355, 0)
        );
        // Varrock fence
        let fence = shortcut_for(9300).unwrap();
        assert_eq!(
            shortcut_destination(fence, p(3240, 3331, 0), p(3240, 3334, 0)),
            p(3240, 3338, 0)
        );
        assert_eq!(
            shortcut_destination(fence, p(3240, 3338, 0), p(3240, 3334, 0)),
            p(3240, 3331, 0)
        );
        // stile: two tiles past the stile
        let stile = shortcut_for(993).unwrap();
        assert_eq!(
            shortcut_destination(stile, p(100, 99, 0), p(100, 100, 0)),
            p(100, 101, 0)
        );
        assert_eq!(
            shortcut_destination(stile, p(100, 101, 0), p(100, 100, 0)),
            p(100, 99, 0)
        );
    }

    #[test]
    fn energy_rates_match_walking_queue() {
        // restore = 100 / ((175 - level) / 0.6) = 60 / (175 - level)
        assert!((energy_restore_per_tick(1) - 60.0 / 174.0).abs() < 1e-6);
        assert!((energy_restore_per_tick(99) - 60.0 / 76.0).abs() < 1e-6);
        assert!(energy_restore_per_tick(99) > energy_restore_per_tick(1));
        assert!((ENERGY_DRAIN_PER_TILE - 0.55).abs() < 1e-6);
    }

    #[test]
    fn seeded_objects_have_unique_tiles_and_real_ids() {
        let seeds = seeded_objects();
        assert!(seeds.len() >= 18);
        let mut tiles: Vec<(u16, u16, u8)> =
            seeds.iter().map(|(_, p)| (p.x, p.y, p.plane)).collect();
        tiles.sort();
        tiles.dedup();
        assert_eq!(tiles.len(), seeds.len());
        for (id, _) in &seeds {
            assert!(
                course_obstacle(*id).is_some() || shortcut_for(*id).is_some(),
                "seeded {id} is not an agility obstacle/shortcut"
            );
        }
        assert!(seeds.iter().any(|(id, p)| *id == 2295 && p.x == 2474));
        assert!(seeds.iter().any(|(id, p)| *id == 2286 && p.y == 3426));
    }

    fn p(x: u16, y: u16, plane: u8) -> Position {
        Position { x, y, plane }
    }
}
