//! Original WORNITEMS_387 removal using Decoders530.IF_ITEM_OPT_1.
use super::invalid;
use crate::{PacketReader, PacketWriter, ProtocolError};
pub const REMOVE_OPCODE: u8 = 81;
pub const WORN_HASH: u32 = 387 << 16 | 28;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remove {
    pub slot: u16,
    pub item_id: u16,
    pub interface_hash: u32,
}
impl Remove {
    pub fn encode(self) -> (u8, Vec<u8>) {
        let mut w = PacketWriter::new();
        w.write_u16(self.slot ^ 128);
        w.write_u16(self.item_id);
        w.write_u16(self.interface_hash as u16);
        w.write_u16((self.interface_hash >> 16) as u16);
        (REMOVE_OPCODE, w.into_bytes())
    }
    pub fn decode(data: &[u8]) -> Result<Self, ProtocolError> {
        if data.len() != 8 {
            return Err(invalid("equipment removal size"));
        }
        let mut r = PacketReader::new(data);
        let slot = r.read_u16()? ^ 128;
        let item_id = r.read_u16()?;
        let child = r.read_u16()?;
        let interface = r.read_u16()?;
        Ok(Self {
            slot,
            item_id,
            interface_hash: u32::from(interface) << 16 | u32::from(child),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equipment_remove_matches_original_literal_and_fixed_size() {
        let value = Remove {
            slot: 3,
            item_id: 1277,
            interface_hash: WORN_HASH,
        };
        let bytes = [0, 131, 4, 253, 0, 28, 1, 131];
        assert_eq!(value.encode(), (81, bytes.to_vec()));
        assert_eq!(Remove::decode(&bytes).unwrap(), value);
        assert_eq!(super::super::sizes::FROM_CLIENT[81], 8);
        let frame = super::super::frame(81, &bytes, &super::super::sizes::FROM_CLIENT).unwrap();
        assert_eq!(frame, [vec![81], bytes.to_vec()].concat());
        let mixed = [0x12, 0xb4, 0x9a, 0xbc, 0x33, 0x44, 0x11, 0x22];
        let value = Remove {
            slot: 0x1234,
            item_id: 0x9abc,
            interface_hash: 0x11223344,
        };
        assert_eq!(value.encode().1, mixed);
        assert_eq!(Remove::decode(&mixed).unwrap(), value);
    }
    #[test]
    fn equipment_remove_rejects_short_and_trailing_payloads() {
        for len in (0..8).chain([9, 16]) {
            assert!(Remove::decode(&vec![0; len]).is_err());
        }
        let value = Remove {
            slot: u16::MAX,
            item_id: u16::MAX,
            interface_hash: u32::MAX,
        };
        assert_eq!(Remove::decode(&value.encode().1).unwrap(), value);
    }
    #[test]
    fn equipment_container_uses_original_component_and_fourteen_physical_slots() {
        use crate::packets::InvItemView;
        let bytes = super::super::container(
            94,
            14,
            &[
                InvItemView {
                    slot: 3,
                    item_id: 1277,
                    amount: 1,
                    name: String::new(),
                },
                InvItemView {
                    slot: 13,
                    item_id: 882,
                    amount: 300,
                    name: String::new(),
                },
            ],
        );
        let mut r = PacketReader::new(&bytes);
        assert_eq!(r.read_u32().unwrap(), WORN_HASH);
        assert_eq!(r.read_u16().unwrap(), 94);
        assert_eq!(r.read_u16().unwrap(), 14);
        for slot in 0..14 {
            let amount = r.read_u8_s().unwrap();
            let amount = if amount == 255 {
                r.read_u32().unwrap()
            } else {
                u32::from(amount)
            };
            let id = r.read_u16().unwrap();
            assert_eq!(
                (amount, id),
                match slot {
                    3 => (1, 1278),
                    13 => (300, 883),
                    _ => (0, 0),
                }
            );
        }
        assert_eq!(r.remaining(), 0);
        assert_eq!(
            &super::super::container(93, 0, &[])[..4],
            &(149u32 << 16).to_be_bytes()
        );
    }
    #[test]
    fn equipment_source_port_removal_and_container_fixtures_match() {
        let fixtures = include_str!("../../tests/fixtures/equipment530-reference.hex");
        assert_eq!(fixtures.lines().count(), 4);
        for line in fixtures.lines() {
            let (name, hex) = line.split_once(' ').unwrap();
            let data = hex
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect::<Vec<_>>();
            if name == "container" {
                use crate::packets::InvItemView;
                assert_eq!(
                    super::super::container(
                        94,
                        14,
                        &[
                            InvItemView {
                                slot: 3,
                                item_id: 1277,
                                amount: 1,
                                name: String::new()
                            },
                            InvItemView {
                                slot: 13,
                                item_id: 882,
                                amount: 300,
                                name: String::new()
                            },
                        ]
                    ),
                    data
                );
            } else {
                let expected = match name {
                    "sword" => Remove {
                        slot: 3,
                        item_id: 1277,
                        interface_hash: WORN_HASH,
                    },
                    "mixed" => Remove {
                        slot: 0x1234,
                        item_id: 0x9abc,
                        interface_hash: 0x11223344,
                    },
                    "boundaries" => Remove {
                        slot: u16::MAX,
                        item_id: u16::MAX,
                        interface_hash: u32::MAX,
                    },
                    other => panic!("unknown fixture {other}"),
                };
                assert_eq!(Remove::decode(&data).unwrap(), expected);
                assert_eq!(expected.encode().1, data);
            }
        }
    }
}
