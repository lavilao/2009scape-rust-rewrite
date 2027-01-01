//! Movement poses from BasType.decode at upstream 88f3482.
use super::Cursor;
use crate::cache::CacheError;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BasDef {
    pub idle: Option<u16>,
    pub walk: Option<u16>,
}

pub fn decode_bas_def(data: &[u8]) -> Result<BasDef, CacheError> {
    let mut d = Cursor::new(data, 0);
    let mut def = BasDef::default();
    loop {
        let op = d.u8()?;
        match op {
            0 => return Ok(def),
            1 => {
                let idle = d.u16()? as u16;
                let walk = d.u16()? as u16;
                def.idle = (idle != u16::MAX).then_some(idle);
                def.walk = (walk != u16::MAX).then_some(walk);
            }
            2..=9 | 26 | 30 | 32 | 33 | 35 | 36 | 38..=45 => {
                let _ = d.u16()?;
            }
            27 => {
                if d.u8()? >= 12 {
                    return Err(CacheError::CorruptPayload("BAS body slot".into()));
                }
                for _ in 0..6 {
                    let _ = d.u16()?;
                }
            }
            29 | 31 | 34 | 37 => {
                let _ = d.u8()?;
            }
            _ => {
                return Err(CacheError::CorruptPayload(format!(
                    "unknown BAS opcode {op}"
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bas_original_pose_widths_and_missing_values() {
        assert_eq!(decode_bas_def(&[0]).unwrap(), BasDef::default());
        let mut data = Vec::new();
        for op in (2u8..=9).chain([26, 30, 32, 33, 35, 36]).chain(38..=45) {
            data.extend([op, 0x12, 0x34]);
        }
        for op in [29, 31, 34, 37] {
            data.extend([op, 0x12]);
        }
        data.extend([27, 11]);
        for _ in 0..6 {
            data.extend([0x12, 0x34]);
        }
        data.extend([1, 3, 40, 3, 51, 0]);
        assert_eq!(
            decode_bas_def(&data).unwrap(),
            BasDef {
                idle: Some(808),
                walk: Some(819)
            }
        );
        for end in 0..data.len() {
            assert!(decode_bas_def(&data[..end]).is_err(), "prefix {end}");
        }
        assert_eq!(
            decode_bas_def(&[1, 255, 255, 255, 255, 0]).unwrap(),
            BasDef::default()
        );
        assert_eq!(
            decode_bas_def(&[1, 0, 0, 255, 255, 0]).unwrap(),
            BasDef {
                idle: Some(0),
                walk: None
            }
        );
        assert!(decode_bas_def(&[27, 12, 0]).is_err());
        assert!(decode_bas_def(&[255, 0]).is_err());
    }
}
