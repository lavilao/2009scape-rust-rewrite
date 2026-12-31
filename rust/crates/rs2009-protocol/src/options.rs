//! Native client preferences. Old saves without a record keep the title-screen volume.
pub const OPCODE: u8 = 118;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub music: u8,
    pub effects: u8,
    pub brightness: u8,
    pub fixed: bool,
    pub hide_roofs: bool,
    pub one_button: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            music: 70,
            effects: 70,
            brightness: 2,
            fixed: false,
            hide_roofs: true,
            one_button: false,
        }
    }
}
impl Options {
    pub fn bytes(self) -> [u8; 4] {
        [
            self.music,
            self.effects,
            self.brightness,
            u8::from(self.fixed)
                | (u8::from(self.hide_roofs) << 1)
                | (u8::from(self.one_button) << 2),
        ]
    }
    pub fn frame(self) -> Vec<u8> {
        let mut buf = vec![OPCODE];
        buf.extend(self.bytes());
        buf
    }
    pub fn decode(payload: &[u8]) -> Option<Self> {
        let &[music @ 0..=100, effects @ 0..=100, brightness @ 0..=4, flags @ 0..=7] = payload
        else {
            return None;
        };
        Some(Self {
            music,
            effects,
            brightness,
            fixed: flags & 1 != 0,
            hide_roofs: flags & 2 != 0,
            one_button: flags & 4 != 0,
        })
    }
    pub fn light(self) -> f32 {
        0.70 + 0.15 * f32::from(self.brightness)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn options_reject_invalid_levels_and_reserved_flags() {
        for flags in 0..8 {
            let data = [0, 100, 4, flags];
            assert_eq!(Options::decode(&data).unwrap().bytes(), data);
        }
        for data in [[101, 1, 2, 0], [1, 101, 2, 0], [1, 1, 5, 0], [1, 1, 1, 8]] {
            assert_eq!(Options::decode(&data), None);
        }
        assert_eq!(Options::decode(&[1, 2]), None);
    }
}
