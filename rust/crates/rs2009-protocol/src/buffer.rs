//! RS2 packet buffer: big/little/middle-endian integers, 24-bit values,
//! smart types, byte transforms and bit access.
//!
//! Middle-endian layouts verified by byte-exact tests below:
//! * ME16: BE `[b0,b1]` → wire `[b1,b0]`
//! * ME32: BE `[b0,b1,b2,b3]` → wire `[b1,b0,b3,b2]` (adjacent pairs swapped)
//! * ME24: BE `[b0,b1,b2]` → wire `[b1,b0,b2]`

use super::ProtocolError;

/// Big-endian RS2 packet writer.
#[derive(Debug, Default, Clone)]
pub struct PacketWriter {
    buf: Vec<u8>,
    bit_pos: Option<usize>,
}

impl PacketWriter {
    pub fn new() -> Self {
        Self {
            buf: Vec::new(),
            bit_pos: None,
        }
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    // ---- plain bytes -------------------------------------------------------

    pub fn write_u8(&mut self, value: u8) {
        self.buf.push(value);
    }

    pub fn write_i8(&mut self, value: i8) {
        self.buf.push(value as u8);
    }

    pub fn write_bytes(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    // ---- big-endian --------------------------------------------------------

    pub fn write_u16(&mut self, value: u16) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_i16(&mut self, value: i16) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_u24(&mut self, value: u32) {
        let v = value & 0x00FF_FFFF;
        self.buf
            .extend_from_slice(&[(v >> 16) as u8, (v >> 8) as u8, v as u8]);
    }

    pub fn write_u32(&mut self, value: u32) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_i32(&mut self, value: i32) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_u64(&mut self, value: u64) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    // ---- little-endian -----------------------------------------------------

    pub fn write_u16_le(&mut self, value: u16) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub fn write_i16_le(&mut self, value: i16) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub fn write_u24_le(&mut self, value: u32) {
        let v = value & 0x00FF_FFFF;
        self.buf
            .extend_from_slice(&[v as u8, (v >> 8) as u8, (v >> 16) as u8]);
    }

    pub fn write_u32_le(&mut self, value: u32) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    // ---- middle-endian (adjacent byte pairs swapped) ------------------------

    /// ME16: BE bytes `[b0,b1]` written as `[b1,b0]`.
    pub fn write_u16_me(&mut self, value: u16) {
        let [b0, b1] = value.to_be_bytes();
        self.buf.extend_from_slice(&[b1, b0]);
    }

    /// ME32: BE bytes `[b0,b1,b2,b3]` written as `[b1,b0,b3,b2]`.
    pub fn write_u32_me(&mut self, value: u32) {
        let [b0, b1, b2, b3] = value.to_be_bytes();
        self.buf.extend_from_slice(&[b1, b0, b3, b2]);
    }

    /// ME24: BE bytes `[b0,b1,b2]` written as `[b1,b0,b2]`.
    pub fn write_u24_me(&mut self, value: u32) {
        let v = value & 0x00FF_FFFF;
        let b0 = (v >> 16) as u8;
        let b1 = (v >> 8) as u8;
        let b2 = v as u8;
        self.buf.extend_from_slice(&[b1, b0, b2]);
    }

    // ---- transformed bytes (RS2 byte transforms, named after the classic
    // client "add/neg/sub" helpers; round-trip tested) -----------------------

    /// `+128` transform (`C` in client deobs).
    pub fn write_u8_c(&mut self, value: u8) {
        self.buf.push(value.wrapping_add(128));
    }

    /// `128 - value` transform (`S`).
    pub fn write_u8_s(&mut self, value: u8) {
        self.buf.push(128u8.wrapping_sub(value));
    }

    /// `-value` transform (`I`).
    pub fn write_u8_i(&mut self, value: u8) {
        self.buf.push(value.wrapping_neg());
    }

    // ---- smart types ---------------------------------------------------------

    /// Unsigned smart: 1 byte for 0..128, else 2 bytes `| 0x8000`.
    pub fn write_smart(&mut self, value: u16) {
        if value < 128 {
            self.write_u8(value as u8);
        } else {
            self.write_u16(value | 0x8000);
        }
    }

    /// Signed smart: 1 byte for -64..64, else 2 bytes `-1 & 0x7FFF`.
    pub fn write_smart_signed(&mut self, value: i16) {
        if value >= 0 {
            self.write_u8(value as u8);
        } else {
            self.write_u16((-value as u16) | 0x8000);
        }
    }

    // ---- strings -------------------------------------------------------------

    /// JAG字符串 with C (NUL) terminator — `jagstr` in 508/530 clients.
    pub fn write_jagstr(&mut self, s: &str) {
        self.buf.extend_from_slice(s.as_bytes());
        self.buf.push(0);
    }

    /// JAG string with `10` terminator (used by newer 5xx packets).
    pub fn write_jagstr10(&mut self, s: &str) {
        self.buf.extend_from_slice(s.as_bytes());
        self.buf.push(10);
    }

    // ---- bit access ------------------------------------------------------------

    /// Switches the buffer into bit mode. Subsequent `write_bits` calls pack
    /// values bit-by-bit (used for movement/update packets).
    pub fn start_bit_access(&mut self) {
        self.bit_pos = Some(self.buf.len() * 8);
    }

    /// Writes `num_bits` (1..=32) of `value` at the current bit position.
    pub fn write_bits(&mut self, value: u32, num_bits: u8) {
        let pos = self
            .bit_pos
            .expect("call start_bit_access before write_bits");
        debug_assert!((1..=32).contains(&num_bits));
        let byte_count = ((pos + num_bits as usize) + 7) / 8;
        while self.buf.len() < byte_count {
            self.buf.push(0);
        }
        let mut bit_val = value & (u32::MAX >> (32 - num_bits as u32));
        let mut bit_pos = pos;
        for _ in 0..num_bits {
            let byte_idx = bit_pos / 8;
            let bit_idx = 7 - (bit_pos % 8);
            if bit_val & (1 << (num_bits - 1)) != 0 {
                self.buf[byte_idx] |= 1 << bit_idx;
            }
            bit_val <<= 1;
            bit_val &= u32::MAX >> (32 - num_bits as u32);
            bit_pos += 1;
        }
        self.bit_pos = Some(pos + num_bits as usize);
    }

    /// Ends bit mode, aligning to the next byte boundary.
    pub fn finish_bit_access(&mut self) {
        let pos = self
            .bit_pos
            .take()
            .expect("finish_bit_access without start");
        let byte_len = (pos + 7) / 8;
        self.buf.truncate(byte_len);
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.buf
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

/// RS2 packet reader with the matching endianness/transform set.
#[derive(Debug, Clone)]
pub struct PacketReader<'a> {
    buf: &'a [u8],
    pos: usize,
    bit_pos: Option<usize>,
}

impl<'a> PacketReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            bit_pos: None,
        }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], ProtocolError> {
        if self.remaining() < n {
            return Err(ProtocolError::BufferUnderflow {
                needed: n,
                available: self.remaining(),
            });
        }
        let slice = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    pub fn read_u8(&mut self) -> Result<u8, ProtocolError> {
        Ok(self.take(1)?[0])
    }

    pub fn read_i8(&mut self) -> Result<i8, ProtocolError> {
        Ok(self.read_u8()? as i8)
    }

    pub fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], ProtocolError> {
        self.take(n)
    }

    pub fn read_u16(&mut self) -> Result<u16, ProtocolError> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn read_i16(&mut self) -> Result<i16, ProtocolError> {
        Ok(self.read_u16()? as i16)
    }

    pub fn read_u24(&mut self) -> Result<u32, ProtocolError> {
        let b = self.take(3)?;
        Ok(((b[2] as u32) | ((b[1] as u32) << 8) | ((b[0] as u32) << 16)) & 0x00FF_FFFF)
    }

    pub fn read_u32(&mut self) -> Result<u32, ProtocolError> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_i32(&mut self) -> Result<i32, ProtocolError> {
        Ok(self.read_u32()? as i32)
    }

    pub fn read_u64(&mut self) -> Result<u64, ProtocolError> {
        let b = self.take(8)?;
        Ok(u64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_u16_le(&mut self) -> Result<u16, ProtocolError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn read_u24_le(&mut self) -> Result<u32, ProtocolError> {
        let b = self.take(3)?;
        Ok((b[0] as u32) | ((b[1] as u32) << 8) | ((b[2] as u32) << 16))
    }

    pub fn read_u32_le(&mut self) -> Result<u32, ProtocolError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u16_me(&mut self) -> Result<u16, ProtocolError> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[1], b[0]]))
    }

    pub fn read_u32_me(&mut self) -> Result<u32, ProtocolError> {
        // wire [b1,b0,b3,b2] -> BE [b0,b1,b2,b3]
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[1], b[0], b[3], b[2]]))
    }

    pub fn read_u24_me(&mut self) -> Result<u32, ProtocolError> {
        // wire [w0,w1,w2] = [b1,b0,b2] where BE bytes are [b0,b1,b2]
        // -> value = b0<<16 | b1<<8 | b2 = w1<<16 | w0<<8 | w2
        let b = self.take(3)?;
        Ok(((b[1] as u32) << 16) | ((b[0] as u32) << 8) | (b[2] as u32))
    }

    pub fn read_u8_c(&mut self) -> Result<u8, ProtocolError> {
        Ok(self.read_u8()?.wrapping_sub(128))
    }

    pub fn read_u8_s(&mut self) -> Result<u8, ProtocolError> {
        Ok(128u8.wrapping_sub(self.read_u8()?))
    }

    pub fn read_u8_i(&mut self) -> Result<u8, ProtocolError> {
        Ok(self.read_u8()?.wrapping_neg())
    }

    pub fn read_smart(&mut self) -> Result<u16, ProtocolError> {
        let peek = self.take(1)?[0];
        if peek & 0x80 != 0 {
            self.pos -= 1;
            Ok(self.read_u16()? & 0x7FFF)
        } else {
            Ok(peek as u16)
        }
    }

    pub fn read_smart_signed(&mut self) -> Result<i16, ProtocolError> {
        // 2-byte form (0x8000 flag) encodes a NEGATIVE value; 1-byte form is positive.
        let peek = self.take(1)?[0];
        if peek & 0x80 != 0 {
            self.pos -= 1;
            let v = self.read_u16()? & 0x7FFF;
            Ok(-(v as i32) as i16)
        } else {
            Ok(peek as i16)
        }
    }

    pub fn read_jagstr(&mut self) -> Result<String, ProtocolError> {
        let start = self.pos;
        while self.pos < self.buf.len() && self.buf[self.pos] != 0 {
            self.pos += 1;
        }
        if self.pos >= self.buf.len() {
            return Err(ProtocolError::InvalidPayload("unterminated jagstr".into()));
        }
        let s = String::from_utf8_lossy(&self.buf[start..self.pos]).into_owned();
        self.pos += 1; // consume terminator
        Ok(s)
    }

    pub fn read_jagstr10(&mut self) -> Result<String, ProtocolError> {
        let start = self.pos;
        while self.pos < self.buf.len() && self.buf[self.pos] != 10 {
            self.pos += 1;
        }
        if self.pos >= self.buf.len() {
            return Err(ProtocolError::InvalidPayload(
                "unterminated jagstr10".into(),
            ));
        }
        let s = String::from_utf8_lossy(&self.buf[start..self.pos]).into_owned();
        self.pos += 1;
        Ok(s)
    }

    // ---- bit access --------------------------------------------------------------

    pub fn start_bit_access(&mut self) {
        self.bit_pos = Some(self.pos * 8);
    }

    pub fn available_bits(&self) -> usize {
        self.buf.len() * 8 - self.bit_pos.unwrap_or(self.pos * 8)
    }

    /// Reads `num_bits` (1..=32) at the current bit position.
    pub fn read_bits(&mut self, num_bits: u8) -> Result<u32, ProtocolError> {
        let pos = self.bit_pos.ok_or_else(|| {
            ProtocolError::InvalidPayload("read_bits without start_bit_access".into())
        })?;
        debug_assert!((1..=32).contains(&num_bits));
        let end = pos + num_bits as usize;
        if end > self.buf.len() * 8 {
            return Err(ProtocolError::BufferUnderflow {
                needed: (end + 7) / 8,
                available: self.buf.len(),
            });
        }
        let mut value = 0u32;
        let mut cursor = pos;
        for _ in 0..num_bits {
            let byte_idx = cursor / 8;
            let bit_idx = 7 - (cursor % 8);
            let bit = (self.buf[byte_idx] >> bit_idx) & 1;
            value = (value << 1) | (bit as u32);
            cursor += 1;
        }
        self.bit_pos = Some(end);
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_endian_round_trip() {
        let mut w = PacketWriter::new();
        w.write_u8(0xAB);
        w.write_u16(0x1234);
        w.write_u24(0x0B_CDEF);
        w.write_u32(0x1234_5678);
        w.write_u64(0x0123_4567_89AB_CDEF);
        let mut r = PacketReader::new(w.as_bytes());
        assert_eq!(r.read_u8().unwrap(), 0xAB);
        assert_eq!(r.read_u16().unwrap(), 0x1234);
        assert_eq!(r.read_u24().unwrap(), 0x0B_CDEF);
        assert_eq!(r.read_u32().unwrap(), 0x1234_5678);
        assert_eq!(r.read_u64().unwrap(), 0x0123_4567_89AB_CDEF);
    }

    #[test]
    fn little_endian_round_trip() {
        let mut w = PacketWriter::new();
        w.write_u16_le(0x1234);
        w.write_u24_le(0x0B_CDEF);
        w.write_u32_le(0x1234_5678);
        let mut r = PacketReader::new(w.as_bytes());
        assert_eq!(r.read_u16_le().unwrap(), 0x1234);
        assert_eq!(r.read_u24_le().unwrap(), 0x0B_CDEF);
        assert_eq!(r.read_u32_le().unwrap(), 0x1234_5678);
    }

    #[test]
    fn middle_endian_byte_layout_is_exact() {
        // ME32 = [b1,b0,b3,b2]
        let mut w = PacketWriter::new();
        w.write_u32_me(0x1234_5678);
        assert_eq!(w.as_bytes(), &[0x34, 0x12, 0x78, 0x56]);

        // ME16 = [b1,b0]
        let mut w = PacketWriter::new();
        w.write_u16_me(0x1234);
        assert_eq!(w.as_bytes(), &[0x34, 0x12]);

        // ME24 = [b1,b0,b2]
        let mut w = PacketWriter::new();
        w.write_u24_me(0x0A_BC_DE);
        assert_eq!(w.as_bytes(), &[0xBC, 0x0A, 0xDE]);
    }

    #[test]
    fn middle_endian_round_trip() {
        let mut w = PacketWriter::new();
        w.write_u16_me(0xFEED);
        w.write_u24_me(0x12_3456);
        w.write_u32_me(0xDEAD_BEEF);
        let mut r = PacketReader::new(w.as_bytes());
        assert_eq!(r.read_u16_me().unwrap(), 0xFEED);
        assert_eq!(r.read_u24_me().unwrap(), 0x12_3456);
        assert_eq!(r.read_u32_me().unwrap(), 0xDEAD_BEEF);
    }

    #[test]
    fn byte_transforms_round_trip() {
        let mut w = PacketWriter::new();
        w.write_u8_c(0x10);
        w.write_u8_s(0x10);
        w.write_u8_i(0x10);
        let mut r = PacketReader::new(w.as_bytes());
        assert_eq!(r.read_u8_c().unwrap(), 0x10);
        assert_eq!(r.read_u8_s().unwrap(), 0x10);
        assert_eq!(r.read_u8_i().unwrap(), 0x10);
    }

    #[test]
    fn smart_round_trip() {
        let mut w = PacketWriter::new();
        w.write_smart(5);
        w.write_smart(300);
        w.write_smart_signed(-7);
        let mut r = PacketReader::new(w.as_bytes());
        assert_eq!(r.read_smart().unwrap(), 5);
        assert_eq!(r.read_smart().unwrap(), 300);
        assert_eq!(r.read_smart_signed().unwrap(), -7);
    }

    #[test]
    fn jagstr_round_trip() {
        let mut w = PacketWriter::new();
        w.write_jagstr("hello");
        w.write_jagstr10("world");
        let mut r = PacketReader::new(w.as_bytes());
        assert_eq!(r.read_jagstr().unwrap(), "hello");
        assert_eq!(r.read_jagstr10().unwrap(), "world");
    }

    #[test]
    fn bit_access_round_trip() {
        let mut w = PacketWriter::new();
        w.start_bit_access();
        w.write_bits(3, 2);
        w.write_bits(0x1F, 5);
        w.write_bits(300, 12);
        w.finish_bit_access();
        // 19 bits -> 3 bytes
        assert_eq!(w.len(), 3);
        let mut r = PacketReader::new(w.as_bytes());
        r.start_bit_access();
        assert_eq!(r.read_bits(2).unwrap(), 3);
        assert_eq!(r.read_bits(5).unwrap(), 0x1F);
        assert_eq!(r.read_bits(12).unwrap(), 300);
    }

    #[test]
    fn underflow_is_reported() {
        let mut w = PacketWriter::new();
        w.write_u8(1);
        let mut r = PacketReader::new(w.as_bytes());
        assert!(r.read_u32().is_err());
    }
}
