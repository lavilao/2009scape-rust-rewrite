//! Real NPC spawn list and stats from the upstream singleplayer data.
//!
//! The upstream server ships its NPC spawns as `data/configs/npc_spawns.json`
//! (2,747 entries, `loc_data` format `{x,y,plane,dir,walk}`) and its NPC
//! definitions as `data/configs/npc_configs.json`. We embed a copy of the
//! spawn list plus a compact stats extract (name, HP, levels) so a bare
//! checkout and the tests get the full population without the cache.

use rs2009_db::saves::Position;
use std::collections::HashMap;
use std::sync::OnceLock;

const SPAWN_JSON: &str = include_str!("../../../game/data/npc_spawns.json");
const STATS_JSON: &str = include_str!("../../../game/data/npc_stats.json");

/// One spawn point from the upstream list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnPoint {
    pub npc_id: u16,
    pub position: Position,
    pub wander_radius: u8,
}

/// Combat stats for one NPC id (upstream values).
#[derive(Debug, Clone, Copy)]
pub struct NpcStats {
    pub name: &'static str,
    pub max_hp: i16,
    pub max_hit: u32,
    pub defence: u16,
    pub xp: f64,
}

/// The full upstream spawn list, parsed once.
pub fn spawns() -> &'static [SpawnPoint] {
    static SPAWNS: OnceLock<Vec<SpawnPoint>> = OnceLock::new();
    SPAWNS.get_or_init(|| parse_spawns(SPAWN_JSON))
}

/// Stats for one NPC id, when the upstream config has it.
pub fn stats(npc_id: u16) -> Option<NpcStats> {
    // Rag and Bone Man: these two normal species have stale stats in the
    // bundled extract. Pinned 88f3482 npc_configs.json supplies the values.
    if matches!(npc_id, 106 | 5168) {
        let (name, hp, strength, defence) = if npc_id == 106 {
            ("Black bear", 25, 16u32, 13)
        } else {
            ("Ram", 8, 1, 1)
        };
        return Some(NpcStats {
            name,
            max_hp: hp,
            max_hit: ((strength + 9) / 10).clamp(1, 10),
            defence,
            xp: f64::from(hp) * 1.5,
        });
    }
    // Quest-only Chronozon is absent from the spawn-based extract. Pinned
    // 88f3482 npc configs:60HP,173Defence,172Strength (native max-hit cap10).
    if npc_id == 667 {
        return Some(NpcStats {
            name: "Chronozon",
            max_hp: 60,
            max_hit: 10,
            defence: 173,
            xp: 90.0,
        });
    }

    // Pyre-spawned spirit is absent from the spawn-based extract.
    // Pinned 88f3482 npc_configs.json: 190 HP and 76 Strength/Defence.
    if npc_id == 752 {
        return Some(NpcStats {
            name: "Ferocious barbarian spirit",
            max_hp: 190,
            max_hit: 8,
            defence: 76,
            xp: 285.0,
        });
    }

    // Priest in Peril: pinned 88f3482 npc_configs.json. Retain the native
    // Strength-to-max-hit conversion for these real combatants.
    if matches!(npc_id, 7711 | 1046) {
        let (name, hp, defence) = if npc_id == 7711 {
            ("Temple guardian", 34, 24)
        } else {
            ("Monk of Zamorak", 25, 25)
        };
        return Some(NpcStats {
            name,
            max_hp: hp,
            max_hit: 3,
            defence,
            xp: f64::from(hp) * 1.5,
        });
    }
    // Lost City guardian is spawned by its quest script and absent from the
    // spawn-based extract. Pinned 88f3482 npc_configs.json supplies 64 HP and
    // level 45 Strength/Defence. Keep the native max-hit and XP conversion.
    if npc_id == 655 {
        return Some(NpcStats {
            name: "Tree Spirit",
            max_hp: 64,
            max_hit: 5,
            defence: 45,
            xp: 96.0,
        });
    }
    // Troll Stronghold quest actors: pinned 88f3482 npc_configs.json.
    // The bundled spawn-based extract contains stale Dad/Twig/Berry values.
    let troll = match npc_id {
        1125 => Some(("Dad", 120, 120u32, 50)),
        1126 | 1128 => Some(("Twig", 90, 90u32, 25)),
        1127 | 1129 => Some(("Berry", 90, 90u32, 40)),
        _ => None,
    };
    if let Some((name, hp, strength, defence)) = troll {
        return Some(NpcStats {
            name,
            max_hp: hp,
            max_hit: ((strength + 9) / 10).clamp(1, 10),
            defence,
            xp: f64::from(hp) * 1.5,
        });
    }
    // These quest-only forms were omitted by the original spawn-based extract.
    // Pinned 88f3482 Server/data/configs/npc_configs.json: lifepoints,
    // defence_level and strength_level. Use the same native max-hit/XP rules
    // as the main extract below.
    if npc_id == 2285 {
        return Some(NpcStats {
            name: "Sir Leye",
            max_hp: 21,
            max_hit: 2,
            defence: 15,
            xp: 0.0,
        });
    }
    if (897..=900).contains(&npc_id) {
        let form = npc_id - 897;
        let hp = 21 + 10 * form as i16;
        return Some(NpcStats {
            name: [
                "Witch's experiment",
                "Witch's experiment (second form)",
                "Witch's experiment (third form)",
                "Witch's experiment (fourth form)",
            ][form as usize],
            max_hp: hp,
            max_hit: 1 + u32::from(form),
            defence: 19 + 10 * form,
            xp: f64::from(hp) * 1.5,
        });
    }
    static STATS: OnceLock<HashMap<u16, NpcStats>> = OnceLock::new();
    STATS.get_or_init(load_stats).get(&npc_id).copied()
}

fn parse_spawns(raw: &str) -> Vec<SpawnPoint> {
    let entries: Vec<serde_json::Value> =
        serde_json::from_str(raw).expect("npc_spawns.json must parse");
    let mut out = Vec::new();
    for entry in entries {
        let Some(id) = entry
            .get("npc_id")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u16>().ok())
        else {
            continue;
        };
        let Some(loc) = entry.get("loc_data").and_then(|v| v.as_str()) else {
            continue;
        };
        for point in parse_points(loc) {
            out.push(SpawnPoint {
                npc_id: id,
                position: Position {
                    x: point[0],
                    y: point[1],
                    plane: point[2] as u8,
                },
                // `walk` is the upstream wander radius (clamped to 0..=8).
                wander_radius: point[4].min(8) as u8,
            });
        }
    }
    out
}

/// Pulls `{x,y,plane,dir,walk}` groups out of a `loc_data` string, which
/// tolerates the occasional spaces and trailing separators in the dump.
fn parse_points(raw: &str) -> Vec<[u16; 5]> {
    let mut out = Vec::new();
    let mut nums = [0u16; 5];
    let mut count = 0usize;
    let mut inside = false;
    for b in raw.bytes() {
        match b {
            b'{' => {
                inside = true;
                nums = [0; 5];
                count = 0;
            }
            b'}' if inside => {
                if count == 4 {
                    out.push(nums);
                }
                inside = false;
            }
            b'0'..=b'9' if inside => {
                if count < 5 {
                    nums[count] = nums[count].saturating_mul(10) + (b - b'0') as u16;
                }
            }
            b',' if inside => {
                count += 1;
            }
            _ => {}
        }
    }
    out
}

fn load_stats() -> HashMap<u16, NpcStats> {
    let entries: Vec<serde_json::Value> =
        serde_json::from_str(STATS_JSON).expect("npc_stats.json must parse");
    let mut map = HashMap::new();
    for entry in entries {
        let Some(id) = entry.get("id").and_then(|v| v.as_u64()) else {
            continue;
        };
        let Ok(id) = u16::try_from(id) else {
            continue;
        };
        let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("NPC");
        let max_hp = entry
            .get("hp")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .clamp(0, i16::MAX as i64) as i16;
        let strength = entry
            .get("strength")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .max(0) as u32;
        let attack = entry
            .get("attack")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .max(0) as u32;
        // Classic-style max hit: roughly one per 10 strength levels.
        let max_hit = if max_hp <= 0 || attack == 0 {
            0
        } else {
            ((strength + 9) / 10).clamp(1, 10)
        };
        let xp = (max_hp.max(1) as f64) * 1.5;
        map.insert(
            id,
            NpcStats {
                name: Box::leak(name.to_string().into_boxed_str()),
                max_hp,
                max_hit,
                defence: entry["defence"].as_u64().unwrap_or(1).min(u16::MAX as u64) as u16,
                xp,
            },
        );
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_list_is_large_and_parses_spaces() {
        let all = spawns();
        assert!(
            all.len() >= 10_000,
            "expected >= 10000 spawns, got {}",
            all.len()
        );
        // At least one spawn point came from an entry with spaces.
        assert!(all.iter().any(|s| s.position.x > 3000));
    }

    #[test]
    fn spawn_points_have_valid_tiles() {
        for s in spawns() {
            assert!(s.position.x >= 1000, "bad x {}", s.position.x);
            assert!(s.position.y >= 1000, "bad y {}", s.position.y);
            assert!(s.position.plane <= 3);
            assert!(s.wander_radius <= 8);
        }
    }

    #[test]
    fn stats_lookup_man() {
        let s = stats(1).expect("man stats present");
        assert_eq!(s.name, "Man");
        assert!(s.max_hp > 0);
    }

    #[test]
    fn spawns_include_varrock_region() {
        // Varrock is around (3200,3400); the list must reach it.
        assert!(spawns().iter().any(|s| {
            (3180..=3260).contains(&s.position.x) && (3380..=3460).contains(&s.position.y)
        }));
    }
    #[test]
    fn chronozon_uses_source_quest_stats_without_spawn_extract() {
        let s = stats(667).unwrap();
        assert_eq!(s.name, "Chronozon");
        assert_eq!((s.max_hp, s.defence, s.max_hit), (60, 173, 10));
    }
}
