//! Revision 530 item definitions shared by the icon renderer and bank.
use crate::PacketReader;

#[derive(Clone, Debug)]
pub struct ItemDef {
    pub model: Option<u16>,
    pub name: String,
    pub ground_options: [Option<String>; 5],
    pub inventory_options: [Option<String>; 5],
    pub zoom: u16,
    pub angles: [u16; 3],
    pub offset: [i16; 2],
    pub resize: [u16; 3],
    pub recolors: Vec<(u16, u16)>,
    pub retextures: Vec<(u16, u16)>,
    pub palette: Vec<u8>,
    pub variants: [(u16, u16); 10],
    pub certificate: Option<u16>,
    pub certificate_template: Option<u16>,
    pub lent: Option<u16>,
    pub lent_template: Option<u16>,
    pub stackable: bool,
    pub ambient: i8,
    pub contrast: i8,
}

impl Default for ItemDef {
    fn default() -> Self {
        Self {
            model: None,
            name: "null".into(),
            ground_options: [None, None, Some("Take".into()), None, None],
            inventory_options: [None, None, None, None, Some("Drop".into())],
            zoom: 2000,
            angles: [0; 3],
            offset: [0; 2],
            resize: [128; 3],
            recolors: Vec::new(),
            retextures: Vec::new(),
            palette: Vec::new(),
            variants: [(0, 0); 10],
            certificate: None,
            certificate_template: None,
            lent: None,
            lent_template: None,
            stackable: false,
            ambient: 0,
            contrast: 0,
        }
    }
}

impl ItemDef {
    /// Unknown or truncated opcodes invalidate the definition. Continuing at
    /// an unknown payload would turn arbitrary bytes into a model id.
    pub fn decode(data: &[u8]) -> Option<Self> {
        let mut r = PacketReader::new(data);
        let mut d = Self::default();
        loop {
            match r.read_u8().ok()? {
                0 => return Some(d),
                1 => d.model = Some(r.read_u16().ok()?),
                2 => d.name = r.read_jagstr().ok()?,
                op @ 30..=34 => {
                    let label = r.read_jagstr().ok()?;
                    d.ground_options[usize::from(op - 30)] =
                        (!label.eq_ignore_ascii_case("Hidden")).then_some(label);
                }
                op @ 35..=39 => {
                    d.inventory_options[usize::from(op - 35)] = Some(r.read_jagstr().ok()?);
                }
                4 => d.zoom = r.read_u16().ok()?,
                5 => d.angles[0] = r.read_u16().ok()?,
                6 => d.angles[1] = r.read_u16().ok()?,
                7 => d.offset[0] = r.read_i16().ok()?,
                8 => d.offset[1] = r.read_i16().ok()?,
                11 => d.stackable = true,
                12 => {
                    r.read_u32().ok()?;
                }
                16 | 65 => {}
                23..=26 | 78 | 79 | 90..=93 => {
                    r.read_u16().ok()?;
                }
                op @ (40 | 41) => {
                    let count = r.read_u8().ok()?;
                    let pairs = if op == 40 {
                        &mut d.recolors
                    } else {
                        &mut d.retextures
                    };
                    for _ in 0..count {
                        pairs.push((r.read_u16().ok()?, r.read_u16().ok()?));
                    }
                }
                42 => {
                    let count = usize::from(r.read_u8().ok()?);
                    d.palette = r.read_bytes(count).ok()?.to_vec();
                }
                95 => d.angles[2] = r.read_u16().ok()?,
                96 | 115 => {
                    r.read_u8().ok()?;
                }
                97 => d.certificate = Some(r.read_u16().ok()?),
                98 => d.certificate_template = Some(r.read_u16().ok()?),
                op @ 100..=109 => {
                    d.variants[usize::from(op - 100)] = (r.read_u16().ok()?, r.read_u16().ok()?);
                }
                op @ 110..=112 => d.resize[usize::from(op - 110)] = r.read_u16().ok()?,
                113 => d.ambient = r.read_i8().ok()?,
                114 => d.contrast = r.read_i8().ok()?,
                121 => d.lent = Some(r.read_u16().ok()?),
                122 => d.lent_template = Some(r.read_u16().ok()?),
                125..=130 => {
                    r.read_bytes(3).ok()?;
                }
                249 => {
                    let count = r.read_u8().ok()?;
                    for _ in 0..count {
                        let string = r.read_u8().ok()? == 1;
                        r.read_u24().ok()?;
                        if string {
                            r.read_jagstr().ok()?;
                        } else {
                            r.read_u32().ok()?;
                        }
                    }
                }
                _ => return None,
            }
        }
    }

    pub fn variant(&self, amount: u32) -> Option<u16> {
        (amount > 1)
            .then(|| {
                self.variants.iter().rev().find_map(|&(id, threshold)| {
                    (threshold != 0 && amount >= u32::from(threshold)).then_some(id)
                })
            })
            .flatten()
    }

    pub fn copy_projection(&mut self, template: &Self) {
        self.model = template.model;
        self.zoom = template.zoom;
        self.angles = template.angles;
        self.offset = template.offset;
    }
}

impl crate::DiskCache {
    /// ObjTypeList definitions in index 19, packed in groups of 256.
    pub fn item_def(&self, id: u16) -> Result<Option<ItemDef>, crate::cache::CacheError> {
        self.group_file(19, id >> 8, id & 255)?
            .map(|data| {
                ItemDef::decode(&data).ok_or_else(|| {
                    crate::cache::CacheError::CorruptPayload(format!(
                        "invalid item definition {id}"
                    ))
                })
            })
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn item_menu_defaults_and_original_slot_gaps_are_preserved() {
        let def = ItemDef::decode(&[0]).unwrap();
        assert_eq!(
            def.ground_options,
            [None, None, Some("Take".into()), None, None]
        );
        assert_eq!(
            def.inventory_options,
            [None, None, None, None, Some("Drop".into())]
        );
        let data = [
            2, b'A', 0, 30, b'h', b'I', b'D', b'D', b'E', b'N', 0, 32, b'S', b'e', b'a', b'r',
            b'c', b'h', 0, 35, b'H', b'i', b'd', b'd', b'e', b'n', 0, 37, b'E', b'a', b't', 0, 39,
            b'D', b'e', b's', b't', b'r', b'o', b'y', 0, 4, 3, 232, 0,
        ];
        let def = ItemDef::decode(&data).unwrap();
        assert_eq!(def.name, "A");
        assert_eq!(
            def.ground_options,
            [None, None, Some("Search".into()), None, None]
        );
        assert_eq!(
            def.inventory_options,
            [
                Some("Hidden".into()),
                None,
                Some("Eat".into()),
                None,
                Some("Destroy".into())
            ]
        );
        assert_eq!(def.zoom, 1000);
        for end in 0..data.len() {
            assert!(ItemDef::decode(&data[..end]).is_none(), "prefix {end}");
        }
    }
}
