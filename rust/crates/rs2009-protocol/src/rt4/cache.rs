use crate::{decompress_container, DiskCache, PacketWriter};
use std::io;
fn data(container: &[u8]) -> Option<&[u8]> {
    let len = u32::from_be_bytes(container.get(1..5)?.try_into().ok()?) as usize;
    let header = if container[0] == 0 { 5 } else { 9 };
    container.get(..len.checked_add(header)?)
}

pub fn references(cache: &DiskCache) -> ([u32; 29], Vec<u8>) {
    let mut crcs = [0; 29];
    let mut master = PacketWriter::new();
    master.write_u8(0);
    master.write_u32(29 * 8);
    for (i, crc) in crcs.iter_mut().enumerate() {
        let mut revision = 0;
        if let Some(bytes) = cache
            .read_container(255, i as u16)
            .ok()
            .as_deref()
            .and_then(data)
        {
            *crc = crc32fast::hash(bytes);
            if let Ok(table) = decompress_container(bytes) {
                if table.len() >= 5 && table[0] >= 6 {
                    revision = u32::from_be_bytes(table[1..5].try_into().unwrap());
                }
            }
        } else if i == 24 {
            *crc = 609698396;
        }
        master.write_u32(*crc);
        master.write_u32(revision);
    }
    (crcs, master.into_bytes())
}

pub fn response(
    index: u8,
    file: u16,
    priority: bool,
    mask: u8,
    container: &[u8],
) -> io::Result<Vec<u8>> {
    let bytes = data(container)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "truncated JS5 container"))?;
    let mut out = vec![index];
    out.extend(file.to_be_bytes());
    out.push(bytes[0] | if priority { 0 } else { 128 });
    for &byte in &bytes[1..] {
        if out.len() % 512 == 0 {
            out.push(255);
        }
        out.push(byte);
    }
    for b in &mut out {
        *b ^= mask;
    }
    Ok(out)
}
#[test]
fn js5_boundaries() {
    let mut data = vec![0, 0, 0, 2, 0];
    data.extend([1; 512]);
    data.extend([2, 3]);
    let out = response(3, 45, false, 0, &data).unwrap();
    assert_eq!(&out[..8], &[3, 0, 45, 128, 0, 0, 2, 0]);
    assert_eq!(out[512], 255);
    assert_eq!(out.len(), 521);
}
