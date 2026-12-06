//! Game packet opcodes (rev 530 family) and small frame builders.
//!
//! Opcodes follow the documented 508 line (530 descends from it). A frame is
//! `[opcode][payload]` — the ISAAC-obfuscated opcode is applied by the net
//! layer (`rs2009-server::net`), not here, so builders can be unit-tested
//! without ciphers.

/// Server → client: chat message to display.
pub const OPCODE_MESSAGE: u8 = 218;
/// Server → client: log the player out.
pub const OPCODE_LOGOUT: u8 = 104;
/// Server → client: full skill update (level + xp).
pub const OPCODE_SKILLS: u8 = 217;
/// Server → client: run energy percentage.
pub const OPCODE_RUN_ENERGY: u8 = 99;
/// Server → client: system update countdown.
pub const OPCODE_SYSTEM_UPDATE: u8 = 8;

/// Skill id constants for [`encode_skill_update`].
pub mod skill_id {
    pub const ATTACK: usize = 0;
    pub const DEFENCE: usize = 1;
    pub const STRENGTH: usize = 2;
    pub const HITPOINTS: usize = 3;
    pub const RANGED: usize = 4;
    pub const PRAYER: usize = 5;
    pub const MAGIC: usize = 6;
    pub const COOKING: usize = 7;
    pub const WOODCUTTING: usize = 8;
    pub const FLETCHING: usize = 9;
    pub const FISHING: usize = 10;
    pub const FIREMAKING: usize = 11;
    pub const CRAFTING: usize = 12;
    pub const SMITHING: usize = 13;
    pub const MINING: usize = 14;
    pub const HERBLORE: usize = 15;
    pub const AGILITY: usize = 16;
    pub const THIEVING: usize = 17;
    pub const SLAYER: usize = 18;
    pub const FARMING: usize = 19;
    pub const RUNECRAFTING: usize = 20;
    pub const CONSTRUCTION: usize = 21;
    pub const HUNTER: usize = 22;
    pub const SUMMONING: usize = 23;
    /// 24 skills total (rev 530, including Summoning).
    pub const COUNT: usize = 24;
}

/// Builds a chat message frame: `[opcode][smart len][jagstr10]`.
pub fn encode_message(text: &str) -> Vec<u8> {
    let mut w = super::buffer::PacketWriter::new();
    w.write_u8(OPCODE_MESSAGE);
    w.write_smart(text.len() as u16);
    w.write_jagstr10(text);
    w.into_bytes()
}

/// Builds the logout frame: `[opcode]` (no payload).
pub fn encode_logout() -> Vec<u8> {
    vec![OPCODE_LOGOUT]
}

/// Builds a full skill update frame: `[opcode][skill u8][level u8][xp i32]`.
pub fn encode_skill_update(skill: usize, level: u8, xp: i32) -> Vec<u8> {
    let mut w = super::buffer::PacketWriter::new();
    w.write_u8(OPCODE_SKILLS);
    w.write_u8(skill as u8);
    w.write_u8(level);
    w.write_i32(xp);
    w.into_bytes()
}

/// Builds the run-energy frame: `[opcode][energy u8]` (0..100).
pub fn encode_run_energy(energy: u8) -> Vec<u8> {
    let mut w = super::buffer::PacketWriter::new();
    w.write_u8(OPCODE_RUN_ENERGY);
    w.write_u8(energy);
    w.into_bytes()
}

/// Builds the system-update frame: `[opcode][u16 seconds]`.
pub fn encode_system_update(seconds: u16) -> Vec<u8> {
    let mut w = super::buffer::PacketWriter::new();
    w.write_u8(OPCODE_SYSTEM_UPDATE);
    w.write_u16(seconds);
    w.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::PacketReader;

    #[test]
    fn message_frame_layout() {
        let bytes = encode_message("Welcome to 2009Scape.");
        assert_eq!(bytes[0], OPCODE_MESSAGE);
        // "Welcome to 2009Scape." = 21 chars -> smart 21 (1 byte)
        assert_eq!(bytes[1], 21);
        assert_eq!(&bytes[2..bytes.len() - 1], b"Welcome to 2009Scape.");
        assert_eq!(*bytes.last().unwrap(), 10);
    }

    #[test]
    fn skill_frame_round_trip() {
        let bytes = encode_skill_update(skill_id::STRENGTH, 99, 13_034_431);
        let mut r = PacketReader::new(&bytes);
        assert_eq!(r.read_u8().unwrap(), OPCODE_SKILLS);
        assert_eq!(r.read_u8().unwrap(), skill_id::STRENGTH as u8);
        assert_eq!(r.read_u8().unwrap(), 99);
        assert_eq!(r.read_i32().unwrap(), 13_034_431);
    }

    #[test]
    fn small_frames() {
        assert_eq!(encode_logout(), vec![OPCODE_LOGOUT]);
        let energy = encode_run_energy(100);
        assert_eq!(energy, vec![OPCODE_RUN_ENERGY, 100]);
        let sysupd = encode_system_update(600);
        assert_eq!(sysupd, vec![OPCODE_SYSTEM_UPDATE, 0x02, 0x58]);
    }

    #[test]
    fn skill_count_matches_530() {
        // 24 skills in rev 530 (Summoning present)
        assert_eq!(skill_id::COUNT, 24);
        assert_eq!(skill_id::SUMMONING, 23);
    }
}
