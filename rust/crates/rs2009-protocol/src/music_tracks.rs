//! Revision-530 track names, unlock hints, and location metadata.
//!
//! The catalog and zones modules record their text-only reference sources.
//! Client and server share the location lookup and archive IDs.

mod catalog;
mod zones;
pub use catalog::{CATALOG, JUKEBOX};

/// Factual metadata for a named archive in the revision-530 music list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackMetadata {
    pub id: u16,
    /// Original interface array index. This differs from the archive ID.
    pub list_index: u16,
    pub name: &'static str,
    /// Reference description, including unavailable and automatic entries.
    pub unlock_hint: &'static str,
}

/// Find metadata by archive ID. The title sentinel has no archive metadata.
pub fn track_metadata(id: u16) -> Option<&'static TrackMetadata> {
    CATALOG
        .binary_search_by_key(&id, |entry| entry.id)
        .ok()
        .map(|index| &CATALOG[index])
}

/// Named entries whose reference unlock description is automatic.
pub const AUTOMATIC_TRACKS: &[u16] = &[16, 207, 321, 400, 401, 457, 466, 547, 552, 621];

/// Iterate the automatic grants without scanning the catalog on world ticks.
pub fn automatic_tracks() -> impl Iterator<Item = u16> {
    AUTOMATIC_TRACKS.iter().copied()
}

/// A named music track (index 6).
pub const fn track(id: u16, name: &'static str) -> (u16, &'static str) {
    (id, name)
}

/// Title playback sentinel. RT4 resolves `scape main` by name at runtime.
/// The named revision-530 Scape Main archive has ID 16 in the catalog.
pub const SCAPE_MAIN: u16 = 0;

/// MusicPlayer.init grants the tutorial entry even when the tutorial is skipped.
pub const TUTORIAL_MUSIC: u16 = 62;
/// MusicPlayer.playDefault selects this when no music zone is active.
pub const DEFAULT_MUSIC_ID: u16 = 76;

/// Return only actual discoveries. The default playback ID on an unmapped
/// tile must not unlock an area the character has never visited.
pub fn mapped_area_track(x: u16, y: u16) -> Option<u16> {
    // Each 64 x 64 region has an unsigned byte per axis. Avoid aliasing
    // off-map coordinates to inhabited regions when packing the two bytes.
    let region = u16::from_be_bytes([(x >> 6).try_into().ok()?, (y >> 6).try_into().ok()?]);
    for zone in zones::ZONES {
        if zone.bounds.contains(x, y) && !zone.holes.iter().any(|hole| hole.contains(x, y)) {
            return Some(zone.track);
        }
    }
    let i = zones::REGIONS
        .binary_search_by_key(&region, |&(key, _)| key)
        .ok()?;
    Some(zones::REGIONS[i].1)
}

/// Automatic playback continues in areas without an unlock rule.
pub fn area_track(x: u16, y: u16) -> u16 {
    mapped_area_track(x, y).unwrap_or(DEFAULT_MUSIC_ID)
}

/// A named jingle (index 11).
pub mod jingle {
    /// Local archive metadata from LevelUpJingles.kt at the revision in zones.rs.
    /// Match by skill name as Hunter and Construction use different slots here.
    pub fn for_level(skill: u8, level: u8) -> Option<u16> {
        use crate::packets::skill_id::*;
        if !(2..=99).contains(&level) {
            return None;
        }
        let (ordinary, milestones): (u16, &[u8]) = match usize::from(skill) {
            ATTACK => (29, &[5, 10, 15, 20, 30, 40, 50, 60, 70, 75, 78, 99]),
            DEFENCE => (
                37,
                &[
                    5, 10, 20, 25, 30, 40, 45, 50, 55, 60, 65, 70, 75, 78, 80, 99,
                ],
            ),
            RANGED => (
                57,
                &[
                    5, 10, 16, 19, 20, 21, 25, 26, 28, 30, 31, 33, 35, 36, 37, 39, 40, 42, 45, 46,
                    50, 55, 60, 61, 65, 70, 78, 80, 99,
                ],
            ),
            PRAYER => (
                55,
                &[
                    2, 4, 7, 8, 9, 10, 13, 16, 19, 22, 25, 26, 28, 31, 34, 35, 37, 40, 43, 44, 45,
                    46, 49, 52, 60, 70, 85, 90, 99,
                ],
            ),
            MAGIC => (
                51,
                &[
                    4, 5, 7, 9, 11, 13, 14, 15, 17, 19, 20, 21, 23, 24, 25, 27, 29, 30, 31, 32, 33,
                    35, 37, 39, 40, 43, 45, 47, 49, 50, 51, 52, 53, 54, 55, 56, 58, 59, 60, 61, 62,
                    63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82,
                    83, 84, 85, 86, 87, 88, 90, 91, 92, 93, 94, 95, 96, 97, 99,
                ],
            ),
            COOKING => (
                33,
                &[
                    4, 5, 6, 7, 8, 10, 11, 12, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 28,
                    29, 30, 31, 32, 33, 34, 35, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49,
                    50, 51, 53, 54, 55, 57, 58, 59, 60, 62, 64, 65, 67, 68, 70, 80, 82, 85, 91, 95,
                    99,
                ],
            ),
            WOODCUTTING => (
                69,
                &[
                    6, 10, 12, 15, 20, 21, 27, 30, 31, 35, 37, 40, 41, 42, 44, 45, 50, 54, 56, 57,
                    58, 60, 61, 75, 80, 82, 99,
                ],
            ),
            FLETCHING => (
                43,
                &[
                    5, 7, 9, 10, 11, 15, 18, 20, 22, 24, 25, 26, 30, 32, 33, 35, 37, 38, 39, 40,
                    41, 42, 43, 45, 46, 48, 49, 50, 51, 52, 53, 54, 55, 56, 58, 59, 60, 61, 62, 63,
                    65, 67, 69, 70, 71, 73, 75, 77, 80, 81, 85, 90, 95, 99,
                ],
            ),
            FISHING => (
                41,
                &[
                    5, 10, 15, 16, 20, 23, 25, 28, 30, 33, 35, 38, 40, 46, 48, 50, 53, 55, 58, 62,
                    65, 68, 70, 76, 79, 81, 90, 96, 99,
                ],
            ),
            FIREMAKING => (
                39,
                &[
                    4, 5, 11, 12, 15, 20, 21, 25, 26, 30, 33, 35, 40, 42, 43, 45, 47, 48, 49, 50,
                    52, 53, 55, 58, 59, 60, 62, 63, 65, 68, 70, 72, 75, 76, 78, 79, 80, 83, 85, 87,
                    89, 92, 95, 99,
                ],
            ),
            CRAFTING => (
                35,
                &[
                    3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 23, 24,
                    25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 40, 41, 42, 43, 44, 45,
                    46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 60, 62, 63, 64, 66, 67, 68,
                    70, 71, 73, 74, 75, 77, 79, 80, 82, 84, 85, 87, 90, 99,
                ],
            ),
            SMITHING => (
                63,
                &[
                    2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
                    24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43,
                    44, 46, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65,
                    66, 68, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87,
                    88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99,
                ],
            ),
            MINING => (
                53,
                &[
                    6, 10, 15, 20, 21, 30, 31, 35, 40, 41, 45, 46, 50, 55, 60, 70, 80, 85, 90, 99,
                ],
            ),
            HERBLORE => (
                45,
                &[
                    3, 5, 8, 11, 12, 19, 20, 22, 25, 26, 30, 31, 34, 35, 36, 38, 39, 40, 44, 45,
                    48, 50, 52, 53, 54, 55, 57, 59, 60, 63, 65, 66, 67, 68, 69, 70, 72, 73, 75, 76,
                    78, 80, 81, 82, 99,
                ],
            ),
            THIEVING => (
                67,
                &[
                    2, 5, 10, 13, 15, 20, 22, 25, 27, 28, 30, 32, 35, 36, 38, 40, 42, 43, 44, 45,
                    47, 49, 50, 52, 53, 55, 59, 63, 65, 70, 72, 75, 78, 80, 82, 85, 99,
                ],
            ),
            SLAYER => (
                61,
                &[
                    5, 7, 10, 15, 17, 20, 22, 25, 30, 32, 33, 35, 37, 39, 40, 42, 45, 47, 50, 51,
                    52, 55, 56, 57, 58, 59, 60, 63, 65, 68, 70, 72, 75, 80, 83, 85, 90, 99,
                ],
            ),
            FARMING => (
                10,
                &[
                    2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 19, 20, 21, 22, 23, 24, 25,
                    26, 27, 28, 29, 30, 31, 32, 33, 36, 38, 39, 42, 44, 45, 47, 48, 50, 51, 52, 53,
                    55, 56, 57, 59, 60, 62, 63, 67, 68, 70, 72, 73, 75, 79, 83, 85, 99,
                ],
            ),
            RUNECRAFTING => (
                59,
                &[
                    2, 5, 6, 9, 10, 11, 13, 14, 15, 19, 20, 22, 23, 26, 27, 28, 33, 35, 38, 40, 42,
                    44, 46, 52, 54, 55, 56, 57, 59, 65, 66, 70, 74, 76, 77, 78, 82, 84, 91, 92, 95,
                    98, 99,
                ],
            ),
            STRENGTH => return Some(if level < 50 { 65 } else { 66 }),
            HITPOINTS => return Some(if level < 50 { 47 } else { 48 }),
            SUMMONING => return Some(if level < 50 { 300 } else { 301 }),
            AGILITY => return Some(28),
            HUNTER => return Some(if level % 2 == 0 { 49 } else { 50 }),
            CONSTRUCTION => return Some(if level % 10 == 0 { 31 } else { 32 }),
            _ => return None,
        };
        Some(ordinary + u16::from(milestones.contains(&level)))
    }

    #[test]
    fn level_cues_use_named_skill_slots_and_milestones() {
        use crate::packets::skill_id::*;
        for skill in 0..COUNT {
            for level in 2..=99 {
                assert!(for_level(skill as u8, level).is_some());
            }
        }
        assert_eq!(for_level(255, 2), None);
        assert_eq!(for_level(MINING as u8, 1), None);
        assert_eq!(for_level(MINING as u8, 5), Some(LEVEL_UP));
        assert_eq!(for_level(MINING as u8, 6), Some(54));
        assert_eq!(for_level(HUNTER as u8, 10), Some(49));
        assert_eq!(for_level(CONSTRUCTION as u8, 10), Some(31));
        assert_eq!(for_level(SUMMONING as u8, 50), Some(301));
    }
    /// Mining Level Up! — the verified cache id (index 11).
    pub const LEVEL_UP: u16 = 53;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_edges_use_the_correct_map_square() {
        assert_eq!(mapped_area_track(3094, 3107), Some(TUTORIAL_MUSIC));
        assert_eq!(mapped_area_track(3222, 3218), Some(76));
        assert_eq!(area_track(3200, 3199), 145);
        assert_eq!(area_track(3199, 3200), 327);
        assert_eq!(area_track(3263, 3263), 76);
        assert_eq!(area_track(3264, 3263), 36);
        assert_eq!(area_track(3264, 3199), 50);
        assert_eq!(area_track(3094, 9502), 85);
    }

    #[test]
    fn special_zones_bridge_regions_and_respect_their_exclusions() {
        assert_eq!(area_track(3075, 3455), 141);
        assert_eq!(area_track(3076, 3455), 492);
        assert_eq!(area_track(3076, 3456), 492);
        assert_eq!(area_track(3081, 3459), 98);
        assert_eq!(area_track(3082, 3459), 492);
        assert_eq!(area_track(3085, 3460), 492);
        assert_eq!(area_track(3086, 3460), 98);
        assert_eq!(area_track(2878, 5276), 404);
        assert_eq!(mapped_area_track(2878, 5277), None);
        assert_eq!(area_track(2879, 5277), 399);
    }

    #[test]
    fn no_discovery_on_unmapped_or_out_of_range_tiles() {
        for (x, y) in [
            (0, 0),
            (3222 + 16384, 3218),
            (3222, 3218 + 16384),
            (u16::MAX, u16::MAX),
        ] {
            assert_eq!(mapped_area_track(x, y), None);
            assert_eq!(area_track(x, y), 76);
        }
    }

    #[test]
    fn all_region_entries_are_sorted_and_every_tile_override_is_reachable() {
        let regions = zones::REGIONS;
        assert_eq!(regions.len(), 643);
        assert!(regions.windows(2).all(|pair| pair[0].0 < pair[1].0));
        let mut ids: std::collections::BTreeSet<_> = regions.iter().map(|&(_, id)| id).collect();
        for zone in zones::ZONES {
            ids.insert(zone.track);
            let zones::Rect(x0, y0, x1, y1) = zone.bounds;
            assert!((x0..=x1).any(|x| (y0..=y1).any(|y| {
                !zone.holes.iter().any(|hole| hole.contains(x, y))
                    && mapped_area_track(x, y) == Some(zone.track)
            })));
        }
        assert_eq!(ids.len(), 476);
    }

    #[test]
    fn jukebox_ids_are_unique() {
        let mut ids: Vec<u16> = JUKEBOX.iter().map(|(id, _)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), JUKEBOX.len());
    }

    #[test]
    fn named_catalog_preserves_reference_indices_and_archive_ids() {
        assert_eq!(CATALOG.len(), 576);
        assert_eq!(JUKEBOX.len(), 577);
        assert!(CATALOG.windows(2).all(|pair| pair[0].id < pair[1].id));
        let indices: std::collections::BTreeSet<_> =
            CATALOG.iter().map(|entry| entry.list_index).collect();
        assert_eq!(indices.len(), CATALOG.len());
        assert!(CATALOG.iter().all(|entry| {
            !entry.name.trim().is_empty() && !entry.unlock_hint.trim().is_empty()
        }));
        let main = track_metadata(16).unwrap();
        assert_eq!((main.name, main.list_index), ("Scape Main", 150));
        assert_eq!(track_metadata(SCAPE_MAIN), None);
        let adventure = track_metadata(177).unwrap();
        assert_eq!(adventure.list_index, 0);
        assert_eq!(adventure.unlock_hint, "at Varrock Palace.");
        // Later duplicate reference rows are marked unavailable. Keep the
        // first named definition and its actual discovery condition.
        let castle_wars = track_metadata(314).unwrap();
        assert_eq!(castle_wars.list_index, 247);
        assert_eq!(castle_wars.unlock_hint, "during the Castle Wars minigame.");
        assert_eq!(track_metadata(556).unwrap().unlock_hint, "not unlockable!");
        assert!(QUEST_TRACKS
            .iter()
            .all(|&(_, id)| track_metadata(id).is_some()));
    }

    #[test]
    fn automatic_reference_entries_are_separate_from_area_discoveries() {
        assert_eq!(
            automatic_tracks().collect::<Vec<_>>(),
            CATALOG
                .iter()
                .filter(|entry| entry.unlock_hint == "automatically.")
                .map(|entry| entry.id)
                .collect::<Vec<_>>()
        );
        assert_eq!(AUTOMATIC_TRACKS.len(), 10);
        assert!(!automatic_tracks().any(|id| id == TUTORIAL_MUSIC));
    }

    #[test]
    fn location_metadata_gaps_are_explicit() {
        let missing: std::collections::BTreeSet<_> = zones::REGIONS
            .iter()
            .map(|&(_, id)| id)
            .chain(zones::ZONES.iter().map(|zone| zone.track))
            .filter(|&id| track_metadata(id).is_none())
            .collect();
        // 232 is a blank reference row. Enum metadata supplies the names
        // for 592 and 595 that are absent from the loose text dump.
        assert_eq!(missing, [232].into());
        assert_eq!(track_metadata(592).unwrap().name, "Winter Funfare");
        assert_eq!(track_metadata(595).unwrap().name, "Cavernous Mythology");
    }

    #[test]
    fn native_rule_inventory_counts_named_entries_and_keeps_unavailable_locked() {
        let mut ids: std::collections::BTreeSet<_> =
            zones::REGIONS.iter().map(|&(_, id)| id).collect();
        ids.extend(zones::ZONES.iter().map(|zone| zone.track));
        ids.extend(automatic_tracks());
        ids.extend(QUEST_TRACKS.iter().map(|&(_, id)| id));
        // Successful POH, MTA room and invited Champion's Challenge entry.
        ids.extend([454, 525, 533, 534, 535, 541, WARRIORS_GUILD_TRACK]);
        let named: std::collections::BTreeSet<_> = ids
            .into_iter()
            .filter(|&id| track_metadata(id).is_some())
            .collect();
        assert_eq!(named.len(), 502);
        assert!(!named.contains(&556));
        assert!(!named.contains(&557));
        assert!(named.contains(&420));
        assert!(named.contains(&525));
        let pairs: std::collections::BTreeSet<_> = QUEST_TRACKS.iter().copied().collect();
        assert_eq!(pairs.len(), QUEST_TRACKS.len());
        for &(quest, _) in QUEST_TRACKS {
            // Dragon Slayer belongs to the original classic quest module.
            assert!(
                quest == 18 || crate::adventures::find(quest).is_some(),
                "quest {quest}"
            );
        }
    }

    #[test]
    fn unlock_snapshot_round_trips_archive_ids_and_rejects_partial_ids() {
        let ids = [0, 16, 62, 255, 256, u16::MAX].into();
        let encoded = frame(&ids);
        assert_eq!(encoded[0], UNLOCKS);
        assert_eq!(decode(&encoded[1..]), Some(ids));
        assert_eq!(frame(&Default::default()), [UNLOCKS]);
        assert_eq!(decode(&[]), Some(Default::default()));
        assert_eq!(decode(&[0]), None);
        assert_eq!(decode(&[0, 1, 0]), None);
        assert_eq!(decode(&[0, 16, 0, 16]), Some([16].into()));
    }

    #[test]
    fn unlock_snapshot_fits_the_variable_length_frame_limit() {
        let ids = (0..=u16::MAX).collect();
        let encoded = frame(&ids);
        assert_eq!(encoded.len(), 1 + 32767 * 2);
        let decoded = decode(&encoded[1..]).unwrap();
        assert_eq!(decoded.len(), 32767);
        assert_eq!(decoded.last(), Some(&32766));
    }
}

/// Server-to-client snapshot of unlocked archive IDs. No client unlock requests.
pub const UNLOCKS: u8 = 129;
/// WarriorsGuild.java grants this metadata entry after an eligible door action.
pub const WARRIORS_GUILD_TRACK: u16 = 634;
/// Completed quest save keys and archive IDs. Factual associations from
/// dumps/530/music_location_unlocks.txt at the revision pinned in zones.rs.
/// Our surface quests grant these at completion, including dungeon themes.
pub const QUEST_TRACKS: &[(u8, u16)] = &[
    (18, 25),
    (200, 25), // Elvarg and The Grand Tree
    (20, 187),
    (22, 425), // Death Plateau, Recruitment Drive
    (25, 379),
    (25, 519),
    (25, 520), // Shadow of the Storm
    (29, 45),
    (30, 420), // The Lost Tribe, goblin mines below Lumbridge
    (31, 397),
    (31, 398),
    (33, 565),
    (33, 600),
    (33, 602), // Anger, confusion and fear in A Soul's Bane
    (34, 250), // Surok's Theme after What Lies Below
    (37, 470), // Digsite, Tears and Two Cats
    (44, 295),
    (44, 316), // Fremennik Trials
    (46, 216), // Espionage during Cold War
    (48, 304),
    (48, 308),
    (48, 311), // Monkey Madness
    (51, 103),
    (54, 102),
    (58, 478),
    (61, 63), // Waterfall, Clock Tower, Hazeel, Ikov
    (65, 88),
    (66, 202), // Elemental Workshop I and II
    (71, 579),
    (71, 585),
    (71, 589),
    (71, 584),
    (71, 581), // While Guthix Sleeps
    (207, 378),
    (209, 384),
    (209, 388), // The Golem and Icthlarin's Little Helper
];
pub fn frame(tracks: &std::collections::BTreeSet<u16>) -> Vec<u8> {
    let mut bytes = vec![UNLOCKS];
    for id in tracks.iter().take(32767) {
        bytes.extend(id.to_be_bytes());
    }
    bytes
}
pub fn decode(payload: &[u8]) -> Option<std::collections::BTreeSet<u16>> {
    let chunks = payload.chunks_exact(2);
    if !chunks.remainder().is_empty() {
        return None;
    }
    Some(chunks.map(|c| u16::from_be_bytes([c[0], c[1]])).collect())
}
