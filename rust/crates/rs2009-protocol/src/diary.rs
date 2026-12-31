//! Native achievement diary snapshots. Only a tier id can be sent upstream.
use serde::{Deserialize, Serialize};

pub const CLAIM: u8 = 124;
pub const JOURNAL: u8 = 125;
pub const TIERS: [&str; 4] = ["Easy", "Medium", "Hard", "Elite"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    pub name: String,
    pub tiers: [Tier; 4],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tier {
    pub id: u8,
    pub tasks: [(String, bool); 2],
    pub claimed: bool,
    pub reward: String,
}

impl Tier {
    pub fn complete(&self) -> bool {
        self.tasks.iter().all(|(_, done)| *done)
    }
}

pub fn journal(areas: &[Area]) -> Vec<u8> {
    let mut frame = vec![JOURNAL];
    serde_json::to_writer(&mut frame, areas).expect("diary snapshot");
    frame
}

pub fn claim(id: u8) -> Vec<u8> {
    vec![CLAIM, id]
}

/// Item ids, display names and worn slots from game/data/item_configs.json.
/// The cache-less server and client use the same fallback labels.
pub const GEAR: &[(u16, &str, u8)] = &[
    (13560, "Explorer's ring 1", 12),
    (13561, "Explorer's ring 2", 12),
    (13562, "Explorer's ring 3", 12),
    (11136, "Karamja gloves 1", 9),
    (11138, "Karamja gloves 2", 9),
    (11140, "Karamja gloves 3", 9),
    (14571, "Fremennik sea boots 1", 10),
    (14572, "Fremennik sea boots 2", 10),
    (14573, "Fremennik sea boots 3", 10),
    (11756, "Varrock armour 1", 4),
    (11757, "Varrock armour 2", 4),
    (11758, "Varrock armour 3", 4),
    (14577, "Falador shield 1", 5),
    (14578, "Falador shield 2", 5),
    (14579, "Falador shield 3", 5),
    (14631, "Seer's headband", 0),
    (14632, "Enhanced excalibur", 3),
];

pub fn item_label(id: u16) -> Option<&'static str> {
    match id {
        13227 => Some("Mysterious lamp"),
        11137
        | 11139
        | 11141
        | 11753..=11755
        | 11185..=11187
        | 14574..=14576
        | 14580..=14582
        | 14633..=14635 => Some("Antique lamp"),
        _ => GEAR.iter().find(|row| row.0 == id).map(|row| row.1),
    }
}
