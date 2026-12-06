//! ISAAC stream cipher used by RuneScape 2 (rev 530 family) to obfuscate
//! packet opcodes, plus the session-seed derivation verified against
//! Hyperion's `RS2LoginDecoder`:
//!
//! * `session_seed = server_seed (u64) ^ client_seed (u32 zero-extended)`
//! * decode cipher seed ints = `[seed>>32, seed, seed>>32, seed]`
//! * encode cipher seed ints = the same ints, each `+50`
//!
//! The +50 rule on the *encode* (server→client) cipher is the RS2 quirk kept
//! bit-identical to upstream.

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

    /// Builds the server *decode* cipher from a login session seed
    /// (`server_seed ^ client_seed`).
    pub fn decode_cipher(session_seed: u64) -> Self {
        Self::new([
            (session_seed >> 32) as u32,
            session_seed as u32,
            (session_seed >> 32) as u32,
            session_seed as u32,
        ])
    }

    /// Builds the server *encode* cipher: same seed ints as the decode cipher
    /// but each +50 (verified against Hyperion `RS2LoginDecoder`).
    pub fn encode_cipher(session_seed: u64) -> Self {
        let [a, b, c, d] = [
            (session_seed >> 32) as u32,
            session_seed as u32,
            (session_seed >> 32) as u32,
            session_seed as u32,
        ];
        Self::new([
            a.wrapping_add(50),
            b.wrapping_add(50),
            c.wrapping_add(50),
            d.wrapping_add(50),
        ])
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

    /// Encrypts an outgoing opcode: `opcode + next()` (mod 256).
    pub fn encode_opcode(&mut self, opcode: u8) -> u8 {
        (opcode as u32).wrapping_add(self.next_u32()) as u8
    }

    /// Decrypts an incoming opcode: `opcode - next()` (mod 256).
    pub fn decode_opcode(&mut self, opcode: u8) -> u8 {
        (opcode as u32).wrapping_sub(self.next_u32()) as u8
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
    s[0] ^= s[1] << 11;
    s[3] = s[3].wrapping_add(s[0]);
    s[1] = s[1].wrapping_add(s[2]);
    s[1] ^= s[2] >> 2;
    s[4] = s[4].wrapping_add(s[1]);
    s[2] = s[2].wrapping_add(s[3]);
    s[2] ^= s[3] << 8;
    s[5] = s[5].wrapping_add(s[2]);
    s[3] = s[3].wrapping_add(s[4]);
    s[3] ^= s[4] >> 16;
    s[6] = s[6].wrapping_add(s[3]);
    s[4] = s[4].wrapping_add(s[5]);
    s[4] ^= s[5] << 10;
    s[7] = s[7].wrapping_add(s[4]);
    s[5] = s[5].wrapping_add(s[6]);
    s[5] ^= s[6] >> 4;
    s[0] = s[0].wrapping_add(s[5]);
    s[6] = s[6].wrapping_add(s[7]);
    s[6] ^= s[7] << 8;
    s[1] = s[1].wrapping_add(s[6]);
    s[7] = s[7].wrapping_add(s[0]);
    s[7] ^= s[0] >> 9;
    s[2] = s[2].wrapping_add(s[7]);
    s[0] = s[0].wrapping_add(s[1]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isaac_is_deterministic_for_seed() {
        let mut a = IsaacCipher::new([1, 2, 3, 4]);
        let mut b = IsaacCipher::new([1, 2, 3, 4]);
        assert_eq!(a.next_u32(), b.next_u32());
        assert_eq!(a.next_u32(), b.next_u32());
        // and different for a different seed
        let mut c = IsaacCipher::new([5, 6, 7, 8]);
        assert_ne!(a.next_u32(), c.next_u32());
    }

    #[test]
    fn opcode_encode_decode_round_trip() {
        // Any two ciphers with the same seed produce the same stream; a peer
        // running the identical cipher decodes what the other encoded.
        let mut encode_side = IsaacCipher::new([9, 8, 7, 6]);
        let mut decode_side = IsaacCipher::new([9, 8, 7, 6]);
        let raw = 0x3B;
        let wire = encode_side.encode_opcode(raw);
        assert_eq!(decode_side.decode_opcode(wire), raw);
    }

    #[test]
    fn encode_cipher_seed_has_plus_50() {
        // The +50 rule: encode cipher stream must differ from decode cipher stream,
        // and equal a cipher seeded with ints+50 (identity check by construction).
        let seed = 42u64;
        let mut e = IsaacCipher::encode_cipher(seed);
        let mut m = IsaacCipher::new([
            ((seed >> 32) as u32).wrapping_add(50),
            (seed as u32).wrapping_add(50),
            ((seed >> 32) as u32).wrapping_add(50),
            (seed as u32).wrapping_add(50),
        ]);
        let mut d = IsaacCipher::decode_cipher(seed);
        let mut m2 = IsaacCipher::encode_cipher(seed); // separate stream for the inequality check
        for _ in 0..8 {
            assert_eq!(e.next_u32(), m.next_u32());
            assert_ne!(d.next_u32(), m2.next_u32());
        }
    }

    #[test]
    fn wrapping_opcode_helpers() {
        let mut c = IsaacCipher::new([1, 2, 3, 4]);
        let next = {
            let n = c.next_u32() as u8;
            n
        };
        // encode then decode with the same cipher restores the opcode
        let mut c2 = IsaacCipher::new([1, 2, 3, 4]);
        let encoded = c2.encode_opcode(0x2A);
        assert_eq!(encoded, 0x2A_u8.wrapping_add(next));
        let mut c3 = IsaacCipher::new([1, 2, 3, 4]);
        assert_eq!(c3.decode_opcode(encoded), 0x2A);
    }
}
