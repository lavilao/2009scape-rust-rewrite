//! Track names and the region→track mapping for area music (#55).
//!
//! Music ids are the 2009-era cache ids (index 6), verified against the
//! 400-engine track list; jingles live in index 11 (same packed format).
//! The area table covers the seeded Lumbridge world — rectangles in tile
//! coordinates, first match wins, searched top-down.

/// A named music track (index 6).
pub const fn track(id: u16, name: &'static str) -> (u16, &'static str) {
    (id, name)
}

/// Title jukebox entry. RT4 playback resolves `scape main` by name at runtime.
pub const SCAPE_MAIN: u16 = 0;

/// The jukebox list: the famous F2P-era tracks by cache id.
pub const JUKEBOX: &[(u16, &str)] = &[
    track(SCAPE_MAIN, "Scape Main (title)"),
    track(2, "Autumn Voyage"),
    track(6, "Jolly R"),
    track(8, "Wildwood"),
    track(12, "Long Way Home"),
    track(35, "Sea Shanty 2"),
    track(50, "Al Kharid"),
    track(54, "Scape Soft"),
    track(62, "Newbie Melody"),
    track(75, "Venture"),
    track(76, "Harmony"),
    track(92, "Sea Shanty"),
    track(101, "Gnome Village 2"),
    track(122, "Shine"),
    track(133, "The Tower"),
    track(145, "Yesteryear"),
    track(151, "Start"),
    track(157, "Medieval"),
    track(158, "Quest"),
    track(177, "Adventure"),
    track(179, "Underground"),
    track(188, "In the Manor"),
    track(189, "Wolf Mountain"),
    track(222, "Major Miner"),
    track(284, "Miscellania"),
];

/// One area-music rectangle: music plays while the player stands inside
/// (tile coordinates, inclusive).
pub struct AreaTrack {
    /// (min x, max x, min y, max y)
    pub rect: (u16, u16, u16, u16),
    pub track: u16,
}

/// Area music for the Lumbridge-seeded world. Rectangle order matters:
/// more specific areas first, the fallback last. Track ids follow the
/// 2009-era list (Lumbridge = Newbie Melody 62, Al Kharid desert = 50,
/// the wizards' tower = The Tower 133, the swamp = Troubled 183...).
pub const AREA_TRACKS: &[AreaTrack] = &[
    // Tutorial Island (surface and mine): original music_location_unlocks.txt.
    AreaTrack {
        rect: (3072, 3155, 3072, 3134),
        track: 62,
    },
    AreaTrack {
        rect: (3072, 3135, 9472, 9535),
        track: 62,
    },
    // the castle and town
    AreaTrack {
        rect: (3200, 3260, 3190, 3260),
        track: 62, // Newbie Melody
    },
    // the swamp south of the town: darker
    AreaTrack {
        rect: (3130, 3260, 3130, 3189),
        track: 183, // Troubled
    },
    // Wizards' Tower direction (west swamp): The Tower
    AreaTrack {
        rect: (3100, 3129, 3140, 3200),
        track: 133, // The Tower
    },
    // east of the river: Al Kharid desert vibe
    AreaTrack {
        rect: (3261, 3400, 3100, 3300),
        track: 50, // Al Kharid
    },
    // everything else around town keeps the town theme
    AreaTrack {
        rect: (3100, 3400, 3100, 3300),
        track: 62, // Newbie Melody
    },
];

/// The track for a tile position (area music).
pub fn area_track(x: u16, y: u16) -> u16 {
    for area in AREA_TRACKS {
        let (min_x, max_x, min_y, max_y) = area.rect;
        if x >= min_x && x <= max_x && y >= min_y && y <= max_y {
            return area.track;
        }
    }
    62 // Newbie Melody — the world default
}

/// A named jingle (index 11).
pub mod jingle {
    /// Mining Level Up! — the verified cache id (index 11).
    pub const LEVEL_UP: u16 = 53;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lumbridge_town_plays_newbie_melody() {
        assert_eq!(area_track(3222, 3218), 62);
    }

    #[test]
    fn swamp_plays_troubled() {
        assert_eq!(area_track(3200, 3160), 183);
        assert_eq!(area_track(3222, 3150), 183);
    }

    #[test]
    fn tower_area_plays_the_tower() {
        assert_eq!(area_track(3110, 3170), 133);
    }

    #[test]
    fn east_of_the_river_plays_al_kharid() {
        assert_eq!(area_track(3280, 3200), 50);
    }

    #[test]
    fn jukebox_ids_are_unique() {
        let mut ids: Vec<u16> = JUKEBOX.iter().map(|(id, _)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), JUKEBOX.len());
    }
}
