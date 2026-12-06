//! World list packet (opcode 255) — served on `wl_port` (5555).
//!
//! 508-family layout (self-consistent; 530 descends from it):
//! `[status u8][payload_len u16]` then payload:
//! * `[1]` world-list update flag
//! * `[1]` country count, then per country `[smart id][C-string name]`
//! * `[smart min_world][smart max_world][smart world_count]`
//! * per world: `[smart id][u8 country_index][u32 members flag]`
//!   `[C-string activity][C-string address]`
//! * player-count trailer: `[u8 count]` then per world
//!   `[smart id][u16 players]`

use super::{
    buffer::{PacketReader, PacketWriter},
    ProtocolError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldEntry {
    pub id: u16,
    pub country_index: u8,
    pub members: bool,
    pub activity: String,
    pub address: String,
    pub players: u16,
}

/// Encodes a single-world world-list response (offline singleplayer).
pub fn encode_singleplayer_world_list(
    world_id: u16,
    activity: &str,
    members: bool,
    player_count: u16,
) -> Vec<u8> {
    let mut payload = PacketWriter::new();
    payload.write_u8(1); // world list update flag
    payload.write_u8(1); // country count
    payload.write_smart(0); // country id (0 = "Localhost")
    payload.write_jagstr("Localhost");
    payload.write_smart(world_id); // min world id
    payload.write_smart(world_id); // max world id
    payload.write_smart(1); // active worlds count

    payload.write_smart(world_id);
    payload.write_u8(0); // country index
    payload.write_u32(if members { 0x1 } else { 0x0 }); // members flag
    payload.write_jagstr(activity);
    payload.write_jagstr("127.0.0.1");

    // Player count trailer
    payload.write_u8(1);
    payload.write_smart(world_id);
    payload.write_u16(player_count);

    let mut frame = PacketWriter::new();
    frame.write_u8(0); // status OK
    frame.write_u16(payload.len() as u16);
    let mut bytes = frame.into_bytes();
    bytes.extend_from_slice(payload.as_bytes());
    bytes
}

/// Decodes a single-world world-list response (client-side verification).
pub fn decode_singleplayer_world_list(
    bytes: &[u8],
) -> Result<(u8, WorldEntry), ProtocolError> {
    let mut r = PacketReader::new(bytes);
    let status = r.read_u8()?;
    let _len = r.read_u16()? as usize;
    let _update_flag = r.read_u8()?;
    let country_count = r.read_u8()?;
    for _ in 0..country_count {
        let _id = r.read_smart()?;
        let _name = r.read_jagstr()?;
    }
    let _min = r.read_smart()?;
    let _max = r.read_smart()?;
    let world_count = r.read_smart()?;
    if world_count != 1 {
        return Err(ProtocolError::InvalidPayload(format!(
            "expected 1 world, got {world_count}"
        )));
    }
    let id = r.read_smart()?;
    let country_index = r.read_u8()?;
    let members = r.read_u32()? != 0;
    let activity = r.read_jagstr()?;
    let address = r.read_jagstr()?;
    let count_entries = r.read_u8()?;
    let mut players = 0;
    for _ in 0..count_entries {
        let _wid = r.read_smart()?;
        players = r.read_u16()?;
    }
    Ok((
        status,
        WorldEntry {
            id: id as u16,
            country_index,
            members,
            activity,
            address,
            players,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_list_round_trip() {
        let bytes = encode_singleplayer_world_list(1, "2009Scape Classic.", true, 1);
        let (status, entry) = decode_singleplayer_world_list(&bytes).unwrap();
        assert_eq!(status, 0);
        assert_eq!(entry.id, 1);
        assert!(entry.members);
        assert_eq!(entry.activity, "2009Scape Classic.");
        assert_eq!(entry.address, "127.0.0.1");
        assert_eq!(entry.players, 1);
    }

    #[test]
    fn world_list_non_members_flag() {
        let bytes = encode_singleplayer_world_list(2, "Free", false, 0);
        let (_, entry) = decode_singleplayer_world_list(&bytes).unwrap();
        assert_eq!(entry.id, 2);
        assert!(!entry.members);
    }
}
