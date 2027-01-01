//! Decoders530.USEWITH_ITEM field order from upstream 88f3482.
use super::invalid;
use crate::{PacketReader, PacketWriter, ProtocolError};

pub const OPCODE: u8 = 27;
pub const INVENTORY_HASH: u32 = 149 << 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemRef {
    pub slot: u16,
    pub interface_hash: u32,
    pub item_id: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UseWithItem {
    pub used: ItemRef,
    pub target: ItemRef,
}

impl UseWithItem {
    pub fn encode(self) -> Vec<u8> {
        let mut w = PacketWriter::new();
        w.write_u16(self.used.slot);
        w.write_u32_le(self.used.interface_hash);
        w.write_u16_le(self.target.slot);
        w.write_u32_le(self.target.interface_hash);
        w.write_u16_le(self.used.item_id ^ 128);
        w.write_u16_le(self.target.item_id ^ 128);
        w.into_bytes()
    }

    pub fn decode(data: &[u8]) -> Result<Self, ProtocolError> {
        if data.len() != 16 {
            return Err(invalid("item-on-item size"));
        }
        let mut r = PacketReader::new(data);
        let used_slot = r.read_u16()?;
        let used_hash = r.read_u32_le()?;
        let target_slot = r.read_u16_le()?;
        let target_hash = r.read_u32_le()?;
        let used_id = r.read_u16_le()? ^ 128;
        let target_id = r.read_u16_le()? ^ 128;
        Ok(Self {
            used: ItemRef {
                slot: used_slot,
                interface_hash: used_hash,
                item_id: used_id,
            },
            target: ItemRef {
                slot: target_slot,
                interface_hash: target_hash,
                item_id: target_id,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> UseWithItem {
        UseWithItem {
            used: ItemRef {
                slot: 0x1234,
                interface_hash: 0x11223344,
                item_id: 0x9abc,
            },
            target: ItemRef {
                slot: 0x5678,
                interface_hash: 0x55667788,
                item_id: 0xdef0,
            },
        }
    }

    #[test]
    fn original_field_order_and_transforms_have_independent_bytes() {
        let bytes = [
            0x12, 0x34, 0x44, 0x33, 0x22, 0x11, 0x78, 0x56, 0x88, 0x77, 0x66, 0x55, 0x3c, 0x9a,
            0x70, 0xde,
        ];
        assert_eq!(UseWithItem::decode(&bytes).unwrap(), sample());
        assert_eq!(sample().encode(), bytes);
        assert_eq!(super::super::sizes::FROM_CLIENT[usize::from(OPCODE)], 16);
    }

    #[test]
    fn source_port_java_fixtures_match_and_frame_without_length_prefix() {
        let fixture = include_str!("../../tests/fixtures/item-use530-reference.hex");
        assert_eq!(fixture.lines().count(), 3);
        for line in fixture.lines() {
            let (name, hex) = line.split_once(' ').unwrap();
            assert_eq!(hex.len(), 32, "{name}");
            let data = hex
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect::<Vec<_>>();
            let value = UseWithItem::decode(&data).unwrap();
            assert_eq!(value.encode(), data, "{name}");
            let frame =
                super::super::frame(OPCODE, &data, &super::super::sizes::FROM_CLIENT).unwrap();
            assert_eq!(frame.len(), 17);
            assert_eq!(frame[0], 27);
            assert_eq!(&frame[1..], data);
            if name == "vinegar" {
                assert_eq!((value.used.slot, value.target.slot), (0, 1));
                assert_eq!((value.used.item_id, value.target.item_id), (7810, 1931));
                assert_eq!(
                    (value.used.interface_hash, value.target.interface_hash),
                    (INVENTORY_HASH, INVENTORY_HASH)
                );
            } else if name == "mixed" {
                assert_eq!(value, sample());
            } else {
                assert_eq!(name, "boundaries");
                assert_eq!((value.used.slot, value.target.slot), (u16::MAX, 0));
                assert_eq!((value.used.item_id, value.target.item_id), (u16::MAX, 0));
                assert_eq!(
                    (value.used.interface_hash, value.target.interface_hash),
                    (u32::MAX, 0)
                );
            }
        }
    }

    #[test]
    fn malformed_sizes_are_rejected_before_field_reads() {
        let data = sample().encode();
        for len in 0..data.len() {
            assert!(UseWithItem::decode(&data[..len]).is_err(), "length {len}");
        }
        let mut trailing = data;
        trailing.push(0);
        assert!(UseWithItem::decode(&trailing).is_err());
    }
}
