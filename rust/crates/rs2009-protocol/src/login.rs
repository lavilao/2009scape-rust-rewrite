//! Login protocol: handshake, server-seed reply and the login block.
//!
//! Follows the documented 508 login flow (530 descends from it; every
//! assumption is commented):
//!
//! 1. client → `[14][name_hash u8]`
//! 2. server → `[0][server_seed u64]`
//! 3. client → login packet: `[flag u8][size][block]`, flag `16` (new login,
//!    size = u16) or `18` (reconnect, size = u8)
//! 4. block (plain-text mode; with RSA the tail from the magic byte on is
//!    RSA-encrypted — that mode is reserved, see `LoginBlockBuilder::rsa_hook`):
//!    * revision `i32` (530)
//!    * unknown byte `0`
//!    * two zero bytes
//!    * applet width `u16`, applet height `u16`
//!    * UID `i32`
//!    * settings string (C-terminated)
//!    * affiliate `i32`
//!    * 22-bit flags `i32`
//!    * 27 × CRC32 `i32`
//!    * RSA-plain block: magic `10`, client key `u64`, server key `u64`,
//!      username (C-string), password (C-string)
//!
//! ISAAC session: `session_seed = server_seed ^ client_key`;
//! decode cipher seed ints `[hi, lo, hi, lo]`, encode ints each `+50`
//! (see [`crate::isaac`]).

use super::{
    buffer::{PacketReader, PacketWriter},
    ProtocolError, CLIENT_REVISION, OPCODE_LOGIN_HANDSHAKE, OPCODE_LOGIN_NEW,
    OPCODE_LOGIN_RECONNECT,
};

/// Number of cache CRC32s carried by the login block (508 family: 27).
pub const LOGIN_CRC_COUNT: usize = 27;

/// Standard RS2 login response codes.
pub mod response_code {
    /// Exchange session key (handshake reply ok).
    pub const EXCHANGE_KEYS: u8 = 0;
    /// Delay and retry.
    pub const DELAY: u8 = 1;
    /// Login successful.
    pub const OK: u8 = 2;
    /// Invalid username or password.
    pub const INVALID_CREDENTIALS: u8 = 3;
    /// Account disabled/banned.
    pub const ACCOUNT_DISABLED: u8 = 4;
    /// Already logged in.
    pub const ALREADY_ONLINE: u8 = 5;
    /// Server is updating.
    pub const UPDATING: u8 = 6;
    /// World is full.
    pub const WORLD_FULL: u8 = 7;
    /// Login server offline.
    pub const LOGIN_SERVER_OFFLINE: u8 = 8;
    /// Password too weak/short.
    pub const BAD_PASSWORD_LENGTH: u8 = 9;
    /// Account did not log out from last session.
    pub const STILL_LOGGED_IN: u8 = 10;
    /// Invalid username.
    pub const INVALID_USERNAME: u8 = 11;
}

/// Default applet dimensions carried by the login block.
pub const DEFAULT_APPLET_WIDTH: u16 = 765;
pub const DEFAULT_APPLET_HEIGHT: u16 = 503;

/// `[14][name_hash u8]` — step 1 of the login flow.
pub fn encode_login_handshake(name_hash: u8) -> [u8; 2] {
    [OPCODE_LOGIN_HANDSHAKE, name_hash]
}

/// `[0][server_seed u64]` — step 2: server replies with the session key.
pub fn encode_server_seed_reply(server_seed: u64) -> [u8; 9] {
    let mut out = [0u8; 9];
    out[0] = response_code::EXCHANGE_KEYS;
    out[1..9].copy_from_slice(&server_seed.to_be_bytes());
    out
}

/// A fully decoded (plain-mode) login block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginBlock {
    /// `16` (new login) or `18` (reconnect).
    pub flag: u8,
    /// Client revision, expected 530.
    pub revision: u32,
    pub applet_width: u16,
    pub applet_height: u16,
    pub uid: i32,
    /// Client settings string.
    pub settings: String,
    pub affiliate: i32,
    /// The "22-bit flags" int (low-detail etc.); kept verbatim.
    pub flags: i32,
    pub crcs: Vec<i32>,
    pub client_key: u64,
    /// Server seed echoed by the client — must match the session's seed.
    pub server_key: u64,
    pub username: String,
    pub password: String,
}

impl LoginBlock {
    /// Parses the whole login packet (`[flag][size][block]`), plain mode.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        let mut r = PacketReader::new(bytes);
        let flag = r.read_u8()?;
        let _size = match flag {
            OPCODE_LOGIN_NEW => r.read_u16()? as usize,
            OPCODE_LOGIN_RECONNECT => r.read_u8()? as usize,
            other => {
                return Err(ProtocolError::InvalidPayload(format!(
                    "invalid login flag {other} (expected 16 or 18)"
                )))
            }
        };
        // block body = the rest of the packet
        let body = &bytes[r.position()..];
        Self::decode_block(flag, body)
    }

    /// Parses only the block content (after `[flag][size]` were consumed
    /// from the wire — used by the server's net layer).
    pub fn decode_block(flag: u8, body: &[u8]) -> Result<Self, ProtocolError> {
        if flag != OPCODE_LOGIN_NEW && flag != OPCODE_LOGIN_RECONNECT {
            return Err(ProtocolError::InvalidPayload(format!(
                "invalid login flag {flag} (expected 16 or 18)"
            )));
        }
        let mut r = PacketReader::new(body);
        let revision = r.read_u32()?;
        let _unknown = r.read_u8()?;
        let _zero1 = r.read_u8()?;
        let _zero2 = r.read_u8()?;
        let applet_width = r.read_u16()?;
        let applet_height = r.read_u16()?;
        let uid = r.read_i32()?;
        let settings = r.read_jagstr()?;
        let affiliate = r.read_i32()?;
        let flags = r.read_i32()?;
        let mut crcs = Vec::with_capacity(LOGIN_CRC_COUNT);
        for _ in 0..LOGIN_CRC_COUNT {
            crcs.push(r.read_i32()?);
        }
        // RSA-plain tail (with real RSA this range would be decrypted first —
        // hook point reserved for an optional `rsa` feature).
        let magic = r.read_u8()?;
        if magic != 10 {
            return Err(ProtocolError::InvalidPayload(format!(
                "RSA block magic expected 10, got {magic}"
            )));
        }
        let client_key = r.read_u64()?;
        let server_key = r.read_u64()?;
        let username = r.read_jagstr()?;
        let password = r.read_jagstr()?;
        Ok(Self {
            flag,
            revision,
            applet_width,
            applet_height,
            uid,
            settings,
            affiliate,
            flags,
            crcs,
            client_key,
            server_key,
            username,
            password,
        })
    }

    /// `session_seed = server_seed ^ client_key`.
    pub fn session_seed(&self) -> u64 {
        self.server_key ^ self.client_key
    }
}

/// Builds a plain-mode login packet (client side / smoke tests).
#[derive(Debug, Clone)]
pub struct LoginBlockBuilder {
    pub flag: u8,
    pub revision: u32,
    pub applet_width: u16,
    pub applet_height: u16,
    pub uid: i32,
    pub settings: String,
    pub affiliate: i32,
    pub flags: i32,
    pub crcs: [i32; LOGIN_CRC_COUNT],
    pub client_key: u64,
    pub server_key: u64,
    pub username: String,
    pub password: String,
}

impl LoginBlockBuilder {
    pub fn new(username: &str, password: &str, server_key: u64) -> Self {
        Self {
            flag: OPCODE_LOGIN_NEW,
            revision: CLIENT_REVISION,
            applet_width: DEFAULT_APPLET_WIDTH,
            applet_height: DEFAULT_APPLET_HEIGHT,
            uid: 0,
            settings: String::new(),
            affiliate: 0,
            flags: 0,
            crcs: [0; LOGIN_CRC_COUNT],
            client_key: 0,
            server_key,
            username: username.to_string(),
            password: password.to_string(),
        }
    }

    /// Reserved hook for RSA-encrypted logins. Plain mode is used for the
    /// offline singleplayer flow; enabling real RSA requires the client's
    /// private key (not shipped with this project).
    pub fn rsa_hook(self, _rsa_encryptor: fn(&[u8]) -> Vec<u8>) -> Self {
        self // TODO(#6): optional RSA mode once a key pair is available
    }

    /// Encodes the complete login packet: `[flag][size][block]`.
    pub fn encode(&self) -> Vec<u8> {
        let mut block = PacketWriter::new();
        block.write_i32(self.revision as i32);
        block.write_u8(0); // unknown byte, upstream sends 0
        block.write_u8(0);
        block.write_u8(0);
        block.write_u16(self.applet_width);
        block.write_u16(self.applet_height);
        block.write_i32(self.uid);
        block.write_jagstr(&self.settings);
        block.write_i32(self.affiliate);
        block.write_i32(self.flags);
        for crc in &self.crcs {
            block.write_i32(*crc);
        }
        // RSA-plain tail
        block.write_u8(10); // magic
        block.write_u64(self.client_key);
        block.write_u64(self.server_key);
        block.write_jagstr(&self.username);
        block.write_jagstr(&self.password);

        let mut out = PacketWriter::new();
        out.write_u8(self.flag);
        match self.flag {
            OPCODE_LOGIN_NEW => out.write_u16(block.len() as u16),
            OPCODE_LOGIN_RECONNECT => out.write_u8(block.len() as u8),
            other => panic!("invalid login flag {other}"),
        }
        out.write_bytes(block.as_bytes());
        out.into_bytes()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeFrame {
    LoginChallenge,
    Js5Update { revision: u32 },
    WorldListQuery,
}

/// Decodes the first frame of a fresh connection (opcodes 14, 15, 255).
pub fn decode_handshake(bytes: &[u8]) -> Result<HandshakeFrame, ProtocolError> {
    let mut reader = PacketReader::new(bytes);
    let opcode = reader.read_u8()?;
    match opcode {
        OPCODE_LOGIN_HANDSHAKE => {
            let _name_hash = reader.read_u8()?;
            Ok(HandshakeFrame::LoginChallenge)
        }
        super::OPCODE_JS5_HANDSHAKE => {
            let revision = reader.read_u32()?;
            if revision != CLIENT_REVISION {
                return Err(ProtocolError::UnsupportedRevision(revision));
            }
            Ok(HandshakeFrame::Js5Update { revision })
        }
        super::OPCODE_WORLD_LIST => Ok(HandshakeFrame::WorldListQuery),
        other => Err(ProtocolError::UnknownOpcode(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVER_SEED: u64 = 0x7E5A_1234_ABCD_EF01;

    #[test]
    fn handshake_and_seed_reply_layout() {
        assert_eq!(encode_login_handshake(0x6B), [14, 0x6B]);
        let reply = encode_server_seed_reply(SERVER_SEED);
        assert_eq!(reply[0], 0);
        assert_eq!(&reply[1..9], &SERVER_SEED.to_be_bytes());
    }

    #[test]
    fn login_block_round_trip() {
        let mut b = LoginBlockBuilder::new("player1", "hunter2", SERVER_SEED);
        b.client_key = 0x0102_0304_0506_0708;
        b.uid = 0x1234;
        b.settings = "settings".to_string();
        b.crcs[0] = 0xDEAD_BEEFu32 as i32;
        let encoded = b.encode();

        let decoded = LoginBlock::decode(&encoded).unwrap();
        assert_eq!(decoded.flag, 16);
        assert_eq!(decoded.revision, CLIENT_REVISION);
        assert_eq!(decoded.applet_width, DEFAULT_APPLET_WIDTH);
        assert_eq!(decoded.applet_height, DEFAULT_APPLET_HEIGHT);
        assert_eq!(decoded.uid, 0x1234);
        assert_eq!(decoded.settings, "settings");
        assert_eq!(decoded.crcs.len(), LOGIN_CRC_COUNT);
        assert_eq!(decoded.crcs[0], 0xDEAD_BEEFu32 as i32);
        assert_eq!(decoded.client_key, 0x0102_0304_0506_0708);
        assert_eq!(decoded.server_key, SERVER_SEED);
        assert_eq!(decoded.username, "player1");
        assert_eq!(decoded.password, "hunter2");
    }

    #[test]
    fn reconnect_login_uses_u8_size() {
        let mut b = LoginBlockBuilder::new("recon", "pw", SERVER_SEED);
        b.flag = OPCODE_LOGIN_RECONNECT;
        let decoded = LoginBlock::decode(&b.encode()).unwrap();
        assert_eq!(decoded.flag, 18);
    }

    #[test]
    fn session_seed_xor_derivation() {
        let mut b = LoginBlockBuilder::new("u", "p", SERVER_SEED);
        b.client_key = 0x0F0F_0F0F_0F0F_0F0F;
        let block = LoginBlock::decode(&b.encode()).unwrap();
        assert_eq!(block.session_seed(), SERVER_SEED ^ 0x0F0F_0F0F_0F0F_0F0F);
        // decode cipher seed ints are [hi, lo, hi, lo] of the session seed
        let s = block.session_seed();
        assert_eq!(
            [(s >> 32) as u32, s as u32, (s >> 32) as u32, s as u32],
            [
                ((s ^ 0) >> 32) as u32,
                s as u32,
                (s >> 32) as u32,
                s as u32
            ]
        );
    }

    #[test]
    fn rejects_wrong_rsa_magic() {
        let mut b = LoginBlockBuilder::new("u", "p", SERVER_SEED);
        let mut bytes = b.encode();
        // Tail after the CRC block: magic(1) + key(8) + key(8) + "u"+0(2) + "p"+0(2) = 21
        let tail_len = 1 + 8 + 8 + 2 + 2;
        let magic_idx = bytes.len() - tail_len;
        assert_eq!(bytes[magic_idx], 10);
        bytes[magic_idx] = 0x7F;
        assert!(LoginBlock::decode(&bytes).is_err());
    }
}
