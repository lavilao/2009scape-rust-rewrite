//! Revision 530 item definitions shared by the icon renderer and bank.
use crate::PacketReader;

#[derive(Clone, Debug)]
pub struct ItemDef {
    pub model: Option<u16>,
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
                2 | 30..=39 => {
                    r.read_jagstr().ok()?;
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
