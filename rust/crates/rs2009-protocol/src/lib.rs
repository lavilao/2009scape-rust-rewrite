//! RS2 (RuneScape 2, rev 530 family) protocol primitives.
//!
//! Modules:
//! * [`buffer`] — packet buffer with the RS2 endianness zoo (BE, LE,
//!   middle-endian, 24-bit, smart types, bit access)
//! * [`isaac`] — ISAAC stream cipher with the verified +50 rule
//! * [`js5`] — the JS5 update/file server protocol (port 43593)
//! * [`login`] — the login handshake and login block (ports 43594/5555)
//! * [`worldlist`] — world list packet encoding
//! * [`packets`] — game packet opcodes and small frame builders
//! * [`cache`] — on-disk cache reader (dat2/idxN, containers, reference
//!   tables, 32-bit jag name hash) and terrain (`mX_Y`) decoding
//!
//! Honesty note on the protocol line: the 530 client's exact wire layout is
//! not fully documented publicly; this crate follows the *documented 508
//! family* layouts (which 530 descends from) and marks every such spot with
//! comments. The cache/terrain formats in [`cache`] were validated
//! byte-for-byte against a real 530 cache (OpenRS2 archive build 530,
//! 2009-02-01).

pub mod activities;
pub mod adventures;
pub mod appearance;
pub mod arenas;
pub mod bank;
pub mod buffer;
pub mod cache;
pub mod capes;
pub mod competition;
pub mod construction;
pub mod diary;
pub mod exchange;
pub mod hunter;
pub mod interfaces;
pub mod isaac;
pub mod item;
pub mod js5;
pub mod login;
pub mod magic;
pub mod model;
pub mod music;
pub mod music_tracks;
pub mod npc_combat;
pub mod options;
pub mod packets;
pub mod rt4;
pub mod skilling_games;
pub mod social;
pub mod summoning;
pub mod trails;
pub mod worldlist;

pub use buffer::{PacketReader, PacketWriter};
pub use cache::{
    decode_terrain, decompress_container, jag_name_hash, DiskCache, RefTable, TerrainChunk,
    TerrainTile, COMPRESSION_BZIP2, COMPRESSION_GZIP, COMPRESSION_NONE,
};
pub use isaac::IsaacCipher;
pub use js5::{decode_js5_request, encode_js5_response, Js5Request};
pub use login::{decode_handshake, HandshakeFrame, LoginBlock, LoginBlockBuilder};
pub use model::{
    decode_bas_def, decode_frame, decode_framemap, decode_loc_def, decode_model, decode_npc_def,
    decode_seq_def, BasDef, FrameDef, Framemap, LocDef, ModelData, NpcDef, SeqDef, Skeleton,
};
pub use worldlist::{decode_singleplayer_world_list, encode_singleplayer_world_list, WorldEntry};

use thiserror::Error;

/// Client revision this rewrite targets (2009Scape singleplayer: rev 530).
pub const CLIENT_REVISION: u32 = 530;

pub const OPCODE_LOGIN_HANDSHAKE: u8 = 14;
pub const OPCODE_JS5_HANDSHAKE: u8 = 15;
pub const OPCODE_LOGIN_NEW: u8 = 16;
pub const OPCODE_LOGIN_RECONNECT: u8 = 18;
pub const OPCODE_WORLD_LIST: u8 = 255;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("Unexpected end of packet buffer (needed {needed} bytes, had {available})")]
    BufferUnderflow { needed: usize, available: usize },
    #[error("Unsupported client revision {0} (expected {CLIENT_REVISION})")]
    UnsupportedRevision(u32),
    #[error("Unknown handshake opcode: 0x{0:02X}")]
    UnknownOpcode(u8),
    #[error("Invalid packet payload: {0}")]
    InvalidPayload(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_js5_530_handshake() {
        let mut w = PacketWriter::new();
        w.write_u8(OPCODE_JS5_HANDSHAKE);
        w.write_u32(530);
        assert_eq!(
            decode_handshake(w.as_bytes()).unwrap(),
            HandshakeFrame::Js5Update { revision: 530 }
        );
    }

    #[test]
    fn decodes_login_challenge_handshake() {
        let mut w = PacketWriter::new();
        w.write_u8(OPCODE_LOGIN_HANDSHAKE);
        w.write_u8(0x6b); // name hash of "test"
        assert_eq!(
            decode_handshake(w.as_bytes()).unwrap(),
            HandshakeFrame::LoginChallenge
        );
    }
}

pub mod texture;
pub mod tutorial;
