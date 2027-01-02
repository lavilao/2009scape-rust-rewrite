//! Decoders530.ITEM_ACTION_1 through ITEM_ACTION_5 at upstream 88f3482.
use super::{invalid, item_use::ItemRef};
use crate::{PacketReader, PacketWriter, ProtocolError};

pub const OPCODES: [u8; 5] = [156, 55, 153, 161, 135];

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
        [
            Self::First,
            Self::Second,
            Self::Third,
            Self::Fourth,
            Self::Fifth,
        ]
        .get(slot)
        .copied()
    }

    pub fn slot(self) -> usize {
        self as usize
    }

    pub fn opcode(self) -> u8 {
        OPCODES[self as usize]
    }

    pub fn from_opcode(opcode: u8) -> Option<Self> {
        Some(match opcode {
            156 => Self::First,
            55 => Self::Second,
            153 => Self::Third,
            161 => Self::Fourth,
            135 => Self::Fifth,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action {
    pub option: OptionIndex,
    pub item: ItemRef,
}

impl Action {
    pub fn encode(self) -> (u8, Vec<u8>) {
        let ItemRef {
            slot,
            interface_hash: hash,
            item_id: id,
        } = self.item;
        let mut w = PacketWriter::new();
        match self.option {
            OptionIndex::First => {
                w.write_u16_le(slot ^ 128);
                w.write_u16(id ^ 128);
                w.write_u32_le(hash);
            }
            OptionIndex::Second => {
                w.write_u16_le(id);
                w.write_u16(slot ^ 128);
                // IoBuffer.intA reads BE bytes in order 2, 3, 0, 1.
                w.write_u32(hash.rotate_left(16));
            }
            OptionIndex::Third => {
                w.write_u32_le(hash);
                w.write_u16_le(slot);
                w.write_u16_le(id);
            }
            OptionIndex::Fourth => {
                w.write_u32_le(hash);
                w.write_u16_le(id ^ 128);
                w.write_u16_le(slot ^ 128);
            }
            OptionIndex::Fifth => {
                w.write_u16(id ^ 128);
                w.write_u16(slot ^ 128);
                // IoBuffer.intB reads BE bytes in order 1, 0, 3, 2.
                w.write_u32_me(hash);
            }
        }
        (self.option.opcode(), w.into_bytes())
    }

    pub fn decode(opcode: u8, data: &[u8]) -> Result<Self, ProtocolError> {
        let option =
            OptionIndex::from_opcode(opcode).ok_or_else(|| invalid("inventory action opcode"))?;
        if data.len() != 8 {
            return Err(invalid("inventory action size"));
        }
        let mut r = PacketReader::new(data);
        let item = match option {
            OptionIndex::First => {
                let slot = r.read_u16_le()? ^ 128;
                let item_id = r.read_u16()? ^ 128;
                ItemRef {
                    slot,
                    item_id,
                    interface_hash: r.read_u32_le()?,
                }
            }
            OptionIndex::Second => {
                let item_id = r.read_u16_le()?;
                let slot = r.read_u16()? ^ 128;
                ItemRef {
                    slot,
                    item_id,
                    interface_hash: r.read_u32()?.rotate_left(16),
                }
            }
            OptionIndex::Third => {
                let interface_hash = r.read_u32_le()?;
                let slot = r.read_u16_le()?;
                ItemRef {
                    slot,
                    interface_hash,
                    item_id: r.read_u16_le()?,
                }
            }
            OptionIndex::Fourth => {
                let interface_hash = r.read_u32_le()?;
                let item_id = r.read_u16_le()? ^ 128;
                ItemRef {
                    slot: r.read_u16_le()? ^ 128,
                    interface_hash,
                    item_id,
                }
            }
            OptionIndex::Fifth => {
                let item_id = r.read_u16()? ^ 128;
                let slot = r.read_u16()? ^ 128;
                ItemRef {
                    slot,
                    item_id,
                    interface_hash: r.read_u32_me()?,
                }
            }
        };
        Ok(Self { option, item })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_five_original_layouts_match_literal_bytes() {
        let layouts: [(OptionIndex, [u8; 8]); 5] = [
            (
                OptionIndex::First,
                [0xb4, 0x12, 0x9a, 0x3c, 0x44, 0x33, 0x22, 0x11],
            ),
            (
                OptionIndex::Second,
                [0xbc, 0x9a, 0x12, 0xb4, 0x33, 0x44, 0x11, 0x22],
            ),
            (
                OptionIndex::Third,
                [0x44, 0x33, 0x22, 0x11, 0x34, 0x12, 0xbc, 0x9a],
            ),
            (
                OptionIndex::Fourth,
                [0x44, 0x33, 0x22, 0x11, 0x3c, 0x9a, 0xb4, 0x12],
            ),
            (
                OptionIndex::Fifth,
                [0x9a, 0x3c, 0x12, 0xb4, 0x22, 0x11, 0x44, 0x33],
            ),
        ];
        for (option, bytes) in layouts {
            let expected = Action {
                option,
                item: ItemRef {
                    slot: 0x1234,
                    item_id: 0x9abc,
                    interface_hash: 0x11223344,
                },
            };
            assert_eq!(expected.encode(), (option.opcode(), bytes.to_vec()));
            assert_eq!(Action::decode(option.opcode(), &bytes).unwrap(), expected);
        }
    }

    #[test]
    fn inventory_source_port_fixtures_check_each_field_and_original_fixed_framing() {
        let fixture = include_str!("../../tests/fixtures/inventory530-reference.hex");
        assert_eq!(fixture.lines().count(), 20);
        for line in fixture.lines() {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            assert_eq!(fields.len(), 3);
            let op = fields[1].parse::<u8>().unwrap();
            let hex = fields[2];
            assert_eq!(hex.len(), 16);
            let bytes = hex
                .as_bytes()
                .chunks_exact(2)
                .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                .collect::<Vec<_>>();
            let item = match fields[0] {
                "mixed" => ItemRef {
                    slot: 0x1234,
                    item_id: 0x9abc,
                    interface_hash: 0x11223344,
                },
                "sword" => ItemRef {
                    slot: 0,
                    item_id: 1277,
                    interface_hash: 149 << 16,
                },
                "boundaries" => ItemRef {
                    slot: u16::MAX,
                    item_id: u16::MAX,
                    interface_hash: u32::MAX,
                },
                "zero" => ItemRef {
                    slot: 0,
                    item_id: 0,
                    interface_hash: 0,
                },
                other => panic!("unknown fixture {other}"),
            };
            let expected = Action {
                option: OptionIndex::from_opcode(op).unwrap(),
                item,
            };
            assert_eq!(Action::decode(op, &bytes).unwrap(), expected, "{line}");
            assert_eq!(expected.encode(), (op, bytes.clone()), "{line}");
            assert_eq!(super::super::sizes::FROM_CLIENT[usize::from(op)], 8);
            let frame = super::super::frame(op, &bytes, &super::super::sizes::FROM_CLIENT).unwrap();
            assert_eq!(frame[0], op);
            assert_eq!(&frame[1..], bytes);
        }
    }

    #[test]
    fn inventory_rejects_all_wrong_sizes_and_unassigned_opcodes() {
        for op in OPCODES {
            for len in (0..8).chain([9, 16]) {
                assert!(Action::decode(op, &vec![0; len]).is_err());
            }
        }
        for op in 0..=u8::MAX {
            if !OPCODES.contains(&op) {
                assert!(Action::decode(op, &[0; 8]).is_err());
                assert!(OptionIndex::from_opcode(op).is_none());
            }
        }
    }
}

/// Existing native operations supported by the original inventory adapter.
/// Other labels require their own content implementation.
pub fn native_action(label: &str) -> Option<u8> {
    use crate::packets::item_action;
    if label.eq_ignore_ascii_case("Wear")
        || label.eq_ignore_ascii_case("Wield")
        || label.eq_ignore_ascii_case("Equip")
    {
        Some(item_action::EQUIP)
    } else if label.eq_ignore_ascii_case("Drop") {
        Some(item_action::DROP)
    } else if label.eq_ignore_ascii_case("Eat") || label.eq_ignore_ascii_case("Drink") {
        Some(item_action::EAT)
    } else if label.eq_ignore_ascii_case("Bury") {
        Some(item_action::BURY)
    } else if label.eq_ignore_ascii_case("Clean") {
        Some(item_action::CLEAN)
    } else {
        None
    }
}

/// Raw lent templates need their original post-decode operation replacement.
/// Until that is implemented they cannot provide inventory action metadata.
pub fn definition_action(def: &crate::item::ItemDef, slot: usize) -> Option<u8> {
    if def.lent_template.is_some() {
        return None;
    }
    native_action(def.inventory_options.get(slot)?.as_deref()?)
}

#[cfg(test)]
mod definition_tests {
    use super::*;
    use crate::{item::ItemDef, packets::item_action};
    #[test]
    fn supported_item_labels_resolve_every_original_slot_without_guesses() {
        for slot in 0..5 {
            assert_eq!(OptionIndex::from_slot(slot).unwrap().slot(), slot);
            for (label, expected) in [
                ("Wear", item_action::EQUIP),
                ("Wield", item_action::EQUIP),
                ("Equip", item_action::EQUIP),
                ("Drop", item_action::DROP),
                ("Eat", item_action::EAT),
                ("Drink", item_action::EAT),
                ("Bury", item_action::BURY),
                ("Clean", item_action::CLEAN),
            ] {
                let mut def = ItemDef::default();
                def.inventory_options = Default::default();
                def.inventory_options[slot] = Some(label.to_lowercase());
                assert_eq!(definition_action(&def, slot), Some(expected));
                assert_eq!(definition_action(&def, (slot + 1) % 5), None);
                def.lent_template = Some(799);
                assert_eq!(definition_action(&def, slot), None);
            }
        }
        assert_eq!(OptionIndex::from_slot(5), None);
        assert_eq!(OptionIndex::from_slot(usize::MAX), None);
        for label in ["", "Hidden", "Destroy", "Discard", "Read", "Eat later"] {
            assert_eq!(native_action(label), None);
        }
        assert_eq!(definition_action(&ItemDef::default(), 5), None);
    }
}
