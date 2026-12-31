//! Bank settings travel separately from inventory snapshots and public chat.
use serde::{Deserialize, Serialize};

pub const CONTROL: u8 = 116;
pub const STATUS: u8 = 117;
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    Select(u8),
    Rename(u8, String),
    Assign(u8, u8),
    Move(u8, u8),
    Release(u8),
    Insert,
    Placeholders,
    Notes,
    DepositPack,
    DepositBox,
    SetPin(String),
    Unlock(String),
    DeletePin,
    KeepPin,
}
impl std::fmt::Debug for Control {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Bank control")
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub tabs: [String; 9],
    pub selected: u8,
    pub assigned: Vec<u8>,
    pub insert: bool,
    pub placeholders: bool,
    pub noted: bool,
    pub deposit_only: bool,
    pub protected: bool,
    pub locked: bool,
    pub deletion_days: Option<u64>,
}
pub fn frame(op: u8, value: &impl Serialize) -> Vec<u8> {
    let mut buf = vec![op];
    serde_json::to_writer(&mut buf, value).unwrap();
    buf
}
