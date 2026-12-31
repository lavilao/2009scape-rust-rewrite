//! RT4 DataMap metadata. The two enumerations are keyed by the same button
//! number, not by archive ID or by offset in the packed group.
use rs2009_protocol::{cache::DiskCache, PacketReader};
use std::collections::BTreeMap;

const NAMES: u16 = 1345;
const IDS: u16 = 1351;

fn rows<T>(
    data: &[u8],
    kind: u8,
    value: impl Fn(&mut PacketReader<'_>) -> Option<T>,
) -> Option<BTreeMap<u32, T>> {
    let mut input = PacketReader::new(data);
    let mut result = BTreeMap::new();
    loop {
        match input.read_u8().ok()? {
            0 => return (input.remaining() == 0).then_some(result),
            1 | 2 => {
                input.read_u8().ok()?;
            }
            3 => {
                input.read_jagstr().ok()?;
            }
            4 => {
                input.read_i32().ok()?;
            }
            tag if tag == kind => {
                for _ in 0..input.read_u16().ok()? {
                    result.insert(input.read_u32().ok()?, value(&mut input)?);
                }
            }
            _ => return None,
        }
    }
}

fn join(names: &[u8], ids: &[u8]) -> Option<BTreeMap<u16, String>> {
    let mut labels = rows(names, 5, |input| input.read_jagstr().ok())?;
    let files = rows(ids, 6, |input| input.read_i32().ok())?;
    let mut titles = BTreeMap::new();
    for (button, raw_id) in files {
        let (Ok(id), Some(label)) = (u16::try_from(raw_id), labels.remove(&button)) else {
            continue;
        };
        // Spare buttons can point at a file which already has a valid title.
        if !label.trim().is_empty() {
            titles.entry(id).or_insert(label);
        }
    }
    Some(titles)
}

pub(super) fn titles(cache: &DiskCache) -> Option<BTreeMap<u16, String>> {
    let files = cache.group_files(17, NAMES >> 8).ok()?;
    let lookup = |key: u16| {
        files
            .iter()
            .find(|(sub, _)| *sub == key & 255)
            .map(|(_, bytes)| bytes.as_slice())
    };
    join(lookup(NAMES)?, lookup(IDS)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn join_by_button_skip_blanks_and_reject_truncated_definitions() {
        let names = b"\x01i\x02s\x03none\0\x05\0\x03\0\0\0\x09Oak\0\0\0\0\x02 \0\0\0\0\x08Hill\0\0";
        let ids = b"\x04\xff\xff\xff\xff\x06\0\x03\0\0\0\x02\0\0\0\x33\0\0\0\x08\0\0\0\x33\0\0\0\x09\0\0\x01\x01\0";
        assert_eq!(
            join(names, ids).unwrap(),
            [(51, "Hill".into()), (257, "Oak".into())].into()
        );
        assert!(join(ids, names).is_none());
        for end in 0..names.len() {
            assert!(join(&names[..end], ids).is_none());
        }
        for end in 0..ids.len() {
            assert!(join(names, &ids[..end]).is_none());
        }
    }
    #[test]
    #[ignore = "requires revision 530 reference tables and enum group 5, no audio"]
    fn revision_530_catalogue() {
        let cache = DiskCache::open(std::env::var_os("RS2009_CACHE").unwrap()).unwrap();
        let ids = cache.ref_table(6).unwrap();
        let named = titles(&cache).unwrap();
        assert_eq!(ids.ids.len(), 668);
        assert_eq!(named.len(), 576);
        assert!(named.keys().all(|id| ids.ids.binary_search(id).is_ok()));
        assert_eq!(named[&76], "Harmony");
        assert_eq!(named[&36], "Arabian");
        let panel = super::super::Panel::new(Some(std::path::Path::new(
            &std::env::var_os("RS2009_CACHE").unwrap(),
        )));
        assert_eq!(panel.names.len(), 668);
        assert_eq!(panel.names[&76], "Harmony");
        assert_eq!(panel.names[&667], "Track 667");
    }
}
