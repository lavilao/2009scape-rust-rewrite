//! Private farming state. Keys are patch varbits, not indices into the server's
//! site list. All times use Unix seconds so growth continues across a restart.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Farm {
    #[serde(default)]
    pub bins: BTreeMap<u16, Bin>,
    pub plots: BTreeMap<u16, Plot>,
    pub tools: BTreeMap<u16, u32>,
    pub seedlings: Vec<(u16, u64)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Health {
    #[default]
    Healthy,
    Diseased,
    Dead,
}

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plot {
    pub seed: u16,
    /// Number of weed layers removed on a vacant patch, or growth stage after planting.
    pub stage: u8,
    pub next: u64,
    pub health: Health,
    pub compost: u8,
    pub watered: bool,
    pub protected: bool,
    pub checked: bool,
    pub remaining: u8,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bin {
    pub amount: u8,
    pub product: u16,
    pub ready: u64,
}
