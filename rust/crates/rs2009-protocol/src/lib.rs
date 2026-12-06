use thiserror::Error;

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
}

/// Big-endian RS2 packet writer matching the RT4 530 client buffer layout.
#[derive(Debug, Default, Clone)]
pub struct PacketWriter {
    buf: Vec<u8>,
}

impl PacketWriter {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn write_u8(&mut self, value: u8) {
        self.buf.push(value);
    }

    pub fn write_u16(&mut self, value: u16) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_u32(&mut self, value: u32) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_u64(&mut self, value: u64) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    /// Writes a NUL-terminated ASCII/JSTR string (RS2 530 jagstr format).
    pub fn write_cstr(&mut self, s: &str) {
        self.buf.extend_from_slice(s.as_bytes());
        self.buf.push(0);
    }

    /// Writes a smart 1-or-2 byte unsigned integer (0..127 -> 1 byte, 128..32767 -> 2 bytes | 0x8000).
    pub fn write_smart(&mut self, value: u16) {
        if value < 128 {
            self.write_u8(value as u8);
        } else {
            self.write_u16(value | 0x8000);
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.buf
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

/// Big-endian RS2 packet reader.
#[derive(Debug, Clone)]
pub struct PacketReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> PacketReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn read_u8(&mut self) -> Result<u8, ProtocolError> {
        if self.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow {
                needed: 1,
                available: self.remaining(),
            });
        }
        let v = self.buf[self.pos];
        self.pos += 1;
        Ok(v)
    }

    pub fn read_u16(&mut self) -> Result<u16, ProtocolError> {
        if self.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow {
                needed: 2,
                available: self.remaining(),
            });
        }
        let v = u16::from_be_bytes([self.buf[self.pos], self.buf[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    pub fn read_u32(&mut self) -> Result<u32, ProtocolError> {
        if self.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow {
                needed: 4,
                available: self.remaining(),
            });
        }
        let v = u32::from_be_bytes([
            self.buf[self.pos],
            self.buf[self.pos + 1],
            self.buf[self.pos + 2],
            self.buf[self.pos + 3],
        ]);
        self.pos += 4;
        Ok(v)
    }
}

/// ISAAC stream cipher used by RuneScape 2 (rev 530) to obfuscate packet opcodes.
#[derive(Debug, Clone)]
pub struct IsaacCipher {
    results: [u32; 256],
    memory: [u32; 256],
    count: usize,
    acc: u32,
    last: u32,
    counter: u32,
}

impl IsaacCipher {
    pub fn new(seed: [u32; 4]) -> Self {
        let mut cipher = Self {
            results: [0; 256],
            memory: [0; 256],
            count: 0,
            acc: 0,
            last: 0,
            counter: 0,
        };
        for (i, &val) in seed.iter().enumerate() {
            cipher.results[i] = val;
        }
        cipher.init(true);
        cipher
    }

    pub fn next_u32(&mut self) -> u32 {
        if self.count == 0 {
            self.isaac();
            self.count = 255;
        } else {
            self.count -= 1;
        }
        self.results[self.count]
    }

    fn isaac(&mut self) {
        self.counter = self.counter.wrapping_add(1);
        self.last = self.last.wrapping_add(self.counter);
        for i in 0..256 {
            let x = self.memory[i];
            self.acc ^= match i & 3 {
                0 => self.acc << 13,
                1 => self.acc >> 6,
                2 => self.acc << 2,
                _ => self.acc >> 16,
            };
            self.acc = self.memory[(i + 128) & 0xff].wrapping_add(self.acc);
            let y = self.memory[((x >> 2) & 0xff) as usize]
                .wrapping_add(self.acc)
                .wrapping_add(self.last);
            self.memory[i] = y;
            self.last = self.memory[((y >> 10) & 0xff) as usize].wrapping_add(x);
            self.results[i] = self.last;
        }
    }

    fn init(&mut self, use_seed: bool) {
        let mut s = [0x9e37_79b9_u32; 8];
        for _ in 0..4 {
            mix(&mut s);
        }
        for i in (0..256).step_by(8) {
            if use_seed {
                for j in 0..8 {
                    s[j] = s[j].wrapping_add(self.results[i + j]);
                }
            }
            mix(&mut s);
            self.memory[i..i + 8].copy_from_slice(&s);
        }
        if use_seed {
            for i in (0..256).step_by(8) {
                for j in 0..8 {
                    s[j] = s[j].wrapping_add(self.memory[i + j]);
                }
                mix(&mut s);
                self.memory[i..i + 8].copy_from_slice(&s);
            }
        }
        self.isaac();
        self.count = 256;
    }
}

fn mix(s: &mut [u32; 8]) {
    s[0] ^= s[1] << 11; s[3] = s[3].wrapping_add(s[0]); s[1] = s[1].wrapping_add(s[2]);
    s[1] ^= s[2] >> 2;  s[4] = s[4].wrapping_add(s[1]); s[2] = s[2].wrapping_add(s[3]);
    s[2] ^= s[3] << 8;  s[5] = s[5].wrapping_add(s[2]); s[3] = s[3].wrapping_add(s[4]);
    s[3] ^= s[4] >> 16; s[6] = s[6].wrapping_add(s[3]); s[4] = s[4].wrapping_add(s[5]);
    s[4] ^= s[5] << 10; s[7] = s[7].wrapping_add(s[4]); s[5] = s[5].wrapping_add(s[6]);
    s[5] ^= s[6] >> 4;  s[0] = s[0].wrapping_add(s[5]); s[6] = s[6].wrapping_add(s[7]);
    s[6] ^= s[7] << 8;  s[1] = s[1].wrapping_add(s[6]); s[7] = s[7].wrapping_add(s[0]);
    s[7] ^= s[0] >> 9;  s[2] = s[2].wrapping_add(s[7]); s[0] = s[0].wrapping_add(s[1]);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandshakeFrame {
    LoginChallenge,
    Js5Update { revision: u32 },
    WorldListQuery,
}

pub fn decode_handshake(bytes: &[u8]) -> Result<HandshakeFrame, ProtocolError> {
    let mut reader = PacketReader::new(bytes);
    let opcode = reader.read_u8()?;
    match opcode {
        OPCODE_LOGIN_HANDSHAKE => {
            let _name_hash = reader.read_u8()?;
            Ok(HandshakeFrame::LoginChallenge)
        }
        OPCODE_JS5_HANDSHAKE => {
            let revision = reader.read_u32()?;
            if revision != CLIENT_REVISION {
                return Err(ProtocolError::UnsupportedRevision(revision));
            }
            Ok(HandshakeFrame::Js5Update { revision })
        }
        OPCODE_WORLD_LIST => Ok(HandshakeFrame::WorldListQuery),
        other => Err(ProtocolError::UnknownOpcode(other)),
    }
}

/// Encodes a single-world RS2 530 World List response for `wl_port = 43595`.
pub fn encode_singleplayer_world_list(
    world_id: u16,
    activity: &str,
    members: bool,
    player_count: u16,
) -> Vec<u8> {
    let mut payload = PacketWriter::new();
    payload.write_u8(1); // world list update flag
    payload.write_u8(1); // country count
    payload.write_smart(0); // country id
    payload.write_cstr("Localhost");
    payload.write_smart(world_id); // min world id
    payload.write_smart(world_id); // max world id
    payload.write_smart(1); // active worlds count

    payload.write_smart(world_id);
    payload.write_u8(0); // country index
    payload.write_u32(if members { 0x1 } else { 0x0 }); // members flag
    payload.write_cstr(activity);
    payload.write_cstr("127.0.0.1");

    // Player count trailer
    payload.write_u8(1);
    payload.write_smart(world_id);
    payload.write_u16(player_count);

    let mut frame = PacketWriter::new();
    frame.write_u8(0); // status OK
    frame.write_u16(payload.as_bytes().len() as u16);
    let mut bytes = frame.into_bytes();
    bytes.extend_from_slice(payload.as_bytes());
    bytes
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
    fn isaac_is_deterministic_for_seed() {
        let mut a = IsaacCipher::new([1, 2, 3, 4]);
        let mut b = IsaacCipher::new([1, 2, 3, 4]);
        assert_eq!(a.next_u32(), b.next_u32());
        assert_eq!(a.next_u32(), b.next_u32());
    }
}
