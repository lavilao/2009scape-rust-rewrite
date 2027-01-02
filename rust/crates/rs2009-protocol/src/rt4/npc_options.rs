//! Decoders530 NPC_ACTION_1 through NPC_ACTION_5 at upstream 88f3482.
use super::invalid;
use crate::{PacketReader, PacketWriter, ProtocolError};

pub const OPCODES: [u8; 5] = [78, 3, 148, 30, 218];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionIndex {
    First,
    Second,
    Third,
    Fourth,
    Fifth,
}

impl OptionIndex {
    pub fn from_slot(slot: usize) -> Option<Self> {
        Some(match slot {
            0 => Self::First,
            1 => Self::Second,
            2 => Self::Third,
            3 => Self::Fourth,
            4 => Self::Fifth,
            _ => return None,
        })
    }

    pub fn slot(self) -> usize {
        self as usize
    }

    pub fn opcode(self) -> u8 {
        OPCODES[self as usize]
    }

    pub fn from_opcode(op: u8) -> Option<Self> {
        Some(match op {
            78 => Self::First,
            3 => Self::Second,
            148 => Self::Third,
            30 => Self::Fourth,
            218 => Self::Fifth,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action {
    pub option: OptionIndex,
    pub index: u16,
}

impl Action {
    pub fn encode(self) -> (u8, Vec<u8>) {
        let mut out = PacketWriter::new();
        match self.option {
            OptionIndex::First | OptionIndex::Fifth => out.write_u16_le(self.index),
            OptionIndex::Second => out.write_u16_le(self.index ^ 128),
            OptionIndex::Third => out.write_u16(self.index ^ 128),
            OptionIndex::Fourth => out.write_u16(self.index),
        }
        (self.option.opcode(), out.into_bytes())
    }

    pub fn decode(op: u8, data: &[u8]) -> Result<Self, ProtocolError> {
        let option = OptionIndex::from_opcode(op).ok_or_else(|| invalid("NPC action opcode"))?;
        let mut input = PacketReader::new(data);
        let index = match option {
            OptionIndex::First | OptionIndex::Fifth => input.read_u16_le()?,
            OptionIndex::Second => input.read_u16_le()? ^ 128,
            OptionIndex::Third => input.read_u16()? ^ 128,
            OptionIndex::Fourth => input.read_u16()?,
        };
        if input.remaining() != 0 {
            return Err(invalid("NPC action size"));
        }
        Ok(Self { option, index })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npc_option_slots_preserve_original_order() {
        for (slot, op) in OPCODES.into_iter().enumerate() {
            let option = OptionIndex::from_slot(slot).unwrap();
            assert_eq!(option.slot(), slot);
            assert_eq!(option.opcode(), op);
        }
        assert!(OptionIndex::from_slot(5).is_none());
        assert!(OptionIndex::from_slot(usize::MAX).is_none());
    }

    #[test]
    fn all_java_npc_option_source_fixtures_match() {
        let fixtures = include_str!("../../tests/fixtures/npc-options530-reference.hex");
        assert_eq!(fixtures.lines().count(), 40);
        for row in fixtures.lines() {
            let mut fields = row.split_whitespace();
            let op = fields.next().unwrap().parse::<u8>().unwrap();
            let index = fields.next().unwrap().parse::<u16>().unwrap();
            let data = fields
                .next()
                .unwrap()
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect::<Vec<_>>();
            let action = Action {
                option: OptionIndex::from_opcode(op).unwrap(),
                index,
            };
            assert_eq!(action.encode(), (op, data.clone()));
            assert_eq!(Action::decode(op, &data).unwrap(), action);
        }
    }

    #[test]
    fn all_original_npc_options_match_literal_source_layouts() {
        for (option, bytes) in [
            (OptionIndex::First, [0x34, 0x12]),
            (OptionIndex::Second, [0xb4, 0x12]),
            (OptionIndex::Third, [0x12, 0xb4]),
            (OptionIndex::Fourth, [0x12, 0x34]),
            (OptionIndex::Fifth, [0x34, 0x12]),
        ] {
            let action = Action {
                option,
                index: 0x1234,
            };
            assert_eq!(action.encode(), (option.opcode(), bytes.to_vec()));
            assert_eq!(Action::decode(option.opcode(), &bytes).unwrap(), action);
            assert_eq!(
                super::super::sizes::FROM_CLIENT[option.opcode() as usize],
                2
            );
        }
    }

    #[test]
    fn original_npc_option_boundaries_and_strict_lengths() {
        for option in [
            OptionIndex::First,
            OptionIndex::Second,
            OptionIndex::Third,
            OptionIndex::Fourth,
            OptionIndex::Fifth,
        ] {
            for index in [0, 1, 127, 128, 255, 256, 32767, 65535] {
                let action = Action { option, index };
                let (op, mut bytes) = action.encode();
                assert_eq!(Action::decode(op, &bytes).unwrap(), action);
                for end in 0..bytes.len() {
                    assert!(Action::decode(op, &bytes[..end]).is_err());
                }
                bytes.push(0);
                assert!(Action::decode(op, &bytes).is_err());
            }
        }
        assert!(Action::decode(0, &[0, 1]).is_err());
    }
}
