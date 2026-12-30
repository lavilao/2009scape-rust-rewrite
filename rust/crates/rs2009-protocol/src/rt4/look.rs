//! Appearance block from RT4 Player.decodeAppearance (client 5f83213).

use super::{invalid, login::unpack};
use crate::{
    appearance::{CharacterDesign, COLORS, LOOKS},
    PacketReader, ProtocolError,
};

/// Return the canonical account name and the identity kits visible on the wire.
/// Equipment, hidden kits and NPC transformations have no representation in
/// CharacterDesign. Keep the default for those parts and consume the full body.
pub fn decode(data: &[u8]) -> Result<(String, CharacterDesign), ProtocolError> {
    let mut r = PacketReader::new(data);
    let flags = r.read_u8()?;
    let mut design = CharacterDesign {
        gender: flags & 1,
        ..CharacterDesign::default()
    };
    r.read_bytes(2)?; // skull and prayer icons
    let choices = &LOOKS[usize::from(design.gender)];
    for slot in 0..12 {
        let high = r.read_u8()?;
        if high == 0 {
            continue;
        }
        let value = u16::from_be_bytes([high, r.read_u8()?]);
        if slot == 0 && value == u16::MAX {
            r.read_bytes(3)?; // NPC id and team replace the entire slot list
            break;
        }
        if value >= 0x8000 {
            continue; // Equipment.objIds index
        }
        let part = match slot {
            8 => 0,
            11 => 1,
            4 => 2,
            6 => 3,
            9 => 4,
            7 => 5,
            10 => 6,
            _ => continue,
        };
        if let Some(index) = choices[part].iter().position(|&kit| kit == value - 256) {
            design.styles[part] = index as u8;
        }
    }
    for (color, palette) in design.colors.iter_mut().zip(COLORS) {
        let id = r.read_u8()?;
        if palette.contains(&id) {
            *color = id;
        }
    }
    r.read_u16()?; // base animation set
    let name = unpack(r.read_u64()?)?;
    // Combat level, then either a skill total or boosted level and range.
    r.read_bytes(3)?;
    if r.read_u8()? != 0 {
        r.read_bytes(8)?; // four area sound ids for a nonzero sound radius
    }
    if r.remaining() != 0 {
        return Err(invalid("trailing appearance bytes"));
    }
    Ok((name, design))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rt4::scene::appearance;

    #[test]
    fn all_designer_kits_survive_rt4_without_local_mouse_settings() {
        for (gender, parts) in LOOKS.iter().enumerate() {
            let mut d = CharacterDesign {
                gender: gender as u8,
                colors: [20, 24, 26, 3, 7],
                one_button: true,
                ..CharacterDesign::default()
            };
            for (part, styles) in parts.iter().enumerate() {
                for index in 0..styles.len() {
                    d.styles[part] = index as u8;
                    let data = appearance("Ab C9", d, 80).unwrap();
                    let (name, result) = decode(&data).unwrap();
                    assert_eq!(name, "ab_c9");
                    assert_eq!(
                        result,
                        CharacterDesign {
                            one_button: false,
                            ..d
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn equipment_and_sound_fields_keep_the_other_kits_aligned() {
        let data = [
            5, 255, 255, // female, skill total follows combat level
            0, 0, 0, 0, 128, 10, 0, 1, 64, 1, 75, 1, 46, 1, 160, 1, 80, 0,
            255, 24, 26, 6, 7, // two out-of-range colours default to zero
            0, 1, // animation set
            0, 0, 0, 0, 0, 0, 0, 2, // b
            50, 3, 0, 4, 0, 1, 0, 2, 0, 3, 0, 4,
        ];
        let (name, design) = decode(&data).unwrap();
        assert_eq!(name, "b");
        assert_eq!(design.gender, 1);
        assert_eq!(design.styles, [1, 0, 0, 3, 4, 5, 1]);
        assert_eq!(design.colors, [0, 24, 26, 0, 7]);
        assert!(design.valid());
        for end in 0..data.len() {
            assert!(decode(&data[..end]).is_err(), "truncated at {end}");
        }
    }

    #[test]
    fn npc_transform_ends_slots_and_invalid_names_and_extra_data_fail() {
        let mut data = vec![0, 255, 255, 255, 255, 0, 42, 1];
        data.extend([0; 5]);
        data.extend([0, 1]);
        data.extend(1u64.to_be_bytes());
        data.extend([3, 3, 255, 0]);
        assert_eq!(
            decode(&data).unwrap(),
            ("a".into(), CharacterDesign::default())
        );
        data.push(0);
        assert!(decode(&data).is_err());
        data.pop();
        data[22] = 0;
        assert!(decode(&data).is_err());
    }
}
